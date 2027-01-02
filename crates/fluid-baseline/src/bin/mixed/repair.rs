//! Re-evaluate the transverse momentum balance after changing the velocity.
use super::{BTreeMap, Frame, Key, Pair, Trial, Triple, convection, norm2, peak, split};

use std::collections::BTreeSet;
fn selective(m: &str) -> bool {
    matches!(m, "admit" | "defer" | "instant" | "flood" | "single-admit")
}

pub(super) fn accepts(mode: &str) -> bool {
    selective(mode) || matches!(mode, "repair" | "locked" | "once" | "twice" | "four")
}

type Field = BTreeMap<Key, Triple>;
struct Step {
    next: Field,
    gaps: Field,
    pressure: BTreeMap<Key, Pair>,
    residual: f64,
    outside: f64,
    discarded: f64,
}

fn step(
    frame: &Frame,
    drive: &Field,
    current: &[(Key, Triple)],
    locked: bool,
    cutoff: f64,
) -> Step {
    let products = convection(frame, current);
    let mut mismatch = Field::new();
    let mut pressure = BTreeMap::new();
    let mut outside = 0_f64;
    let mut next = drive.clone();
    for &(key, u) in current {
        let mu = 0.05 * norm2(frame.wave(key));
        let original = drive.get(&key).copied().unwrap_or_default();
        mismatch.insert(key, [0, 1, 2].map(|j| (u[j] - original[j]) * mu));
    }
    for (&key, u) in drive {
        // A term removed by a previous update still contributes to the equation.
        mismatch
            .entry(key)
            .or_insert_with(|| u.map(|v| v * (-0.05 * norm2(frame.wave(key)))));
    }
    for (key, adv) in products {
        if key == [0; 3] || !frame.supported(key) {
            outside = outside.max(peak(adv));
            continue;
        }
        let k = frame.wave(key);
        let (transverse, term) = split(k, adv);
        pressure.insert(key, term);
        let gap = mismatch.entry(key).or_default();
        for j in 0..3 {
            gap[j] = gap[j] + transverse[j];
        }
        if locked && !drive.contains_key(&key) {
            continue;
        }
        let u = next.entry(key).or_default();
        for j in 0..3 {
            u[j] = u[j] - transverse[j] * (1. / (0.05 * norm2(k)));
        }
    }
    let residual = mismatch.values().map(|v| peak(*v)).fold(outside, f64::max);
    let mut discarded = 0_f64;
    next.retain(|&key, u| {
        let magnitude = peak(*u) * 0.05 * norm2(frame.wave(key));
        if magnitude <= cutoff {
            discarded = discarded.max(magnitude);
            false
        } else {
            true
        }
    });
    Step {
        next,
        gaps: mismatch,
        pressure,
        residual,
        outside,
        discarded,
    }
}

