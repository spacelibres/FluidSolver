//! Audit paired pressure decisions and transverse controls.
use fluid_evaluation::{Grid, read_field};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, f64::consts::TAU, fs};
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

type Coeff = [f64; 2];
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
struct Readout {
    before: Coeff,
    after: Coeff,
    small: bool,
    take: bool,
    added: usize,
    units: f64,
    blocked: usize,
}
fn inspect_trace(r: &Record<'_>, dir: Direction, scale: f64, n: usize) -> Readout {
    let log = artifact(r, 6, "log");
    let mut seen = BTreeMap::new();
    let mut added = 0;
    let mut blocked = 0;
    for l in log.lines().filter(|l| l.starts_with("weak,")) {
        let f = l.split(',').collect::<Vec<_>>();
        assert_eq!(f.len(), 10);
        let key = [1, 2, 3].map(|j| f[j].parse::<i32>().unwrap());
        assert!(key != [0; 3] && key.iter().all(|v| v.unsigned_abs() < n as u32 / 2));
        let before = [num(f[4]), num(f[5])];
        let (level, rest) = (num(f[6]), num(f[7]));
        let small = f[8].parse::<bool>().unwrap();
        let take = f[9].parse::<bool>().unwrap();
        let l = before[0].hypot(before[1])
            * TAU
            * f64::from(key.map(i32::abs).into_iter().max().unwrap());
        let u = f64::EPSILON * scale;
        let expected = match (small, r[3]) {
            (false, "faint" | "open-weak") => true,
            (false, "strip") => l > 1e-12 * scale,
            (false, _) => l > 4. * u,
            (true, "faint") => level > 8. * u && rest <= level * 0.01,
            (true, "strict") => l > 8. * u && rest <= level * 0.01,
            (true, "project") => l > 2. * u,
            (true, _) => l > 2. * u && rest <= level * 0.01,
        };
        assert_eq!(take, expected);
        if !small && !take {
            blocked += 1;
        }
        if small && take {
            added += 1;
        }
        assert!(seen.insert(key, (before, small, take, l)).is_none());
    }
    assert_eq!(seen.len(), (n - 1).pow(3) - 1);
    let (before, small, take, l) = seen[&dir];
    Readout {
        before,
        units: l / (f64::EPSILON * scale),
        blocked,
        after: if take { before } else { [0.; 2] },
        small,
        take,
        added,
    }
}

