//! Audit paired weak signals without using generated reference fields.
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
struct Signal {
    direction: Direction,
    height: f64,
    angle: f64,
}
impl Signal {
    fn coeff_error(&self, [x, y]: Coeff) -> f64 {
        let half = self.height * 0.5;
        (x - half * self.angle.sin()).hypot(y + half * self.angle.cos()) / half.abs()
    }
    fn inspect(&self, a: &Record<'_>, b: &Record<'_>, n: usize) -> (Vec<f64>, f64, f64, f64) {
        let base = force(a, n);
        let changed = force(b, n);
        let mut peak = 0_f64;
        let mut error = 0.;
        let mut total = 0.;
        let k = self.direction.map(|x| f64::from(x) * TAU);
        let mut fit = [0.; 2];
        let mut pressure = vec![];
        for (i, (u, v)) in base.iter().zip(changed).enumerate() {
            let x = [i % n, i / n % n, i / n / n].map(|j| (j as f64 + 0.5) / n as f64);
            let t = (0..3).map(|j| k[j] * x[j]).sum::<f64>();
            pressure.push(self.height * (t + self.angle).sin());
            for j in 0..3 {
                peak = peak.max(v[j].abs());
                let z = t + 0.5 * k[j] / n as f64;
                let want = k[j] * self.height * (z + self.angle).cos();
                let delta = v[j] - u[j];
                total += want * want;
                error += (delta - want).powi(2);
                fit[0] -= k[j] * delta * z.sin();
                fit[1] -= k[j] * delta * z.cos();
            }
        }
        let scale = n.pow(3) as f64 * k.iter().map(|v| v * v).sum::<f64>();
        (
            centered(pressure),
            (error / total).sqrt(),
            self.coeff_error(fit.map(|x| x / scale)),
            peak,
        )
    }
}
struct Readout {
    before: Coeff,
    after: Coeff,
    small: bool,
    take: bool,
    added: usize,
    margin: f64,
}
fn inspect_trace(r: &Record<'_>, dir: Direction, scale: f64, n: usize) -> Readout {
    let log = artifact(r, 6, "log");
    let mut seen = BTreeMap::new();
    let mut added = 0;
    for l in log.lines().filter(|l| l.starts_with("weak,")) {
        let f = l.split(',').collect::<Vec<_>>();
        assert_eq!(f.len(), 10);
        let key = [1, 2, 3].map(|j| f[j].parse::<i32>().unwrap());
        assert!(key != [0; 3] && key.iter().all(|v| v.unsigned_abs() < n as u32 / 2));
        let before = [num(f[4]), num(f[5])];
        let (level, rest) = (num(f[6]), num(f[7]));
        let small = f[8].parse::<bool>().unwrap();
        let take = f[9].parse::<bool>().unwrap();
        assert_eq!(
            take,
            !small
                || (r[3] != "old-cut"
                    && level > 8. * f64::EPSILON * scale
                    && (r[3] == "free-cut" || rest <= 0.01 * level))
        );
        if small && take {
            added += 1;
        }
        assert!(seen.insert(key, (before, small, take, level)).is_none());
    }
    assert_eq!(seen.len(), (n - 1).pow(3) - 1);
    let (before, small, take, level) = seen[&dir];
    Readout {
        before,
        margin: level / (8. * f64::EPSILON * scale),
        after: if take { before } else { [0.; 2] },
        small,
        take,
        added,
    }
}
fn relative(x: Vec<f64>, truth: &[f64]) -> f64 {
    let num = centered(x)
        .iter()
        .zip(truth)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f64>();
    let den = truth.iter().map(|x| x * x).sum::<f64>();
    let result = (num / den).sqrt();
    assert!(result.is_finite());
    result
}

