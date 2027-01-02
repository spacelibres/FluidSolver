//! Replay each field in isolation. Only the evaluator can see both endpoints.
use super::{
    BTreeMap, Direction, Field, Grid, TAU, Truth, digest, errors, force, num, read, read_field,
};
use fluid_evaluation::{balance, compare};
use std::{
    env, fs,
    io::Write,
    process::{Command, Stdio},
};

const MODES: [&str; 6] = [
    "trace-loop",
    "direct-read",
    "fine-read",
    "fine-write",
    "fine-both",
    "carry",
];
const HEADER: &str = "family,environment,base,case,offset,n,method,coefficient,other,strong,physical_p,physical_u,physical_worst,fields,strict,base_sha256,field_sha256";

struct Output {
    field: Field,
    hash: String,
    coeff: BTreeMap<Direction, [f64; 4]>,
    pass: bool,
}

fn run(r: &[&str], grid: &Grid, scale: f64, z: usize, physical: Option<f64>) -> Vec<Output> {
    let v = physical.unwrap_or(1.);
    let parent_mode = if physical.is_some() {
        "carry"
    } else {
        "return-loop"
    };
    let dir = format!("results/{}/{}", r[0], grid.n);
    let input = read(&format!("{dir}/force.csv"));
    let parent = read(&format!("{dir}/{parent_mode}.csv"));
    let previous = read(&format!("{dir}/{parent_mode}.log"));
    for (s, h) in [(&input, r[4]), (&parent, r[5]), (&previous, r[6])] {
        assert_eq!(digest(s), h);
    }
    let old = read_field(grid, &parent).unwrap();
    let reference = read_field(grid, &read(&format!("{dir}/reference.csv"))).unwrap();
    let f = force(&input, grid.n);
    let baseline = balance(grid, &f, &reference).unwrap();
    let exe = env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("mixed.exe");
    let mut results = vec![];
    let modes: &[&str] = if physical.is_some() {
        &["carry-physical"]
    } else {
        &MODES
    };
    for &method in modes {
        let mut child = Command::new(fs::canonicalize("tmp/limit.exe").unwrap())
            .arg(&exe)
            .arg(method)
            .args(physical.map(|u| u.to_string()))
            .current_dir(format!("{dir}/blank"))
            .env_clear()
            .env("SystemRoot", env::var_os("SystemRoot").unwrap())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let raw = child.wait_with_output().unwrap();
        let log = String::from_utf8(raw.stderr).unwrap();
        assert!(raw.status.success(), "{method} {log}");
        let stable = |s: &&str| {
            !["strong,", "wall=", "repair,"]
                .iter()
                .any(|p| s.starts_with(p))
        };
        assert!(
            log.lines()
                .filter(stable)
                .eq(previous.lines().filter(stable))
        );
        assert!(log.lines().any(|s| s.starts_with("repair,0,")));
        if physical.is_some() {
            let stable = |s: &&str| !s.starts_with("wall=");
            assert!(
                log.lines()
                    .filter(stable)
                    .eq(previous.lines().filter(stable))
            );
        }
        let mut coeff = BTreeMap::new();
        for line in log.lines().filter(|s| s.starts_with("strong,")) {
            let t: Vec<_> = line.split(',').collect();
            assert_eq!(t.len(), 9);
            let key = [1, 2, 3].map(|j| t[j].parse::<i32>().unwrap());
            assert_eq!(t[4].parse::<usize>().unwrap(), z);
            assert_eq!(key[z], 0);
            let values = [5, 6, 7, 8].map(|j| num(t[j]));
            assert!(coeff.insert(key, values).is_none());
        }
        assert_eq!(coeff.len(), 4);
        let text = String::from_utf8(raw.stdout).unwrap();
        let hash = digest(&text);
        if method == "trace-loop" {
            assert_eq!(hash, r[5]);
        }
        let field = read_field(grid, &text).unwrap();
        for (a, b) in field.iter().zip(&old) {
            for j in 0..4 {
                if j != z {
                    let unit = if j == 3 { v * v } else { v };
                    assert_eq!(a[j].to_bits(), (b[j] * unit).to_bits());
                }
            }
        }
        if v == 0.5 {
            for (x, y) in field.iter().zip(&old) {
                assert_eq!(x[z].to_bits(), (y[z] * v).to_bits());
            }
        }
        let unit_field: Field = field
            .iter()
            .map(|p| [p[0] / v, p[1] / v, p[2] / v, p[3] / (v * v)])
            .collect();
        let b = balance(grid, &f, &unit_field).unwrap();
        let c = compare(grid, &unit_field, &reference, scale).unwrap();
        let pass = b.divergence.peak <= 1e-10
            && b.velocity_mean.iter().all(|x| x.abs() <= 1e-10)
            && b.momentum.rms <= 1.1 * baseline.momentum.rms + 1e-8
            && b.momentum.peak <= 1.1 * baseline.momentum.peak + 1e-8
            && b.energy_gap.abs() <= 1.1 * baseline.energy_gap.abs() + 1e-8
            && b.seam_links_checked == 6 * grid.n.pow(2)
            && [3, 4].iter().all(|&j| {
                let m = &c.fields[j];
                !m.summary.floor_active
                    && m.summary.relative < 0.01
                    && m.gradient.scaled <= 0.02
                    && m.rotation.scaled <= 0.02
            });
        results.push(Output {
            field,
            hash,
            coeff,
            pass,
        });
    }
    if physical.is_some() {
        return results;
    }
    assert_eq!(results[0].coeff, results[3].coeff);
    assert_eq!(results[2].coeff, results[4].coeff);
    for (key, v) in &results[4].coeff {
        assert_eq!(v[..2], results[5].coeff[key][..2]);
    }
    results
}

