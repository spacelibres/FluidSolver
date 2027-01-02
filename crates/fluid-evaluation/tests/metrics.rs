use fluid_evaluation::{Error, Grid, balance, compare, format_field, read_field, summarize};

fn unit() -> Grid {
    Grid::new(4).unwrap()
}

#[test]
fn distinguishes_weight_swap_from_reordering() {
    let a = summarize(&[2., 0.], &[2., 2.], &[1., 3.], 1.).unwrap();
    let b = summarize(&[0., 2.], &[2., 2.], &[3., 1.], 1.).unwrap();
    let c = summarize(&[2., 0.], &[2., 2.], &[3., 1.], 1.).unwrap();
    assert_eq!([a.mae, a.rmse, a.relative], [0.5, 1., 0.5]);
    assert_eq!([a.mae, a.rmse, a.relative], [b.mae, b.rmse, b.relative]);
    assert_eq!(c.relative, 3_f64.sqrt() / 2.);
}
#[test]
fn rejects_bad_weights_scale_and_overflow() {
    for w in [0., -1., f64::NAN, f64::INFINITY] {
        assert!(matches!(
            summarize(&[0.], &[1.], &[w], 1.),
            Err(Error::Weight)
        ));
    }
    assert!(matches!(
        summarize(&[0.], &[1.], &[1.], 0.),
        Err(Error::InvalidScale)
    ));
    assert!(matches!(
        summarize(&[1e250], &[1.], &[1.], 1.),
        Err(Error::Arithmetic)
    ));
}
#[test]
fn quantiles_obey_cumulative_mass_and_scale_floor() {
    let m = summarize(&[3., 0., 2.], &[0.; 3], &[1., 95., 4.], 2.).unwrap();
    assert_eq!((m.p95, m.p99), (0., 2.));
    assert!(m.floor_active);
    assert_eq!(m.relative, m.rmse / 2e-12);
}
#[test]
fn locations_ties_and_wraparound() {
    let g = unit();
    let mut p = vec![[0.; 4]; 64];
    let mut r = p.clone();
    r[3][0] = 1.;
    p[0][0] = -1.;
    p[1][0] = 1.;
    let c = compare(&g, &p, &r, 1.).unwrap();
    let u = &c.fields[0];
    assert_eq!((u.predicted_peak.index, u.predicted_peak.ties), (0, 2));
    assert_eq!(u.reference_peak.location, [0., 0.125, 0.125]);
    assert_eq!(u.peak_distance, 0.25);
    assert_eq!(u.max_error.ties, 3);
    assert_eq!(c.gradient_cells.len(), 7);
    assert_eq!(c.rotation_cells.len(), 7);
    assert_eq!(c.fields[4].reference_peak.location, [0.875, 0.125, 0.125]);
}
#[test]
fn vector_error_uses_difference_before_norm() {
    let g = unit();
    let c = compare(&g, &[[1., 0., 0., 0.]; 64], &[[-1., 0., 0., 0.]; 64], 1.).unwrap();
    assert_eq!(c.fields[4].summary.relative, 2.);
    assert_eq!(c.rotation_cells, (0..7).collect::<Vec<_>>());
}
#[test]
fn gauge_is_independent_of_reference() {
    let g = unit();
    let mut p = vec![[0., 0., 0., 7.]; 64];
    let mut r = vec![[0., 0., 0., -4.]; 64];
    p[0][3] += 2.;
    r[0][3] += 2.;
    let result = compare(&g, &p, &r, 1.).unwrap();
    assert_eq!(
        (result.predicted_gauge, result.reference_gauge),
        (7.03125, -3.96875)
    );
    assert_eq!(result.fields[3].summary.rmse, 0.);
    r[1][3] = 2.;
    let other = compare(&g, &p, &r, 1.).unwrap();
    assert_eq!(result.predicted_gauge, other.predicted_gauge);
    assert!(other.fields[3].summary.rmse > 0.);
}
#[test]
fn roundtrip_and_bad_records() {
    let g = unit();
    let rows = vec![[0.1, -0., -1e-90, 3.14159e-14]; 64];
    let raw = format_field(&g, &rows).unwrap();
    let out = read_field(&g, &raw).unwrap();
    for (x, y) in out.iter().flatten().zip(rows.iter().flatten()) {
        assert_eq!(x.to_bits(), y.to_bits());
    }
    for (wrong, e) in [
        ("8,0,0,0,1e-1", Error::Index),
        ("4,1,0,0,1e-1", Error::Index),
        ("4,0,0,0,1e-1,0.1", Error::Shape),
        ("4,0,0,0,NaN", Error::NonFinite),
    ] {
        let mutated = raw.replacen("4,0,0,0,1e-1", wrong, 1);
        assert_ne!(mutated, raw);
        assert_eq!(read_field(&g, &mutated), Err(e));
    }
    assert_eq!(read_field(&g, &(raw + "\n")), Err(Error::Shape));
}
#[test]
fn check_pressure_sign_and_periodic_flux_at_a_single_face() {
    let g = unit();
    let mut q = vec![[0.; 4]; 64];
    q[3][3] = 1.;
    let b = balance(&g, &[[0.; 3]; 64], &q).unwrap();
    assert_eq!(b.momentum_map[2][0], -4.);
    assert_eq!(b.momentum_map[3][0], 4.);
    q[3][0] = 1.;
    let b = balance(&g, &[[0.; 3]; 64], &q).unwrap();
    assert_eq!(b.divergence_map[3], 4.);
    assert_eq!(b.divergence_map[0], -4.);
    assert_eq!(b.flow[0][3], 1. / 16.);
    assert_eq!(b.flow_span, [1. / 16., 0., 0.]);
    assert_eq!(b.pressure_span, 1.);
    assert!((b.dissipation - 0.075).abs() < 1e-15);
}
#[test]
fn rejects_bad_geometry_and_count() {
    assert!(matches!(Grid::new(5), Err(Error::Shape)));
    let mut g = unit();
    g.prev[0][0] = 0;
    assert_eq!(g.validate(), Err(Error::Boundary));
    let mut g = unit();
    g.weight[0] += 1e-5;
    g.weight[1] -= 1e-5;
    assert_eq!(g.validate(), Err(Error::Weight));
    let g = unit();
    assert!(matches!(compare(&g, &[], &[], 0.1), Err(Error::Shape)));
}
