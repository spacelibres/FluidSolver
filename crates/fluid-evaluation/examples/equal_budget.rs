//! Independent check of full-field delivery under the frozen development budget.
use fluid_evaluation::{Case, assess, read_field};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
const PREVIOUS: &str = include_str!("../../../research/manifests/BASELINE_FIELDS.csv");
const CHOICES: &str = include_str!("../../../research/manifests/BASELINE_CHOICES.csv");

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn budget(source: &str, n: usize) -> u64 {
    assert_eq!(
        digest(CHOICES.replace("\r\n", "\n").as_bytes()),
        "b3d6190362c604fec038fcc0ece8a1c5716e6c0c504063cd2f4485d8b8b8403b"
    );
    let col = match source {
        "P2-SIM-039" => 4,
        "P2-SIM-041" => 5,
        _ => panic!("source"),
    };
    let values: Vec<u64> = CHOICES
        .lines()
        .skip(1)
        .map(|s| s.split(',').collect::<Vec<_>>())
        .filter(|x| x[0] == n.to_string())
        .map(|x| {
            assert_eq!(x[3], "b3");
            x[col].parse().unwrap()
        })
        .collect();
    assert_eq!(values, [values[0]; 3]);
    values[0]
}
struct Test<'a> {
    case: Case,
    source: &'a str,
    n: usize,
    payload: Vec<u8>,
    limit: u64,
    exe: PathBuf,
    dir: PathBuf,
}
impl Test<'_> {
    fn measure(&self, round: usize, steps: Option<usize>) -> (u64, String) {
        let cfg = steps.map_or_else(|| "b3".to_owned(), |k| format!("prefix-{k}"));
        let mut child = Command::new(fs::canonicalize("tmp/limit.exe").unwrap())
            .current_dir(&self.dir)
            .env_clear()
            .env("SystemRoot", env::var_os("SystemRoot").unwrap())
            .arg(&self.exe)
            .args([cfg.as_str(), "full"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(&self.payload)
            .unwrap();
        let output = child.wait_with_output().unwrap();
        let log = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{log}");
        let limits: Vec<_> = log
            .split_whitespace()
            .filter_map(|s| s.split_once('=').map(|v| v.1))
            .collect();
        assert_eq!(limits.len(), 3);
        assert!(
            limits[0].parse::<f64>().unwrap() < 180.
                && limits[2].parse::<u64>().unwrap() <= 5 * 1024 * 1024 * 1024
        );
        let nl = output.stdout.iter().position(|x| *x == 10).unwrap();
        let header = std::str::from_utf8(&output.stdout[..nl]).unwrap();
        let x: Vec<_> = header.split(',').collect();
        let data = &output.stdout[nl + 1..];
        let n = self.n;
        let source = self.source;
        assert_eq!(x.len(), 10);
        assert_eq!(x[0], "cold-full");
        assert_eq!(x[7], "1");
        assert_eq!(
            x[1],
            if steps.is_some() {
                "unconverged"
            } else {
                "structural"
            }
        );
        assert_eq!(x[9].parse::<usize>().unwrap(), n.pow(3));
        assert_eq!(data.len(), 32 * n.pow(3));
        let total = x[6].parse::<u64>().unwrap();
        assert_eq!(
            total,
            x[2..5]
                .iter()
                .map(|s| s.parse::<u64>().unwrap())
                .sum::<u64>()
        );
        let words = data.as_chunks::<8>().0;
        let sig = words.iter().fold(0u64, |s, &v| {
            s.rotate_left(9).wrapping_add(u64::from_le_bytes(v))
        });
        assert_eq!(sig, x[8].parse::<u64>().unwrap());
        let field: Vec<_> = words
            .as_chunks::<4>()
            .0
            .iter()
            .map(|x| x.map(f64::from_le_bytes))
            .collect();
        if steps.is_none() || steps == Some(128) {
            let name = if steps.is_none() { "b3" } else { "b2-128" };
            let row = PREVIOUS
                .lines()
                .skip(1)
                .map(|s| s.split(',').collect::<Vec<_>>())
                .find(|z| z[1] == source && z[2] == n.to_string() && z[3] == name)
                .unwrap();
            let text = fs::read_to_string(format!("results/{}/field.csv", row[0])).unwrap();
            assert_eq!(digest(text.as_bytes()), row[26]);
            let previous = read_field(&self.case.grid, &text).unwrap();
            assert!(
                field
                    .iter()
                    .flatten()
                    .zip(previous.iter().flatten())
                    .all(|(a, b)| a.to_bits() == b.to_bits())
            );
        }
        let hash = digest(data);
        let a = assess(&self.case, &field).unwrap();
        let u = a.comparison.fields[4].summary.relative;
        let p = a.comparison.fields[3].summary.relative;
        let o = &a.observed;
        let work = steps.map_or(String::new(), |k| k.to_string());
        println!(
            "{source},{n},{round},{cfg},{work},{},{},{},{},{},{total},{},{u:e},{p:e},{:e},{:e},{:e},{:e},{},{},{},{hash}",
            x[1],
            self.limit,
            x[2],
            x[3],
            x[4],
            total <= self.limit,
            o.divergence.peak,
            o.momentum.rms,
            o.momentum.peak,
            o.energy_gap,
            limits[0],
            limits[1],
            limits[2]
        );
        (total, hash)
    }
    fn run(&self, preflight: bool) {
        if preflight {
            self.measure(0, Some(128));
            self.measure(0, None);
            return;
        }
        let mut control = None;
        for r in [1, 3, 5] {
            let (_, hash) = self.measure(r, None);
            assert_eq!(control.get_or_insert(hash.clone()), &hash);
        }
        let mut misses = 0;
        for k in 0..=128 {
            let mut hash = None;
            let mut over = true;
            for r in 1..=5 {
                let (t, h) = self.measure(r, Some(k));
                assert_eq!(hash.get_or_insert(h.clone()), &h);
                over &= t > self.limit;
            }
            misses = if over { misses + 1 } else { 0 };
            if misses == 2 {
                break;
            }
        }
        for r in [2, 4] {
            assert_eq!(self.measure(r, None).1, control.as_ref().unwrap().as_str());
        }
    }
}
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let [mode, folder] = args.as_slice() else {
        panic!("verify|collect empty-dir")
    };
    assert!(matches!(mode.as_str(), "verify" | "collect"));
    let dir = fs::canonicalize(folder).unwrap();
    assert!(fs::read_dir(&dir).unwrap().next().is_none());
    let exe = env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("measure.exe");
    println!(
        "source,n,round,config,steps,status,budget_ns,geometry_ns,solve_ns,query_ns,total_ns,within,relative_velocity,relative_pressure,divergence_peak,momentum_rms,momentum_peak,energy_gap,wall_s,cpu_s,peak_bytes,output_sha256_le"
    );
    for line in include_str!("../../../research/manifests/STEADY_INPUTS.csv")
        .lines()
        .skip(1)
    {
        let x: Vec<_> = line.split(',').collect();
        let source = x[0];
        let n = x[2].parse().unwrap();
        let case = Case::load(Path::new("."), source, n).unwrap();
        let payload = fs::read(x[7]).unwrap();
        assert_eq!(digest(&payload), x[9]);
        let test = Test {
            case,
            source,
            n,
            payload,
            limit: budget(source, n),
            exe: exe.clone(),
            dir: dir.clone(),
        };
        test.run(mode == "verify");
    }
    assert!(fs::read_dir(dir).unwrap().next().is_none());
}
#[test]
fn limits_are_by_case_not_geometric_means() {
    assert_eq!(
        [4, 8, 16].map(|n| budget("P2-SIM-039", n)),
        [22000, 50400, 356800]
    );
    assert_eq!(
        [4, 8, 16].map(|n| budget("P2-SIM-041", n)),
        [19800, 51400, 422300]
    );
}
