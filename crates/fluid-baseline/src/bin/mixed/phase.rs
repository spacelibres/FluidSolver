//! Use the measured line rotations to separate divergence-free forcing and pressure.
use super::{State, Trial, Vector, axis};
use std::{
    collections::BTreeMap,
    ops::{Add, Mul, Sub},
};
#[path = "repair.rs"]
mod repair;
pub(super) fn accepts(m: &str) -> bool {
    repair::accepts(m) || matches!(m, "phase" | "no-offset" | "no-even" | "no-guard")
}

#[derive(Copy, Clone, Default, Debug)]
struct Pair(f64, f64);
impl Pair {
    fn rot(a: f64) -> Self {
        Self(a.cos(), a.sin())
    }
    fn quarter(self) -> Self {
        Self(-self.1, self.0)
    }
    fn norm(self) -> f64 {
        self.0.hypot(self.1)
    }
}
impl Add for Pair {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self(self.0 + b.0, self.1 + b.1)
    }
}
impl Sub for Pair {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self(self.0 - b.0, self.1 - b.1)
    }
}
impl Mul<f64> for Pair {
    type Output = Self;
    fn mul(self, b: f64) -> Self {
        Self(self.0 * b, self.1 * b)
    }
}
impl Mul for Pair {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        Self(self.0 * b.0 - self.1 * b.1, self.0 * b.1 + self.1 * b.0)
    }
}

type Triple = [Pair; 3];
type Key = [i32; 3];
fn dot(k: Vector, v: Triple) -> Pair {
    v[0] * k[0] + v[1] * k[1] + v[2] * k[2]
}
fn norm2(k: Vector) -> f64 {
    k[0] * k[0] + k[1] * k[1] + k[2] * k[2]
}
fn peak(v: Triple) -> f64 {
    v.into_iter().map(Pair::norm).fold(0., f64::max)
}
fn split(k: Vector, f: Triple) -> (Triple, Pair) {
    let d = dot(k, f) * (1. / norm2(k));
    ([0, 1, 2].map(|j| f[j] - d * k[j]), d.quarter() * -1.)
}

struct Frame {
    n: usize,
    theta: Vec<f64>,
}
impl Frame {
    fn key(&self, i: usize) -> Key {
        let n = self.n;
        [i % n, i / n % n, i / n / n].map(|a| {
            if a <= n / 2 {
                a as i32
            } else {
                a as i32 - n as i32
            }
        })
    }
    fn wave(&self, key: Key) -> Vector {
        key.map(|m| self.theta[m.unsigned_abs() as usize] * m.signum() as f64 * self.n as f64)
    }
    fn supported(&self, a: Key) -> bool {
        a.iter().all(|m| (m.unsigned_abs() as usize) < self.n / 2)
    }
    fn analyze(&self, f: &[Vector], offset: bool) -> Vec<Triple> {
        let n = self.n;
        let mut v: Vec<_> = f.iter().map(|r| r.map(|x| Pair(x, 0.))).collect();
        for (j, s) in [1, n, n * n].into_iter().enumerate() {
            let mut out = vec![[Pair::default(); 3]; v.len()];
            for (i, row) in out.iter_mut().enumerate() {
                let m = self.key(i)[j];
                let angle = -self.theta[m.unsigned_abs() as usize] * m.signum() as f64;
                let start = i - (i / s % n) * s;
                for t in 0..n {
                    let r = Pair::rot(angle * (t as f64 + 0.5));
                    for (a, b) in row.iter_mut().zip(v[start + t * s]) {
                        *a = *a + b * r;
                    }
                }
                for (b, a) in row.iter_mut().enumerate() {
                    let shift = if b == j && offset { 0.5 * angle } else { 0. };
                    *a = *a * Pair::rot(shift) * (1. / n as f64);
                }
            }
            v = out;
        }
        v
    }
}

fn convection(frame: &Frame, active: &[(Key, Triple)]) -> BTreeMap<Key, Triple> {
    let mut products = BTreeMap::new();
    for &(p, u) in active {
        for &(q, v) in active {
            let at = [0, 1, 2].map(|j| p[j] + q[j]);
            let weight = dot(frame.wave(q), u).quarter();
            let acc = products.entry(at).or_insert([Pair::default(); 3]);
            for (a, b) in acc.iter_mut().zip(v) {
                *a = *a + weight * b;
            }
        }
    }
    products
}

