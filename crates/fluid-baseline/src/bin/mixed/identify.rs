//! Select a transverse pair from the observed planar strong support.
use super::{BTreeMap, Frame, Key, Pair, Trial, Triple, Vector, dot, norm2, peak, split};

pub(super) fn multi(mode: &str) -> bool {
    matches!(
        mode,
        "sum-all"
            | "one-lift"
            | "coupled"
            | "apart"
            | "traced"
            | "raw-normal"
            | "retain"
            | "deduct"
            | "always-both"
            | "sideband"
            | "return-once"
            | "return-loop"
    )
}

pub(super) fn accepts(mode: &str) -> bool {
    multi(mode)
        || matches!(
            mode,
            "isolate" | "unsteady" | "no-mean" | "crowd" | "no-side"
        )
}

fn average(field: &[Vector], n: usize, axis: usize) -> Vec<Vector> {
    let shift = [1, n, n * n][axis] * n / 2;
    field
        .iter()
        .enumerate()
        .map(|(i, row)| [0, 1, 2].map(|j| (row[j] + field[i ^ shift][j]) * 0.5))
        .collect()
}

fn common_normal(keys: &[Key]) -> Option<usize> {
    if keys.is_empty() {
        return None;
    }
    (0..3).find(|&j| {
        keys.iter()
            .all(|a| a[j] == 0 && (0..3).all(|d| d == j || a[d] % 2 != 0))
    })
}

fn stabilize(
    frame: &Frame,
    velocity: &mut [(Key, Triple)],
    scale: f64,
    z: usize,
    mode: &str,
) -> f64 {
    // Use one power-of-two spacing, independent of the last bits of the peak.
    let bin = 2_f64.powi(scale.log2().floor() as i32 - 42);
    if !bin.is_normal() {
        return 0.;
    }
    let round = |x: f64| (x / bin).round() * bin;
    for (a, row) in velocity {
        let k = frame.wave(*a);
        let mu = 0.05 * norm2(k);
        let rounded = row.map(|x| Pair(round(x.0 * mu), round(x.1 * mu)));
        let original = row[z];
        *row = split(k, rounded).0.map(|x| x * (1. / mu));
        if matches!(mode, "traced" | "raw-normal") {
            let [x, y, w] = *a;
            assert_eq!(a[z], 0);
            eprintln!(
                "normal,{x},{y},{w},{:e},{:e},{:e},{:e}",
                original.0 * mu / bin,
                original.1 * mu / bin,
                rounded[z].0 / bin,
                rounded[z].1 / bin
            );
            if mode == "raw-normal" {
                row[z] = original;
            }
        }
    }
    bin
}

// Evaluate the strong-strong contribution *before* quantizing either factor.
fn transport(frame: &Frame, velocity: &[(Key, Triple)], z: usize) -> BTreeMap<Key, Pair> {
    let mut result = BTreeMap::<Key, Pair>::new();
    for &(p, v) in velocity {
        let k = frame.wave(p);
        for &(a, u) in velocity {
            let q = [0, 1, 2].map(|j| p[j] + a[j]);
            if q == [0; 3] || !frame.supported(q) {
                continue;
            }
            let value = result.entry(q).or_default();
            *value = *value + dot(k, u).quarter() * v[z];
        }
    }
    result
}

// Mapping G_p to the transport it induces at q=a+p. Only the planar
// background participates in the dot product. Inputs are viscous forces.
fn exchange(
    frame: &Frame,
    background: &[(Key, Triple)],
    state: &BTreeMap<Key, Pair>,
    cutoff: f64,
) -> BTreeMap<Key, Pair> {
    let mut result = BTreeMap::<Key, Pair>::new();
    for (&p, &g) in state {
        if g.norm() <= cutoff {
            continue;
        }
        let k = frame.wave(p);
        let v = g * (1. / (0.05 * norm2(k)));
        for &(a, u) in background {
            let q = [0, 1, 2].map(|j| a[j] + p[j]);
            if q == [0; 3] || !frame.supported(q) {
                continue;
            }
            let entry = result.entry(q).or_default();
            *entry = *entry + dot(k, u).quarter() * v;
        }
    }
    result
}

