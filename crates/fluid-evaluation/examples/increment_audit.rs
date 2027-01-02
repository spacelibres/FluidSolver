//! Measure paired pressure changes against analytic increments, without subtracting references.
use fluid_evaluation::{Grid, read_field};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, f64::consts::TAU, fs};

fn file(path: &str, digest: &str) -> String {
    let data = fs::read_to_string(path).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(data.as_bytes())), digest);
    data
}
fn force(text: &str) -> Vec<[f64; 3]> {
    text.lines()
        .skip(1)
        .map(|l| {
            let values = l.split(',').collect::<Vec<_>>();
            [4, 5, 6].map(|k| values[k].parse::<f64>().unwrap())
        })
        .collect()
}
fn centered(mut v: Vec<f64>) -> Vec<f64> {
    let avg = v.iter().sum::<f64>() / v.len() as f64;
    for a in &mut v {
        *a -= avg;
    }
    v
}
fn expected(n: usize, term: &str, h: f64) -> Vec<f64> {
    centered(
        (0..n.pow(3))
            .map(|i| {
                let [x, y, z] =
                    [i % n, i / n % n, i / n / n].map(|j| TAU * (j as f64 + 0.5) / n as f64);
                let first = (x + 0.37).cos();
                let third = (3. * y - 0.58).cos();
                h * match term {
                    "none" | "shear" => 0.,
                    "cos" => z.cos(),
                    "x1" => first,
                    "x3" => (3. * x - 0.23).cos(),
                    "xyz2" => (2. * (x + y + z) + 0.64).cos(),
                    "y3" => third,
                    "xz2" => (2. * x + 2. * z + 0.72).cos(),
                    "mixed" => first + 0.5 * third,
                    "xy3" => (3. * x + 3. * y - 0.81).cos(),
                    "alias" => (1. + 1. / (n + 1) as f64) * z.cos(),
                    _ => panic!("{term}"),
                }
            })
            .collect(),
    )
}

// Compare every relative image of the paired parent that achieves at most
// the true pair's peak. The worker does not see this pairing.
struct Images {
    count: usize,
    distinct: usize,
    max_gap: f64,
    low: usize,
    high: usize,
    peak: f64,
    best: f64,
    tied: Vec<usize>,
}
fn alternatives(n: usize, p: &[[f64; 3]], q: &[[f64; 3]]) -> Images {
    let peak = p
        .iter()
        .flatten()
        .zip(q.iter().flatten())
        .map(|(x, y)| (x - y).abs())
        .fold(0., f64::max);
    let mut count = 0;
    let mut distinct = 0;
    let mut max_gap = 0_f64;
    let mut low = usize::MAX;
    let mut high = 0;
    let mut tied = Vec::new();
    let mut best = peak;
    for r in 0..3 {
        'other: for offset in 0..p.len() {
            let shift = [offset % n, offset / n % n, offset / n / n];
            let mut changed = 0;
            let mut gap = 0_f64;
            let mut score = 0_f64;
            for (i, entry) in q.iter().enumerate() {
                let coord = [i % n, i / n % n, i / n / n];
                let [x, y, z] = [0, 1, 2].map(|j| (coord[(j + r) % 3] + shift[j]) % n);
                let source = p[x + n * (y + n * z)];
                for (axis, value) in source.into_iter().enumerate() {
                    let j = (axis + r) % 3;
                    score = score.max((value - entry[j]).abs());
                    if score > peak {
                        continue 'other;
                    }
                    changed += usize::from(value != entry[j]);
                    gap = gap.max((value - p[i][j]).abs());
                }
            }
            if score < best {
                tied.clear();
                best = score;
            }
            if score == best {
                tied.push(changed);
            }
            count += 1;
            distinct += usize::from(gap > 0.);
            max_gap = max_gap.max(gap);
            low = low.min(changed);
            high = high.max(changed);
        }
    }
    assert!(count > 0);
    Images {
        count,
        distinct,
        max_gap,
        low,
        high,
        peak,
        best,
        tied,
    }
}

