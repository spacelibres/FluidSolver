//! Same-round diagnostic for the fixed-work baseline on previously measured loads.
use fluid_evaluation::{Field, Grid, balance, compare, read_field};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Write,
    path::PathBuf,
    process::{Command, Stdio},
};
const O: &str = include_str!("../../../research/manifests/ADMISSION.csv");
const W: &str = include_str!("../../../research/manifests/CHAIN.csv");
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn num(x: &str) -> f64 {
    let z = x.parse::<f64>().unwrap();
    assert!(z.is_finite());
    z
}

fn force(n: usize, text: &str) -> Vec<[f64; 3]> {
    let mut it = text.lines();
    assert_eq!(it.next(), Some("n,i,j,k,fx,fy,fz"));
    let values = it
        .enumerate()
        .map(|(i, l)| {
            let r = l.split(',').collect::<Vec<_>>();
            assert_eq!(r.len(), 7);
            assert_eq!(
                [0, 1, 2, 3].map(|k| r[k].parse::<usize>().unwrap()),
                [n, i % n, i / n % n, i / n / n]
            );
            [4, 5, 6].map(|k| num(r[k]))
        })
        .collect::<Vec<_>>();
    assert_eq!(values.len(), n.pow(3));
    values
}

struct Trial {
    source: String,
    grid: Grid,
    scale: f64,
    target: Field,
    payload: Vec<u8>,
    load: Vec<[f64; 3]>,
    dir: PathBuf,
    exe: PathBuf,
    ceilings: [u64; 5],
}

fn pin(id: &str, n: usize, cfg: &str) -> Vec<&'static str> {
    let file = if id.starts_with('O') { O } else { W };
    let mut rows = file
        .lines()
        .skip(1)
        .map(|s| s.split(',').collect::<Vec<_>>())
        .filter(|r| r[1] == id && r[2] == n.to_string() && r[3] == cfg);
    let r = rows.next().unwrap();
    assert!(rows.next().is_none());
    r
}

fn budgets(id: &str, n: usize) -> [u64; 5] {
    let data = fs::read_to_string("research/manifests/ADMISSION_TIME_RUNS.csv").unwrap();
    assert_eq!(
        digest(data.replace("\r\n", "\n").as_bytes()),
        "93d8d865e63849c666c948a725c2c54a31906987af1cc3323edd37d699d81551"
    );
    let mut out = [0_u64; 5];
    for l in data.lines().skip(1) {
        let q = l.split(',').collect::<Vec<_>>();
        if q[4] == id && q[5] == n.to_string() && q[3] == "admit" && q[6] == "cold-full" {
            let i = q[2].parse::<usize>().unwrap() - 1;
            assert_eq!(q[32], "true");
            assert_eq!(out[i], 0);
            out[i] = q[13].parse().unwrap();
        }
    }
    assert!(out.iter().all(|&t| t > 0));
    out
}

impl Trial {
    fn new(id: &str, n: usize, folder: &str) -> Self {
        let r = pin(id, n, "admit");
        let root = format!("results/{}/{n}", r[0]);
        let input = fs::read_to_string(format!("{root}/force.csv")).unwrap();
        assert_eq!(digest(input.as_bytes()), r[4]);
        let grid = Grid::new(n).unwrap();
        let target = read_field(
            &grid,
            &fs::read_to_string(format!("{root}/reference.csv")).unwrap(),
        )
        .unwrap();
        let load = force(n, &input);
        let spec = if id.starts_with('O') {
            include_str!("../../../research/manifests/ADMISSION_DESIGN.csv")
        } else {
            include_str!("../../../research/manifests/CHAIN_DESIGN.csv")
        };
        let row = spec
            .lines()
            .skip(1)
            .map(|l| l.split(',').collect::<Vec<_>>())
            .find(|r| r[0] == id)
            .unwrap();
        let scale = num(row[3]).abs().max(num(row[4]).abs());
        let exe = env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("measure.exe");
        Self {
            source: id.into(),
            grid,
            target,
            load,
            payload: input.into_bytes(),
            scale,
            dir: fs::canonicalize(folder).unwrap(),
            exe,
            ceilings: budgets(id, n),
        }
    }
    fn measure(&self, round: usize, steps: usize) -> (bool, String) {
        let cfg = if round == 0 && steps == 512 {
            "b2-512".into()
        } else {
            format!("prefix-{steps}")
        };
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
        let n = self.grid.n;
        let source = self.source.as_str();
        assert_eq!(x.len(), 10);
        assert_eq!(x[0], "cold-full");
        assert_eq!(x[7], "1");
        if round > 0 {
            assert_eq!(x[1], "unconverged");
        }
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

        if round == 0 {
            let row = pin(source, n, &format!("b2-{steps}"));
            let text =
                fs::read_to_string(format!("results/{}/{n}/b2-{steps}.csv", row[0])).unwrap();
            assert_eq!(digest(text.as_bytes()), row[5]);
            assert_eq!(x[1], row[10]);
            let expected = read_field(&self.grid, &text).unwrap();
            assert!(
                field
                    .iter()
                    .flatten()
                    .zip(expected.iter().flatten())
                    .all(|(a, b)| a.to_bits() == b.to_bits())
            );
        }
        let hash = digest(data);
        let cmp = compare(&self.grid, &field, &self.target, self.scale).unwrap();
        let (u, p) = (
            cmp.fields[4].summary.relative,
            cmp.fields[3].summary.relative,
        );
        let o = balance(&self.grid, &self.load, &field).unwrap();
        let limit = if round == 0 {
            0
        } else {
            self.ceilings[round - 1]
        };
        let within = total <= limit;
        println!(
            "{source},{n},{round},{steps},{},{limit},{},{},{},{total},{within},{u:e},{p:e},{:e},{:e},{:e},{:e},{},{},{},{hash}",
            x[1],
            x[2],
            x[3],
            x[4],
            o.divergence.peak,
            o.momentum.rms,
            o.momentum.peak,
            o.energy_gap,
            limits[0],
            limits[1],
            limits[2]
        );
        (within, hash)
    }
    fn run(&self) {
        let mut misses = 0;
        for k in 0..=128 {
            let mut saved = None;
            let mut any = false;
            for r in 1..=5 {
                let (hit, hash) = self.measure(r, k);
                assert_eq!(saved.get_or_insert(hash.clone()), &hash);
                any |= hit;
            }
            misses = if any { 0 } else { misses + 1 };
            if misses == 2 {
                break;
            }
        }
    }
}
fn main() {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let [id, size, folder] = args.as_slice() else {
        panic!("id n blank")
    };
    assert!(fs::read_dir(folder).unwrap().next().is_none());
    println!(
        "source,n,round,steps,status,budget_ns,geometry_ns,solve_ns,query_ns,total_ns,within,relative_velocity,relative_pressure,divergence_peak,momentum_rms,momentum_peak,energy_gap,wall_s,cpu_s,peak_bytes,output_sha256_le"
    );
    if id == "verify" {
        assert_eq!(size, "all");
        for family in ["O", "W"] {
            for j in 0..12 {
                for n in [8, 16] {
                    let trial = Trial::new(&format!("{family}{j}"), n, folder);
                    if family == "O" {
                        trial.measure(0, 128);
                    }
                    trial.measure(0, 512);
                }
            }
        }
    } else {
        Trial::new(id, size.parse().unwrap(), folder).run();
    }
    assert!(fs::read_dir(folder).unwrap().next().is_none());
}
