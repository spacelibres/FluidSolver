//! Offline branch verification against separately executed workers, including refusals.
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

fn increment(before: &Record<'_>, after: &Record<'_>, n: usize, height: f64) -> f64 {
    let grid = Grid::new(n).unwrap();
    let field = |row: &Record<'_>| read_field(&grid, &artifact(row, 5, "csv")).unwrap();
    let diff = field(after)
        .iter()
        .zip(field(before))
        .map(|(a, b)| a[3] - b[3])
        .collect::<Vec<_>>();
    let avg = diff.iter().sum::<f64>() / diff.len() as f64;
    let mut err = 0.;
    let mut base = 0.;
    for (i, d) in diff.iter().enumerate() {
        let sum = i % n + i / n % n + i / n / n;
        let p = height * (2. * TAU * (sum as f64 + 1.5) / n as f64 + 0.64).cos();
        err += (d - avg - p).powi(2);
        base += p * p;
    }
    let v = (err / base).sqrt();
    assert!(v.is_finite());
    v
}
fn same(a: &Record<'_>, b: &Record<'_>) {
    for i in [4, 5, 10, 17, 18, 19, 20, 21, 22, 23, 31, 32, 33] {
        assert_eq!(a[i], b[i], "{}/{}/{} vs {} col {i}", a[1], a[2], a[3], b[3]);
    }
}
fn main() {
    let table = fs::read_to_string("research/manifests/ROUTING.csv").unwrap();
    let mut rows = BTreeMap::new();
    for line in table.lines().skip(1) {
        let r = line.split(',').collect::<Vec<_>>();
        assert_eq!(r.len(), 34);
        assert!(rows.insert((r[1], r[2], r[3]), r).is_none());
    }
    assert_eq!(rows.len(), 800);
    println!("case,n,method,branch,reason,status,pass_1,delta_relative,wall_s,cpu_s,peak_bytes");
    for (&(id, size, name), r) in &rows {
        if !matches!(
            name,
            "consensus" | "route" | "limited" | "retry" | "select" | "fixed" | "r3-split"
        ) {
            continue;
        }
        let log = artifact(r, 6, "log");
        let cons = &rows[&(id, size, "consensus")];
        let mut path = "control";
        let mut why = "";
        if matches!(name, "route" | "limited" | "retry") {
            let branch = log
                .lines()
                .filter_map(|l| l.strip_prefix("branch,"))
                .collect::<Vec<_>>();
            assert_eq!(branch.len(), 1);
            (path, why) = branch[0].split_once(',').unwrap();
            let miss = cons[10].strip_prefix("refused-");
            let expected = match miss {
                None => "memory",
                Some("unseen") => "direct",
                Some(_) if name == "limited" => "refused",
                Some(
                    "weak" | "curl" | "shape" | "path" | "winding" | "ambiguous" | "disagreement",
                ) => "direct",
                Some(s) => panic!("unexpected {s}"),
            };
            assert_eq!(path, expected);
            if why == "extrema" {
                assert_eq!(name, "route");
                assert_eq!(miss, Some("unseen"));
            } else {
                assert_eq!(why, miss.unwrap_or("matched"));
            }
            same(
                r,
                if path == "direct" {
                    &rows[&(id, size, "select")]
                } else {
                    cons
                },
            );
            if name == "route" {
                same(r, &rows[&(id, size, "retry")]);
            }
        }
        let mut delta = String::new();
        if matches!(id, "J6" | "K1") {
            let (control, h) = if id == "J6" {
                ("J0", 3e-16)
            } else {
                ("K0", -7e-16)
            };
            let c = &rows[&(control, size, name)];
            if c[10] == "predicted" && r[10] == "predicted" {
                delta = format!("{:e}", increment(c, r, size.parse().unwrap(), h));
            }
        }
        println!(
            "{id},{size},{name},{path},{why},{},{},{delta},{},{},{}",
            r[10], r[33], r[7], r[8], r[9]
        );
    }
}