fn spectral(a: &Output, b: &Output, t: &Truth) -> String {
    let [s] = t.harmonics.as_slice() else {
        return ",,".into();
    };
    assert!(s.side && !s.pressure);
    let k = s.d.map(|i| TAU * f64::from(i));
    let amp = s.height / (0.05 * k.iter().map(|v| v * v).sum::<f64>().sqrt());
    let mut signal = 0.;
    let mut other = 0.;
    assert!(a.coeff.contains_key(&s.d));
    for (key, l) in &a.coeff {
        let r = b.coeff[key];
        let [x, y] = [0, 1].map(|j| ((r[j] - l[j]) + (r[j + 2] - l[j + 2])) * 2. / amp);
        if *key == s.d || *key == s.d.map(|i| -i) {
            let sign = if *key == s.d { 1. } else { -1. };
            signal += 0.5 * ((x - s.phase.sin()).powi(2) + (y + sign * s.phase.cos()).powi(2));
        } else {
            other += 0.5 * (x * x + y * y);
        }
    }
    format!(
        "{:e},{:e},{:e}",
        signal.sqrt(),
        other.sqrt(),
        (signal + other).sqrt()
    )
}

#[derive(Default)]
pub(super) struct Replay {
    cache: BTreeMap<(String, usize), Vec<Output>>,
}
impl Replay {
    pub(super) fn scaled(
        &mut self,
        row: &[&str],
        grid: &Grid,
        scale: f64,
        z: usize,
        unit: f64,
    ) -> (Field, String, bool) {
        let out = &self
            .cache
            .entry((row[1].to_string(), grid.n))
            .or_insert_with(|| run(row, grid, scale, z, Some(unit)))[0];
        (out.field.clone(), out.hash.clone(), out.pass)
    }
    pub(super) fn header() {
        println!("{HEADER}");
    }
    pub(super) fn pair(
        &mut self,
        rows: [&[&str]; 2],
        r: &[&str],
        grid: &Grid,
        unit: &Truth,
        physical: &Truth,
        offset: usize,
    ) {
        let n = grid.n;
        let v = num(r[12]) / (0.05 * num(r[11]));
        let z = unit.harmonics[0].z;
        let [base, id] = rows.map(|d| d[1]);
        for row in rows {
            self.cache
                .entry((row[1].to_owned(), n))
                .or_insert_with(|| run(row, grid, num(r[3]), z, None));
        }
        let [a, b] = [base, id].map(|key| &self.cache[&(key.to_owned(), n)]);
        for ((x, y), method) in a.iter().zip(b).zip(MODES) {
            let modes = spectral(x, y, unit);
            let [p, u, w] = errors(&x.field, &y.field, physical, n, v);
            let fields = x.pass && y.pass;
            let strict = fields && p < 0.01 && u < 0.01 && w < 0.01;
            println!(
                "{},{},{base},{id},{offset},{n},{method},{modes},{p:e},{u:e},{w:e},{fields},{strict},{},{}",
                r[16], r[15], x.hash, y.hash
            );
        }
        // The changed input is never the base of another pair.
        self.cache.remove(&(id.to_owned(), n));
    }
}
