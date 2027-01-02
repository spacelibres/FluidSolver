//! Run from the repository root with `pressure_probe low` or `pressure_probe high`. Use cube or stretch for geometry contrasts.
mod dynamics;
mod geometry;
mod observe;
use dynamics::{State, Vector, max_div, slope, step};
use std::f64::consts::TAU;
const EPS: f64 = 1e-10;

#[derive(Clone, Copy)]
struct Case {
    n: usize,
    k: f64,
    phase: Vector,
}
impl Case {
    fn angles(self, i: usize) -> Vector {
        let n = self.n;
        std::array::from_fn(|a| {
            self.k * ((i / [1, n, n * n][a] % n) as f64 + 0.5) / n as f64 + self.phase[a]
        })
    }
    fn initial(self, i: usize) -> Vector {
        // Each component is unchanged along its own face normal.
        let [x, y, z] = self.angles(i).map(f64::sin);
        [0.3 * y - 0.2 * z, 0.4 * x + 0.1 * z, -0.15 * x + 0.25 * y]
    }
    fn body(self, i: usize) -> Vector {
        let t = self.angles(i);
        std::array::from_fn(|a| {
            let mut u = t;
            u[a] += self.k / (2. * self.n as f64);
            let [x, y, z] = u;
            0.17 * self.k
                * match a {
                    0 => x.cos() * y.cos() * z.sin(),
                    1 => -x.sin() * y.sin() * z.sin(),
                    _ => x.sin() * y.cos() * z.cos(),
                }
        })
    }
    fn potential(self, i: usize) -> f64 {
        let [x, y, z] = self.angles(i);
        0.17 * x.sin() * y.cos() * z.sin()
    }
    fn reference(self, i: usize) -> f64 {
        let [x, y, z] = self.angles(i).map(f64::cos);
        0.12 * x * y + 0.03 * x * z + 0.025 * y * z
    }
}
fn measure(x: &[f64], target: &[f64], factor: f64) -> [f64; 3] {
    assert_eq!(x.len(), target.len());
    let mut peak = 0.0_f64;
    let mut sum = 0.;
    let mut norm = 0.;
    for (&a, &b) in x.iter().zip(target) {
        let d = (a - factor * b).abs();
        assert!(d.is_finite());
        peak = peak.max(d);
        sum += d * d;
        norm += b * b;
    }
    assert!(norm > 0.);
    [peak, (sum / x.len() as f64).sqrt(), (sum / norm).sqrt()]
}
fn check(n: usize, label: &str, current: &State, base: &State) -> bool {
    let velocity = &current.velocity;
    let fill = velocity
        .iter()
        .chain(&current.acceleration)
        .flatten()
        .all(|x| x.is_finite());
    let peak = velocity
        .iter()
        .flatten()
        .map(|x| x.abs())
        .fold(0., f64::max);
    let delta = velocity
        .iter()
        .flatten()
        .zip(base.velocity.iter().flatten())
        .map(|(x, y)| (x - y).abs())
        .fold(0., f64::max);
    let div = max_div(n, velocity);
    let residual = max_div(n, &current.acceleration);
    let mean = current.pressure.iter().sum::<f64>() / velocity.len() as f64;
    println!("quality,{n},{label},{peak:e},{delta:e},{div:e},{residual:e},{mean:e}");
    fill && peak <= 2. && delta <= EPS && div <= EPS && residual <= 1e-8 && mean.abs() <= EPS
}
fn run(c: Case) -> ([f64; 2], bool) {
    let n = c.n;
    let len = n.pow(3);
    let u: Vec<_> = (0..len).map(|i| c.initial(i)).collect();
    let force: Vec<_> = (0..len).map(|i| c.body(i)).collect();
    let phi: Vec<_> = (0..len).map(|i| c.potential(i)).collect();
    let face: Vec<_> = (0..len)
        .map(|i| std::array::from_fn(|a| slope(n, &phi, i, a)))
        .collect();
    let base = step(n, &u, &vec![[0.; 3]; len]);
    let body = step(n, &u, &force);
    let diff = step(n, &u, &face);
    let mut ok = max_div(n, &u) <= EPS;
    for (name, s) in [("base", &base), ("body", &body), ("face", &diff)] {
        ok &= check(n, name, s, &base);
    }
    for (i, v) in u.iter().enumerate() {
        let mut row = format!("field,{n},{i}");
        for w in [v, &base.velocity[i], &body.velocity[i], &diff.velocity[i]] {
            for x in w {
                row.push_str(&format!(",{x:e}"));
            }
        }
        println!(
            "{row},{:e},{:e},{:e}",
            base.pressure[i], body.pressure[i], diff.pressure[i]
        );
    }
    let p: Vec<_> = (0..len).map(|i| c.reference(i)).collect();
    let q = c.k / (2. * n as f64);
    let h = q.cos().powi(2);
    let inc = |s: &State| {
        s.pressure
            .iter()
            .zip(&base.pressure)
            .map(|(x, y)| x - y)
            .collect::<Vec<_>>()
    };
    let (db, df) = (inc(&body), inc(&diff));
    let mut errors = [0.; 2];
    for (name, x, y, factor) in [
        ("base", &base.pressure, &p, h),
        ("body", &db, &phi, q / q.sin()),
        ("face", &df, &phi, 1.),
    ] {
        let [peak, rms, rel] = measure(x, y, 1.);
        let [peak_d, rms_d, _] = measure(x, y, factor);
        println!("error,{n},{name},{peak:e},{rms:e},{rel:e},{peak_d:e},{rms_d:e}");
        ok &= peak_d <= EPS;
        if name != "face" {
            errors[usize::from(name == "body")] = rms;
            ok &= n != 32 || rel <= 0.05;
        }
    }
    let sign: Vec<_> = base.pressure.iter().map(|x| -x).collect();
    let mut outlier = base.pressure.clone();
    outlier[0] += 1e-4;
    let a = measure(&sign, &p, h)[0];
    let b = measure(&vec![0.; len], &phi, 1.)[0];
    let d = measure(&outlier, &p, h)[0];
    println!("fault,{n},{a:e},{b:e},{d:e}");
    ok &= a > EPS && b > EPS && d > EPS;
    (errors, ok)
}
fn main() {
    let arg = std::env::args().nth(1);
    if matches!(arg.as_deref(), Some("alpha" | "beta")) {
        return observe::collect(arg.as_deref() == Some("beta"));
    }
    if matches!(arg.as_deref(), Some("cube" | "stretch")) {
        return geometry::experiment(arg.as_deref() == Some("stretch"));
    }
    let (m, phase) = match std::env::args().nth(1).as_deref() {
        Some("low") => (1., [0.; 3]),
        Some("high") => (2., [0.31, -0.47, 0.19]),
        _ => panic!("low, high, cube, stretch, alpha or beta"),
    };
    let mut pass = true;
    let mut last: Option<[f64; 2]> = None;
    for n in [8, 16, 32] {
        let (e, ok) = run(Case {
            n,
            k: m * TAU,
            phase,
        });
        pass &= ok;
        if let Some(prev) = last {
            let rates: [f64; 2] = std::array::from_fn(|i| (prev[i] / e[i]).log2());
            println!("order,{n},{:e},{:e}", rates[0], rates[1]);
            pass &= rates.iter().all(|r| (1.5..=2.5).contains(r));
        }
        last = Some(e);
    }
    println!("decision,{pass}");
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_fault_survives_full_field_check() {
        let p = vec![1.; 512];
        let mut d = p.clone();
        d[0] += 1e-4;
        let [max, rms, _] = measure(&d, &p, 1.);
        assert!(max > EPS && max > 20. * rms);
    }
    #[test]
    fn reference_mixes_all_pairs() {
        let c = Case {
            n: 8,
            k: TAU,
            phase: [-TAU / 16.; 3],
        };
        assert!((c.reference(0) - 0.175).abs() < 1e-14);
        assert!(max_div(8, &(0..512).map(|i| c.initial(i)).collect::<Vec<_>>()) < 1e-12);
    }
}
