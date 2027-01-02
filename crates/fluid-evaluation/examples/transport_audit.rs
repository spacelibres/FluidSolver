//! Reconstruct the full-field correspondence independently of the first matched plane.
use fluid_evaluation::{Field, Grid, read_field};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs};

fn read(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_else(|_| panic!("{path}"))
}
fn digest(x: &str) -> String {
    format!("{:x}", Sha256::digest(x.as_bytes()))
}
fn vectors(raw: &str) -> Vec<[f64; 3]> {
    raw.lines()
        .skip(1)
        .map(|l| {
            let row = l.split(',').collect::<Vec<_>>();
            [4, 5, 6].map(|j| row[j].parse::<f64>().unwrap())
        })
        .collect()
}
fn centered(field: &Field) -> Vec<f64> {
    let mean = field.iter().map(|x| x[3]).sum::<f64>() / field.len() as f64;
    field.iter().map(|x| x[3] - mean).collect()
}
fn norm(x: &[f64]) -> f64 {
    x.iter().map(|v| v * v).sum::<f64>().sqrt()
}
fn main() {
    let csv = read("research/manifests/TRANSPORT.csv");
    let mut table = BTreeMap::new();
    for line in csv.lines().skip(1) {
        let row = line.split(',').collect::<Vec<_>>();
        assert_eq!(row.len(), 34);
        let n = row[2].parse::<usize>().unwrap();
        assert!(table.insert((row[1], n, row[3]), row).is_none());
    }
    assert_eq!(table.len(), 272);
    println!(
        "case,n,method,status,slot,turn,offset,comparisons,matches,spread,force_mismatch_cells,inverse_equal,quiet,rel_p,pass_1,alias_distance,alias_radius"
    );
    for case in ["G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8"] {
        for n in [8usize, 16] {
            let grid = Grid::new(n).unwrap();
            let target = |key: &str| {
                let run = table[&(key, n, "reuse")][0];
                let raw = read(&format!("results/{run}/{n}/reference.csv"));
                centered(&read_field(&grid, &raw).unwrap())
            };
            let mut distance = String::new();
            let mut radius = String::new();
            if case == "G7" {
                let a = target("G1");
                let b = target("G7");
                let d = a.iter().zip(&b).map(|(x, y)| x - y).collect::<Vec<_>>();
                let separation = norm(&d);
                let radii = 0.01 * (norm(&a) + norm(&b));
                assert!(separation > radii);
                for (i, v) in d.iter().enumerate() {
                    let z = (i / n / n) as f64 + 0.5;
                    let analytic = 0.004
                        * (1. + 1. / (n + 1) as f64)
                        * (std::f64::consts::TAU * z / n as f64).cos();
                    assert!((v + analytic).abs() < 1e-14);
                }
                distance = format!("{separation:e}");
                radius = format!("{radii:e}");
            }
            for method in ["reuse", "plane", "select"] {
                let row = &table[&(case, n, method)];
                let root = format!("results/{}/{n}", row[0]);
                let drive = read(&format!("{root}/force.csv"));
                let output = read(&format!("{root}/{method}.csv"));
                let log = read(&format!("{root}/{method}.log"));
                assert_eq!(
                    [digest(&drive), digest(&output), digest(&log)],
                    [row[4], row[5], row[6]]
                );
                let status = row[10];
                if case == "G7" {
                    let pair = &table[&("G1", n, method)];
                    assert_eq!(&row[4..6], &pair[4..6]);
                    assert_eq!(pair[33], "true");
                    assert_eq!(row[33], "false");
                }
                let info = |tag: &str| log.lines().find_map(|l| l.strip_prefix(tag));
                let mut details: [String; 9] = Default::default();
                if method == "select" {
                    let quiet = info("quiet,").is_some();
                    assert_eq!(quiet, matches!(case, "G4" | "G5"));
                    details[8] = quiet.to_string();
                    if case == "G6" {
                        assert!(info("attempt,").is_some());
                        details[6] = String::new();
                    }
                } else {
                    let stats = info("search,").unwrap().split(',').collect::<Vec<_>>();
                    let matches = stats[1].parse::<usize>().unwrap();
                    details[3..6]
                        .clone_from_slice(&stats.iter().map(|s| s.to_string()).collect::<Vec<_>>());
                    if matches == 0 {
                        assert_eq!(status, "refused-unseen");
                        assert!(
                            case == "G8"
                                || (method == "reuse" && matches!(case, "G3" | "G5" | "G6"))
                        );
                    } else {
                        assert!(
                            case != "G8"
                                && (method == "plane" || matches!(case, "G1" | "G2" | "G4" | "G7"))
                        );
                        assert_eq!(status, "predicted");
                        let map = info("mapping,")
                            .unwrap()
                            .split(',')
                            .map(|s| s.parse::<usize>().unwrap())
                            .collect::<Vec<_>>();
                        let [slot, turn, offset] = [map[0], map[1], map[2]];
                        assert!(turn < 3 && offset < n.pow(3));
                        let key = ["F2", "F6"][slot];
                        let source = table[&(key, n, "select")][0];
                        let path = format!("results/{source}/{n}");
                        let origin = vectors(&read(&format!("{path}/force.csv")));
                        let query = vectors(&drive);
                        let old = read_field(&grid, &read(&format!("{path}/select.csv"))).unwrap();
                        let new = read_field(&grid, &output).unwrap();
                        let mut mismatch = 0;
                        let mut visited = vec![false; old.len()];
                        for i in 0..old.len() {
                            let mut xyz = [0; 3];
                            for (axis, step) in [1, n, n * n].into_iter().enumerate() {
                                xyz[(axis + turn) % 3] = (i / step % n + n - offset / step % n) % n;
                            }
                            let j = xyz[0] + n * (xyz[1] + n * xyz[2]);
                            assert!(!visited[j]);
                            visited[j] = true;
                            let mut same = true;
                            for k in 0..3 {
                                let to = (k + turn) % 3;
                                same &= origin[i][k].to_bits() == query[j][to].to_bits();
                                assert_eq!(old[i][k].to_bits(), new[j][to].to_bits());
                            }
                            assert_eq!(old[i][3].to_bits(), new[j][3].to_bits());
                            if !same {
                                assert!(method == "plane" && xyz[2] != n - 1);
                                mismatch += 1;
                            }
                        }
                        assert_eq!(mismatch > 0, matches!(case, "G3" | "G5" | "G6"));
                        if case == "G3" {
                            assert_eq!(row[33], "false");
                        }
                        if matches!(case, "G1" | "G2" | "G4") {
                            assert_eq!(row[33], "true");
                        }
                        for k in 0..3 {
                            details[k] = map[k].to_string();
                        }
                        details[6] = mismatch.to_string();
                        details[7] = true.to_string();
                    }
                }
                if status.starts_with("refused-") {
                    assert!(output.is_empty() && row[33].is_empty());
                }
                println!(
                    "{case},{n},{method},{status},{},{},{},{distance},{radius}",
                    details.join(","),
                    row[21],
                    row[33]
                );
            }
        }
    }
}
