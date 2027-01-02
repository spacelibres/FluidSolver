//! Replay velocity assembly against the original isolate and no-side fields.
use fluid_evaluation::{Field, Grid, balance, compare, read_field};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    f64::consts::TAU,
    fs,
    io::Write,
    process::{Command, Stdio},
};
type Record<'a> = Vec<&'a str>;

fn artifact(row: &Record<'_>, index: usize, ext: &str) -> String {
    let path = format!("results/{}/{}/{}.{}", row[0], row[2], row[3], ext);
    let data = fs::read_to_string(path).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(data.as_bytes())), row[index]);
    data
}

fn centered(mut v: Vec<f64>) -> Vec<f64> {
    let avg = v.iter().sum::<f64>() / v.len() as f64;
    v.iter_mut().for_each(|x| *x -= avg);
    v
}

type Direction = [i32; 3];
fn num(x: &str) -> f64 {
    let y = x.parse::<f64>().unwrap();
    assert!(y.is_finite());
    y
}

fn force(r: &Record<'_>, n: usize) -> Vec<[f64; 3]> {
    let data = fs::read_to_string(format!("results/{}/{n}/force.csv", r[0])).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(data.as_bytes())), r[4]);
    let mut v = vec![];
    for (i, l) in data.lines().skip(1).enumerate() {
        let f = l.split(',').collect::<Vec<_>>();
        assert_eq!(f.len(), 7);
        assert_eq!(
            [0, 1, 2, 3].map(|a| f[a].parse::<usize>().unwrap()),
            [n, i % n, i / n % n, i / n / n]
        );
        v.push([4, 5, 6].map(|j| num(f[j])));
    }
    assert_eq!(v.len(), n.pow(3));
    v
}

#[path = "identification_audit/signal.rs"]
mod signal;
use signal::Signal;
fn digest(v: &[u8]) -> String {
    format!("{:x}", Sha256::digest(v))
}

