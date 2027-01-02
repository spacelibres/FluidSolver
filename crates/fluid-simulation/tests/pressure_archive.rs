//! Cross-check published development summaries without accessing private raw files.
use std::collections::BTreeMap;
const PLAN: &str = include_str!("../../../research/manifests/PRESSURE_FORECAST.csv");
const READINGS: &str = include_str!("../../../research/manifests/PRESSURE_OBSERVATIONS.csv");

#[test]
fn frozen_matrix_matches_observations() {
    let mut expected = BTreeMap::new();
    for row in PLAN.lines().skip(1) {
        let values: Vec<_> = row.split(',').collect();
        let key = (values[0], values[1], values[2]);
        let scores: [f64; 3] = std::array::from_fn(|k| values[k + 3].parse().unwrap());
        assert!(expected.insert(key, scores).is_none());
    }
    assert_eq!(expected.len(), 24);
    let mut count = [0; 3];
    let mut seen = BTreeMap::new();
    for row in READINGS.lines().skip(1) {
        let values: Vec<_> = row.split(',').collect();
        let key = (values[0], values[1], values[2]);
        let prediction = expected.remove(&key).unwrap();
        let actual = values[3].parse::<f64>().unwrap();
        assert!(actual.is_finite() && actual >= 0.);
        for (j, p) in prediction.into_iter().enumerate() {
            let d = (p - actual).abs();
            assert_eq!(d, values[4 + j].parse::<f64>().unwrap());
            let pass = d <= 1e-10;
            let registered = [key.2 == "equal", key.2 != "shared", true];
            assert_eq!(pass, registered[j]);
            count[j] += usize::from(pass);
        }
        seen.insert(key, actual);
    }
    assert!(expected.is_empty());
    assert_eq!(count, [6, 18, 24]);
    for shape in ["alpha", "beta"] {
        for n in ["12", "16", "24"] {
            let single = seen[&(shape, n, "single")];
            let shared = seen[&(shape, n, "shared")];
            // Post hoc diagnostic, not a term fitted in the frozen prediction.
            let r = 9.0_f64 / 13.;
            let rho = ((shared / single).powi(2) - 1. - r * r) / (2. * r);
            println!("{shape} n={n} observed overlap {rho:.15}");
            assert!((rho + 0.5).abs() < 1e-10);
        }
    }
}
