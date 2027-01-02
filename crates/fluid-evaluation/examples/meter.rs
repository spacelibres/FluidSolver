//! Offline development recorder. The measured executable never links this package.
use fluid_evaluation::{Case, assess, read_field};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Instant, SystemTime, UNIX_EPOCH},
};
const CONFIG: [&str; 6] = ["b1-128", "b1-256", "b2-128", "b2-256", "b2-512", "b3"];
const LIST: &str = include_str!("../../../research/manifests/STEADY_INPUTS.csv");
const FIELDS: &str = include_str!("../../../research/manifests/BASELINE_FIELDS.csv");
const HEADER: &str = "process,round,config,parent,n,kind,status,geometry_ns,solve_ns,query_ns,check_ns,check_calls,total_ns,calls,points_per_call,signature,group_ns,empty_ns,startup_ns,input_file_ns,receive_ns,parse_ns,serialize_ns,send_ns,wrapper_wall_s,cpu_s,peak_bytes,reference_ns,assessment_ns,matched_bytes,source_field";
#[derive(Clone, Copy)]
struct Input {
    parent: &'static str,
    n: usize,
    path: &'static str,
    digest: &'static str,
    bytes: usize,
}
fn hex(input: &[u8]) -> String {
    format!("{:x}", Sha256::digest(input))
}
fn inputs() -> Vec<Input> {
    assert_eq!(
        hex(LIST.replace("\r\n", "\n").as_bytes()),
        "514610b3f1873f7263fc7774153524632c25f5b06d8079065b6bbd72f0c23b1c"
    );
    LIST.lines()
        .skip(1)
        .map(|l| {
            let x: Vec<_> = l.split(',').collect();
            assert_eq!(&x[3..7], ["256", "rest", "development-only", "false"]);
            Input {
                parent: x[0],
                n: x[2].parse().unwrap(),
                path: x[7],
                bytes: x[8].parse().unwrap(),
                digest: x[9],
            }
        })
        .collect()
}

struct Job {
    config: &'static str,
    mode: &'static str,
    inputs: Vec<Input>,
}
fn schedule(phase: &str, round: usize) -> Vec<Job> {
    let data = inputs();
    let mut jobs = vec![];
    for mode in ["one", "full", "ready", "switch", "resize"] {
        let selected = match phase {
            "verify" => true,
            "cold" => matches!(mode, "one" | "full"),
            "warm" => mode == "ready",
            "change" => matches!(mode, "switch" | "resize"),
            _ => panic!("phase"),
        };
        if !selected {
            continue;
        }
        for &case in &data {
            if mode == "switch" && case.parent != data[0].parent {
                continue;
            }
            let mut pair = vec![case];
            if mode == "switch" {
                pair.push(
                    *data
                        .iter()
                        .find(|b| b.n == case.n && b.parent != case.parent)
                        .unwrap(),
                );
            }
            if mode == "resize" {
                let n = if case.n == 16 { 4 } else { 2 * case.n };
                pair.push(
                    *data
                        .iter()
                        .find(|b| b.n == n && b.parent == case.parent)
                        .unwrap(),
                );
            }
            for k in 0..CONFIG.len() {
                jobs.push(Job {
                    mode,
                    config: CONFIG[(k + round - 1) % 6],
                    inputs: pair.clone(),
                });
            }
        }
    }
    jobs
}

