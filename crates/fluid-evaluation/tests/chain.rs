//! Independent post-run check of the predeclared W-group decision.
//! Reads published tables only. No access to solver inputs or private fields.
use std::collections::{BTreeMap, BTreeSet};

fn table(csv: &str) -> BTreeMap<(&str, &str, &str), Vec<&str>> {
    let mut rows = BTreeMap::new();
    for line in csv.lines().skip(1) {
        let r: Vec<_> = line.split(',').collect();
        assert!(rows.insert((r[1], r[2], r[3]), r).is_none());
    }
    rows
}

#[test]
fn repeated_expansions_match_both_missing_harmonics() {
    let full = table(include_str!("../../../research/manifests/CHAIN.csv"));
    let audit = include_str!("../../../research/manifests/CHAIN_AUDIT.csv");
    let design = include_str!("../../../research/manifests/CHAIN_DESIGN.csv");
    let mut cases = BTreeMap::new();
    for line in design.lines().skip(1) {
        let r: Vec<_> = line.split(',').collect();
        assert!(cases.insert(r[0], r).is_none());
    }
    assert_eq!((cases.len(), full.len()), (12, 240));
    let mut seen = BTreeSet::new();
    let mut counts = [0; 4];
    for line in audit.lines().skip(1) {
        let r: Vec<_> = line.split(',').collect();
        if r[2] != "admit" {
            continue;
        }
        let (id, n) = (r[0], r[1]);
        assert!(matches!(n, "8" | "16") && seen.insert((id, n)));
        let spec = &cases[id];
        let first = &full[&(id, n, "single-admit")];
        let repeat = &full[&(id, n, "admit")];
        assert_eq!(first[4], repeat[4]);
        assert_eq!((repeat[33], r[4]), ("true", "true"));
        let order = match spec[2] {
            "xyz" => [0, 1, 2],
            "yzx" => [1, 2, 0],
            "zxy" => [2, 0, 1],
            _ => panic!("axes"),
        };
        let depth = match spec[1] {
            "chain-check" => {
                assert_eq!(first[10], "refused-residual");
                let speed = spec[3].parse::<f64>().unwrap().abs();
                let bin = [0.04, 0.08, 0.16].iter().position(|&v| v == speed).unwrap();
                counts[bin] += 1;
                2
            }
            "single-check" => {
                assert_eq!(first[33], "true");
                assert_eq!(first[5], repeat[5]);
                counts[3] += 1;
                1
            }
            _ => panic!("partition"),
        };
        let steps: Vec<usize> = r[16].split('|').map(|s| s.parse().unwrap()).collect();
        assert_eq!(steps.len(), depth);
        assert!(steps.windows(2).all(|w| w[0] < w[1]));
        let mut remaining = BTreeSet::new();
        for (m, step) in steps.iter().enumerate() {
            for x in [-1, 1] {
                for y in [-1, 1] {
                    let mut k = [0; 3];
                    k[order[0]] = x;
                    k[order[1]] = y * (m as i32 + 1);
                    let [i, j, l] = k;
                    remaining.insert(format!("{step}:{i}/{j}/{l}"));
                }
            }
        }
        for key in r[20].split('|') {
            assert!(remaining.remove(key), "{id}/{n} unexpected {key}");
        }
        assert!(remaining.is_empty());
    }
    assert_eq!(counts, [6, 6, 6, 6]);
}
