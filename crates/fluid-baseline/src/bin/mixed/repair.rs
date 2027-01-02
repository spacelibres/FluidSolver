//! Re-evaluate the transverse momentum balance after changing the velocity.
use super::{BTreeMap, Frame, Key, Pair, Trial, Triple, convection, norm2, peak, split};

pub(super) fn accepts(mode: &str) -> bool {
    matches!(mode, "repair" | "locked" | "once" | "twice" | "four")
}

type Field = BTreeMap<Key, Triple>;
struct Step {
    next: Field,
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
        pressure,
        residual,
        outside,
        discarded,
    }
}

pub(super) fn refine(
    frame: &Frame,
    u: &mut Vec<(Key, Triple)>,
    p: &mut BTreeMap<Key, Pair>,
    mode: &str,
    scale: f64,
) -> Trial<()> {
    let drive = u.iter().copied().collect::<Field>();
    let limit = match mode {
        "once" => 1,
        "twice" => 2,
        "four" => 4,
        _ => 20,
    };
    let tol = 1e-10 * scale;
    for count in 0..=limit {
        let Step {
            next,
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
