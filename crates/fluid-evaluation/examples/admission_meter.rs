//! Offline development recorder. The measured executable never links this package.
use fluid_evaluation::{Grid, read_field};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

#[path = "meter/values.rs"]
mod values;
use values::check_values;
const CONFIG: [&str; 6] = ["admit", "flood", "defer", "instant", "locked", "repair"];
const O: &str = include_str!("../../../research/manifests/ADMISSION.csv");
const W: &str = include_str!("../../../research/manifests/CHAIN.csv");
const HEADER: &str = "process,round,config,parent,n,kind,status,geometry_ns,solve_ns,query_ns,check_ns,check_calls,total_ns,calls,points_per_call,signature,group_ns,empty_ns,startup_ns,input_file_ns,receive_ns,parse_ns,serialize_ns,send_ns,wrapper_wall_s,cpu_s,peak_bytes,reference_ns,assessment_ns,matched_bytes,source_field,pass_1";

#[derive(Clone, Copy)]
struct Input {
    parent: &'static str,
    n: usize,
}
impl Input {
    fn row(&self, config: &str) -> Vec<&'static str> {
        let source = if self.parent.starts_with('O') { O } else { W };
        let mut rows =
            source.lines().skip(1).map(split).filter(|r| {
                r[1] == self.parent && number(r[2]) == self.n as u128 && r[3] == config
            });
        let result = rows.next().expect("missing control");
        assert!(rows.next().is_none());
        result
    }
}
fn hex(input: &[u8]) -> String {
    format!("{:x}", Sha256::digest(input))
}
struct Job {
    config: &'static str,
    mode: &'static str,
    inputs: Vec<Input>,
}
fn schedule(phase: &str, round: usize, block: usize) -> Vec<Job> {
    assert!(block < 4);
    let mut jobs = vec![];
    let data = if block < 2 { O } else { W };
    let data: Vec<_> = data
        .lines()
        .skip(1)
        .map(split)
        .filter(|r| r[1].starts_with(['O', 'W']) && r[3] == "admit")
        .map(|r| Input {
            parent: r[1],
            n: r[2].parse().unwrap(),
        })
        .collect();
    assert_eq!(data.len(), 24);
    let offset = 12 * (block % 2);
    let data = &data[offset..offset + 12];
    let modes: &[&str] = match phase {
        "cold" => &["one", "full"],
        "warm" => &["ready"],
        "change" => &["switch", "resize"],
        _ => panic!("phase"),
    };
    for &mode in modes {
        for (j, case) in data.iter().enumerate() {
            let mut pair = vec![*case];
            match mode {
                "switch" if j % 4 < 2 => pair.push(data[j + 2]),
                "resize" if j % 2 == 0 => pair.push(data[j + 1]),
                "switch" | "resize" => continue,
                _ => (),
            }
            for k in 0..6 {
                jobs.push(Job {
                    mode,
                    config: CONFIG[(j + k + round - 1) % 6],
                    inputs: pair.clone(),
                });
            }
        }
    }
    jobs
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
            let row = case.row(config);
            let clock = Instant::now();
            let input = fs::read(format!("results/{}/{}/force.csv", row[0], case.n)).unwrap();
            io_time += clock.elapsed().as_nanos();
            assert_eq!(hex(&input), row[4]);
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
            .args(["--timed", config, mode])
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
            "ready" if inputs[0].row(config)[10].starts_with("refused-") => &["prepare"],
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
            let refused = status.starts_with("refused-");
            assert_eq!(*label, if refused { "refused" } else { kind });
            if refused {
                assert_eq!((*query, *check, *signature, *points), ("0", "0", "0", "0"));
            }
            let total = number(total);
            let calls = number(calls);
            let count = number(points) as usize;
            assert_eq!(total, number(geom) + number(solve) + number(query));
            let checks = if kind.starts_with("ready-") {
                assert!(total >= 100_000_000 && calls > 0);
                calls
            } else {
                assert_eq!(calls, 1);
                if refused || kind == "prepare" { 0 } else { 64 }
            };
            summed += total;
            buf = &buf[row_end + 1..];
            let (values, tail) = buf.split_at(count * 32);
            buf = tail;
            let case = inputs[if mode == "ready" { 0 } else { pos }];
            let n = case.n;
            let pinned = case.row(config);
            assert_eq!(*status, pinned[10]);
            let id = pinned[0];
            let start = Instant::now();
            let text = fs::read_to_string(format!("results/{id}/{n}/{config}.csv")).unwrap();
            assert_eq!(hex(text.as_bytes()), pinned[5]);
            let reference = start.elapsed().as_nanos();
            let start = Instant::now();
            if refused {
                assert!(text.is_empty() && values.is_empty() && pinned[33].is_empty());
            } else {
                let field = read_field(&Grid::new(n).unwrap(), &text).unwrap();
                check_values(values, &field, kind, n, signature.parse().unwrap());
            }
            let assessment = start.elapsed().as_nanos();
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
            cells.push((pinned[33] == "true").to_string());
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
    let [phase, round, block, folder] = args.as_slice() else {
        panic!("phase round block empty-dir")
    };
    let round: usize = round.parse().unwrap();
    assert!(
        (1..=match phase.as_str() {
            "change" => 1,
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
            .join("mixed.exe"),
    };
    println!("{HEADER}");
    for (j, job) in schedule(phase, round, block.parse().unwrap())
        .into_iter()
        .enumerate()
    {
        runner.measure(j + 1, job);
    }
    assert!(fs::read_dir(&runner.folder).unwrap().next().is_none());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotations_cover_the_archive() {
        for r in 1..=7 {
            for block in 0..4 {
                for (phase, count) in [("cold", 144), ("warm", 72), ("change", 72)] {
                    let jobs = schedule(phase, r, block);
                    assert_eq!(jobs.len(), count);
                    for group in jobs.chunks_exact(6) {
                        let names = group
                            .iter()
                            .map(|x| x.config)
                            .collect::<std::collections::BTreeSet<_>>();
                        assert_eq!(names.len(), 6);
                        for job in group {
                            let first = job.inputs[0];
                            if job.mode == "switch" {
                                assert_eq!(first.n, job.inputs[1].n);
                                assert_ne!(first.parent, job.inputs[1].parent);
                            }
                            if job.mode == "resize" {
                                assert_ne!(first.n, job.inputs[1].n);
                                assert_eq!(first.parent, job.inputs[1].parent);
                            }
                        }
                    }
                }
            }
        }
    }
}
