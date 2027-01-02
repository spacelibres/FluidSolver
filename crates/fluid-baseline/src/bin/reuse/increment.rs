//! Isolate a change of pressure from a matched physical observation.
use super::{Map, Memory, State, Vector};
use std::f64::consts::PI;

type Check<T> = Result<T, &'static str>;
pub(super) fn accepts(mode: &str) -> bool {
    matches!(mode, "increment" | "raw-step" | "ignore")
}

fn adjacent(i: usize, s: usize, n: usize, forward: bool) -> usize {
    let j = i / s % n;
    match (forward, j) {
        (true, x) if x + 1 == n => i - (n - 1) * s,
        (true, _) => i + s,
        (false, 0) => i + (n - 1) * s,
        _ => i - s,
    }
}

fn closed(n: usize, d: &[Vector], noise: f64) -> Check<()> {
    let step = [1, n, n * n];
    let mut square = 0_f64;
    let mut winding = 0_f64;
    for (i, v) in d.iter().enumerate() {
        for (a, &s) in step.iter().enumerate() {
            for (b, &t) in step.iter().enumerate().skip(a + 1) {
                let around =
                    v[a] + d[adjacent(i, s, n, true)][b] - d[adjacent(i, t, n, true)][a] - v[b];
                square = square.max(around.abs());
            }
            if (i / s).is_multiple_of(n) {
                let sum = (0..n).map(|j| d[i + j * s][a]).sum::<f64>();
                winding = winding.max(sum.abs());
            }
        }
    }
    eprintln!("loops,{square:e},{winding:e}");
    if square > 4. * noise {
        return Err("curl");
    }
    if winding > n as f64 * noise {
        return Err("winding");
    }
    Ok(())
}

// Integrate from the origin along a rectangular path, one axis at a time.
fn potential(n: usize, d: &[Vector], order: [usize; 3]) -> Vec<f64> {
    let steps = [1, n, n * n];
    let mut p = vec![0.; d.len()];
    for &j in &order {
        let s = steps[j];
        for i in 0..p.len() {
            if !(i / s).is_multiple_of(n) {
                p[i] = p[i - s] + d[i - s][j] / n as f64;
            }
        }
    }
    let mean = p.iter().sum::<f64>() / p.len() as f64;
    for v in &mut p {
        *v -= mean;
    }
    p
}

fn scale(n: usize, d: &[Vector], noise: f64) -> Check<usize> {
    let line = include_str!("../../../../../research/manifests/PROBE_MEMORY.csv")
        .lines()
        .skip(1)
        .find(|l| l.split(',').next() == Some(n.to_string().as_str()))
        .ok_or("range")?;
    let mut fit = None;
    for (k, token) in line.split(',').nth(3).unwrap().split('|').enumerate() {
        let shape = token.parse::<f64>().unwrap();
        let mut defect = 0_f64;
        for (i, v) in d.iter().enumerate() {
            for (j, s) in [1, n, n * n].into_iter().enumerate() {
                let r = (2. - shape) * v[j]
                    - d[adjacent(i, s, n, true)][j]
                    - d[adjacent(i, s, n, false)][j];
                defect = defect.max(r.abs());
            }
        }
        if defect <= 4. * noise {
            if fit.is_some() {
                return Err("ambiguous");
            }
            fit = Some(k + 1);
        }
    }
    fit.ok_or("shape")
}

pub(super) fn correct(n: usize, d: &[Vector], bound: f64, mode: &str) -> Check<Vec<f64>> {
    let peak = d.iter().flatten().map(|x| x.abs()).fold(0., f64::max);
    let eps = f64::EPSILON * bound;
    eprintln!("difference,{peak:e},{eps:e}");
    if peak == 0. || mode == "ignore" {
        return Ok(vec![0.; d.len()]);
    }
    if peak <= 64. * eps {
        return Err("weak");
    }
    let noise = 4. * eps + 1e-11 * peak;
    closed(n, d, noise)?;
    let m = scale(n, d, noise)?;
    let mut p = potential(n, d, [0, 1, 2]);
    let other = potential(n, d, [2, 1, 0]);
    let disagreement = p
        .iter()
        .zip(other)
        .map(|(a, b)| (a - b).abs())
        .fold(0., f64::max);
    if disagreement > 12. * noise {
        return Err("path");
    }
    let q = PI * m as f64 / n as f64;
    let factor = if mode == "raw-step" { 1. } else { q.sin() / q };
    eprintln!("integration,{m},{disagreement:e},{factor:e}");
    for v in &mut p {
        *v *= factor;
    }
    Ok(p)
}

