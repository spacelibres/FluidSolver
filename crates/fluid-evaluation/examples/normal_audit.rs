//! Replay a normal-only change. The worker sees exactly one forcing field.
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
    returned: Vec<f64>,
    field: Field,
    hash: String,
    trace: BTreeMap<Direction, [f64; 4]>,
    step: f64,
}
fn run(r: &Record<'_>, n: usize, scale: f64, mode: &str) -> Output {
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
        .arg(mode)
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
    if matches!(mode, "traced" | "always-both") {
        assert_eq!(hash, r[5]);
    }
    let old = artifact(r, 6, "log");
    let log = std::str::from_utf8(&raw.stderr).unwrap();
    let stable = |s: &&str| {
        let variable = ["coupling,", "candidate,", "join,", "return,", "identify,"];
        !(mode.starts_with("return-") && variable.iter().any(|p| s.starts_with(p)))
            && !["normal,", "repair,", "wall="]
                .iter()
                .any(|prefix| s.starts_with(prefix))
    };
    assert!(old.lines().filter(stable).eq(log.lines().filter(stable)));
    assert!(log.lines().any(|l| l.starts_with("repair,0,")));
    let info: Vec<_> = log
        .lines()
        .find(|l| l.starts_with("identify,"))
        .unwrap()
        .split(',')
        .collect();
    let step = num(info[2]);
    assert!(step > 0.);
    let mut trace = BTreeMap::new();
    for l in log.lines().filter(|l| l.starts_with("normal,")) {
        let parts: Vec<_> = l.split(',').collect();
        assert_eq!(parts.len(), 8);
        let key = [1, 2, 3].map(|j| parts[j].parse::<i32>().unwrap());
        assert_eq!(key[info[1].parse::<usize>().unwrap()], 0);
        let v = [4, 5, 6, 7].map(|j| num(parts[j]));
        assert_eq!(v[0].round(), v[2]);
        assert_eq!(v[1].round(), v[3]);
        assert!(trace.insert(key, v).is_none());
    }
    assert_eq!(trace.len(), 4);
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
    let returned: Vec<_> = log
        .lines()
        .filter_map(|s| s.strip_prefix("return,"))
        .enumerate()
        .map(|(i, s)| {
            let (step, value) = s.split_once(',').unwrap();
            assert_eq!(step.parse::<usize>().unwrap(), i);
            num(value)
        })
        .collect();
    assert_eq!(
        returned.len(),
        match mode {
            "return-once" => 1,
            "return-loop" => 3,
            _ => 0,
        }
    );
    Output {
        returned,
        field,
        hash,
        step,
        trace,
    }
}
fn component(signal: &Signal, n: usize, delta: &[[f64; 3]]) -> f64 {
    let k = signal.d.map(|v| TAU * f64::from(v));
    let expected = signal.height / (0.05 * k.iter().map(|v| v * v).sum::<f64>().sqrt());
    let mut x = 0.;
    let mut y = 0.;
    for (i, row) in delta.iter().enumerate() {
        let coord = [i % n, i / n % n, i / n / n];
        let phase = signal.phase
            + (0..3)
                .map(|j| k[j] * (coord[j] as f64 + 0.5) / n as f64)
                .sum::<f64>();
        x += row[signal.z] * phase.sin();
        y += row[signal.z] * phase.cos();
    }
    let scale = 2. / n.pow(3) as f64;
    (x * scale - expected).hypot(y * scale) / expected.abs()
}

fn readings(left: &Output, right: &Output, key: Direction) -> [f64; 2] {
    let a = left.trace[&key];
    let b = right.trace[&key];
    [0, 2].map(|j| (b[j] - a[j]).hypot(b[j + 1] - a[j + 1]))
}

