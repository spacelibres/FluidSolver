//! Preserve competing explanations until a support or prediction check can separate them.
use super::{Map, Memory, State, Vector, increment};

#[derive(Clone, Copy)]
struct Candidate {
    slot: usize,
    map: Map,
    shift: usize,
    changed: usize,
}

pub(super) fn accepts(mode: &str) -> bool {
    matches!(mode, "first" | "support" | "unanimous" | "consensus")
}

fn search(n: usize, bank: &[Memory], input: &[Vector]) -> Vec<Candidate> {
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
                        if peak > best || peak >= 0.05 {
                            continue 'shift;
                        }
                    }
                }
                if peak < best {
                    best = peak;
                    choices.clear();
                }
                choices.push(Candidate {
                    slot,
                    map,
                    shift,
                    changed,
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
    let mut choices = search(n, bank, input);
    let total = choices.len();
    let min = choices.iter().map(|c| c.changed).min().ok_or("unseen")?;
    let max = choices.iter().map(|c| c.changed).max().unwrap();
    if matches!(mode, "support" | "consensus") {
        choices.retain(|c| c.changed == min);
    }
    if mode == "first" {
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
