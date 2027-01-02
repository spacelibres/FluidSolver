//! Calibrated shape separation along each face component's own coordinate.
use super::{Trial, Vector, bend, subtract_line_mean};
use std::f64::consts::PI;

pub(super) fn accepts(mode: &str) -> bool {
    matches!(mode, "axis" | "uniform" | "keep-drive" | "omit-p")
}

pub(super) fn library(n: usize) -> Trial<Vec<f64>> {
    let label = n.to_string();
    let row = include_str!("../../../../../research/manifests/PROBE_MEMORY.csv")
        .lines()
        .skip(1)
        .find(|l| l.split(',').next() == Some(label.as_str()))
        .ok_or("range")?;
    let vals = row
        .split(',')
        .nth(3)
        .unwrap()
        .split('|')
        .map(|v| v.parse::<f64>().unwrap())
        .collect::<Vec<_>>();
    if vals.len() + 1 != n / 2 || vals.windows(2).any(|w| w[0] >= w[1]) {
        return Err("range");
    }
    Ok(vals)
}

// Subtract each competing response; normalize by the desired response.
fn isolate(line: &[f64], n: usize, j: usize, shapes: &[f64], m: usize) -> Vec<f64> {
    let mut v = line.to_vec();
    for (k, &other) in shapes.iter().enumerate() {
        if m == k {
            continue;
        }
        let delta = bend(&v, n, j);
        for (x, d) in v.iter_mut().zip(delta) {
            *x = (d - other * *x) / (shapes[m] - other);
        }
    }
    v
}

fn pressure(n: usize, edge: &[Vector], tol: f64) -> Trial<Vec<f64>> {
    let mut p = vec![0.; edge.len()];
    for i in 1..p.len() {
        let (axis, s) = if !i.is_multiple_of(n) {
            (0, 1)
        } else if !(i / n).is_multiple_of(n) {
            (1, n)
        } else {
            (2, n * n)
        };
        p[i] = p[i - s] + edge[i - s][axis] / n as f64;
    }
    let mut peak = 0_f64;
    for (i, f) in edge.iter().enumerate() {
        for (j, s) in [1, n, n * n].into_iter().enumerate() {
            let next = if i / s % n == n - 1 {
                i - (n - 1) * s
            } else {
                i + s
            };
            peak = peak.max(((p[next] - p[i]) * n as f64 - f[j]).abs());
        }
    }
    eprintln!("edge,{peak:e},{tol:e}");
    if peak > tol || p.iter().any(|x| !x.is_finite()) {
        return Err("path");
    }
    let avg = p.iter().sum::<f64>() / p.len() as f64;
    p.iter_mut().for_each(|x| *x -= avg);
    Ok(p)
}

pub(super) fn split(n: usize, f: &[Vector], mode: &str) -> Trial<(Vec<Vector>, Vec<f64>)> {
    let shapes = library(n)?;
    let bound = f.iter().flatten().map(|v| v.abs()).fold(0., f64::max);
    let tol = 1e-10 * bound;
    let mut drive = f.to_vec();
    let mut edge = vec![[0.; 3]; f.len()];
    let mut strongest = (0_f64, 1.);
    for j in 0..3 {
        let line = f.iter().map(|v| v[j]).collect::<Vec<_>>();
        let (part, mean) = subtract_line_mean(n, j, &line);
        let step = [1, n, n * n][j];
        let alt = (0..f.len())
            .filter(|i| (i / step).is_multiple_of(n))
            .map(|i| {
                (0..n / 2)
                    .map(|k| part[i + 2 * k * step] - part[i + (2 * k + 1) * step])
                    .sum::<f64>()
                    .abs()
                    / n as f64
            })
            .fold(0., f64::max);
        if alt > tol {
            return Err("shape");
        }
        let mut recovered = vec![0.; f.len()];
        for (row, &base) in drive.iter_mut().zip(&mean) {
            row[j] = base;
        }
        for m in 0..shapes.len() {
            let channel = isolate(&part, n, j, &shapes, m);
            let q = PI * (m + 1) as f64 / n as f64;
            let factor = q.sin() / q;
            let mut peak = 0_f64;
            for (i, &v) in channel.iter().enumerate() {
                recovered[i] += v;
                edge[i][j] += v * factor;
                peak = peak.max(v.abs());
            }
            if peak > strongest.0 {
                strongest = (peak, factor);
            }
            if peak > tol {
                eprintln!("channel,{j},{},{peak:e},{factor:e}", m + 1);
            }
        }
        let defect = recovered
            .iter()
            .zip(&part)
            .map(|(x, y)| (x - y).abs())
            .fold(0., f64::max);
        eprintln!("rebuild,{j},{defect:e},{tol:e}");
        if defect > tol {
            return Err("shape");
        }
    }
    if mode == "uniform" {
        for ((v, old), base) in edge.iter_mut().zip(f).zip(&drive) {
            for j in 0..3 {
                v[j] = (old[j] - base[j]) * strongest.1;
            }
        }
    }
    let mut p = pressure(n, &edge, tol)?;
    if mode == "omit-p" {
        p.fill(0.);
    }
    if mode == "keep-drive" {
        drive = f.to_vec();
    }
    Ok((drive, p))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unequal_signed_rates_recover_exact_pressure_and_transverse_drive() {
        for n in [8usize, 16] {
            let w = 2. * PI;
            let mut input = Vec::new();
            let mut exact = Vec::new();
            for i in 0..n.pow(3) {
                let [x, y, z] =
                    [i % n, i / n % n, i / n / n].map(|j| w * (j as f64 + 0.5) / n as f64);
                let phase = x - 2. * y + 3. * z + 0.17;
                let base = [y.sin(), z.cos(), x.sin()];
                let f = [1., -2., 3.].map(|a| a * w * (phase + a * PI / n as f64).cos());
                input.push([0, 1, 2].map(|j| f[j] + base[j]));
                exact.push((base, phase.sin()));
            }
            let (d, p) = split(n, &input, "axis").unwrap();
            for (i, (base, a)) in exact.into_iter().enumerate() {
                assert!((p[i] - a).abs() < 1e-11);
                assert!((0..3).all(|j| (base[j] - d[i][j]).abs() < 1e-11));
            }
            assert_eq!(split(n, &input, "uniform"), Err("path"));
        }
    }
    #[test]
    fn catches_nonperiodic_edge_and_unobserved_alternation() {
        let mut line = vec![[1., 0., 0.]; 512];
        assert_eq!(pressure(8, &line, 1e-10), Err("path"));
        for v in line.iter_mut().step_by(2) {
            v[0] = -1.;
        }
        assert!(split(8, &line, "axis").is_err());
    }
}
