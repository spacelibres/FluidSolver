//! Use the measured line rotations to separate divergence-free forcing and pressure.
use super::{State, Trial, Vector, axis};
use std::{
    collections::BTreeMap,
    ops::{Add, Mul, Sub},
};
#[path = "identify.rs"]
mod identify;
#[path = "remainder.rs"]
mod remainder;
#[path = "repair.rs"]
mod repair;
fn longitudinal(m: &str) -> bool {
    matches!(m, "sift" | "strict" | "open-weak" | "strip" | "project")
}
fn keep_pressure(
    mode: &str,
    small: bool,
    parallel: f64,
    level: f64,
    transverse: f64,
    scale: f64,
) -> bool {
    let unit = f64::EPSILON * scale;
    if !small {
        return match mode {
            "open-weak" => true,
            "strip" => parallel > 1e-12 * scale,
            _ => parallel > 4. * unit,
        };
    }
    let cutoff = if mode == "strict" { 8. } else { 2. };
    parallel > cutoff * unit && (mode == "project" || transverse <= 0.01 * level)
}
fn weak(m: &str) -> bool {
    longitudinal(m) || matches!(m, "old-cut" | "loose-cut" | "free-cut" | "faint")
}
pub(super) fn accepts(m: &str) -> bool {
    remainder::accepts(m)
        || m == "joined"
        || identify::accepts(m)
        || weak(m)
        || repair::accepts(m)
        || matches!(m, "parts" | "phase" | "no-offset" | "no-even" | "no-guard")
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
    fn analyze(&self, f: &[Vector], offset: bool, paired: bool) -> Vec<Triple> {
        let n = self.n;
        let mut v: Vec<_> = f.iter().map(|r| r.map(|x| Pair(x, 0.))).collect();
        for (j, s) in [1, n, n * n].into_iter().enumerate() {
            let mut out = vec![[Pair::default(); 3]; v.len()];
            for (i, row) in out.iter_mut().enumerate() {
                let m = self.key(i)[j];
                let angle = -self.theta[m.unsigned_abs() as usize] * m.signum() as f64;
                let start = i - (i / s % n) * s;
                // With dyadic n, separate two samples by an odd number of half turns.
                let gap = if paired && m != 0 && n.is_power_of_two() {
                    n >> (m.unsigned_abs().trailing_zeros() + 1)
                } else {
                    0
                };
                for t in 0..n {
                    if gap != 0 && (t / gap) % 2 == 1 {
                        continue;
                    }
                    let r = Pair::rot(angle * (t as f64 + 0.5));
                    for (c, a) in row.iter_mut().enumerate() {
                        let mut b = v[start + t * s][c];
                        if gap != 0 {
                            b = b - v[start + (t + gap) * s][c];
                        }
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
    solve_in_units(n, f, mode, 1.)
}

// Scale velocity during reconstruction. Pressure is scaled after centering.
pub(super) fn solve_in_units(n: usize, f: &[Vector], mode: &str, unit: f64) -> Trial<Vec<State>> {
    if unit != 1. && (mode != "carry" || unit <= 0. || !(unit * unit).is_normal()) {
        return Err("unit");
    }
    let fine = remainder::accepts(mode).then_some(mode);
    let mode = if fine.is_some() { "return-loop" } else { mode };
    let joined = mode == "joined" || (identify::multi(mode) && mode != "apart");
    let trial = if mode == "joined" { "isolate" } else { mode };
    let mode = if identify::accepts(trial) {
        "project"
    } else {
        mode
    };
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
    let extra = (longitudinal(mode) || matches!(mode, "faint" | "free-cut"))
        .then(|| frame.analyze(f, true, true));
    let mut trace = String::new();
    for (i, row) in frame
        .analyze(f, mode != "no-offset", false)
        .into_iter()
        .enumerate()
    {
        let key = frame.key(i);
        let small = peak(row) <= 1e-12 * scale;
        let mut store_strong = true;
        if weak(mode) && key != [0; 3] && frame.supported(key) {
            use std::fmt::Write;
            let k = frame.wave(key);
            let source = if small {
                extra.as_ref().map_or(row, |v| v[i])
            } else {
                row
            };
            let (rest, estimate) = split(k, source);
            let level = peak(source);
            let transverse = peak(rest);
            let parallel = estimate.norm() * k.into_iter().map(f64::abs).fold(0., f64::max);
            let take = if longitudinal(mode) {
                keep_pressure(mode, small, parallel, level, transverse, scale)
            } else {
                !small
                    || (mode != "old-cut"
                        && level > 8. * f64::EPSILON * scale
                        && (mode == "free-cut" || transverse <= 0.01 * level))
            };
            store_strong = take;
            if take && small {
                p.insert(key, estimate);
            }
            let [x, y, z] = key;
            let Pair(re, im) = estimate;
            writeln!(
                trace,
                "weak,{x},{y},{z},{re:e},{im:e},{level:e},{transverse:e},{small},{take}"
            )
            .unwrap();
        }
        if small {
            removed = removed.max(peak(row));
            continue;
        }
        if key == [0; 3] || !frame.supported(key) {
            return Err("shape");
        }
        let k = frame.wave(key);
        let (drive, pressure) = split(k, row);
        if store_strong {
            p.insert(key, pressure);
        }
        if peak(drive) > 1e-12 * scale {
            let u = drive.map(|v| v * (1. / (0.05 * norm2(k))));
            leakage = leakage.max(dot(k, u).norm());
            velocity.push((key, u));
        } else {
            removed = removed.max(peak(drive));
        }
    }
    let strong_count = velocity.len();
    let initial = fine.map(|_| velocity.clone());
    if identify::accepts(trial) {
        identify::select(&frame, f, trial, scale, &mut velocity, &mut p)?;
    }
    let plan = match (fine, initial) {
        (Some(m), Some(rows)) => Some(remainder::Plan::new(&frame, f, m, &rows, &mut velocity)?),
        _ => None,
    };
    let snapshot = plan.as_ref().map(|_| velocity.clone());
    // Preserve original membership through any later reordering or removal.
    let selected: std::collections::BTreeSet<_> = if joined {
        velocity[strong_count..].iter().map(|r| r.0).collect()
    } else {
        Default::default()
    };
    if velocity.len() > 96 {
        return Err("rank");
    }
    if weak(mode) && !identify::accepts(trial) {
        eprint!("{trace}");
    }
    let parts = mode == "parts";
    if parts {
        for &[x, y, z] in p.keys() {
            eprintln!("source,{x},{y},{z}");
        }
    }
    let mode = if weak(mode) || parts { "admit" } else { mode };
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
    if parts {
        for &([x, y, z], _) in &velocity {
            eprintln!("motion,{x},{y},{z}");
        }
        for (&key, &Pair(a, b)) in &p {
            let [x, y, z] = key;
            let [u, v, w] = frame.wave(key);
            eprintln!("part,{x},{y},{z},{u:e},{v:e},{w:e},{a:e},{b:e}");
        }
    }
    if let Some(original) = snapshot
        && (original.len() != velocity.len()
            || original.iter().zip(&velocity).any(|((a, u), (b, v))| {
                a != b || u.iter().zip(v).any(|(x, y)| x.0 != y.0 || x.1 != y.1)
            }))
    {
        return Err("residual");
    }
    let is_selected = |key: Key| selected.contains(&key);
    if joined {
        for &(key, u) in &velocity {
            if is_selected(key) {
                let [x, y, z] = frame.wave(key);
                eprintln!(
                    "join,{x:e},{y:e},{z:e},{:e},{:e},{:e},{:e},{:e},{:e}",
                    u[0].0, u[0].1, u[1].0, u[1].1, u[2].0, u[2].1
                );
            }
        }
    }
    let mut out = vec![[0.; 4]; f.len()];
    for (i, r) in out.iter_mut().enumerate() {
        let x = [i % n, i / n % n, i / n / n].map(|j| (j as f64 + 0.5) / n as f64);
        let phase = |k: Vector| k[0] * x[0] + k[1] * x[1] + k[2] * x[2];
        let mut tail = [0.; 3];
        for &(key, u) in &velocity {
            let k = frame.wave(key);
            let target = if is_selected(key) {
                &mut tail[..]
            } else {
                &mut r[..3]
            };
            for j in 0..3 {
                target[j] += (u[j] * Pair::rot(phase(k) + 0.5 * k[j] / n as f64)).0;
            }
        }
        if !selected.is_empty() {
            for j in 0..3 {
                r[j] += tail[j];
            }
        }
        if let Some(plan) = &plan {
            plan.assemble(&frame, &velocity, x, r, unit);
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
    fn parallel_threshold_and_mixed_signal() {
        let e = f64::EPSILON;
        assert!(!keep_pressure("sift", false, 4. * e, 1., 1., 1.));
        assert!(keep_pressure("sift", false, 5. * e, 1., 1., 1.));
        assert!(!keep_pressure("strip", false, 5. * e, 1., 1., 1.));
        assert!(!keep_pressure("project", true, 0., 8. * e, 8. * e, 1.));
        assert!(!keep_pressure("sift", true, 5. * e, 5. * e, 5. * e, 1.));
        assert!(keep_pressure("project", true, 5. * e, 5. * e, 5. * e, 1.));
    }
    #[test]
    fn paired_even_and_odd_modes_cancel_constant_background() {
        let n = 8;
        let frame = Frame {
            n,
            theta: (0..=4)
                .map(|x| std::f64::consts::TAU * x as f64 / n as f64)
                .collect(),
        };
        let f: Vec<_> = (0..512)
            .map(|i| [1., (i as f64 * 0.27).cos(), 0.])
            .collect();
        let old = frame.analyze(&f, true, false);
        let new = frame.analyze(&f, true, true);
        for (i, (x, y)) in old.iter().zip(new).enumerate() {
            if i > 0 {
                assert_eq!(y[0].norm(), 0.);
            }
            for j in 0..3 {
                assert!((x[j] - y[j]).norm() < 1e-14);
            }
        }
    }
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
    fn joined_preserves_pressure_and_recombines_small_tail() {
        let n = 8;
        let tau = std::f64::consts::TAU;
        let mut f = vec![];
        for i in 0..n * n * n {
            let x = tau * ((i % n) as f64 + 0.5) / n as f64;
            let y = tau * ((i / n % n) as f64 + 0.5) / n as f64;
            // Only the z velocity varies and its convective derivative is zero.
            f.push([
                0.,
                0.,
                0.15 * x.sin() * y.sin() + 2e-15 * (2. * x - y).cos(),
            ]);
        }
        let first = solve(n, &f, "isolate").unwrap();
        let next = solve(n, &f, "joined").unwrap();
        let quiet = solve(n, &f, "no-side").unwrap();
        assert_ne!(first, next);
        for ((a, b), c) in first.iter().zip(&next).zip(&quiet) {
            assert_eq!(a[3], b[3]);
            let delta = a[2] - c[2];
            assert!((b[2] - c[2] - delta).abs() < 1e-16);
        }
        let h = f64::EPSILON * 0.5;
        assert_eq!((1. + h) + h, 1.);
        assert!(1. + (h + h) > 1.);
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