fn check_values(bytes: &[u8], expected: &[[f64; 4]], kind: &str, n: usize, sig: u64) {
    let expected_count = match kind {
        "cold-one" | "ready-one" => 1,
        "ready-batch" => 10_000,
        _ => n * n * n,
    };
    assert_eq!(bytes.len(), expected_count * 32);
    let mut observed = 0u64;
    for (j, record) in bytes.as_chunks::<32>().0.iter().enumerate() {
        let index = match kind {
            "cold-one" | "ready-one" => n * n * n / 2 + n * n / 2 + n / 2,
            "ready-batch" => (11 + 37 * j) % expected.len(),
            _ => j,
        };
        for (v, word) in expected[index].iter().zip(record.as_chunks::<8>().0) {
            assert_eq!(*word, v.to_le_bytes(), "output mismatch at {j}");
            observed = observed.rotate_left(9).wrapping_add(v.to_bits());
        }
    }
    assert_eq!(observed, sig);
}
struct Runner {
    exe: PathBuf,
    limit: PathBuf,
    folder: PathBuf,
    round: usize,
}
fn split(data: &str) -> Vec<&str> {
    data.split(',').collect()
}
fn number(s: &str) -> u128 {
    s.parse().unwrap()
}

impl Runner {
    fn measure(&self, process: usize, job: Job) {
        let Job {
            config,
            mode,
            inputs,
        } = job;
        let mut payload = vec![];
        let mut io_time = 0;
        for case in &inputs {
            let clock = Instant::now();
            let input = fs::read(case.path).unwrap();
            io_time += clock.elapsed().as_nanos();
            assert_eq!(input.len(), case.bytes);
            assert_eq!(hex(&input), case.digest);
            if !payload.is_empty() {
                payload.push(30);
            }
            payload.extend_from_slice(&input);
        }
        let mut cmd = Command::new(&self.limit);
        cmd.current_dir(&self.folder)
            .env_clear()
            .env("SystemRoot", env::var_os("SystemRoot").unwrap())
            .arg(&self.exe)
            .args([config, mode])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let mut child = cmd.spawn().unwrap();
        child.stdin.take().unwrap().write_all(&payload).unwrap();
        let raw = child.wait_with_output().unwrap();
        let logs = String::from_utf8(raw.stderr).unwrap();
        assert!(raw.status.success(), "{logs}");
        let cost = split(logs.lines().find(|l| l.starts_with("cost,")).expect("cost"));
        let limits: Vec<_> = logs
            .split_whitespace()
            .filter_map(|s| s.split_once('=').map(|v| v.1))
            .collect();
        assert_eq!(limits.len(), 3, "{logs}");
        assert!(
            limits[0].parse::<f64>().unwrap() <= 180.
                && number(limits[2]) <= 5 * 1024 * 1024 * 1024
                && raw.stdout.len() < 64 * 1024 * 1024
        );
        assert_eq!(cost.len(), 8);
        let startup = number(cost[1]).checked_sub(stamp).expect("clock drift");
        let overall = number(cost[5]);
        let empty = number(cost[4]);
        let mut buf = raw.stdout.as_slice();
        let kinds: &[&str] = match mode {
            "one" => &["cold-one"],
            "full" => &["cold-full"],
            "ready" => &["prepare", "ready-one", "ready-batch"],
            "switch" => &["pair-first", "pair-second"],
            "resize" => &["grid-first", "grid-rebuild"],
            _ => unreachable!(),
        };
        let mut summed = 0;
        for (pos, &kind) in kinds.iter().enumerate() {
            let row_end = buf.iter().position(|x| *x == 10).unwrap();
            let parts = split(std::str::from_utf8(&buf[..row_end]).unwrap());
            let [
                label,
                status,
                geom,
                solve,
                query,
                check,
                total,
                calls,
                signature,
                points,
            ] = parts.as_slice()
            else {
                panic!("wire")
            };
            assert_eq!(*label, kind);
            let total = number(total);
            let calls = number(calls);
            let count = number(points) as usize;
            assert_eq!(total, number(geom) + number(solve) + number(query));
            let checks = if kind.starts_with("ready-") {
                assert!(total >= 100_000_000 && calls > 0);
                calls
            } else {
                assert_eq!(calls, 1);
                if kind == "prepare" { 0 } else { 64 }
            };
            summed += total;
            buf = &buf[row_end + 1..];
            let (values, tail) = buf.split_at(count * 32);
            buf = tail;
            let case = inputs[if mode == "ready" { 0 } else { pos }];
            let n = case.n;
            let mut rows = FIELDS
                .lines()
                .skip(1)
                .map(split)
                .filter(|x| x[1] == case.parent && number(x[2]) == n as u128 && x[3] == config);
            let pinned = rows.next().unwrap();
            assert!(rows.next().is_none());
            assert_eq!(*status, pinned[4]);
            let id = pinned[0];
            let text = fs::read_to_string(format!("results/{id}/field.csv")).unwrap();
            assert_eq!(hex(text.as_bytes()), pinned[26]);
            let start = Instant::now();
            let fixture = Case::load(Path::new("."), case.parent, n).unwrap();
            let reference = start.elapsed().as_nanos();
            let field = read_field(&fixture.grid, &text).unwrap();
            check_values(values, &field, kind, n, signature.parse().unwrap());
            let start = Instant::now();
            let result = assess(&fixture, &field).unwrap();
            let assessment = start.elapsed().as_nanos();
            for (gate, pass) in result.gates.iter().zip(&pinned[23..26]) {
                assert_eq!(
                    gate.failed.is_empty(),
                    match *pass {
                        "True" => true,
                        "False" => false,
                        _ => panic!("gate"),
                    }
                );
            }
            let mut cells = vec![
                process.to_string(),
                self.round.to_string(),
                config.into(),
                case.parent.into(),
                n.to_string(),
                kind.into(),
                status.to_string(),
            ];
            cells.extend([geom, solve, query, check].map(|v| v.to_string()));
            cells.extend(
                [
                    checks,
                    total,
                    calls,
                    count as u128,
                    number(signature),
                    overall,
                    empty,
                    startup,
                    io_time,
                ]
                .map(|x| x.to_string()),
            );
            cells.extend(
                [
                    cost[2], cost[3], cost[6], cost[7], limits[0], limits[1], limits[2],
                ]
                .map(str::to_string),
            );
            cells.extend([reference, assessment, values.len() as u128].map(|x| x.to_string()));
            cells.push(id.into());
            assert_eq!(cells.len(), split(HEADER).len());
            println!("{}", cells.join(","));
        }
        assert!(buf.is_empty());
        if mode != "ready" {
            assert!(overall >= summed);
        }
    }
}
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let [phase, round, folder] = args.as_slice() else {
        panic!("phase round empty-dir")
    };
    let round: usize = round.parse().unwrap();
    assert!(
        (1..=match phase.as_str() {
            "verify" | "change" => 1,
            "cold" => 5,
            "warm" => 7,
            _ => 0,
        })
            .contains(&round)
    );
    let folder = fs::canonicalize(folder).unwrap();
    assert!(fs::read_dir(&folder).unwrap().next().is_none());
    let runner = Runner {
        round,
        folder,
        limit: fs::canonicalize("tmp/limit.exe").unwrap(),
        exe: env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("measure.exe"),
    };
    println!("{HEADER}");
    for (j, job) in schedule(phase, round).into_iter().enumerate() {
        runner.measure(j + 1, job);
    }
    assert!(fs::read_dir(&runner.folder).unwrap().next().is_none());
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schedule_covers_every_case_and_rotates() {
        assert_eq!(schedule("verify", 1).len(), 162);
        assert_eq!(schedule("change", 1).len(), 54);
        for r in 1..=7 {
            for (mode, count) in [("cold", 72), ("warm", 36)] {
                let j = schedule(mode, r);
                assert_eq!(j.len(), count);
                for b in j.as_chunks::<6>().0 {
                    for (i, x) in b.iter().enumerate() {
                        assert_eq!(x.config, CONFIG[(i + r - 1) % 6]);
                    }
                }
            }
        }
    }
    #[test]
    #[should_panic(expected = "output mismatch")]
    fn rejects_one_bit_even_with_a_matching_reference_signature() {
        let mut data = [0; 32];
        data[31] = 1;
        check_values(&data, &[[0.; 4]; 64], "cold-one", 4, 0);
    }
}