fn main() {
    let csv = fs::read_to_string("research/manifests/WEAK.csv").unwrap();
    let mut rows = BTreeMap::new();
    for l in csv.lines().skip(1) {
        let r = l.split(',').collect::<Vec<_>>();
        assert_eq!(r.len(), 34);
        assert!(rows.insert((r[1], r[2], r[3]), r).is_none());
    }
    assert_eq!(rows.len(), 1472);
    let pairs = [
        ("L0", "L4", [-3, 0, 1], 7e-16, 0.8),
        ("M0", "M2", [3, 1, -2], 7e-16, -0.33),
        ("P0", "P1", [-3, 2, 0], 0.0028, -0.53),
        ("P0", "P2", [-3, 2, 0], 7e-16, -0.53),
        ("P0", "P3", [-3, 2, 0], 1e-16, -0.53),
        ("P0", "P4", [-3, 2, 0], 2e-17, -0.53),
        ("P0", "P5", [-3, 2, 0], 1e-17, -0.53),
        ("P6", "P7", [-1, 2, 2], -0.0036, 0.29),
        ("P6", "P8", [-1, 2, 2], -7e-16, 0.29),
        ("P6", "P9", [-1, 2, 2], -1e-16, 0.29),
        ("P6", "P10", [-1, 2, 2], -2e-17, 0.29),
        ("P6", "P11", [1, 1, 0], -7e-16, 0.29),
    ];
    println!(
        "base,case,n,method,height,force_rel,matched_rel,pre_rel,kept_rel,ideal_rel,delta_rel,small,take,added_base,added,pass_base,pass_1,dual,wall_s,margin,old_change,added_rel"
    );
    for (base, id, direction, height, angle) in pairs {
        let signal = Signal {
            direction,
            height,
            angle,
        };
        for size in ["8", "16"] {
            let n = size.parse::<usize>().unwrap();
            let grid = Grid::new(n).unwrap();
            let field = |r: &Record<'_>| read_field(&grid, &artifact(r, 5, "csv")).unwrap();
            for method in ["old-cut", "loose-cut", "free-cut", "faint"] {
                let a = &rows[&(base, size, method)];
                let b = &rows[&(id, size, method)];
                let (truth, input, fit, peak) = signal.inspect(a, b, n);
                let baseline = force(a, n)
                    .into_iter()
                    .flatten()
                    .map(f64::abs)
                    .fold(0., f64::max);
                let x = inspect_trace(a, direction, baseline, n);
                let y = inspect_trace(b, direction, peak, n);
                let error = |u: Coeff, v: Coeff| signal.coeff_error([v[0] - u[0], v[1] - u[1]]);
                let pre = error(x.before, y.before);
                let kept = error(x.after, y.after);
                let u = field(a);
                let v = field(b);
                for (r, s) in [(a, &u), (b, &v)] {
                    let control = &rows[&(r[1], size, "admit")];
                    assert_eq!(r[4], control[4]);
                    if method == "old-cut" {
                        assert_eq!(r[5], control[5]);
                    }
                    for (p, q) in s.iter().zip(field(control)) {
                        assert_eq!(p[..3], q[..3]);
                    }
                }
                let ideal = relative(
                    u.iter()
                        .zip(&truth)
                        .map(|(p, t)| (p[3] + t) - p[3])
                        .collect(),
                    &truth,
                );
                let actual = relative(u.iter().zip(&v).map(|(p, q)| q[3] - p[3]).collect(), &truth);
                // Post-hoc: subtract the actual outputs of the frozen old-cut path.
                let old_base = field(&rows[&(base, size, "old-cut")]);
                let old_signal = field(&rows[&(id, size, "old-cut")]);
                let diff = centered(
                    old_base
                        .iter()
                        .zip(old_signal)
                        .map(|(p, q)| q[3] - p[3])
                        .collect(),
                );
                let old_change = (diff.iter().map(|p| p * p).sum::<f64>()
                    / truth.iter().map(|p| p * p).sum::<f64>())
                .sqrt();
                let added_rel = relative(
                    u.iter()
                        .zip(&v)
                        .zip(diff)
                        .map(|((p, q), d)| q[3] - p[3] - d)
                        .collect(),
                    &truth,
                );
                let dual = a[33] == "true" && b[33] == "true" && actual < 0.01;
                println!(
                    "{base},{id},{size},{method},{height:e},{input:e},{fit:e},{pre:e},{kept:e},{ideal:e},{actual:e},{},{},{},{},{},{},{dual},{},{:e},{old_change:e},{added_rel:e}",
                    y.small, y.take, x.added, y.added, a[33], b[33], b[7], y.margin
                );
            }
        }
    }
}
#[test]
fn signed_coefficient_and_pressure_offset() {
    let wave = Signal {
        direction: [-1, 2, 2],
        height: -2.,
        angle: 0.,
    };
    assert_eq!(wave.coeff_error([0., 1.]), 0.);
    assert_eq!(wave.coeff_error([0., 0.]), 1.);
    assert_eq!(relative(vec![3., 5.], &[-1., 1.]), 0.);
}