fn main() {
    let later = match std::env::args().nth(1).as_deref() {
        None => false,
        Some("consensus") => true,
        _ => panic!("audit"),
    };
    let path = if later { "CONSENSUS" } else { "INCREMENT" };
    let csv = fs::read_to_string(format!("research/manifests/{path}.csv")).unwrap();
    let mut table = BTreeMap::new();
    for line in csv.lines().skip(1) {
        let d = line.split(',').collect::<Vec<_>>();
        assert_eq!(d.len(), 34);
        assert!(
            table
                .insert((d[1], d[2].parse::<usize>().unwrap(), d[3]), d)
                .is_none()
        );
    }
    assert_eq!(table.len(), if later { 684 } else { 420 });
    println!(
        "case,n,method,status,control,compatible_images,changed_images,max_parent_gap,min_changes,max_changes,mode,quiet,pass_1,delta_relative,delta_peak,delta_pass{}",
        if later {
            ",parent_peak,best_peak,ulp_gap,best_count,kept,attempted"
        } else {
            ""
        }
    );
    for line in include_str!("../../../research/manifests/REUSE_DESIGN.csv")
        .lines()
        .skip(1)
        .filter(|l| l.starts_with("G4,") || l.starts_with("G5,") || l.starts_with("G6,"))
        .chain(
            include_str!("../../../research/manifests/INCREMENT_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/CONSENSUS_DESIGN.csv")
                .lines()
                .skip(1),
        )
    {
        let d = line.split(',').collect::<Vec<_>>();
        let case = d[0];
        if (!later && case.starts_with('I'))
            || (later && case.starts_with('H') && !matches!(case, "H0" | "H3" | "H5" | "H6"))
        {
            continue;
        }
        let control = if case.starts_with('G') {
            "G4"
        } else if case.starts_with('I') {
            if d[1] == "F6" { "I0" } else { "I8" }
        } else if d[1] == "F6" {
            "H0"
        } else {
            "H8"
        };
        for n in [8usize, 16] {
            let grid = Grid::new(n).unwrap();
            let signal = expected(n, d[6], d[7].parse().unwrap());
            let energy = signal.iter().map(|x| x * x).sum::<f64>();
            let drive = |key: &str| {
                let row = &table[&(key, n, "select")];
                force(&file(&format!("results/{}/{n}/force.csv", row[0]), row[4]))
            };
            let Images {
                count,
                distinct: different,
                max_gap: gap,
                low,
                high,
                peak,
                best,
                tied,
            } = alternatives(n, &drive(control), &drive(case));
            for name in [
                "increment",
                "ignore",
                "raw-step",
                "select",
                "fixed",
                "learn",
                "reuse",
                "r3-split",
                "plane",
            ]
            .into_iter()
            .chain(
                ["first", "support", "unanimous", "consensus"]
                    .into_iter()
                    .filter(|_| later),
            ) {
                let row = &table[&(case, n, name)];
                let base = &table[&(control, n, name)];
                let log = file(&format!("results/{}/{n}/{name}.log", row[0]), row[6]);
                let suffix = if later {
                    let steps = peak.to_bits() - best.to_bits();
                    let mut extra = String::from(",");
                    if matches!(name, "first" | "support" | "unanimous" | "consensus") {
                        let summary = log
                            .lines()
                            .find_map(|l| l.strip_prefix("choices,"))
                            .unwrap()
                            .split(',')
                            .map(|s| s.parse::<usize>().unwrap())
                            .collect::<Vec<_>>();
                        let least = *tied.iter().min().unwrap();
                        let keep = match name {
                            "first" => 1,
                            "unanimous" => tied.len(),
                            _ => tied.iter().filter(|&&v| v == least).count(),
                        };
                        assert_eq!(
                            summary,
                            vec![tied.len(), least, *tied.iter().max().unwrap(), keep],
                            "{case}/{n}/{name}"
                        );
                        let attempted = log.lines().filter(|s| s.starts_with("candidate,")).count();
                        assert!(attempted > 0 && attempted <= keep);
                        if row[10] == "predicted" {
                            assert_eq!(attempted, keep);
                        }
                        extra = format!("{keep},{attempted}");
                    }
                    format!(",{peak:e},{best:e},{steps},{},{extra}", tied.len())
                } else {
                    String::new()
                };
                let frequency = log
                    .lines()
                    .find_map(|l| l.strip_prefix("integration,"))
                    .and_then(|s| s.split(',').next())
                    .unwrap_or("");
                let quiet = if matches!(name, "select" | "fixed") {
                    log.lines().any(|l| l.starts_with("quiet,")).to_string()
                } else {
                    String::new()
                };
                let mut stats = String::from(",,");
                if energy > 0. && row[10] == "predicted" && base[10] == "predicted" {
                    let pressure = |id: &str, sha: &str| {
                        read_field(&grid, &file(&format!("results/{id}/{n}/{name}.csv"), sha))
                            .unwrap()
                    };
                    let before = pressure(base[0], base[5]);
                    let after = pressure(row[0], row[5]);
                    let diff = centered(
                        after
                            .iter()
                            .zip(&before)
                            .map(|(x, y)| x[3] - y[3])
                            .collect(),
                    );
                    let err = diff
                        .iter()
                        .zip(&signal)
                        .map(|(x, y)| (x - y).powi(2))
                        .sum::<f64>();
                    let peak = diff
                        .iter()
                        .zip(&signal)
                        .map(|(x, y)| (x - y).abs())
                        .fold(0., f64::max);
                    let relative = (err / energy).sqrt();
                    assert!(relative.is_finite());
                    stats = format!("{relative:e},{peak:e},{}", relative < 0.01);
                }
                println!(
                    "{case},{n},{name},{},{control},{count},{different},{gap:e},{low},{high},{frequency},{quiet},{},{stats}{suffix}",
                    row[10], row[33]
                );
            }
        }
    }
}