fn count(mode: &str, peaks: &[(Key, Pair)]) -> usize {
    if multi(mode) {
        return peaks.len();
    }
    match mode {
        "no-side" => 0,
        "crowd" => peaks.len(),
        _ if peaks.len() > 1 && peaks[1].1.norm() > 0.35 * peaks[0].1.norm() => 0,
        _ => peaks.len().min(1),
    }
}

// Solve for the viscous part on every observable planar position before screening.
// Keys with zero measured force still participate: transport can mask a signal.
fn correct(
    frame: &Frame,
    background: &[(Key, Triple)],
    observed: &BTreeMap<Key, Pair>,
    rounds: usize,
) -> BTreeMap<Key, Pair> {
    let mut edges = vec![];
    let mut bound = BTreeMap::<Key, f64>::new();
    for &p in observed.keys() {
        let k = frame.wave(p);
        for &(a, u) in background {
            let q = [0, 1, 2].map(|j| a[j] + p[j]);
            if observed.contains_key(&q) {
                let factor = dot(k, u).quarter() * (1. / (0.05 * norm2(k)));
                *bound.entry(q).or_default() += factor.norm();
                edges.push((p, q, factor));
            }
        }
    }
    let rho = bound.into_values().fold(0., f64::max);
    let mut state = observed.clone();
    let mut difference = 0_f64;
    for _ in 0..rounds {
        let mut next = observed.clone();
        for &(p, q, w) in &edges {
            let t = next.get_mut(&q).unwrap();
            *t = *t - w * state[&p];
        }
        difference = next
            .iter()
            .map(|(p, &v)| (v - state[p]).norm())
            .fold(0., f64::max);
        state = next;
    }
    eprintln!("coupling,{rounds},{rho:e},{difference:e},{}", edges.len());
    state
}

