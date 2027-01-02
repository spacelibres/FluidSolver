//! Public within-case comparisons. The original failure rows remain unchanged.
use std::collections::BTreeMap;
const OLD: &str = include_str!("../../../research/manifests/STEADY_REFERENCE.csv");
const NEW: &str = include_str!("../../../research/manifests/SHARED_FLUX.csv");
const DRIFT: &str = include_str!("../../../research/manifests/FLUX_DRIFT.csv");

fn cases(csv: &str, first: u32) -> BTreeMap<(u32, usize, usize, String), Vec<&str>> {
    let mut out = BTreeMap::new();
    for line in csv.lines().skip(1) {
        let columns: Vec<_> = line.split(',').collect();
        assert_eq!(columns.len(), 31);
        let group = columns[0]
            .strip_prefix("P2-SIM-")
            .unwrap()
            .parse::<u32>()
            .unwrap()
            - first;
        let key = (
            group,
            columns[1].parse().unwrap(),
            columns[2].parse().unwrap(),
            columns[3].to_string(),
        );
        assert!(out.insert(key, columns).is_none());
    }
    assert_eq!(out.len(), 24);
    out
}
#[test]
fn mean_defects_removed_without_erasing_spatial_bias() {
    let old = cases(OLD, 35);
    let new = cases(NEW, 39);
    assert!(old.keys().eq(new.keys()));
    let mut differences = 0;
    let mut witnesses = 0;
    for (key, new_row) in &new {
        let before = &old[key];
        let value = |j: usize| new_row[j].parse::<f64>().unwrap();
        assert_eq!(new_row[29], "true");
        assert!(value(5) <= 1e-10 && value(10) <= 1e-10 && value(11) <= 1e-6);
        if before[29] == "false" {
            let old_peak = before[5].parse::<f64>().unwrap();
            assert!(old_peak > 1e-10 && value(5) * 100. <= old_peak);
            differences += 1;
        }
        if key.1 == 4 {
            assert!(value(15) > 0.23 && value(16) > 0.23);
            assert_eq!(new_row[30], "true");
            witnesses += 1;
        } else {
            assert!((1.5..=2.5).contains(&value(19)) && (1.5..=2.5).contains(&value(20)));
            if key.1 == 16 {
                assert!(value(15) < 0.02 && value(16) < 0.02);
            }
        }
    }
    assert_eq!((differences, witnesses), (4, 8));
}
#[test]
fn original_drift_is_balanced_by_shadow_integral() {
    let mut failed = cases(OLD, 35);
    failed.retain(|_, v| v[29] == "false");
    for line in DRIFT.lines().skip(1) {
        let row: Vec<_> = line.split(',').collect();
        assert_eq!(row.len(), 6);
        let key = (
            2,
            row[0].parse().unwrap(),
            row[1].parse().unwrap(),
            "perturbed".into(),
        );
        let v = failed.remove(&key).unwrap();
        assert!((0.0..=1e-12).contains(&row[2].parse().unwrap()));
        for j in 0..3 {
            let integral = row[j + 3].parse::<f64>().unwrap();
            let drift = v[j + 25].parse::<f64>().unwrap();
            assert!((integral + drift).abs() < 1e-12);
        }
    }
    assert!(failed.is_empty());
}