pub(super) fn solve(n: usize, f: &[Vector], mode: &str) -> Trial<Vec<State>> {
    let mut theta = vec![0.];
    theta.extend(
        axis::library(n)?
            .iter()
            .map(|v| 2. * (0.5 * v.sqrt()).asin()),
    );
    theta.push(std::f64::consts::PI);
    let frame = Frame { n, theta };
    let scale = f.iter().flatten().map(|x| x.abs()).fold(0., f64::max);
    if scale == 0. {
        return Err("weak");
    }
    let tol = 1e-10 * scale;
    let mut p = BTreeMap::<Key, Pair>::new();
    let mut velocity = vec![];
    let mut removed = 0_f64;
    let mut leakage = 0_f64;
    for (i, row) in frame
        .analyze(f, mode != "no-offset")
        .into_iter()
        .enumerate()
    {
        let key = frame.key(i);
        if peak(row) <= 1e-12 * scale {
            removed = removed.max(peak(row));
            continue;
        }
        if key == [0; 3] || !frame.supported(key) {
            return Err("shape");
        }
        let k = frame.wave(key);
        let (drive, pressure) = split(k, row);
        p.insert(key, pressure);
        if peak(drive) > 1e-12 * scale {
            let u = drive.map(|v| v * (1. / (0.05 * norm2(k))));
            leakage = leakage.max(dot(k, u).norm());
            velocity.push((key, u));
        } else {
            removed = removed.max(peak(drive));
        }
    }
    if velocity.len() > 96 {
        return Err("rank");
    }
    if repair::accepts(mode) {
        repair::refine(&frame, &mut velocity, &mut p, mode, scale)?;
    } else {
        let mut defect = 0_f64;
        for (key, adv) in convection(&frame, &velocity) {
            if key == [0; 3] || !frame.supported(key) {
                defect = defect.max(peak(adv));
                continue;
            }
            let (remainder, term) = split(frame.wave(key), adv);
            defect = defect.max(peak(remainder));
            if mode != "no-even" {
                let entry = p.entry(key).or_default();
                *entry = *entry - term;
            }
        }
        eprintln!(
            "balance,{},{},{removed:e},{leakage:e},{defect:e},{tol:e}",
            velocity.len(),
            p.len()
        );
        if mode != "no-guard" && defect > tol {
            return Err("incompatible");
        }
    }
    let mut out = vec![[0.; 4]; f.len()];
    for (i, r) in out.iter_mut().enumerate() {
        let x = [i % n, i / n % n, i / n / n].map(|j| (j as f64 + 0.5) / n as f64);
        let phase = |k: Vector| k[0] * x[0] + k[1] * x[1] + k[2] * x[2];
        for &(key, u) in &velocity {
            let k = frame.wave(key);
            for j in 0..3 {
                r[j] += (u[j] * Pair::rot(phase(k) + 0.5 * k[j] / n as f64)).0;
            }
        }
        for (&key, &value) in &p {
            r[3] += (value * Pair::rot(phase(frame.wave(key)))).0;
        }
        if r.iter().any(|x| !x.is_finite()) {
            return Err("range");
        }
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pressure_and_drive_recompose() {
        let k = [-2., 3., 1.];
        let f = [Pair(0.1, 1.), Pair(-2., 3.), Pair(-0.4, 0.2)];
        let (v, p) = split(k, f);
        assert!(dot(k, v).norm() < 1e-14);
        for j in 0..3 {
            assert!((f[j] - v[j] - p.quarter() * k[j]).norm() < 1e-14);
        }
    }
    #[test]
    fn signed_potential_does_not_move_the_fluid() {
        let n = 8;
        let wave = std::f64::consts::TAU;
        let mut input = vec![];
        let mut target = vec![];
        for i in 0..n * n * n {
            let [x, y, z] =
                [i % n, i / n % n, i / n / n].map(|j| (j as f64 + 0.5) * wave / n as f64);
            let t = 2. * x - y + 3. * z + 0.47;
            input.push([2., -1., 3.].map(|k| wave * k * (t + wave * k / (2. * n as f64)).cos()));
            target.push(t.sin());
        }
        let v = solve(n, &input, "phase").unwrap();
        for (row, p) in v.iter().zip(target) {
            assert!(row[..3].iter().all(|x| x.abs() < 1e-12));
            assert!((row[3] - p).abs() < 1e-12);
        }
    }
    #[test]
    fn refuses_mean_and_alternating_modes() {
        let mut f = vec![[1., 0., 0.]; 512];
        assert_eq!(solve(8, &f, "phase"), Err("shape"));
        for row in f.iter_mut().step_by(2) {
            row[0] = -1.;
        }
        assert_eq!(solve(8, &f, "phase"), Err("shape"));
    }
}
