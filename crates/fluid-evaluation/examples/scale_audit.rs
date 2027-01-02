//! Independent checks of the offline predictions registered in SCALE_RECOVERY.md.
use fluid_evaluation::{Field, Grid, read_field};
use sha2::{Digest, Sha256};
use std::{f64::consts::PI, fs};

fn mean_pressure(v: &Field) -> f64 {
    v.iter().map(|x| x[3]).sum::<f64>() / v.len() as f64
}
fn main() {
    let manifest = fs::read_to_string("research/manifests/SCALE_RECOVERY.csv").unwrap();
    let rows = manifest
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect::<Vec<_>>())
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 264);
    let keys = rows
        .iter()
        .map(|r| {
            assert_eq!(r.len(), 34);
            (r[1], r[2], r[3])
        })
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(keys.len(), 264);
    let mut matched = std::collections::BTreeSet::new();
    println!(
        "run,source,n,expected_rates,status,rate_1,rate_2,recurrence_error,max_rate_error,velocity_bits_equal,relative_pressure,repeat_relative_pressure,repeat_excess_peak_error,one_percent"
    );
    for line in include_str!("../../../research/manifests/MIXED_DESIGN.csv")
        .lines()
        .skip(1)
    {
        let parts: Vec<_> = line.split(',').collect();
        let source = parts[0];
        let axes = [0, 1, 2].map(|k| (parts[2].as_bytes()[k] - b'x') as usize);
        let waves: Vec<_> = parts[9]
            .split('|')
            .map(|v| v.split(':').collect::<Vec<_>>())
            .collect();
        for n in [8usize, 16] {
            let grid = Grid::new(n).unwrap();
            let mut rates: Vec<_> = waves
                .iter()
                .map(|wave| {
                    4. * (PI * wave[1].parse::<f64>().unwrap() / n as f64)
                        .sin()
                        .powi(2)
                })
                .collect();
            rates.sort_by(f64::total_cmp);
            rates.dedup();
            let position = |name: &str| {
                rows.iter()
                    .find(|row| row[1] == source && row[2] == n.to_string() && row[3] == name)
                    .unwrap()
            };
            let pair = position("pair");
            let repeat = position("repeat");
            let run = pair[0];
            let root = format!("results/{run}/{n}");
            let log = fs::read_to_string(format!("{root}/pair.log")).unwrap();
            assert_eq!(format!("{:x}", Sha256::digest(log.as_bytes())), pair[6]);
            let status = pair[10];
            let count = rates.len();
            assert!(matched.insert((source, n)));
            assert_eq!(run, repeat[0]);
            assert_eq!(run, position("r3-split")[0]);
            if count == 3 {
                assert_eq!(status, "refused-residual");
                assert_eq!(repeat[10], status);
                let delta = log
                    .lines()
                    .find(|l| l.starts_with("recurrence,"))
                    .unwrap()
                    .split(',')
                    .next_back()
                    .unwrap()
                    .parse::<f64>()
                    .unwrap();
                assert!(delta.is_finite() && delta > 1e-7);
                for row in [pair, repeat] {
                    let empty = fs::read(format!("{root}/{}.csv", row[3])).unwrap();
                    assert!(empty.is_empty());
                    assert_eq!(format!("{:x}", Sha256::digest(empty)), row[5]);
                    assert!(row[16..].iter().all(|s| s.is_empty()));
                }
                println!("{run},{source},{n},{count},{status},,,{delta:e},,,,,,");
                continue;
            }
            assert_eq!(status, "predicted");
            assert_eq!(pair[33], "true");
            assert_eq!(repeat[10], status);
            let diag: Vec<_> = log
                .lines()
                .find(|l| l.starts_with("scales,"))
                .unwrap()
                .split(',')
                .collect();
            let actual: Vec<_> = diag[1..=2]
                .iter()
                .filter(|s| !s.is_empty())
                .map(|v| v.parse::<f64>().unwrap())
                .collect();
            assert_eq!(actual.len(), count);
            assert!(actual.iter().all(|x| x.is_finite()));
            // The single-scale branch never evaluates a two-scale recurrence.
            let residual = if count == 1 {
                assert!(!log.lines().any(|l| l.starts_with("recurrence,")));
                ""
            } else {
                let delta = diag[3].parse::<f64>().unwrap();
                assert!((0.0..=1e-7).contains(&delta));
                assert_eq!(
                    log.lines()
                        .find(|l| l.starts_with("recurrence,"))
                        .unwrap()
                        .split(',')
                        .next_back(),
                    Some(diag[3])
                );
                diag[3]
            };
            let diff = actual
                .iter()
                .zip(&rates)
                .map(|(a, b)| (a - b).abs())
                .fold(0., f64::max);
            assert!(diff <= 1e-7);
            let field = |name: &str| {
                let text = fs::read_to_string(format!("{root}/{name}.csv")).unwrap();
                assert_eq!(
                    format!("{:x}", Sha256::digest(text.as_bytes())),
                    position(name)[5]
                );
                read_field(&grid, &text).unwrap()
            };
            let (l, r, old) = (field("pair"), field("repeat"), field("r3-split"));
            let offset = mean_pressure(&r) - mean_pressure(&l);
            let mut unexplained = 0_f64;
            // Native grid storage is x-fastest. The wave masks use the design's local axes.
            for i in 0..l.len() {
                let pos = [i % n, i / n % n, i / n / n].map(|j| (j as f64 + 0.5) / n as f64);
                for j in 0..3 {
                    assert_eq!(l[i][j].to_bits(), old[i][j].to_bits());
                    assert_eq!(r[i][j].to_bits(), old[i][j].to_bits());
                }
                let mut extra = 0.;
                for wave in &waves {
                    let mut active = 0;
                    let mut d = 0.;
                    for (j, c) in wave[0].bytes().enumerate() {
                        if c == b'1' {
                            active += 1;
                            d += pos[axes[j]];
                        }
                    }
                    let [m, h, phase] = [1usize, 2, 3].map(|j| wave[j].parse::<f64>().unwrap());
                    extra += (active - 1) as f64 * h * (2. * PI * m * d + phase).sin();
                }
                unexplained = unexplained.max((r[i][3] - l[i][3] - offset - extra).abs());
            }
            let u = pair[21].parse::<f64>().unwrap();
            let v = repeat[21].parse::<f64>().unwrap();
            assert!(unexplained <= 1e-8 && u < 1e-7);
            if matches!(source, "D1" | "D3") {
                assert!((v - u).abs() <= 1e-10);
            }
            if matches!(source, "D2" | "D4" | "D6") {
                assert!(v - u > 0.001);
            }
            println!(
                "{run},{source},{n},{count},{status},{},{},{},{diff:e},true,{u:e},{v:e},{unexplained:e},true",
                diag[1], diag[2], residual
            );
        }
    }
    assert_eq!(matched.len(), 24);
}
