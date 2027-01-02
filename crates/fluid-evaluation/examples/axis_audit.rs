//! Audit edge checks and paired increments without using generated reference fields.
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
    let (h, m, k, second) = match after[1] {
        "L1" => (0.0037, 1., 0., 0.),
        "L2" => (0.0037, 3., 0., 0.),
        "L3" => (-3.7e-7, 3., 0., 0.),
        "L4" => (7e-16, 3., 0., 0.),
        "L5" => (0.0037, 3., 2., 0.),
        "L6" => (0.0037, 3., 2., -0.0024),
        _ => panic!("unpaired"),
    };
    let truth = centered(
        (0..n.pow(3))
            .map(|i| {
                let [x, y, z] =
                    [i % n, i / n % n, i / n / n].map(|j| (j as f64 + 0.5) * TAU / n as f64);
                h * (z - m * x + k * y + 0.8).sin() + second * (2. * z + x - y + 0.17).sin()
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
    let csv = fs::read_to_string("research/manifests/AXIS.csv").unwrap();
    let mut rows = BTreeMap::new();
    for l in csv.lines().skip(1) {
        let r = l.split(',').collect::<Vec<_>>();
        assert_eq!(r.len(), 34);
        assert!(rows.insert((r[1], r[2], r[3]), r).is_none());
    }
    assert_eq!(rows.len(), 928);
    println!(
        "case,n,method,status,pass_1,rel_u,rel_p,physics,edge_error,tolerance,channels,delta_relative,dual,wall_s"
    );
    for (&(id, size, name), r) in &rows {
        if !matches!(
            name,
            "axis"
                | "uniform"
                | "keep-drive"
                | "omit-p"
                | "route"
                | "fixed"
                | "select"
                | "r3-split"
        ) {
            continue;
        }
        let log = artifact(r, 6, "log");
        let mut edge = String::from(",,");
        if matches!(name, "axis" | "uniform" | "keep-drive" | "omit-p") {
            let channels = log.lines().filter(|s| s.starts_with("channel,")).count();
            if r[10] != "refused-shape" {
                assert_eq!(log.lines().filter(|s| s.starts_with("rebuild,")).count(), 3);
                let (gap, limit) = log
                    .lines()
                    .find_map(|s| s.strip_prefix("edge,"))
                    .unwrap()
                    .split_once(',')
                    .unwrap();
                assert_eq!(
                    gap.parse::<f64>().unwrap() > limit.parse::<f64>().unwrap(),
                    r[10] == "refused-path"
                );
                edge = format!("{gap},{limit},{channels}");
            }
            if name != "uniform" {
                let other = &rows[&(id, size, "axis")];
                assert_eq!(r[10], other[10]);
            }
        }
        let mut score = String::from(",");
        if matches!(id, "L1" | "L2" | "L3" | "L4" | "L5" | "L6") {
            let c = &rows[&("L0", size, name)];
            if c[10] == "predicted" && r[10] == "predicted" {
                let v = increment(c, r);
                score = format!("{v:e},{}", r[33] == "true" && v < 0.01);
            }
        }
        println!(
            "{id},{size},{name},{},{},{},{},{},{edge},{score},{}",
            r[10], r[33], r[18], r[21], r[17], r[7]
        );
    }
}