fn main() {
    let feedback = match std::env::args().nth(1).as_deref() {
        None => None,
        Some("return-once") => Some("return-once"),
        Some("return-loop") => Some("return-loop"),
        _ => panic!("unknown audit"),
    };
    let batch = if feedback.is_some() {
        "SIDEBAND"
    } else {
        "MULTIPEAK"
    };
    let csv = fs::read_to_string(format!("research/manifests/{batch}.csv")).unwrap();
    let mut rows = BTreeMap::new();
    for line in csv.lines().skip(1) {
        let r: Vec<_> = line.split(',').collect();
        assert_eq!(r.len(), 34);
        assert!(rows.insert((r[1], r[2], r[3]), r).is_none());
    }
    assert_eq!(rows.len(), if feedback.is_some() { 928 } else { 864 });
    let cols = if feedback.is_some() {
        ",first_units,last_units"
    } else {
        ""
    };
    let mut cache = BTreeMap::new();
    println!(
        "base,case,n,step,max_before,max_after,key,before_re,before_im,after_re,after_im,raw_bins,rounded_bins,target_bins,p_err,old_u,old_worst,old_strict,raw_u,raw_worst,raw_strict,raw_base_sha256,raw_case_sha256{cols}"
    );
    let mut count = 0;
    let mut groups = vec![("IDENTIFICATION", "R", 8), ("MULTIPEAK", "S", 10)];
    if feedback.is_some() {
        groups.push(("SIDEBAND", "T", 11));
    }
    for (file, prefix, width) in groups {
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

            let signals: Vec<_> = r[9]
                .split('|')
                .map(|raw| {
                    let mut row = r.clone();
                    row[9] = raw;
                    Signal::from_row(&row)
                })
                .collect();
            let z = signals[0].z;
            for size in ["8", "16"] {
                let n = size.parse::<usize>().unwrap();

                let mut truth = vec![[0.; 4]; n.pow(3)];
                let mut ps = 0.;
                let mut us = 0.;
                for s in &signals {
                    let (values, scale) = s.targets(n);
                    ps += s.height.powi(2);
                    us += scale.powi(2);
                    for (dst, src) in truth.iter_mut().zip(values) {
                        for j in 0..4 {
                            dst[j] += src[j];
                        }
                    }
                }

                for name in [base, id] {
                    cache.entry((name.to_owned(), n)).or_insert_with(|| {
                        let methods =
                            feedback.map_or(["traced", "raw-normal"], |m| ["always-both", m]);
                        let pair = methods.map(|mode| {
                            run(
                                &rows[&(
                                    name,
                                    size,
                                    if feedback.is_some() {
                                        "always-both"
                                    } else {
                                        "coupled"
                                    },
                                )],
                                n,
                                num(r[3]).abs().max(num(r[4]).abs()),
                                mode,
                            )
                        });
                        let [old, raw] = &pair;
                        assert_eq!(old.trace, raw.trace);
                        assert_eq!(old.step, raw.step);
                        for (x, y) in old.field.iter().zip(&raw.field) {
                            for j in 0..4 {
                                if j != z {
                                    assert_eq!(x[j].to_bits(), y[j].to_bits());
                                }
                            }
                        }
                        pair
                    });
                }
                let [a, c] = &cache[&(base.to_owned(), n)];
                let [b, d] = &cache[&(id.to_owned(), n)];
                assert_eq!(a.step, b.step);
                let step = a.step;
                let [before, after] = [0, 1].map(|j| {
                    a.trace
                        .keys()
                        .map(|&key| readings(a, b, key)[j])
                        .fold(0., f64::max)
                });
                let mut focus = String::from(",,,,,,,");
                if let Some(s) = signals
                    .iter()
                    .find(|s| s.side && a.trace.contains_key(&s.d))
                {
                    let k = s.d.map(|v| TAU * f64::from(v));
                    let expected =
                        s.height.abs() * k.iter().map(|v| v * v).sum::<f64>().sqrt() / (2. * step);
                    let [raw, rounded] = readings(a, b, s.d);
                    let [x, y, w] = s.d;
                    let u = a.trace[&s.d];
                    let v = b.trace[&s.d];
                    focus = format!(
                        "{x}/{y}/{w},{:e},{:e},{:e},{:e},{raw:e},{rounded:e},{expected:e}",
                        u[0], u[1], v[0], v[1]
                    );
                }
                let errors = |left: &Output, right: &Output| {
                    let mut delta = vec![];
                    let mut pressure = vec![];
                    let mut u = 0.;
                    for ((x, y), t) in left.field.iter().zip(&right.field).zip(&truth) {
                        let v = [0, 1, 2].map(|j| y[j] - x[j]);
                        delta.push(v);
                        for j in 0..3 {
                            u += (v[j] - t[j]).powi(2);
                        }
                        pressure.push(y[3] - x[3] - t[3]);
                    }
                    let p = centered(pressure).iter().map(|x| x * x).sum::<f64>();
                    let pe = (2. * p / (ps * n.pow(3) as f64)).sqrt();
                    let ue = (2. * u / (us * n.pow(3) as f64)).sqrt();
                    let worst = signals
                        .iter()
                        .filter(|s| s.side)
                        .map(|s| component(s, n, &delta))
                        .fold(0., f64::max);
                    assert!([pe, ue, worst].into_iter().all(f64::is_finite));

                    (pe, ue, worst, pe < 0.01 && ue < 0.01 && worst < 0.01)
                };
                let (pe, ue, we, old) = errors(a, b);
                let (p, u, w, raw) = errors(c, d);
                assert_eq!(pe, p);
                let info = if feedback.is_some() {
                    assert!(c.returned.iter().all(|&v| v == 0.));
                    format!(",{:e},{:e}", d.returned[0], d.returned.last().unwrap())
                } else {
                    String::new()
                };
                println!(
                    "{base},{id},{n},{step:e},{before:e},{after:e},{focus},{pe:e},{ue:e},{we:e},{old},{u:e},{w:e},{raw},{},{}{info}",
                    c.hash, d.hash
                );
                count += 1;
            }
        }
    }
    assert_eq!(count, if feedback.is_some() { 104 } else { 64 });
    assert_eq!(cache.len(), if feedback.is_some() { 116 } else { 72 });
}
