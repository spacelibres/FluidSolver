//! Periodic, unit-density, single-step experiment. Only face vectors enter the step.
use std::f64::consts::{PI, TAU};

pub type Vector = [f64; 3];
pub const DT: f64 = 1. / 2048.;
const NU: f64 = 0.05;

pub struct State {
    pub pressure: Vec<f64>,
    pub velocity: Vec<Vector>,
    pub acceleration: Vec<Vector>,
}

fn shifted(n: usize, i: usize, axis: usize, forward: bool) -> usize {
    let stride = [1, n, n * n][axis];
    let position = (i / stride) % n;
    let target = if forward {
        (position + 1) % n
    } else {
        (position + n - 1) % n
    };
    i - position * stride + target * stride
}

pub fn slope(n: usize, x: &[f64], i: usize, axis: usize) -> f64 {
    (x[shifted(n, i, axis, true)] - x[i]) * n as f64
}

fn divergence(n: usize, u: &[Vector], i: usize, lengths: Vector) -> f64 {
    (0..3)
        .map(|a| (u[i][a] - u[shifted(n, i, a, false)][a]) / lengths[a])
        .sum::<f64>()
        * n as f64
}

pub fn max_div(n: usize, u: &[Vector]) -> f64 {
    max_div_on(n, u, [1.; 3])
}
pub fn max_div_on(n: usize, u: &[Vector], lengths: Vector) -> f64 {
    (0..u.len())
        .map(|i| divergence(n, u, i, lengths).abs())
        .fold(0., f64::max)
}

fn rate(n: usize, u: &[Vector], i: usize, a: usize, lengths: Vector) -> f64 {
    let mut total = 0.;
    for (b, length) in lengths.into_iter().enumerate() {
        let h_inv = n as f64 / length;
        let prev = shifted(n, i, b, false);
        let next = shifted(n, i, b, true);
        let transport = if a == b {
            u[i][a]
        } else {
            (u[i][b] + u[prev][b] + u[shifted(n, i, a, true)][b] + u[shifted(n, prev, a, true)][b])
                * 0.25
        };
        let plus = u[next][a] - u[i][a];
        let minus = u[i][a] - u[prev][a];
        total += NU * h_inv * h_inv * (plus - minus) - 0.5 * h_inv * transport * (plus + minus);
    }
    total
}

// A unit shift multiplies a circle component by exp(±2πik/n).
// Sum directly along each axis. No iteration, fitted parameter or mode truncation.
fn channels(n: usize, mut data: Vec<[f64; 2]>, inverse: bool) -> Vec<[f64; 2]> {
    let sign = if inverse { 1. } else { -1. };
    let scale = if inverse { 1. / n as f64 } else { 1. };
    let circle: Vec<_> = (0..n)
        .map(|k| {
            let (s, c) = (TAU * k as f64 / n as f64).sin_cos();
            [c * scale, sign * s * scale]
        })
        .collect();
    let mut out = vec![[0.; 2]; data.len()];
    for stride in [1, n, n * n] {
        for (i, slot) in out.iter_mut().enumerate() {
            let k = (i / stride) % n;
            let base = i - k * stride;
            let mut z = [0.; 2];
            for j in 0..n {
                let [x, y] = data[base + j * stride];
                let [c, s] = circle[(j * k) % n];
                z[0] += x * c - y * s;
                z[1] += x * s + y * c;
            }
            *slot = z;
        }
        std::mem::swap(&mut data, &mut out);
    }
    data
}

fn balance(n: usize, raw: &[Vector], lengths: Vector) -> Vec<f64> {
    let rhs = (0..raw.len())
        .map(|i| [divergence(n, raw, i, lengths), 0.])
        .collect();
    let mut waves = channels(n, rhs, false);
    let loss: Vec<_> = (0..n)
        .map(|k| (2. * n as f64 * (PI * k as f64 / n as f64).sin()).powi(2))
        .collect();
    waves[0] = [0.; 2];
    for (i, z) in waves.iter_mut().enumerate().skip(1) {
        let factor = -(loss[i % n] / lengths[0].powi(2)
            + loss[i / n % n] / lengths[1].powi(2)
            + loss[i / (n * n)] / lengths[2].powi(2));
        z[0] /= factor;
        z[1] /= factor;
    }
    channels(n, waves, true)
        .into_iter()
        .map(|[x, y]| {
            assert!(x.is_finite() && y.abs() < 1e-10);
            x
        })
        .collect()
}

pub fn step(n: usize, u: &[Vector], body: &[Vector]) -> State {
    step_on(n, u, body, [1.; 3])
}
pub fn step_on(n: usize, u: &[Vector], body: &[Vector], lengths: Vector) -> State {
    assert!(lengths.into_iter().all(|v| v.is_finite() && v > 0.));
    assert_eq!(u.len(), n.pow(3));
    assert_eq!(body.len(), u.len());
    assert!(u.iter().chain(body).flatten().all(|x| x.is_finite()));
    let raw: Vec<_> = body
        .iter()
        .enumerate()
        .map(|(i, f)| std::array::from_fn(|a| rate(n, u, i, a, lengths) + f[a]))
        .collect();
    let pressure = balance(n, &raw, lengths);
    let acceleration: Vec<Vector> = raw
        .iter()
        .enumerate()
        .map(|(i, v)| std::array::from_fn(|a| v[a] - slope(n, &pressure, i, a) / lengths[a]))
        .collect();
    let velocity = u
        .iter()
        .zip(&acceleration)
        .map(|(v, d)| std::array::from_fn(|a| v[a] + DT * d[a]))
        .collect();
    State {
        pressure,
        velocity,
        acceleration,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_pulse_and_constant_force() {
        let n = 5;
        let mut x = vec![0.; n * n * n];
        x[0] = 1.;
        x[76] = -1.;
        let u = vec![[0.; 3]; x.len()];
        let f: Vec<_> = (0..x.len())
            .map(|i| std::array::from_fn(|a| slope(n, &x, i, a) + 0.125))
            .collect();
        let out = step(n, &u, &f);
        assert!(
            out.pressure
                .iter()
                .zip(&x)
                .all(|(a, b)| (a - b).abs() < 1e-12)
        );
        assert!(
            out.acceleration
                .iter()
                .flatten()
                .all(|v| (v - 0.125).abs() < 1e-12)
        );
    }
    #[test]
    fn periodic_faces_cancel() {
        let n = 4;
        let mut u = vec![[0.; 3]; 64];
        u[63] = [1., 2., 3.];
        assert_eq!(divergence(n, &u, 63, [1.; 3]), 24.);
        assert_eq!(divergence(n, &u, 60, [1.; 3]), -4.);
        assert_eq!(divergence(n, &u, 51, [1.; 3]), -8.);
        assert_eq!(divergence(n, &u, 15, [1.; 3]), -12.);
    }
    #[test]
    #[should_panic]
    fn rejects_invalid_load() {
        let mut f = vec![[0.; 3]; 64];
        f[5][2] = f64::NAN;
        step(4, &[[0.; 3]; 64], &f);
    }
}
