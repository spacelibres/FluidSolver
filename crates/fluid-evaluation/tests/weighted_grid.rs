//! Mathematical calibration only. The flow solver still requires a uniform periodic grid.
use fluid_evaluation::{Grid, compare, summarize};

fn cell_volumes(cuts: [&[f64]; 3]) -> Option<Vec<f64>> {
    if cuts.iter().any(|a| {
        a.first() != Some(&0.)
            || a.last() != Some(&1.)
            || a.windows(2).any(|p| !p[0].is_finite() || p[1] <= p[0])
    }) {
        return None;
    }
    let mut volumes = Vec::new();
    for z in cuts[2].windows(2) {
        for y in cuts[1].windows(2) {
            for x in cuts[0].windows(2) {
                let v = (x[1] - x[0]) * (y[1] - y[0]) * (z[1] - z[0]);
                if v <= 0. || !v.is_finite() {
                    return None;
                }
                volumes.push(v);
            }
        }
    }
    Some(volumes)
}
fn mean(w: &[f64], q: &[f64]) -> f64 {
    assert_eq!(w.len(), q.len());
    let total = w.iter().sum::<f64>();
    assert!(w.iter().all(|x| *x > 0. && x.is_finite()) && total > 0. && total.is_finite());
    w.iter().zip(q).map(|(a, b)| a * b).sum::<f64>() / total
}
fn small(delta: f64) {
    assert!(delta.abs() <= 1e-12, "{delta:e}");
}
#[test]
fn distinct_volumes_exact_integration_and_pressure_penalty() {
    let half = &[0., 0.5, 1.][..];
    let w = cell_volumes([&[0., 0.25, 1.], half, half]).unwrap();
    assert_eq!(w, [1. / 16., 3. / 16.].repeat(4));
    assert_eq!(w.iter().sum::<f64>(), 1.);
    let p = [1., 5.].repeat(4);
    let q = [0., 2.].repeat(4);
    assert_eq!(mean(&w, &p), 4.);
    assert_eq!(mean(&w, &q), 1.5);
    for (c, d) in [(0., 0.), (0.1, -0.3), (16., -8.)] {
        let x: Vec<_> = p.iter().map(|v| v + c).collect();
        let y: Vec<_> = q.iter().map(|v| v + d).collect();
        let a = mean(&w, &x);
        let b = mean(&w, &y);
        small(a - 4. - c);
        small(b - 1.5 - d);
        let mut err = vec![];
        let mut reference = vec![];
        for i in 0..w.len() {
            small(x[i] - a - (p[i] - 4.));
            small(y[i] - b - (q[i] - 1.5));
            err.push((x[i] - a) - (y[i] - b));
            reference.push((y[i] - b).abs());
        }
        small(mean(&w, &err));
        let score = |shift: f64| {
            let diff: Vec<_> = err.iter().map(|v| (v + shift).abs()).collect();
            summarize(&diff, &reference, &w, 1.).unwrap()
        };
        let s = score(0.);
        small(s.mae - 0.75);
        small(s.rmse * s.rmse - 0.75);
        small(s.relative - 1.);
        small(s.p95 - 1.5);
        small(s.p99 - 1.5);
        for bias in [0.125, 0.1, 2., -3.] {
            small(score(bias).rmse.powi(2) - s.rmse.powi(2) - bias * bias);
        }
        let diff: Vec<_> = err.iter().map(|v| v.abs()).collect();
        let flip = |r: &[f64]| r.iter().rev().copied().collect::<Vec<_>>();
        let moved = summarize(&flip(&diff), &flip(&reference), &flip(&w), 1.).unwrap();
        small(moved.rmse - s.rmse);
        let wrong = summarize(&diff, &reference, &flip(&w), 1.).unwrap();
        small(s.rmse.powi(2) - wrong.rmse.powi(2) + 1.);
        // Independently integrate the same slabs by dividing the cube into 4³ equal cells.
        let grid = Grid::new(4).unwrap();
        let expand = |r: &[f64]| {
            (0..64)
                .map(|i| [0., 0., 0., r[usize::from(i % 4 != 0)]])
                .collect::<Vec<_>>()
        };
        let real = compare(&grid, &expand(&x), &expand(&y), 1.).unwrap();
        small(real.predicted_gauge - a);
        small(real.reference_gauge - b);
        small(real.fields[3].summary.rmse - s.rmse);
        small(real.fields[3].summary.mae - s.mae);
        small(real.fields[3].summary.relative - s.relative);
        eprintln!(
            "offsets {c} {d} mean_error={:e} mse_error={:e} expanded_rmse_delta={:e}",
            mean(&w, &err),
            s.rmse.powi(2) - 0.75,
            real.fields[3].summary.rmse - s.rmse
        );
    }
}

#[test]
fn finite_positive_weights_and_complete_cube_are_required() {
    let full = &[0., 1.][..];
    for x in [
        &[0., 0., 1.],
        &[0., 1.2, 1.],
        &[0.1, 0.2, 1.],
        &[0., 0.5, 0.8],
        &[0., f64::NAN, 1.],
    ] {
        assert!(cell_volumes([x, full, full]).is_none());
    }
    for w in [
        [0., 0.],
        [2., -1.],
        [1., f64::INFINITY],
        [f64::MAX, f64::MAX],
    ] {
        assert!(summarize(&[1., 2.], &[1., 1.], &w, 1.).is_err());
    }
}
#[test]
fn exact_shift_invariance_does_not_cover_information_lost_before_centering() {
    let g = Grid::new(4).unwrap();
    let slab = |a: f64, b: f64, c: f64| {
        (0..64)
            .map(|i| [0., 0., 0., c + if i % 4 == 0 { a } else { b }])
            .collect::<Vec<_>>()
    };
    let exact = compare(&g, &slab(1., 5., 0.), &slab(0., 2., 0.), 1.).unwrap();
    small(exact.fields[3].summary.rmse.powi(2) - 0.75);
    let c = 2f64.powi(56);
    assert_eq!(c + 1., c + 5.);
    let broken = compare(&g, &slab(1., 5., c), &slab(0., 2., c), 1.).unwrap();
    let m = &broken.fields[3].summary;
    assert_eq!(m.rmse, 0.);
    assert!(m.floor_active);
}

#[test]
fn hand_example_with_geometry_derived_weights_and_no_gauge() {
    let axis = &[0., 1.][..];
    let w = cell_volumes([&[0., 0.25, 1.], axis, axis]).unwrap();
    let reference = [2., 2.];
    let predicted = [4., 2.];
    let err = [predicted[0] - reference[0], predicted[1] - reference[1]];
    for (diff, weights) in [(err, w.clone()), ([err[1], err[0]], vec![w[1], w[0]])] {
        let result = summarize(&diff, &reference, &weights, 1.).unwrap();
        assert!(!result.floor_active);
        assert_eq!((result.mae, result.rmse, result.relative), (0.5, 1., 0.5));
    }
    let wrong = summarize(&err, &reference, &[w[1], w[0]], 1.).unwrap();
    small(wrong.relative - 3f64.sqrt() / 2.);
}
