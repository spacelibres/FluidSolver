//! Select a transverse pair from the observed planar strong support.
use super::{BTreeMap, Frame, Key, Pair, Trial, Triple, Vector, norm2, peak, split};

pub(super) fn accepts(mode: &str) -> bool {
    matches!(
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

fn stabilize(frame: &Frame, velocity: &mut [(Key, Triple)], scale: f64) -> f64 {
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
        *row = split(k, rounded).0.map(|x| x * (1. / mu));
    }
    bin
}

fn count(mode: &str, peaks: &[(Key, Pair)]) -> usize {
    match mode {
        "no-side" => 0,
        "crowd" => peaks.len(),
        _ if peaks.len() > 1 && peaks[1].1.norm() > 0.35 * peaks[0].1.norm() => 0,
        _ => peaks.len().min(1),
    }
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
    let step = if mode == "unsteady" {
        0.
    } else {
        stabilize(frame, velocity, scale)
    };
    let mut peaks = vec![];
    let unit = f64::EPSILON * scale;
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
            if key > key.map(|a| -a) && row[z].norm() > 2. * unit {
                peaks.push((key, row[z]));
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
