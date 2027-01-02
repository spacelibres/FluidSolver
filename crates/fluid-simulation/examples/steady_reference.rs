//! New long integrations. No endpoint or calibration formula enters a time step.
#[path = "pressure_probe/dynamics.rs"]
pub mod dynamics;
use dynamics::{Vector, max_div, step};
use std::f64::consts::TAU;

fn initial(n: usize, i: usize, disturbed: bool) -> Vector {
    if !disturbed {
        return [0.; 3];
    }
    let [x, y, z] = coords(n, i);
    [
        0.21 * (TAU * y + 0.63).cos(),
        -0.17 * (TAU * z + 0.16).sin(),
        0.09 * (TAU * x - 0.41).cos(),
    ]
}
fn coords(n: usize, i: usize) -> Vector {
    [i % n, i / n % n, i / (n * n)].map(|a| (a as f64 + 0.5) / n as f64)
}
fn drive(n: usize, i: usize, amp: f64) -> Vector {
    // Every component is constant in the direction normal to its own face.
    let [x, y, z] = coords(n, i);
    let [r, s, t] = [TAU * x + 0.17, TAU * y - 0.29, TAU * z + 0.43];
    [t.sin() + s.cos(), r.sin() + t.cos(), s.sin() + r.cos()].map(|v| v * (0.05 * TAU * TAU * amp))
}
#[derive(Default)]
struct Quality {
    speed: f64,
    mean: f64,
    div: f64,
}
impl Quality {
    fn observe(&mut self, n: usize, u: &[Vector], p: &[f64], a: &[Vector]) -> [f64; 5] {
        let mut totals = [0.; 4];
        let mut peak = [0.0_f64; 3];
        let mut sq = [0.; 2];
        for ((v, y), x) in u.iter().zip(p).zip(a) {
            for c in 0..3 {
                assert!(v[c].is_finite() && x[c].is_finite());
                totals[c] += v[c];
                sq[0] += v[c] * v[c];
                peak[0] = peak[0].max(v[c].abs());
                peak[2] = peak[2].max(x[c].abs());
            }
            assert!(y.is_finite());
            totals[3] += y;
            sq[1] += y * y;
            peak[1] = peak[1].max(y.abs());
        }
        let count = u.len() as f64;
        self.speed = self.speed.max(peak[0]);
        self.div = self.div.max(max_div(n, u));
        for v in totals {
            self.mean = self.mean.max((v / count).abs());
        }
        [peak[0], peak[1], peak[2], sq[0] / count, sq[1] / count]
    }
}
// Return A-C in acceleration units. Pair transfers *before* the pressure
// constraint. No centering or reference pressure is used.
fn transfers(n: usize, u: &[Vector]) -> Vec<Vector> {
    let mut d = vec![[0.; 3]; u.len()];
    for (i, v) in u.iter().enumerate() {
        let strides = [1, n, n * n];
        let next: [usize; 3] = strides.map(|h| {
            if i / h % n + 1 == n {
                i - h * (n - 1)
            } else {
                i + h
            }
        });
        for (b, stride) in strides.into_iter().enumerate() {
            let back = if (i / stride).is_multiple_of(n) {
                i + stride * (n - 1)
            } else {
                i - stride
            };
            for (a, step) in strides.into_iter().enumerate() {
                let back_next = if back / step % n + 1 == n {
                    back - step * (n - 1)
                } else {
                    back + step
                };
                let through = (v[b] + u[next[a]][b]) * 0.5;
                let into = (u[back][b] + u[back_next][b]) * 0.5;
                let advector = if a == b { v[a] } else { (through + into) * 0.5 };
                let transport = advector * (u[next[b]][a] - u[back][a]) * 0.5 * n as f64;
                let flux = through * (v[a] + u[next[b]][a]) * 0.5 * n as f64;
                d[i][a] += transport - flux;
                d[next[b]][a] += flux;
            }
        }
    }
    d
}
fn average(v: &[Vector]) -> Vector {
    std::array::from_fn(|a| v.iter().map(|row| row[a]).sum::<f64>() / v.len() as f64)
}
fn diagnose(n: usize, rate: usize) {
    let mut u: Vec<_> = (0..n.pow(3)).map(|i| initial(n, i, true)).collect();
    let f: Vec<_> = (0..n.pow(3)).map(|i| drive(n, i, 0.12)).collect();
    let start = average(&u);
    let mut correction = [0.; 3];
    let mut error = 0.0_f64;
    for _ in 0..12 * rate {
        let delta = average(&transfers(n, &u));
        let current = step(n, &u, &f);
        for (v, d) in u.iter_mut().zip(&current.acceleration) {
            for c in 0..3 {
                v[c] += d[c] / rate as f64;
            }
        }
        let now = average(&u);
        for c in 0..3 {
            correction[c] += delta[c] / rate as f64;
            error = error.max((now[c] - start[c] + correction[c]).abs());
        }
    }
    let [x, y, z] = correction;
    println!("drift,{n},{rate},{error:e},{x:e},{y:e},{z:e}");
    let state = step(n, &u, &f);
    for (i, [x, y, z]) in u.iter().enumerate() {
        println!("original,{i},{x:e},{y:e},{z:e},{:e}", state.pressure[i]);
    }
}
fn run(n: usize, amp: f64, rate: usize, disturbed: bool, paired: bool) {
    let count = n.pow(3);
    let mut u: Vec<_> = (0..count).map(|i| initial(n, i, disturbed)).collect();
    let f: Vec<_> = (0..count).map(|i| drive(n, i, amp)).collect();
    let mut low = vec![[f64::INFINITY; 4]; count];
    let mut high = vec![[f64::NEG_INFINITY; 4]; count];
    let mut quality = Quality::default();
    let label = if disturbed { "perturbed" } else { "rest" };
    println!("start,{amp},{n},{rate},{label}");
    for j in 0..=12 * rate {
        let current = if paired {
            let mut effective = transfers(n, &u);
            for (d, force) in effective.iter_mut().zip(&f) {
                for c in 0..3 {
                    d[c] += force[c];
                }
            }
            step(n, &u, &effective)
        } else {
            step(n, &u, &f)
        };
        let p = &current.pressure;
        let a = &current.acceleration;
        let [vmax, pmax, amax, vsq, psq] = quality.observe(n, &u, p, a);
        if j % rate == 0 {
            println!(
                "frame,{},{vmax:e},{pmax:e},{amax:e},{vsq:e},{psq:e}",
                j / rate
            );
        }
        if j >= 11 * rate {
            for (i, [x, y, z]) in u.iter().copied().enumerate() {
                for (k, x) in [x, y, z, p[i]].into_iter().enumerate() {
                    low[i][k] = low[i][k].min(x);
                    high[i][k] = high[i][k].max(x);
                }
            }
        }
        if j == 12 * rate {
            let mut span = [0.0_f64; 2];
            for (i, [x, y, z]) in u.iter().copied().enumerate() {
                for (k, x) in [x, y, z, p[i]].into_iter().enumerate() {
                    let d = &mut span[usize::from(k == 3)];
                    *d = d.max(x - low[i][k]).max(high[i][k] - x);
                }
                let [fx, fy, fz] = f[i];
                println!("end,{i},{x:e},{y:e},{z:e},{:e},{fx:e},{fy:e},{fz:e}", p[i]);
            }
            let Quality { speed, mean, div } = quality;
            println!(
                "quality,{speed:e},{mean:e},{div:e},{:e},{:e},{amax:e}",
                span[0], span[1]
            );
            let ok = speed <= 2.
                && mean <= 1e-10
                && div <= 1e-10
                && span[0] <= 1e-6
                && span[1] <= 1e-6
                && amax <= 1e-6;
            println!("terminal,{n},{rate},{label},{ok}");
            return;
        }
        for (v, d) in u.iter_mut().zip(a) {
            for c in 0..3 {
                v[c] += d[c] / rate as f64;
            }
        }
    }
}
fn main() {
    let (amp, paired) = match std::env::args().nth(1).as_deref() {
        Some("low") => (0.05, false),
        Some("high") => (0.12, false),
        Some("paired-low") => (0.05, true),
        Some("paired-high") => (0.12, true),
        _ => panic!("low, high, paired-low or paired-high"),
    };
    for n in [4, 8, 16] {
        for rate in [128, 256] {
            for perturbed in [false, true] {
                run(n, amp, rate, perturbed, paired);
            }
        }
    }
    if paired && amp == 0.12 {
        for n in [4, 8] {
            for rate in [128, 256] {
                diagnose(n, rate);
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disturbed_start_and_drive_are_solenoidal() {
        for n in [4_usize, 8, 16] {
            let u: Vec<_> = (0..n.pow(3)).map(|i| initial(n, i, true)).collect();
            let f: Vec<_> = (0..n.pow(3)).map(|i| drive(n, i, 0.12)).collect();
            assert_eq!(max_div(n, &u), 0.);
            assert_eq!(max_div(n, &f), 0.);
            assert!(u.iter().flatten().any(|v| v.abs() > 0.15));
        }
    }
    #[test]
    fn constructed_shape_is_unchanged() {
        for n in [4_usize, 8, 16] {
            let f: Vec<_> = (0..n.pow(3)).map(|i| drive(n, i, 0.12)).collect();
            assert!(transfers(n, &f).iter().flatten().all(|d| d.abs() < 1e-14));
        }
    }
    #[test]
    fn tracks_missed_excursion() {
        let mut q = Quality::default();
        let mut u = [[0.; 3]; 64];
        u[1][2] = 2.1;
        q.observe(4, &u, &[0.; 64], &[[0.; 3]; 64]);
        q.observe(4, &[[0.; 3]; 64], &[0.; 64], &[[0.; 3]; 64]);
        assert!(q.speed > 2. && q.div > 1. && q.mean > 0.);
    }
}
