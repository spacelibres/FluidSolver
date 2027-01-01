use fluid_core::KinematicPressure;

fn pressure(value: f64) -> KinematicPressure {
    KinematicPressure::from_m2_per_s2(value).unwrap()
}

#[test]
fn rejects_non_finite_inputs() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(KinematicPressure::from_m2_per_s2(value), None);
    }
}

#[test]
fn subtracts_reference_with_sign() {
    let p = pressure(3.5);
    let q = pressure(-0.5);
    assert_eq!(p.difference(q).unwrap().m2_per_s2(), 4.0);
    assert_eq!(q.difference(p).unwrap().m2_per_s2(), -4.0);
    assert_eq!(p.difference(p).unwrap().m2_per_s2(), 0.0);
}

#[test]
fn rejects_overflow_in_both_directions() {
    let high = pressure(f64::MAX);
    let low = pressure(f64::MIN);
    assert_eq!(high.difference(low), None);
    assert_eq!(low.difference(high), None);
}

#[test]
fn common_shift_preserves_exactly_representable_example() {
    let shift = 32.0;
    let original = pressure(1.0).difference(pressure(0.0)).unwrap();
    let shifted = pressure(1.0 + shift).difference(pressure(shift)).unwrap();
    assert_eq!(shifted, original);
}

#[test]
fn rounding_before_subtraction_can_erase_the_difference() {
    let shift = (1_u64 << 53) as f64;
    assert_eq!(1.0 + shift, shift);
    assert_eq!(pressure(1.0).difference(pressure(0.0)), Some(pressure(1.0)));
    assert_eq!(
        pressure(1.0 + shift).difference(pressure(shift)),
        Some(pressure(0.0))
    );
}