struct Output {
    field: Field,
    prev: Field,
    addition: Vec<[f64; 3]>,
    pair: bool,
    hash: String,
}
fn run(r: &Record<'_>, quiet: &Record<'_>, n: usize, scale: f64) -> Output {
    let dir = format!("results/{}/{n}", r[0]);
    let input = fs::read(format!("{dir}/force.csv")).unwrap();
    assert_eq!(digest(&input), r[4]);
    let worker = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("mixed.exe");
    let mut child = Command::new(fs::canonicalize("tmp/limit.exe").unwrap())
        .arg(worker)
        .arg("joined")
        .env_clear()
        .env("SystemRoot", std::env::var_os("SystemRoot").unwrap())
        .current_dir(format!("{dir}/blank"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(&input).unwrap();
    let raw = child.wait_with_output().unwrap();
    assert!(raw.status.success());

    let hash = digest(&raw.stdout);
    let grid = Grid::new(n).unwrap();
    let field = read_field(&grid, std::str::from_utf8(&raw.stdout).unwrap()).unwrap();
    let prev = read_field(&grid, &artifact(r, 5, "csv")).unwrap();
    let coarse = read_field(&grid, &artifact(quiet, 5, "csv")).unwrap();
    let trace = std::str::from_utf8(&raw.stderr).unwrap();
    let old = artifact(r, 6, "log");
    let common = |s: &&str| !s.starts_with("wall=") && !s.starts_with("join,");
    assert!(old.lines().filter(common).eq(trace.lines().filter(common)));
    let terms: Vec<_> = trace
        .lines()
        .filter_map(|l| l.strip_prefix("join,"))
        .map(|s| {
            let parts: Vec<_> = s.split(',').map(num).collect();
            assert_eq!(parts.len(), 9);
            parts
        })
        .collect();
    assert!(matches!(terms.len(), 0 | 2));
    if terms.is_empty() {
        assert_eq!(hash, r[5]);
    }
    let mut addition = vec![];
    for (i, p) in coarse.iter().enumerate() {
        let point = [i % n, i / n % n, i / n / n].map(|j| (j as f64 + 0.5) / n as f64);
        let mut group = [0.; 3];
        let mut seq = [p[0], p[1], p[2]];
        for t in &terms {
            let angle = t[0] * point[0] + t[1] * point[1] + t[2] * point[2];
            for j in 0..3 {
                let z = angle + 0.5 * t[j] / n as f64;
                let value = t[3 + 2 * j] * z.cos() - t[4 + 2 * j] * z.sin();
                group[j] += value;
                seq[j] += value;
            }
        }
        for j in 0..3 {
            assert_eq!(seq[j].to_bits(), prev[i][j].to_bits());
            assert_eq!((p[j] + group[j]).to_bits(), field[i][j].to_bits());
        }
        assert_eq!(field[i][3].to_bits(), prev[i][3].to_bits());
        addition.push(group);
    }
    let target = read_field(
        &grid,
        &fs::read_to_string(format!("{dir}/reference.csv")).unwrap(),
    )
    .unwrap();
    let f = force(r, n);
    let reference = balance(&grid, &f, &target).unwrap();
    let observed = balance(&grid, &f, &field).unwrap();
    assert!(
        observed.divergence.peak <= 1e-10
            && observed.velocity_mean.iter().all(|v| v.abs() <= 1e-10)
    );
    assert!(observed.momentum.rms <= 1.1 * reference.momentum.rms + 1e-8);
    assert!(observed.momentum.peak <= 1.1 * reference.momentum.peak + 1e-8);
    assert!(observed.energy_gap.abs() <= 1.1 * reference.energy_gap.abs() + 1e-8);
    assert_eq!(observed.seam_links_checked, 6 * n * n);
    let err = compare(&grid, &field, &target, scale).unwrap();
    for m in [&err.fields[4], &err.fields[3]] {
        assert!(
            !m.summary.floor_active
                && m.summary.relative < 0.01
                && m.gradient.scaled <= 0.02
                && m.rotation.scaled <= 0.02
        );
    }
    Output {
        field,
        prev,
        addition,
        pair: !terms.is_empty(),
        hash,
    }
}
fn main() {
    let csv = fs::read_to_string("research/manifests/IDENTIFICATION.csv").unwrap();
    let mut rows = BTreeMap::new();
    for line in csv.lines().skip(1) {
        let r: Vec<_> = line.split(',').collect();
        assert_eq!(r.len(), 34);
        assert!(rows.insert((r[1], r[2], r[3]), r).is_none());
    }
    assert_eq!(rows.len(), 3360);
    let mut cache = BTreeMap::new();
    println!(
        "base,case,n,side,eligible,pair,estimate_u,separate_u,joined_u,p_err,joint,field_sha256,base_sha256"
    );
    let mut count = 0;
    for (file, prefix, width) in [("LONGITUDINAL", "Q", 7), ("IDENTIFICATION", "R", 8)] {
        let spec = fs::read_to_string(format!("research/manifests/{file}_DESIGN.csv")).unwrap();
        let cases: Vec<_> = spec
            .lines()
            .skip(1)
            .map(|l| l.split(',').collect::<Vec<_>>())
            .collect();
        assert_eq!(cases.len(), 2 * width);
        for (index, r) in cases.iter().enumerate() {
            let id = r[0];
            assert_eq!(id, format!("{prefix}{index}"));
            if index % width == 0 {
                continue;
            }
            let parent = &cases[index - index % width];
            assert_eq!(parent[2..9], r[2..9]);
            assert_eq!(Signal::from_row(parent).height, 0.);
            let base = parent[0];
            let s = Signal::from_row(r);
            let eligible = (0..3).any(|j| j != s.z && s.d[j] % 2 == 0);
            for size in ["8", "16"] {
                let n = size.parse::<usize>().unwrap();

                let (truth, u_scale) = s.targets(n);
                for name in [base, id] {
                    cache.entry((name.to_owned(), n)).or_insert_with(|| {
                        run(
                            &rows[&(name, size, "isolate")],
                            &rows[&(name, size, "no-side")],
                            n,
                            num(r[3]).abs().max(num(r[4]).abs()),
                        )
                    });
                }
                let a = &cache[&(base.to_owned(), n)];
                let b = &cache[&(id.to_owned(), n)];
                assert!(!a.pair);
                let mut pre = 0.;
                let mut old = 0.;
                let mut new = 0.;
                let mut pdiff = vec![];
                for (i, target) in truth.iter().enumerate() {
                    for (j, &t) in target[..3].iter().enumerate() {
                        pre += (b.addition[i][j] - t).powi(2);
                        old += (b.prev[i][j] - a.prev[i][j] - t).powi(2);
                        new += (b.field[i][j] - a.field[i][j] - t).powi(2);
                    }
                    pdiff.push(b.field[i][3] - a.field[i][3] - target[3]);
                }
                let relative = |loss: f64, scale: f64| (loss * 2. / n.pow(3) as f64).sqrt() / scale;
                let p_err = relative(centered(pdiff).iter().map(|v| v * v).sum(), s.height.abs());
                let [e, o, v] = [pre, old, new].map(|val| relative(val, u_scale));
                let joint = v < 0.01 && p_err < 0.01;
                println!(
                    "{base},{id},{size},{},{eligible},{},{e:e},{o:e},{v:e},{p_err:e},{joint},{},{}",
                    s.side, b.pair, b.hash, a.hash
                );
                count += 1;
            }
        }
    }
    assert_eq!((count, cache.len()), (52, 60));
}