pub(super) fn predict(
    n: usize,
    bank: &[Memory],
    input: &[Vector],
    mode: &str,
) -> Check<Vec<State>> {
    if !accepts(mode)
        || !matches!(n, 8 | 16)
        || input.len() != n.pow(3)
        || input.iter().flatten().any(|x| !x.is_finite())
    {
        return Err("range");
    }
    let mut best = 0.05_f64;
    let mut found: Option<(usize, Map, usize)> = None;
    let mut ambiguous = false;
    let mut visits = 0;
    for (slot, entry) in bank.iter().enumerate() {
        for turn in 0..3 {
            'shift: for offset in 0..n.pow(3) {
                let map = Map {
                    n,
                    turn,
                    offset: [offset % n, offset / n % n, offset / n / n],
                };
                let mut peak = 0_f64;
                for (i, v) in input.iter().enumerate() {
                    visits += 1;
                    let old = map.vector(entry.force[map.source(i)]);
                    for j in 0..3 {
                        peak = peak.max((v[j] - old[j]).abs());
                        if peak > best {
                            continue 'shift;
                        }
                    }
                }
                if peak < best {
                    best = peak;
                    ambiguous = false;
                    found = Some((slot, map, offset));
                } else if let Some((prev, t, _)) = found {
                    // Exact ties may come from a symmetry. Check both mapped observations.
                    let before: &Memory = &bank[prev];

                    for i in 0..input.len() {
                        if map.vector(entry.force[map.source(i)])
                            != t.vector(before.force[t.source(i)])
                        {
                            ambiguous = true;
                            continue 'shift;
                        }
                    }
                    if t.pull(&before.field)
                        .iter()
                        .flatten()
                        .zip(map.pull(&entry.field).iter().flatten())
                        .any(|(x, y)| (x - y).abs() > 1e-10)
                    {
                        ambiguous = true;
                    }
                }
            }
        }
    }
    if ambiguous {
        return Err("ambiguous");
    }
    let (slot, map, offset) = found.ok_or("unseen")?;
    eprintln!("anchor,{slot},{},{offset},{visits}", map.turn);
    let source = &bank[slot];
    let bound = input
        .iter()
        .chain(&source.force)
        .flatten()
        .map(|x| x.abs())
        .fold(0., f64::max);
    let d = input
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let old = map.vector(source.force[map.source(i)]);
            [0, 1, 2].map(|j| v[j] - old[j])
        })
        .collect::<Vec<_>>();
    let increment = correct(n, &d, bound, mode)?;
    let mut state = map.pull(&source.field);
    for (cell, delta) in state.iter_mut().zip(increment) {
        cell[3] += delta;
    }
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_and_global_obstructions_differ() {
        let mut d = vec![[1., 0., 0.]; 512];
        assert_eq!(closed(8, &d, 1e-14), Err("winding"));
        d[0][1] = 1.;
        assert_eq!(closed(8, &d, 1e-14), Err("curl"));
    }
    #[test]
    fn paired_paths_recover_a_periodic_potential() {
        let n = 8;
        let p = (0..512)
            .map(|i| ((i * 79) % 37) as f64 - 18.)
            .collect::<Vec<_>>();
        let d = (0..512)
            .map(|i| [1, 8, 64].map(|s| 8. * (p[adjacent(i, s, n, true)] - p[i])))
            .collect::<Vec<_>>();
        assert_eq!(closed(n, &d, 0.), Ok(()));
        for order in [[0, 1, 2], [2, 1, 0]] {
            let out = potential(n, &d, order);
            for i in 0..512 {
                assert_eq!(out[i] - out[0], p[i] - p[0]);
            }
        }
    }
    #[test]
    fn sub_resolution_change_is_not_exact() {
        assert_eq!(
            correct(8, &[[1e-16, 0., 0.]; 512], 1., "increment"),
            Err("weak")
        );
        assert_eq!(
            correct(8, &[[0.; 3]; 512], 1., "increment").unwrap(),
            vec![0.; 512]
        );
    }
}