// Independently evaluate the third-component equation from the background field.
fn check_side(inputs: [&Record<'_>; 4], n: usize, d: Direction, h: f64, angle: f64) {
    let grid = Grid::new(n).unwrap();
    let [a, b, c, e] = inputs.map(|r| {
        let reference = fs::read_to_string(format!("results/{}/{n}/reference.csv", r[0])).unwrap();
        (force(r, n), read_field(&grid, &reference).unwrap())
    });
    let j = d.iter().position(|v| *v == 0).unwrap();
    let k = d.map(|m| TAU * f64::from(m));
    let length = k.iter().map(|q| q * q).sum::<f64>().sqrt();
    let amplitude = h / (0.05 * length);
    for i in 0..n.pow(3) {
        let x = [i % n, i / n % n, i / n / n].map(|t| (t as f64 + 0.5) / n as f64);
        let phase = angle + (0..3).map(|m| k[m] * x[m]).sum::<f64>();
        let velocity = amplitude * phase.sin();
        // At the third face the in-plane velocity is sampled at cell centers.
        // Its single cycle per axis gives the exact two-face average factor.
        let advection = (0..3)
            .filter(|&m| m != j)
            .map(|m| {
                let step = [1, n, n * n][m];
                let neighbor = if (i / step).is_multiple_of(n) {
                    i + (n - 1) * step
                } else {
                    i - step
                };
                let center = (a.1[i][m] + a.1[neighbor][m]) / (2. * (TAU / (2. * n as f64)).cos());
                center * k[m]
            })
            .sum::<f64>()
            * amplitude
            * phase.cos();
        let df = 0.05 * length * length * velocity + advection;
        assert_eq!(a.1[i][3], c.1[i][3]);
        assert_eq!(b.1[i][3], e.1[i][3]);
        assert_eq!(c.1[i][..3], e.1[i][..3]);
        let bound = |x: f64, v: f64, y: f64| {
            assert!(((y - x) - v).abs() <= 2. * f64::EPSILON * x.abs() + 1e-13 * h.abs() * length)
        };
        bound(a.1[i][j], velocity, c.1[i][j]);
        bound(a.0[i][j], df, c.0[i][j]);
        for m in 0..3 {
            if j == m {
                assert_eq!(e.0[i][m], c.0[i][m]);
            } else {
                assert_eq!(a.0[i][m], c.0[i][m]);
                assert_eq!(b.0[i][m], e.0[i][m]);
            }
        }
    }
}
fn main() {
    let csv = fs::read_to_string("research/manifests/LONGITUDINAL.csv").unwrap();
    let mut rows = BTreeMap::new();
    for l in csv.lines().skip(1) {
        let r = l.split(',').collect::<Vec<_>>();
        assert_eq!(r.len(), 34);
        assert!(rows.insert((r[1], r[2], r[3]), r).is_none());
    }
    assert_eq!(rows.len(), 2244);
    let pairs = [
        ("P0", "P3", [-3, 2, 0], 1e-16, -0.53),
        ("P0", "P4", [-3, 2, 0], 2e-17, -0.53),
        ("P0", "P5", [-3, 2, 0], 1e-17, -0.53),
        ("P6", "P9", [-1, 2, 2], -1e-16, 0.29),
        ("P6", "P10", [-1, 2, 2], -2e-17, 0.29),
        ("P6", "P11", [1, 1, 0], -7e-16, 0.29),
        ("Q0", "Q1", [0, 2, 1], 1e-16, -0.67),
        ("Q0", "Q2", [0, 2, 1], 2e-17, -0.67),
        ("Q0", "Q3", [0, 1, 1], 7e-16, -0.67),
        ("Q0", "Q4", [0, 1, 1], 1e-16, -0.67),
        ("Q0", "Q5", [0, 2, 1], 1e-16, -0.67),
        ("Q0", "Q6", [0, 2, 1], 1e-16, -0.67),
        ("Q7", "Q8", [-2, 0, 1], -1e-16, 0.41),
        ("Q7", "Q9", [-2, 0, 1], -2e-17, 0.41),
        ("Q7", "Q10", [-1, 0, 1], -7e-16, 0.41),
        ("Q7", "Q11", [-1, 0, 1], -1e-16, 0.41),
        ("Q7", "Q12", [-2, 0, 1], -1e-16, 0.41),
        ("Q7", "Q13", [-2, 0, 1], -1e-16, 0.41),
    ];
    println!(
        "base,case,n,method,height,empty,small,take,units,blocked_base,blocked,added,pre_rel,kept_rel,delta_rel,pass_base,pass_1,dual,wall_s,base_take,base_units,base_rel,side_velocity_rel"
    );
    for (base, id, d, h, angle) in pairs {
        let empty = matches!(id, "Q5" | "Q12");
        for size in ["8", "16"] {
            let n = size.parse::<usize>().unwrap();
            let grid = Grid::new(n).unwrap();
            if empty {
                let names = if id == "Q5" {
                    ["Q0", "Q1", "Q5", "Q6"]
                } else {
                    ["Q7", "Q8", "Q12", "Q13"]
                };
                check_side(
                    names.map(|name| &rows[&(name, size, "faint")]),
                    n,
                    d,
                    h,
                    angle,
                );
            }
            let field = |r: &Record<'_>| read_field(&grid, &artifact(r, 5, "csv")).unwrap();
            let control = |case| field(&rows[&(case, size, "faint")]);
            let (ua, ub) = (control(base), control(id));
            let truth = centered(
                (0..n.pow(3))
                    .map(|i| {
                        let r = [i % n, i / n % n, i / n / n].map(|j| (j as f64 + 0.5) / n as f64);
                        let phase =
                            angle + TAU * (0..3).map(|j| r[j] * f64::from(d[j])).sum::<f64>();
                        if empty { 0. } else { h * phase.sin() }
                    })
                    .collect(),
            );
            let want = if empty {
                [0.; 2]
            } else {
                [h * angle.sin(), -h * angle.cos()]
            };
            let err = |x: Coeff, y: Coeff| {
                (2. * (y[0] - x[0]) - want[0]).hypot(2. * (y[1] - x[1]) - want[1]) / h.abs()
            };
            let scale = |r: &Record<'_>| {
                force(r, n)
                    .into_iter()
                    .flatten()
                    .map(f64::abs)
                    .fold(0., f64::max)
            };

            for method in ["faint", "sift", "strict", "open-weak", "strip", "project"] {
                let a = &rows[&(base, size, method)];
                let b = &rows[&(id, size, method)];
                let x = inspect_trace(a, d, scale(a), n);
                let y = inspect_trace(b, d, scale(b), n);
                let pre = err(x.before, y.before);
                let kept = err(x.after, y.after);
                let u = field(a);
                let v = field(b);
                for (r, s) in u.iter().zip(&ua).chain(v.iter().zip(&ub)) {
                    assert_eq!(r[..3], s[..3]);
                }
                let delta = centered(u.iter().zip(&v).map(|(p, q)| q[3] - p[3]).collect());
                let value = (delta
                    .iter()
                    .zip(&truth)
                    .map(|(x, y)| (x - y).powi(2))
                    .sum::<f64>()
                    * 2.
                    / n.pow(3) as f64)
                    .sqrt()
                    / h.abs();
                assert!(value.is_finite());
                // Post-hoc diagnostics. These do not change the paired pressure gate.
                let background = 2. * x.before[0].hypot(x.before[1]) / h.abs();
                let side = if matches!(id, "Q5" | "Q6" | "Q12" | "Q13") {
                    let k = d.map(|m| TAU * f64::from(m));
                    let axis = d.iter().position(|v| *v == 0).unwrap();
                    let amplitude = h / (0.05 * k.iter().map(|z| z * z).sum::<f64>().sqrt());
                    let mut loss = 0.;
                    for (i, (r, s)) in u.iter().zip(&v).enumerate() {
                        let point =
                            [i % n, i / n % n, i / n / n].map(|j| (j as f64 + 0.5) / n as f64);
                        let phase = angle + (0..3).map(|j| point[j] * k[j]).sum::<f64>();
                        for j in 0..3 {
                            let target = if j == axis {
                                amplitude * phase.sin()
                            } else {
                                0.
                            };
                            loss += (s[j] - r[j] - target).powi(2);
                        }
                    }
                    let relative = (2. * loss / n.pow(3) as f64).sqrt() / amplitude.abs();
                    assert!(relative.is_finite());
                    format!("{relative:e}")
                } else {
                    String::new()
                };
                let dual = a[33] == "true" && b[33] == "true" && value < 0.01;
                println!(
                    "{base},{id},{size},{method},{h:e},{empty},{},{},{:e},{},{},{},{pre:e},{kept:e},{value:e},{},{},{dual},{},{},{:e},{background:e},{side}",
                    y.small,
                    y.take,
                    y.units,
                    x.blocked,
                    y.blocked,
                    y.added,
                    a[33],
                    b[33],
                    b[7],
                    x.take,
                    x.units
                );
            }
        }
    }
}