pub(super) fn select(
    frame: &Frame,
    f: &[Vector],
    mode: &str,
    scale: f64,
    velocity: &mut Vec<(Key, Triple)>,
    p: &mut BTreeMap<Key, Pair>,
) -> Trial<()> {
    let analysis = frame.analyze(f, true, false);
    let strong: Vec<_> = analysis
        .iter()
        .enumerate()
        .filter(|(_, r)| peak(**r) > 1e-12 * scale)
        .map(|(i, _)| frame.key(i))
        .collect();
    let Some(z) = common_normal(&strong).filter(|_| frame.n.is_power_of_two()) else {
        eprintln!("identify,skip");
        return Ok(());
    };
    let unit = f64::EPSILON * scale;
    let mut remove = BTreeMap::new();
    let mut keep = false;
    if matches!(
        mode,
        "retain" | "deduct" | "always-both" | "sideband" | "return-once" | "return-loop"
    ) {
        let prediction = transport(frame, velocity, z);
        let votes = prediction
            .iter()
            .filter(|(key, v)| **key > key.map(|x| -x) && v.norm() > unit)
            .count();
        let active = matches!(mode, "always-both" | "return-once" | "return-loop") || votes >= 2;
        keep = active && mode != "deduct";
        let subtract = active && mode != "retain";
        eprintln!("sideband,{votes},{keep},{subtract}");
        for (&key, &value) in &prediction {
            if key > key.map(|x| -x) {
                let [x, y, w] = key;
                eprintln!("predict,{x},{y},{w},{:e},{:e}", value.0, value.1);
            }
        }
        if subtract {
            remove = prediction;
        }
    }
    let step = if mode == "unsteady" {
        0.
    } else {
        stabilize(
            frame,
            velocity,
            scale,
            z,
            if keep { "raw-normal" } else { mode },
        )
    };
    let mut peaks = vec![];
    let mut observed = BTreeMap::new();
    let mut pressure = 0;
    for axis in 0..3 {
        if axis == z {
            continue;
        }
        let data = if mode == "no-mean" {
            analysis.clone()
        } else {
            frame.analyze(&average(f, frame.n, axis), true, false)
        };
        for (i, row) in data.into_iter().enumerate() {
            let key = frame.key(i);
            if key == [0; 3] || !frame.supported(key) || key[z] != 0 {
                continue;
            }
            // First non-normal even coordinate, including zero.
            if (0..3).find(|&j| j != z && key[j] % 2 == 0) != Some(axis) {
                continue;
            }
            let k = frame.wave(key);
            let (_, value) = split(k, row);
            let parallel = value.norm() * k.into_iter().map(f64::abs).fold(0., f64::max);
            if parallel > 2. * unit {
                p.insert(key, value);
                pressure += 1;
            } else {
                p.remove(&key);
            }
            if multi(mode) {
                let value = match remove.get(&key) {
                    Some(&t) => row[z] - t,
                    None => row[z],
                };
                observed.insert(key, value);
            } else if key > key.map(|a| -a) && row[z].norm() > 2. * unit {
                peaks.push((key, row[z]));
            }
        }
    }
    if multi(mode) {
        let passes = match mode {
            "sum-all" => 0,
            "one-lift" => 1,
            _ => 6,
        };
        let mut state = correct(frame, velocity, &observed, passes);
        let returns = match mode {
            "return-once" => 1,
            "return-loop" => 3,
            _ => 0,
        };
        for t in 0..returns {
            let outgoing = exchange(frame, velocity, &state, 2. * unit);
            let mut back = BTreeMap::new();
            for (key, _) in velocity.iter() {
                if let Some(&g) = outgoing.get(key) {
                    back.insert(*key, g);
                }
            }
            let peak = back.values().map(|g| g.norm()).fold(0., f64::max);
            eprintln!("return,{t},{:e}", peak / unit);
            if t + 1 == returns {
                for (key, v) in velocity.iter_mut() {
                    if let Some(&g) = back.get(key) {
                        v[z] = v[z] - g * (1. / (0.05 * norm2(frame.wave(*key))));
                    }
                }
            } else {
                // The original strong estimate already includes this returned
                // force. Undo its transport in the weak input, always from F-C.
                let mut rhs = observed.clone();
                for (q, g) in exchange(frame, velocity, &back, 0.) {
                    if let Some(v) = rhs.get_mut(&q) {
                        *v = *v + g;
                    }
                }
                state = correct(frame, velocity, &rhs, passes);
            }
        }
        for (key, g) in state {
            if key > key.map(|a| -a) && g.norm() > 2. * unit {
                peaks.push((key, g));
            }
        }
    }
    peaks.sort_by(|a, b| b.1.norm().total_cmp(&a.1.norm()));
    let take = count(mode, &peaks);
    eprintln!(
        "identify,{z},{step:e},{pressure},{},{take},{unit:e}",
        peaks.len()
    );
    if velocity.len() + 2 * take > 96 {
        return Err("rank");
    }
    for (i, (key, g)) in peaks.into_iter().enumerate() {
        let [x, y, w] = key;
        let Pair(a, b) = g;
        eprintln!("candidate,{x},{y},{w},{a:e},{b:e},{}", i < take);
        if i >= take {
            continue;
        }
        let u = g * (1. / (0.05 * norm2(frame.wave(key))));
        let mut row = Triple::default();
        row[z] = u;
        velocity.push((key, row));
        row[z] = Pair(u.0, -u.1);
        velocity.push((key.map(|q| -q), row));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn axial_force_returns_to_strong_position() {
        let frame = Frame {
            n: 8,
            theta: (0..=4)
                .map(|i| std::f64::consts::TAU * i as f64 / 8.)
                .collect(),
        };
        let background = [([-1, 1, 0], [Pair(1., 0.), Pair(1., 0.), Pair(0., 100.)])];
        let weak = BTreeMap::from([([2, 0, 0], Pair(0., 1.))]);
        assert!(exchange(&frame, &background, &weak, 1.).is_empty());
        let returned = exchange(&frame, &background, &weak, 0.);
        let Pair(x, y) = returned[&[1, 1, 0]];
        assert!((x + 10. / std::f64::consts::TAU).abs() < 1e-13);
        assert_eq!(y, 0.);
    }

    #[test]
    fn strong_pair_predicts_phase_and_excludes_zero() {
        let frame = Frame {
            n: 8,
            theta: (0..=4)
                .map(|i| std::f64::consts::TAU * i as f64 / 8.)
                .collect(),
        };
        let zero = Pair::default();
        let values = [
            ([1, -1, 0], [Pair(1., 0.), Pair(1., 0.), zero]),
            ([1, 1, 0], [zero, zero, Pair(0., 2.)]),
        ];
        let t = transport(&frame, &values, 2);
        assert!(!t.contains_key(&[0; 3]));
        let Pair(x, y) = t[&[2, 0, 0]];
        assert!((x + 4. * std::f64::consts::TAU).abs() < 1e-13);
        assert_eq!(y, 0.);
    }

    #[test]
    fn one_pass_recovers_a_masked_position() {
        let frame = Frame {
            n: 8,
            theta: (0..=4)
                .map(|j| std::f64::consts::TAU * j as f64 / 8.)
                .collect(),
        };
        let a = [-1, 1, 0];
        let u = [Pair(1., 0.), Pair(1., 0.), Pair::default()];
        let p = [2, 1, 0];
        let q = [1, 2, 0];
        let obs = BTreeMap::from([(p, Pair(1., 0.)), (q, Pair::default())]);
        let state = correct(&frame, &[(a, u)], &obs, 1);
        let expected = -3. / (0.05 * 5. * std::f64::consts::TAU);
        assert!((state[&q].1 - expected).abs() < 1e-14);
        assert_eq!(state[&p].0, 1.);
    }
    #[test]
    fn only_normal_is_restored() {
        let frame = Frame {
            n: 8,
            theta: (0..=4)
                .map(|j| std::f64::consts::TAU * j as f64 / 8.)
                .collect(),
        };
        let value = Pair(0.012345, -0.01111);
        let mut rows = [([1, 1, 0], [Pair(0.125, 0.), Pair(-0.125, 0.), value])];
        let mut baseline = rows;
        stabilize(&frame, &mut baseline, 1., 2, "coupled");
        stabilize(&frame, &mut rows, 1., 2, "raw-normal");
        for i in 0..2 {
            assert_eq!(baseline[0].1[i].0, rows[0].1[i].0);
            assert_eq!(baseline[0].1[i].1, rows[0].1[i].1);
        }
        assert_ne!(baseline[0].1[2].0, value.0);
        assert_eq!(rows[0].1[2].0, value.0);
        assert_eq!(rows[0].1[2].1, value.1);
    }

    #[test]
    fn plane_requires_two_odd_components() {
        assert_eq!(common_normal(&[]), None);
        assert_eq!(common_normal(&[[1, 0, -3], [-1, 0, 3]]), Some(1));
        assert_eq!(common_normal(&[[1, 1, 0], [1, 0, 1]]), None);
        assert_eq!(common_normal(&[[1, 2, 0]]), None);
    }
    #[test]
    fn close_rivals_are_not_unique() {
        let mut rows = [([1, 2, 0], Pair(1., 0.)), ([2, 1, 0], Pair(0.36, 0.))];
        assert_eq!(count("isolate", &rows), 0);
        assert_eq!(count("crowd", &rows), 2);
        rows[1].1 = Pair(0.35, 0.);
        assert_eq!(count("isolate", &rows), 1);
        assert_eq!(count("no-side", &rows), 0);
    }
}
