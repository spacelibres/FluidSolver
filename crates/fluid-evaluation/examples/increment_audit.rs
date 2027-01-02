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
    band: Vec<usize>,
}
// Independently compare all cyclic translations of the paired control.
fn measured_width(n: usize, p: &[[f64; 3]]) -> f64 {
    let cap = 8. * f64::EPSILON * p.iter().flatten().copied().map(f64::abs).fold(0., f64::max);
    let mut width = 0_f64;
    for stride in [1, n, n * n] {
        let mut gap = 0_f64;
        for k in 1..n {
            for (i, row) in p.iter().enumerate() {
                let a = i / stride % n;
                let j = i - a * stride + ((a + k) % n) * stride;
                for (&x, &y) in row.iter().zip(&p[j]) {
                    gap = gap.max((x - y).abs());
                }
            }
        }
        if gap <= cap {
            width = width.max(gap);
        }
    }
    width
}

fn alternatives(n: usize, p: &[[f64; 3]], q: &[[f64; 3]], width: f64) -> Images {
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
    let mut scores = Vec::new();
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
                    if score - peak > width {
                        continue 'other;
                    }
                    changed += usize::from(value != entry[j]);
                    gap = gap.max((value - p[i][j]).abs());
                }
            }
            scores.push((score, changed));
            if score > peak {
                continue;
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
        band: scores
            .into_iter()
            .filter_map(|(v, c)| (v - best <= width).then_some(c))
            .collect(),
    }
}

fn main() {
    let stage = match std::env::args().nth(1).as_deref() {
        None => 2,
        Some("consensus") => 3,
        Some("resolution") => 4,
        _ => panic!("audit"),
    };
    let later = stage >= 3;
    let expanded = stage == 4;
    let path = if expanded {
        "RESOLUTION"
    } else if later {
        "CONSENSUS"
    } else {
        "INCREMENT"
    };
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
    assert_eq!(
        table.len(),
        if expanded {
            616
        } else if later {
            684
        } else {
            420
        }
    );
    println!(
        "case,n,method,status,control,compatible_images,changed_images,max_parent_gap,min_changes,max_changes,mode,quiet,pass_1,delta_relative,delta_peak,delta_pass{}",
        if expanded {
            ",parent_peak,best_peak,ulp_gap,best_count,kept,attempted,width,in_band,parent_attempted,max_relative_gap"
        } else if later {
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
        .chain(
            include_str!("../../../research/manifests/RESOLUTION_DESIGN.csv")
                .lines()
                .skip(1),
        )
    {
        let d = line.split(',').collect::<Vec<_>>();
        let case = d[0];
        if (expanded && !case.starts_with('J') && !matches!(case, "I0" | "I1" | "I4" | "I7"))
            || (!expanded && case.starts_with('J'))
        {
            continue;
        }
        if (!later && case.starts_with('I'))
            || (later && case.starts_with('H') && !matches!(case, "H0" | "H3" | "H5" | "H6"))
        {
            continue;
        }
        let control = if case.starts_with('J') {
            "J0"
        } else if case.starts_with('G') {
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
            let parent = drive(control);
            let width = if expanded {
                measured_width(n, &parent)
            } else {
                0.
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
                band,
            } = alternatives(n, &parent, &drive(case), width);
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
            )
            .chain(
                ["resolution", "wide", "single"]
                    .into_iter()
                    .filter(|_| expanded),
            ) {
                let row = &table[&(case, n, name)];
                let base = &table[&(control, n, name)];
                let log = file(&format!("results/{}/{n}/{name}.log", row[0]), row[6]);
                let mut suffix = if later {
                    let steps = peak.to_bits() - best.to_bits();
                    let mut extra = String::from(",");
                    let use_band = matches!(name, "resolution" | "wide" | "single");
                    if use_band || matches!(name, "first" | "support" | "unanimous" | "consensus") {
                        let tied = if use_band {
                            let reported = log
                                .lines()
                                .find_map(|s| s.strip_prefix("width,"))
                                .unwrap()
                                .parse::<f64>()
                                .unwrap();
                            assert_eq!(reported, width);
                            &band
                        } else {
                            &tied
                        };
                        let summary = log
                            .lines()
                            .find_map(|l| l.strip_prefix("choices,"))
                            .unwrap()
                            .split(',')
                            .map(|s| s.parse::<usize>().unwrap())
                            .collect::<Vec<_>>();
                        let least = *tied.iter().min().unwrap();
                        let keep = match name {
                            "first" | "single" => 1,
                            "unanimous" | "wide" => tied.len(),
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
                if expanded {
                    assert_eq!(d[1], "F6");
                    let offset = [3, 4, 5].map(|i| d[i].parse::<usize>().unwrap());
                    let index = offset[0] + n * (offset[1] + n * offset[2]);
                    let prefix = format!("candidate,1,{},{index},", d[2]);
                    let found = if log.lines().any(|s| s.starts_with("candidate,")) {
                        log.lines().any(|s| s.starts_with(&prefix)).to_string()
                    } else {
                        String::new()
                    };
                    let mut worst = None;
                    for (a, b) in log
                        .lines()
                        .filter_map(|s| s.strip_prefix("distance,"))
                        .map(|s| s.split_once(',').unwrap())
                    {
                        let scale = b.parse::<f64>().unwrap();
                        if scale > 0. {
                            let v = a.parse::<f64>().unwrap() / scale;
                            worst = Some(v.max(worst.unwrap_or(0.)));
                        }
                    }
                    if row[10] == "refused-disagreement" {
                        assert!(worst.is_some_and(|v| v > 0.005));
                    }
                    if row[10] == "predicted" {
                        assert!(worst.is_none_or(|v| v <= 0.005));
                    }
                    let ratio = worst.map(|v| format!("{v:e}")).unwrap_or_default();
                    suffix.push_str(&format!(",{width:e},{},{found},{ratio}", band.len()));
                }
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
