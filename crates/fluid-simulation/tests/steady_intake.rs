//! Development input contract. No discovery of files beyond the six named cases.
use std::{collections::BTreeSet, fs, path::Path};
const CASES: &str = include_str!("../../../research/manifests/STEADY_INPUTS.csv");
const PROFILES: &str = include_str!("../../../research/manifests/STEADY_PROFILES.csv");
fn valid(text: &str) -> bool {
    let mut keys = BTreeSet::new();
    let mut lines = text.lines();
    if lines.next()
        != Some("source,source_sha256,n,rate,start,partition,formal,local_input,bytes,sha256")
    {
        return false;
    }
    for row in lines {
        let cols: Vec<_> = row.split(',').collect();
        if cols.len() != 10
            || !matches!(cols[0], "P2-SIM-039" | "P2-SIM-041")
            || !matches!(cols[2], "4" | "8" | "16")
            || cols[3..7] != ["256", "rest", "development-only", "false"]
            || cols[7] != format!("results/{}/force-{}.csv", cols[0], cols[2])
            || !keys.insert((cols[0], cols[2]))
            || ![cols[1], cols[9]]
                .into_iter()
                .all(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
            || cols[8].parse::<usize>().unwrap_or(0) == 0
        {
            return false;
        }
    }
    keys.len() == 6
}
#[test]
fn restricted_development_catalog() {
    assert!(valid(CASES));
    for bad in [
        CASES.replace(",false,", ",true,"),
        CASES.replace("development-only", "formal"),
        CASES.replace("force-4.csv", "sim.csv"),
        CASES.replace("P2-SIM-039", "P2-SIM-041"),
    ] {
        assert!(!valid(&bad));
    }
}
#[test]
fn layer_statistics_and_profiles_are_distinct() {
    let mut lines = PROFILES.lines().skip(1);
    for id in ["P2-SIM-039", "P2-SIM-041"] {
        for n in [4, 8, 16] {
            let parse = |row: &str, key: &str| {
                let nums: Vec<f64> = row
                    .strip_prefix(&format!("{id},{n},{key},"))
                    .unwrap()
                    .split(',')
                    .map(|s| s.parse().unwrap())
                    .collect();
                assert!(nums.iter().all(|x| x.is_finite()));
                assert_eq!(nums.len(), 4);
                nums
            };
            let low = parse(lines.next().unwrap(), "min,all,0");
            let high = parse(lines.next().unwrap(), "max,all,0");
            for i in 0..n {
                let rms = parse(lines.next().unwrap(), &format!("layer_rms,z,{i}"));
                let profile = parse(lines.next().unwrap(), &format!("profile,x,{i}"));
                for c in 0..4 {
                    assert!(low[c] < 0. && high[c] > 0.);
                    assert!(low[c] <= profile[c] && profile[c] <= high[c]);
                    assert!((0.0..=high[c].max(-low[c]) + 1e-14).contains(&rms[c]));
                }
            }
        }
    }
    assert!(lines.next().is_none());
}
#[test]
#[ignore = "requires locally rebuilt development forces"]
fn input_layout_and_physical_drive() {
    assert!(valid(CASES));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for line in CASES.lines().skip(1) {
        let v: Vec<_> = line.split(',').collect();
        let n = v[2].parse::<usize>().unwrap();
        let data = fs::read_to_string(root.join(v[7])).unwrap();
        assert_eq!(data.len(), v[8].parse::<usize>().unwrap());
        let mut lines = data.lines();
        assert_eq!(lines.next(), Some("n,i,j,k,fx,fy,fz"));
        for slot in 0..n.pow(3) {
            let ijk = [slot % n, slot / n % n, slot / n / n];
            let row = lines.next().unwrap();
            let force: Vec<f64> = row
                .strip_prefix(&format!("{n},{},{},{},", ijk[0], ijk[1], ijk[2]))
                .unwrap()
                .split(',')
                .map(|x| x.parse().unwrap())
                .collect();
            assert_eq!(force.len(), 3);
            let k = 2. * std::f64::consts::PI;
            let amp = if v[0] == "P2-SIM-039" { 0.05 } else { 0.12 };
            let t: [f64; 3] = std::array::from_fn(|i| {
                k * (ijk[i] as f64 + 0.5) / n as f64 + [0.17, -0.29, 0.43][i]
            });
            for i in 0..3 {
                let expected = amp * 0.05 * k * k * (t[(i + 1) % 3].cos() + t[(i + 2) % 3].sin());
                assert!((force[i] - expected).abs() < 1e-13);
            }
        }
        assert!(lines.next().is_none());
    }
}
