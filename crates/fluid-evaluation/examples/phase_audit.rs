//! Audit the convection guard and paired increments without using generated reference fields.
use fluid_evaluation::{Grid, read_field};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, f64::consts::TAU, fs};
type Record<'a> = Vec<&'a str>;

fn artifact(row: &Record<'_>, index: usize, ext: &str) -> String {
    let path = format!("results/{}/{}/{}.{}", row[0], row[2], row[3], ext);
    let data = fs::read_to_string(path).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(data.as_bytes())), row[index]);
    data
}

fn centered(mut v: Vec<f64>) -> Vec<f64> {
    let avg = v.iter().sum::<f64>() / v.len() as f64;
    v.iter_mut().for_each(|x| *x -= avg);
    v
}
fn increment(before: &Record<'_>, after: &Record<'_>) -> f64 {
    let n = after[2].parse::<usize>().unwrap();
    let grid = Grid::new(n).unwrap();
    let field = |r: &Record<'_>| read_field(&grid, &artifact(r, 5, "csv")).unwrap();
    let delta = centered(
        field(after)
            .iter()
            .zip(field(before))
            .map(|(a, b)| a[3] - b[3])
            .collect(),
    );
    let h = match after[1] {
        "M1" => 0.0034,
        "M2" => 7e-16,
        _ => panic!("unpaired"),
    };
    let truth = centered(
        (0..n.pow(3))
            .map(|i| {
                let [x, y, z] =
                    [i % n, i / n % n, i / n / n].map(|j| (j as f64 + 0.5) * TAU / n as f64);
                h * (-2. * z + 3. * x + y - 0.33).sin()
            })
            .collect(),
    );
    let base = truth.iter().map(|p| p * p).sum::<f64>();
    let err = delta
        .iter()
        .zip(&truth)
        .map(|(a, b)| (a - b).powi(2))
        .sum::<f64>();
    let value = (err / base).sqrt();
    assert!(value.is_finite());
    value
}
fn main() {
    let csv = fs::read_to_string("research/manifests/PHASE.csv").unwrap();
    let mut rows = BTreeMap::new();
    for l in csv.lines().skip(1) {
        let r = l.split(',').collect::<Vec<_>>();
        assert_eq!(r.len(), 34);
        assert!(rows.insert((r[1], r[2], r[3]), r).is_none());
    }
    assert_eq!(rows.len(), 1056);

    println!(
        "case,n,method,status,pass_1,rel_u,rel_p,physics,velocity_count,pressure_count,discarded,divergence,unbalanced,tolerance,delta_relative,dual,wall_s"
    );
    for (&(id, size, name), r) in &rows {
        if !matches!(
            name,
            "phase"
                | "no-offset"
                | "no-even"
                | "no-guard"
                | "axis"
                | "select"
                | "route"
                | "r3-split"
        ) {
            continue;
        }
        let log = artifact(r, 6, "log");
        let mut diag = ",,,,,";
        if matches!(name, "phase" | "no-offset" | "no-even" | "no-guard") {
            let entries = log
                .lines()
                .filter_map(|l| l.strip_prefix("balance,"))
                .collect::<Vec<_>>();
            assert_eq!(entries.len(), 1);
            diag = entries[0];
            let d = diag
                .split(',')
                .map(|s| s.parse::<f64>().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(d.len(), 6);
            assert!(d.iter().all(|v| v.is_finite() && *v >= 0.));
            assert!(d[0] <= 96. && d[2] <= d[5] / 100. * (1. + 1e-12));
            assert_eq!(
                r[10],
                if d[4] > d[5] && name != "no-guard" {
                    "refused-incompatible"
                } else {
                    "predicted"
                }
            );
            if name == "phase" {
                let raw = &rows[&(id, size, "no-guard")];
                let no_even = &rows[&(id, size, "no-even")];
                for other in [raw, no_even] {
                    let evidence = artifact(other, 6, "log");
                    let stats = evidence
                        .lines()
                        .find_map(|l| l.strip_prefix("balance,"))
                        .unwrap();
                    if other[3] == "no-even" {
                        // Omitting the quadratic correction cannot add pressure keys.
                        let fields = stats.split(',').collect::<Vec<_>>();
                        let full = diag.split(',').collect::<Vec<_>>();
                        assert_eq!(fields[0], full[0]);
                        assert!(
                            fields[1].parse::<usize>().unwrap()
                                <= full[1].parse::<usize>().unwrap()
                        );
                        assert_eq!(fields[2..], full[2..]);
                    } else {
                        assert_eq!(stats, diag);
                    }
                }
                assert_eq!(r[10], no_even[10]);
                if r[10] == "predicted" {
                    assert_eq!(raw[5], r[5]);
                    assert_eq!(r[18], no_even[18]);
                }
            }
        }
        let mut score = String::from(",");
        if matches!(id, "M1" | "M2") {
            let c = &rows[&("M0", size, name)];
            if c[10] == "predicted" && r[10] == "predicted" {
                let v = increment(c, r);
                score = format!("{v:e},{}", r[33] == "true" && v < 0.01);
            }
        }
        println!(
            "{id},{size},{name},{},{},{},{},{},{diag},{score},{}",
            r[10], r[33], r[18], r[21], r[17], r[7]
        );
    }
}
