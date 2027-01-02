//! Offline checks for RESPONSE_SELECTION.md. Never linked into the prediction worker.
use fluid_evaluation::{Field, Grid, read_field};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, f64::consts::PI, fs};

fn verified(path: String, hash: &str) -> String {
    let s = fs::read_to_string(path).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(s.as_bytes())), hash);
    s
}
fn finite(s: &str) -> f64 {
    let x = s.parse::<f64>().unwrap();
    assert!(x.is_finite());
    x
}
fn main() {
    let csv = fs::read_to_string("research/manifests/RESPONSE_SELECTION.csv").unwrap();
    let mut groups = BTreeMap::new();
    for l in csv.lines().skip(1) {
        let row = l.split(',').collect::<Vec<_>>();
        assert_eq!(row.len(), 34);
        let n = row[2].parse::<usize>().unwrap();
        let methods = groups
            .entry((row[0], row[1], n))
            .or_insert_with(BTreeMap::new);
        assert!(methods.insert(row[3], row).is_none());
    }
    assert_eq!(groups.len(), 19);
    let mut unit_failures = 0;
    let mut seen = std::collections::BTreeSet::new();
    println!(
        "run,source,n,method,status,probes,retained,orders,leakage_floor,threshold,residual,max_gain_error,third_ratio,velocity_bits_equal,all_difference_peak,rel_p,pass_1"
    );
    for ((run, source, n), methods) in groups {
        assert_eq!(methods.len(), 15);
        assert!(seen.insert((source, n)));
        assert!(n == 16 || (n == 8 && source != "E7"));
        let root = format!("results/{run}/{n}");
        let grid = Grid::new(n).unwrap();
        let read = |m: &str| -> Field {
            read_field(&grid, &verified(format!("{root}/{m}.csv"), methods[m][5])).unwrap()
        };
        let expected = match source {
            "C6" | "D5" | "E3" | "E4" => "1|2|3",
            "E1" => "2",
            "E2" => "1|3",
            "E5" => "1",
            "E6" => "",
            "E7" => "1|2|3|4|6",
            "E8" => "1|2",
            _ => panic!("unexpected case"),
        };
        for m in ["learn", "coarse", "all", "unit"] {
            let row = &methods[m];
            let log = verified(format!("{root}/{m}.log"), row[6]);
            let status = row[10];
            let prefix = format!("{run},{source},{n},{m},{status}");
            let entries = log
                .lines()
                .filter_map(|l| l.strip_prefix("sensor,"))
                .collect::<Vec<_>>();
            if status != "predicted" {
                assert!(verified(format!("{root}/{m}.csv"), row[5]).is_empty());
                assert!(row[16..].iter().all(|v| v.is_empty()));
            }
            if source == "E6" {
                assert!(entries.is_empty() && status == "refused-weak");
                assert!(log.lines().any(|l| l == "reject,weak"));
                println!("{prefix},0,,,,,,,,,,,");
                continue;
            }
            assert_eq!(entries.len(), n / 2 - 1);
            let selection = log
                .lines()
                .find_map(|l| l.strip_prefix("selection,"))
                .unwrap()
                .split(',')
                .collect::<Vec<_>>();
            let [floor, cut, residual] = [1, 2, 3].map(|i| finite(selection[i]));
            assert!(floor > 0. && floor < 1e-8);
            assert_eq!(
                cut,
                match m {
                    "all" => 0.,
                    "coarse" => 1e-5,
                    _ => floor,
                }
            );
            let mut retained = Vec::new();
            let mut max_error = 0_f64;
            let mut third = 0.;
            for (i, s) in entries.iter().enumerate() {
                let d = s.split(',').collect::<Vec<_>>();
                assert_eq!(d[0], (i + 1).to_string());
                let q = PI * (i + 1) as f64 / n as f64;
                max_error = max_error.max((finite(d[1]) - q / q.sin()).abs());
                let energy = finite(d[2]);
                if i == 2 {
                    third = energy;
                }
                let keep = d[3].parse::<bool>().unwrap();
                assert_eq!(keep, m == "all" || energy > cut);
                if keep {
                    retained.push(d[0]);
                }
            }
            assert!(max_error <= 1e-10);
            assert_eq!(retained.len().to_string(), selection[0]);
            let orders = retained.join("|");
            if m == "learn" || m == "unit" {
                assert_eq!(orders, expected);
            }
            if m == "all" {
                assert_eq!(retained.len(), n / 2 - 1);
            }
            let head = format!(
                "{prefix},{},{},{orders},{floor:e},{cut:e},{residual:e},{max_error:e},{third:e}",
                n - 2,
                retained.len()
            );
            if source == "E4" && m == "coarse" {
                assert_eq!(orders, "1|2");
                assert!(status == "refused-residual" && residual > 1e-8);
                println!("{head},,,,");
                continue;
            }
            assert_eq!(status, "predicted");
            assert!(residual <= 1e-8);
            let pred = read(m);
            let old = read("r3-split");
            for (a, b) in pred.iter().zip(&old) {
                for j in 0..3 {
                    assert_eq!(a[j].to_bits(), b[j].to_bits());
                }
            }
            let mut peak = String::new();
            if m == "learn" {
                let all = read("all");
                let differences = pred
                    .iter()
                    .zip(&all)
                    .map(|(a, b)| a[3] - b[3])
                    .collect::<Vec<_>>();
                let offset = differences.iter().sum::<f64>() / differences.len() as f64;
                let largest = differences
                    .iter()
                    .map(|d| (d - offset).abs())
                    .fold(0., f64::max);
                assert!(largest <= 1e-10);
                peak = format!("{largest:e}");
                assert_eq!(row[33], "true");
                assert!(finite(row[21]) < 1e-7);
            }
            if source.starts_with('E') && m == "unit" && row[33] == "false" {
                unit_failures += 1;
            }
            println!("{head},true,{peak},{},{}", row[21], row[33]);
        }
    }
    assert!(unit_failures > 0);
}
