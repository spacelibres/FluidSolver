//! Preserve competing explanations until a support or prediction check can separate them.
use super::{Map, Memory, State, Vector, increment};

#[derive(Clone, Copy)]
struct Candidate {
    slot: usize,
    map: Map,
    shift: usize,
    changed: usize,
    peak: f64,
}

pub(super) fn accepts(mode: &str) -> bool {
    matches!(
        mode,
        "first" | "support" | "unanimous" | "consensus" | "resolution" | "wide" | "single"
    )
}

// Bound the spread over entire coordinate lines, not only adjacent points.
fn resolution(n: usize, bank: &[Memory]) -> f64 {
    let mut width = 0_f64;
    for item in bank {
        let bound = item
            .force
            .iter()
            .flatten()
            .map(|x| x.abs())
            .fold(0., f64::max);
        for step in [1, n, n * n] {
            let mut spread = 0_f64;
            for start in (0..item.force.len()).filter(|i| i / step % n == 0) {
                for j in 0..3 {
                    let mut lo = item.force[start][j];
                    let mut hi = lo;
                    for k in 1..n {
                        let x = item.force[start + step * k][j];
                        lo = lo.min(x);
                        hi = hi.max(x);
                    }
                    spread = spread.max(hi - lo);
                }
            }
            if spread <= 8. * f64::EPSILON * bound {
                width = width.max(spread);
            }
        }
    }
    width
}

fn search(n: usize, bank: &[Memory], input: &[Vector], width: f64) -> Vec<Candidate> {
    let mut best = 0.05_f64;
    let mut choices = Vec::new();
    for (slot, item) in bank.iter().enumerate() {
        for turn in 0..3 {
            'shift: for shift in 0..input.len() {
                let map = Map {
                    n,
                    turn,
                    offset: [shift % n, shift / n % n, shift / n / n],
                };
                let mut peak = 0_f64;
                let mut changed = 0;
                for (i, v) in input.iter().enumerate() {
                    let old = map.vector(item.force[map.source(i)]);
                    for j in 0..3 {
                        changed += usize::from(old[j] != v[j]);
                        peak = peak.max((old[j] - v[j]).abs());
                        if peak - best > width || peak >= 0.05 {
                            continue 'shift;
                        }
                    }
                }
                if peak < best {
                    best = peak;
                    choices.retain(|c: &Candidate| c.peak - best <= width);
                }
                choices.push(Candidate {
                    slot,
                    map,
                    shift,
                    changed,
                    peak,
                });
            }
        }
    }
    choices
}

fn compatible(first: &[State], other: &[State], scale: f64) -> bool {
    let mut gap = 0.;
    let mut peak = 0_f64;
    for (a, b) in first.iter().zip(other) {
        for j in 0..3 {
            if (a[j] - b[j]).abs() > 1e-10 {
                return false;
            }
        }
        gap += (a[3] - b[3]).powi(2);
        peak = peak.max((a[3] - b[3]).abs());
    }
    // For a nonzero correction even tiny absolute deviations may dominate the change.
    peak <= 1e-10 && (scale == 0. || gap.sqrt() <= 0.005 * scale)
}

pub(super) fn predict(
    n: usize,
    bank: &[Memory],
    input: &[Vector],
    mode: &str,
) -> Result<Vec<State>, &'static str> {
    if !accepts(mode)
        || !matches!(n, 8 | 16)
        || input.len() != n.pow(3)
        || input.iter().flatten().any(|x| !x.is_finite())
    {
        return Err("range");
    }
    let expanded = matches!(mode, "resolution" | "wide" | "single");
    let width = if expanded { resolution(n, bank) } else { 0. };
    let mut choices = search(n, bank, input, width);
    if expanded {
        eprintln!("width,{width:e}");
    }
    let total = choices.len();
    let min = choices.iter().map(|c| c.changed).min().ok_or("unseen")?;
    let max = choices.iter().map(|c| c.changed).max().unwrap();
    if matches!(mode, "support" | "consensus" | "resolution" | "single") {
        choices.retain(|c| c.changed == min);
    }
    if matches!(mode, "first" | "single") {
        choices.truncate(1);
    }
    eprintln!("choices,{total},{min},{max},{}", choices.len());
    let mut saved: Option<(Vec<State>, Vec<Vector>, f64)> = None;
    for c in choices {
        let item = &bank[c.slot];
        let bound = input
            .iter()
            .chain(&item.force)
            .flatten()
            .map(|v| v.abs())
            .fold(0., f64::max);
        let source = (0..input.len())
            .map(|i| c.map.vector(item.force[c.map.source(i)]))
            .collect::<Vec<_>>();
        if mode == "support" && saved.as_ref().is_some_and(|(_, v, _)| source != *v) {
            return Err("ambiguous");
        }
        let d = source
            .iter()
            .zip(input)
            .map(|(x, y)| [0, 1, 2].map(|i| y[i] - x[i]))
            .collect::<Vec<_>>();
        eprintln!(
            "candidate,{},{},{},{}",
            c.slot, c.map.turn, c.shift, c.changed
        );
        let change = increment::correct(n, &d, bound, "increment")?;
        let length = change.iter().map(|x| x * x).sum::<f64>().sqrt();
        let mut prediction = c.map.pull(&item.field);
        for (s, v) in prediction.iter_mut().zip(change) {
            s[3] += v;
        }
        if let Some((first, _, norm)) = &saved {
            if expanded {
                let gap = first
                    .iter()
                    .zip(&prediction)
                    .map(|(a, b)| (a[3] - b[3]).powi(2))
                    .sum::<f64>()
                    .sqrt();
                eprintln!("distance,{gap:e},{:e}", length.max(*norm));
            }
            if !compatible(first, &prediction, length.max(*norm)) {
                return Err("disagreement");
            }
        } else {
            saved = Some((prediction, source, length));
        }
    }
    Ok(saved.unwrap().0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn line_spread_distinguishes_real_variation_and_roundoff() {
        let mut force = vec![[1.; 3]; 512];
        force[7][0] += 4. * f64::EPSILON;
        let mut bank = [Memory {
            field: vec![[0.; 4]; 512],
            force,
        }];
        assert_eq!(resolution(8, &bank), 4. * f64::EPSILON);
        bank[0].force[7][0] = 1.001;
        assert_eq!(resolution(8, &bank), 0.);
    }
    #[test]
    fn later_minimum_keeps_only_neighbours_in_range() {
        let mut force = vec![[0.; 3]; 512];
        force[0][0] = 0.01;
        let mut input = vec![[0.; 3]; 512];
        input[1][0] = 0.009;
        let bank = [Memory {
            field: vec![[0.; 4]; 512],
            force,
        }];
        let picks = search(8, &bank, &input, 0.002);
        assert_eq!(picks.len(), 1);
        assert_eq!(picks[0].shift, 7);
        assert_eq!(search(8, &bank, &input, 0.01).len(), 1536);
    }
    #[test]
    fn agreement_is_relative_to_the_small_increment() {
        let a = [[0.; 4]];
        let b = [[0., 0., 0., 1e-16]];
        assert!(!compatible(&a, &b, 1e-15));
        assert!(compatible(&a, &b, 1e-12));
    }
    #[test]
    fn ties_are_not_resolved_by_iteration_order() {
        let mut field = vec![[0.; 4]; 512];
        field[3][3] = 1.;
        let force = vec![[0.; 3]; 512];
        let bank = [Memory {
            field,
            force: force.clone(),
        }];
        assert_eq!(predict(8, &bank, &force, "consensus"), Err("disagreement"));
        assert!(predict(8, &bank, &force, "first").is_ok());
    }
}