// Evaluate the full equation before restricting the next step. Signed partners
// enter together, so the decision cannot split a conjugate pair.
fn screen(
    mode: &str,
    allowed: &mut BTreeSet<Key>,
    gaps: &Field,
    next: &mut Field,
    tol: f64,
) -> Trial<()> {
    let mut inside = 0_f64;
    let mut missing = 0_f64;
    for (k, x) in gaps {
        if allowed.contains(k) {
            inside = inside.max(peak(*x));
        } else {
            missing = missing.max(peak(*x));
        }
    }
    let open = missing > tol
        && match mode {
            "sealed" => false,
            "instant" => true,
            "defer" => inside <= tol,
            _ => missing > inside,
        };
    let mut additions = BTreeSet::new();
    if open {
        for (&k, x) in gaps {
            if allowed.contains(&k) {
                continue;
            }
            let size = peak(*x);
            if size > tol && (mode == "flood" || size >= 0.5 * missing) {
                additions.insert(k);
                additions.insert(k.map(|a| -a));
            }
        }
    }
    let width = allowed.union(&additions).count();
    eprintln!("screen,{inside:e},{missing:e},{},{width}", allowed.len());
    if width > 96 {
        return Err("rank");
    }
    for [x, y, z] in &additions {
        eprintln!("added,{x},{y},{z}");
    }
    allowed.extend(additions);
    next.retain(|k, _| allowed.contains(k));
    Ok(())
}
pub(super) fn refine(
    frame: &Frame,
    u: &mut Vec<(Key, Triple)>,
    p: &mut BTreeMap<Key, Pair>,
    mode: &str,
    scale: f64,
) -> Trial<()> {
    let drive = u.iter().copied().collect::<Field>();
    let mut allowed = drive
        .keys()
        .flat_map(|&k| [k, k.map(|a| -a)])
        .collect::<BTreeSet<_>>();
    if selective(mode) && allowed.len() > 96 {
        return Err("rank");
    }
    let original_width = allowed.len();
    let limit = match mode {
        "once" => 1,
        "twice" => 2,
        "four" => 4,
        _ => 20,
    };
    let tol = 1e-10 * scale;
    for count in 0..=limit {
        let Step {
            mut next,
            gaps,
            pressure,
            residual,
            outside,
            discarded,
        } = step(frame, &drive, u, mode == "locked", 1e-12 * scale);
        if !residual.is_finite()
            || !u
                .iter()
                .all(|(_, row)| row.iter().all(|v| v.norm().is_finite()))
        {
            return Err("range");
        }
        eprintln!(
            "repair,{count},{},{},{residual:e},{outside:e},{discarded:e},{tol:e}",
            u.len(),
            next.len()
        );
        if residual <= tol || count == limit {
            if residual > tol && limit == 20 {
                return Err("residual");
            }
            for (key, term) in pressure {
                let v = p.entry(key).or_default();
                *v = *v - term;
            }
            return Ok(());
        }
        if selective(mode) {
            let rule = if mode == "single-admit" && allowed.len() > original_width {
                "sealed"
            } else {
                mode
            };
            screen(rule, &mut allowed, &gaps, &mut next, tol)?;
        }
        if next.len() > 96 {
            return Err("rank");
        }
        *u = next.into_iter().collect();
    }
    unreachable!()
}
#[cfg(test)]
mod tests {
    use super::*;
    fn frame() -> Frame {
        Frame {
            n: 8,
            theta: (0..=4)
                .map(|j| std::f64::consts::TAU * j as f64 / 8.)
                .collect(),
        }
    }
    #[test]
    fn absence_does_not_clear_a_required_term() {
        let initial = Field::from([([1, 0, 0], [Pair::default(), Pair(1., 0.), Pair::default()])]);
        let s = step(&frame(), &initial, &[], false, 0.);
        assert!(s.residual > 1.);
        assert_eq!(s.next.len(), 1);
    }
    #[test]
    fn missing_locations_are_proposed_and_charged() {
        let a = Pair(0.1, 0.);
        let z = Pair::default();
        let u = [([0, 1, 0], [a, z, z]), ([1, 0, 0], [z, z, a])];
        let drive = Field::from(u);
        let s = step(&frame(), &drive, &u, false, 0.);
        let t = step(&frame(), &drive, &u, true, 0.);
        assert!(s.next.contains_key(&[1, 1, 0]));
        assert!(!t.next.contains_key(&[1, 1, 0]));
        assert!(s.residual > 0. && s.residual == t.residual);
    }
    #[test]
    fn band_overflow_is_not_wrapped() {
        let a = Pair(0.1, 0.);
        let z = Pair::default();
        let u = [([0, 3, 0], [a, z, z]), ([1, 1, 0], [z, z, a])];
        let s = step(&frame(), &Field::from(u), &u, false, 0.);
        assert!(s.outside > 0. && s.residual >= s.outside);
        assert_eq!(s.next.len(), 2);
    }
}
#[cfg(test)]
mod screening_tests {
    use super::*;
    #[test]
    fn wait_until_missing_exceeds_internal_and_include_opposite() {
        let a = [1, 0, 0];
        let b = [0, 1, 0];
        let mut allowed = BTreeSet::from([a, [-1, 0, 0]]);
        let mut gaps = Field::from([(a, [Pair(2., 0.); 3]), (b, [Pair(1., 0.); 3])]);
        let mut next = gaps.clone();
        screen("admit", &mut allowed, &gaps, &mut next, 1e-10).unwrap();
        assert!(!next.contains_key(&b));
        gaps.remove(&a);
        screen("admit", &mut allowed, &gaps, &mut gaps.clone(), 1e-10).unwrap();
        assert_eq!(allowed.len(), 4);
        assert!(allowed.contains(&[0, -1, 0]));
    }
    #[test]
    fn reject_overflow_without_retaining_a_partial_pair() {
        let mut allowed = (-48..=48)
            .filter(|&i| i != 0)
            .map(|i| [i, 0, 0])
            .collect::<BTreeSet<_>>();
        let gaps = Field::from([([0, 1, 0], [Pair(1., 0.); 3])]);
        assert_eq!(
            screen("admit", &mut allowed, &gaps, &mut gaps.clone(), 1e-10),
            Err("rank")
        );
        assert_eq!(allowed.len(), 96);
    }
}
