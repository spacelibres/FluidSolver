//! Post-hoc diagnostic on the known directions of Q. No candidate selection or fitting.
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, f64::consts::TAU, fs};
type Record<'a> = Vec<&'a str>;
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

// Recover the sine and cosine coefficients at the given (non-Nyquist) wave.
// The transverse channel is always the axis with zero wave number.
fn readout(n: usize, d: Direction, f: &[[f64; 3]]) -> [Coeff; 2] {
    let k = d.map(|v| TAU * f64::from(v));
    let squared = k.iter().map(|v| v * v).sum::<f64>();
    let mut out = [[0.; 2]; 2];
    for (i, row) in f.iter().enumerate() {
        let p = [i % n, i / n % n, i / n / n].map(|j| (j as f64 + 0.5) / n as f64);
        let phase = (0..3).map(|j| p[j] * k[j]).sum::<f64>();
        for j in 0..3 {
            if d[j] == 0 {
                out[1][0] += row[j] * phase.sin();
                out[1][1] += row[j] * phase.cos();
            } else {
                let face = phase + k[j] / (2. * n as f64);
                out[0][0] += row[j] * k[j] * face.cos();
                out[0][1] -= row[j] * k[j] * face.sin();
            }
        }
    }
    let norm = 2. / (f.len() as f64 * squared);
    [out[0].map(|v| v * norm), out[1].map(|v| v * norm / 0.05)]
}
fn even(n: usize, axis: usize, f: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let offset = [1, n, n * n][axis] * n / 2;
    assert!(n.is_power_of_two());
    f.iter()
        .enumerate()
        .map(|(i, row)| [0, 1, 2].map(|j| 0.5 * (row[j] + f[i ^ offset][j])))
        .collect()
}
fn main() {
    let table = fs::read_to_string("research/manifests/LONGITUDINAL.csv").unwrap();
    let mut rows = BTreeMap::new();
    for l in table.lines().skip(1) {
        let r = l.split(',').collect::<Vec<_>>();
        if r[3] == "project" && r[1].starts_with('Q') {
            assert!(rows.insert((r[1], r[2]), r).is_none());
        }
    }
    assert_eq!(rows.len(), 28);
    println!(
        "case,n,shift_axis,signal_even,pressure,side,raw_p,raw_w,even_p,even_w,paired_p,paired_w,background_p,background_w"
    );
    for group in 0..2 {
        let (independent, same, axis, angle, sign) = if group == 0 {
            ([0, 2, 1], [0, 1, 1], 1, -0.67_f64, 1.)
        } else {
            ([-2, 0, 1], [-1, 0, 1], 0, 0.41, -1.)
        };
        for size in ["8", "16"] {
            let n = size.parse::<usize>().unwrap();
            let get = |index: usize| {
                let name = format!("Q{}", 7 * group + index);
                force(&rows[&(name.as_str(), size)], n)
            };
            let base = get(0);
            let bx = even(n, axis, &base);
            for t in 1..=6 {
                let id = 7 * group + t;
                let d = if matches!(t, 3 | 4) {
                    same
                } else {
                    independent
                };
                let signal_even = d[axis] % 2 == 0;
                let pressure = t != 5;
                let side = t >= 5;
                let height = sign
                    * match t {
                        2 => 2e-17,
                        3 => 7e-16,
                        _ => 1e-16,
                    };
                let k = TAU
                    * d.into_iter()
                        .map(|v| f64::from(v).powi(2))
                        .sum::<f64>()
                        .sqrt();
                let speed = height / (0.05 * k);
                let error = |x: Coeff, h: f64, active: bool| {
                    let target = if active { h } else { 0. };
                    (x[0] - target * angle.cos()).hypot(x[1] - target * angle.sin()) / h.abs()
                };
                let f = get(t);
                let diff: Vec<_> = f
                    .iter()
                    .zip(&base)
                    .map(|(a, b)| [0, 1, 2].map(|j| a[j] - b[j]))
                    .collect();
                let metrics = |v: &[[f64; 3]]| {
                    let [p, w] = readout(n, d, v);
                    (error(p, height, pressure), error(w, speed, side))
                };
                let (p, w) = metrics(&f);
                let (a, b) = metrics(&even(n, axis, &f));
                let (c, e) = metrics(&diff);
                let [x, y] = readout(n, d, &bx);
                let (r, s) = (error(x, height, false), error(y, speed, false));
                assert!([p, w, a, b, c, e, r, s].into_iter().all(f64::is_finite));
                println!(
                    "Q{id},{n},{axis},{signal_even},{pressure},{side},{p:e},{w:e},{a:e},{b:e},{c:e},{e:e},{r:e},{s:e}"
                );
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn even_channel_follows_physical_axis() {
        for axis in 0..3 {
            let f = (0..512)
                .map(|i| {
                    let j = [i % 8, i / 8 % 8, i / 64][axis];
                    [if j < 4 { 1. } else { -1. }, 2., 0.]
                })
                .collect::<Vec<_>>();
            assert!(even(8, axis, &f).iter().all(|r| *r == [0., 2., 0.]));
        }
    }
    #[test]
    fn projected_pressure_and_velocity_have_the_requested_sign() {
        let d = [0, -2, 1];
        let f = (0..512)
            .map(|i| {
                let y = (i / 8 % 8) as f64 + 0.5;
                let z = (i / 64) as f64 + 0.5;
                let t = TAU * (z - 2. * y) / 8.;
                [
                    0.05 * 5. * TAU * TAU * t.sin(),
                    -2. * TAU * (t - TAU / 8.).cos(),
                    TAU * (t + TAU / 16.).cos(),
                ]
            })
            .collect::<Vec<_>>();
        for [a, b] in readout(8, d, &f) {
            assert!((a - 1.).abs() < 1e-13 && b.abs() < 1e-13);
        }
    }
}
