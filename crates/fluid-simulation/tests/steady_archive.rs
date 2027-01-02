//! Public audit table regression. No raw fields are needed.
use std::collections::BTreeSet;
const AUDIT: &str = include_str!("../../../research/manifests/STEADY_REFERENCE.csv");

#[test]
fn complete_matrix_including_failed_histories() {
    let mut keys = BTreeSet::new();
    let mut failed = 0;
    let mut witnesses = 0;
    for line in AUDIT.lines().skip(1) {
        let v: Vec<_> = line.split(',').collect();
        assert_eq!(v.len(), 31);
        assert!(matches!(v[0], "P2-SIM-035" | "P2-SIM-037"));
        assert!(matches!(v[1], "4" | "8" | "16") && matches!(v[2], "128" | "256"));
        assert!(matches!(v[3], "rest" | "perturbed"));
        assert!(keys.insert((v[0], v[1], v[2], v[3])));
        let num = |i: usize| {
            let x = v[i].parse::<f64>().unwrap();
            assert!(x.is_finite());
            x
        };
        assert_eq!(v[12].is_empty(), v[3] == "perturbed");
        if !v[12].is_empty() {
            assert!(num(12) <= 1e-10);
        }
        assert!(num(4) <= 2. && num(6) <= 1e-10 && num(10) <= 1e-10 && num(11) <= 1e-6);
        for j in [7, 8, 9, 13, 14, 21, 22, 23, 24] {
            assert!(num(j) <= 1e-6);
        }
        let drift = (25..=27).map(|j| num(j).abs()).fold(0., f64::max);
        assert!(drift <= num(5) + 1e-15 && num(28).abs() < 1e-10);
        let bad = v[0] == "P2-SIM-037" && v[1] != "16" && v[3] == "perturbed";
        assert_eq!(bad, num(5) > 1e-10);
        assert_eq!(bad, drift > 1e-10);
        assert_eq!(v[29], if bad { "false" } else { "true" });
        failed += usize::from(bad);
        if v[1] == "4" {
            assert!(num(15) > 0.23 && num(16) > 0.23);
            assert!(v[19].is_empty() && v[20].is_empty());
        } else {
            for j in [19, 20] {
                assert!((1.5..=2.5).contains(&num(j)));
            }
            if v[1] == "16" {
                assert!(num(15) < 0.02 && num(16) < 0.02);
            }
        }
        let counterexample = v[1] == "4" && !bad;
        assert_eq!(v[30], if counterexample { "true" } else { "false" });
        witnesses += usize::from(counterexample);
    }
    assert_eq!((keys.len(), failed, witnesses), (24, 4, 6));
}
