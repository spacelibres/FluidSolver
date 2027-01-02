//! Read-only attribution of old-cut pressure drift on previously seen inputs.
use fluid_evaluation::{Grid, read_field};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    process::{Command, Stdio},
};
type Key = [i32; 3];
type Wave = [f64; 3];
type Pair = [f64; 2];
struct Replay {
    force: BTreeSet<Key>,
    terms: BTreeMap<Key, (Wave, Pair)>,
    field: Vec<f64>,
}
fn digest(v: &[u8]) -> String {
    format!("{:x}", Sha256::digest(v))
}
fn turn(k: Wave, i: usize, n: usize) -> (f64, f64) {
    let x = [i % n, i / n % n, i / n / n].map(|j| (j as f64 + 0.5) / n as f64);
    let angle = k[0] * x[0] + k[1] * x[1] + k[2] * x[2];
    (angle.cos(), angle.sin())
}
fn center(mut x: Vec<f64>) -> Vec<f64> {
    let mean = x.iter().sum::<f64>() / x.len() as f64;
    for v in &mut x {
        *v -= mean;
    }
    x
}
fn replay(r: &[&str], n: usize) -> Replay {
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
        .arg("parts")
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
    assert_eq!(digest(&raw.stdout), r[5]);
    let grid = Grid::new(n).unwrap();
    let field: Vec<_> = read_field(&grid, std::str::from_utf8(&raw.stdout).unwrap())
        .unwrap()
        .into_iter()
        .map(|x| x[3])
        .collect();
    let mut force = BTreeSet::new();
    let mut motion = BTreeSet::new();
    let mut terms = BTreeMap::new();
    let mut passes = 0;
    for l in std::str::from_utf8(&raw.stderr).unwrap().lines() {
        let a: Vec<_> = l.split(',').collect();
        let key = || [1, 2, 3].map(|j| a[j].parse::<i32>().unwrap());
        let value = |j: usize| {
            let z = a[j].parse::<f64>().unwrap();
            assert!(z.is_finite());
            z
        };
        match a[0] {
            "source" => assert!(force.insert(key())),
            "motion" => assert!(motion.insert(key())),
            "part" => assert!(
                terms
                    .insert(key(), ([4, 5, 6].map(value), [7, 8].map(value)))
                    .is_none()
            ),
            "repair" => {
                assert_eq!(a[1], "0");
                passes += 1;
            }
            _ => {}
        }
    }
    assert_eq!(passes, 1);
    assert_eq!(motion, force);
    assert_eq!(force.len(), 4);
    let mut sums = BTreeSet::new();
    for a in &motion {
        for b in &motion {
            let key = [0, 1, 2].map(|j| a[j] + b[j]);
            if key != [0; 3] {
                sums.insert(key);
            }
        }
    }
    assert!(force.is_disjoint(&sums));
    assert_eq!(
        terms.keys().copied().collect::<BTreeSet<_>>(),
        force.union(&sums).copied().collect()
    );
    let rebuilt = center(
        (0..n.pow(3))
            .map(|i| {
                let mut total = 0.;
                for &(k, [a, b]) in terms.values() {
                    let (c, s) = turn(k, i, n);
                    total += a * c - b * s;
                }
                total
            })
            .collect(),
    );
    for (x, y) in field.iter().zip(rebuilt) {
        assert_eq!(x.to_bits(), y.to_bits());
    }
    Replay {
        force,
        terms,
        field,
    }
}
fn norm(x: &[f64]) -> f64 {
    x.iter().map(|v| v * v).sum::<f64>().sqrt()
}
fn main() {
    let data = fs::read_to_string("research/manifests/WEAK.csv").unwrap();
    let mut lookup = BTreeMap::new();
    for l in data.lines().skip(1) {
        let r: Vec<_> = l.split(',').collect();
        if r[3] == "old-cut" {
            assert!(lookup.insert((r[1], r[2]), r).is_none());
        }
    }
    assert_eq!(lookup.len(), 32);
    println!("base,case,n,total,direct,convection,assembly,largest_direct,largest_convection");
    let mut seen = BTreeMap::new();
    let mut count = 0;
    let audit = fs::read_to_string("research/manifests/WEAK_AUDIT.csv").unwrap();
    for line in audit.lines().skip(1) {
        let a: Vec<_> = line.split(',').collect();
        if a[3] != "faint" || a[11] != "true" {
            continue;
        }
        let (base, id, size) = (a[0], a[1], a[2]);
        let n = size.parse::<usize>().unwrap();
        let h = a[4].parse::<f64>().unwrap().abs();
        for name in [base, id] {
            seen.entry((name, size))
                .or_insert_with(|| replay(&lookup[&(name, size)], n));
        }
        let u = &seen[&(base, size)];
        let v = &seen[&(id, size)];
        assert_eq!(u.force, v.force);
        assert!(u.terms.keys().eq(v.terms.keys()));
        let total = center(u.field.iter().zip(&v.field).map(|(x, y)| y - x).collect());
        let mut parts = [vec![0.; total.len()], vec![0.; total.len()]];
        let mut largest = [(0., [0; 3]); 2];
        for (&key, &(k, [x, y])) in &u.terms {
            let (j, [z, w]) = v.terms[&key];
            assert_eq!(j, k);
            let group = usize::from(!u.force.contains(&key));
            let (da, db) = (z - x, w - y);
            if da.hypot(db) > largest[group].0 {
                largest[group] = (da.hypot(db), key);
            }
            for (i, val) in parts[group].iter_mut().enumerate() {
                let (c, s) = turn(k, i, n);
                *val += da * c - db * s;
            }
        }
        let [direct, conv] = parts.map(center);
        let residue: Vec<_> = (0..total.len())
            .map(|i| total[i] - direct[i] - conv[i])
            .collect();
        let scale = h * (total.len() as f64 / 2.).sqrt();
        let [all, f, c, r] = [&total, &direct, &conv, &residue].map(|v| norm(v) / scale);
        assert!((all - a[20].parse::<f64>().unwrap()).abs() < 1e-12);
        let [first, second] = largest.map(|(amp, [x, y, z])| {
            if amp == 0. {
                "none".to_owned()
            } else {
                format!("{x}/{y}/{z}")
            }
        });
        println!("{base},{id},{n},{all:e},{f:e},{c:e},{r:e},{first},{second}");
        count += 1;
    }
    assert_eq!((count, seen.len()), (18, 26));
}
