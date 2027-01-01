use fluid_core::KinematicPressure as Pressure;
use fluid_data::pressure_anchor::compare;

fn p(x: f64) -> Pressure {
    Pressure::from_m2_per_s2(x).unwrap()
}

#[test]
fn reject_missing_reference_or_unpaired_samples() {
    assert!(compare(&[], &[], 0).is_err());
    assert!(compare(&[p(3.)], &[], 0).is_err());
    assert!(compare(&[p(3.)], &[p(4.)], 1).is_err());
    assert_eq!(compare(&[p(3.)], &[p(4.)], 0).unwrap().conflicts, 0);
}

#[test]
fn rounding_can_hide_a_change_relative_to_a_large_anchor() {
    let x = [p(2.0_f64.powi(55)), p(1.), p(0.)];
    let y = [x[0], p(0.), p(0.)];
    for i in 0..3 {
        assert_eq!(x[i].difference(x[0]), y[i].difference(y[0]));
    }
    assert_ne!(x[1].difference(x[2]), y[1].difference(y[2]));
    let r = compare(&x, &y, 0).unwrap();
    assert_eq!(r.conflicts, 1);
    assert_eq!(r.first, Some(1));
    assert_eq!(r.max_floor_log2, Some(0));
    assert_eq!(compare(&x, &y, 1).unwrap().conflicts, 2);
}

#[test]
fn handles_extreme_opposites_subnormal_and_signed_zero() {
    let a = [p(f64::MAX), p(-f64::MAX)];
    assert!(a[0].difference(a[1]).is_none());
    assert_eq!(compare(&a, &a, 0).unwrap().conflicts, 0);
    let r = compare(&a, &[a[1], a[0]], 0).unwrap();
    assert_eq!(r.max_floor_log2, Some(1025));
    let tiny = p(f64::from_bits(1));
    let x = [p(-0.), tiny, p(f64::MIN_POSITIVE)];
    let y = [
        p(0.),
        p(0.),
        p(f64::from_bits(f64::MIN_POSITIVE.to_bits() - 1)),
    ];
    assert_eq!(compare(&x, &y, 0).unwrap().max_floor_log2, Some(-1074));
    assert_eq!(compare(&x, &y, 0).unwrap().conflicts, 2);
}

#[test]
fn exact_small_fields_match_exhaustive_integer_point_pairs() {
    let triples: Vec<_> = (-2..=2)
        .flat_map(|a| (-2..=2).flat_map(move |b| (-2..=2).map(move |c| [a, b, c])))
        .collect();
    for &x in &triples {
        for &y in &triples {
            let all = (0..3).all(|i| (0..3).all(|j| x[i] - x[j] == y[i] - y[j]));
            for a in 0..3 {
                let got = compare(&x.map(|v| p(v as f64)), &y.map(|v| p(v as f64)), a).unwrap();
                assert_eq!(got.conflicts == 0, all);
                assert_eq!(got.first.is_none(), all);
                assert_eq!(got.max_floor_log2.is_none(), all);
            }
        }
    }
}
