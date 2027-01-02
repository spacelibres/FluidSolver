//! Replay field and physics gates from local artifacts, including non-deliveries.
use fluid_evaluation::{Grid, balance, compare, read_field};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

fn read(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_else(|_| panic!("{path}"))
}
fn digest(x: &str) -> String {
    format!("{:x}", Sha256::digest(x.as_bytes()))
}
fn num(x: &str) -> f64 {
    let z = x.parse::<f64>().unwrap();
    assert!(z.is_finite());
    z
}

fn force(n: usize, text: &str) -> Vec<[f64; 3]> {
    let mut it = text.lines();
    assert_eq!(it.next(), Some("n,i,j,k,fx,fy,fz"));
    let values = it
        .enumerate()
        .map(|(i, l)| {
            let r = l.split(',').collect::<Vec<_>>();
            assert_eq!(r.len(), 7);
            assert_eq!(
                [0, 1, 2, 3].map(|k| r[k].parse::<usize>().unwrap()),
                [n, i % n, i / n % n, i / n / n]
            );
            [4, 5, 6].map(|k| num(r[k]))
        })
        .collect::<Vec<_>>();
    assert_eq!(values.len(), n.pow(3));
    values
}

fn check(v: &BTreeMap<&str, &str>, cross: bool, amp: f64, unit: Option<f64>) -> [usize; 5] {
    let n = v["n"].parse::<usize>().unwrap();
    let dir = format!("results/{}/{n}", v["run"]);
    let prefix = format!("{dir}/{}", v["method"]);
    let drive = read(&format!("{dir}/force.csv"));
    let text = read(&format!("{prefix}.csv"));
    let log = read(&format!("{prefix}.log"));
    assert_eq!(digest(&drive), v["input_sha256"]);
    assert_eq!(digest(&text), v["field_sha256"]);
    if !cross {
        assert_eq!(digest(&log), v["log_sha256"]);
    }
    let status = v["status"];
    let path = format!("{prefix}.json");
    assert!(num(v["wall_s"]) <= 180. && num(v["peak_bytes"]) <= 5368709120.);
    if status == "domain-rejected" || status.starts_with("refused-") {
        let why = status.strip_prefix("refused-").unwrap_or("Domain");
        assert!(
            log.lines()
                .any(|l| l == format!("failed,{why}") || l == format!("reject,{why}"))
        );
        assert!(text.is_empty() && !std::path::Path::new(&path).exists());
        for key in [
            "assessment_sha256",
            "rel_u",
            "rel_p",
            "physics",
            "pass_1",
            "pass_5",
            "pass_10",
        ] {
            assert_eq!(v[key], "");
        }
        return [1, 0, 0, 0, 0];
    }
    assert!(matches!(
        status,
        "steady" | "unconverged" | "predicted" | "structural"
    ));
    assert!(log.lines().any(|line| line == format!("status,{status}")));
    assert_eq!(digest(&read(&path)), v["assessment_sha256"]);
    let grid = Grid::new(n).unwrap();
    let mut field = read_field(&grid, &text).unwrap();
    if v["method"] == "carry-physical" {
        let speed = unit.expect("physical unit");
        let factors = [speed, speed, speed, speed * speed];
        for point in &mut field {
            for (x, scale) in point.iter_mut().zip(factors) {
                *x /= scale;
            }
        }
    }
    let name = if cross { "exact" } else { "reference" };
    let target = read_field(&grid, &read(&format!("{dir}/{name}.csv"))).unwrap();
    let input = force(n, &drive);
    let observed = balance(&grid, &input, &field).unwrap();
    let truth = balance(&grid, &input, &target).unwrap();
    let physics = observed.divergence.peak <= 1e-10
        && observed.seam_links_checked == 6 * n * n
        && observed.velocity_mean.iter().all(|x| x.abs() <= 1e-10)
        && observed.momentum.rms <= 1.1 * truth.momentum.rms + 1e-8
        && observed.momentum.peak <= 1.1 * truth.momentum.peak + 1e-8
        && observed.energy_gap.abs() <= 1.1 * truth.energy_gap.abs() + 1e-8;
    assert_eq!(physics, v["physics"].parse::<bool>().unwrap(), "{prefix}");
    let keys = if cross {
        [
            "momentum_rms",
            "reference_rms",
            "momentum_peak",
            "reference_peak",
            "reference_energy",
        ]
    } else {
        ["rms", "ref_rms", "peak", "ref_peak", "ref_energy"]
    };
    for (key, value) in keys.into_iter().chain(["div_peak", "energy"]).zip([
        observed.momentum.rms,
        truth.momentum.rms,
        observed.momentum.peak,
        truth.momentum.peak,
        truth.energy_gap,
        observed.divergence.peak,
        observed.energy_gap,
    ]) {
        assert_eq!(num(v[key]), value, "{prefix} {key}");
    }
    let cmp = compare(&grid, &field, &target, amp).unwrap();
    let mut passed = [physics && status != "unconverged"; 3];
    for (index, suffix) in [(4, "u"), (3, "p")] {
        let metric = &cmp.fields[index];
        assert!(!metric.summary.floor_active);
        let values = [
            metric.summary.relative,
            metric.gradient.scaled,
            metric.rotation.scaled,
        ];
        for (label, value) in ["rel", "grad", "rot"].into_iter().zip(values) {
            assert_eq!(
                num(v[format!("{label}_{suffix}").as_str()]),
                value,
                "{prefix}"
            );
        }
        for (ok, t) in passed.iter_mut().zip([0.1, 0.05, 0.01]) {
            *ok &= values[0] < t && values[1] <= 2. * t && values[2] <= 2. * t;
        }
    }
    for (k, b) in ["pass_10", "pass_5", "pass_1"].into_iter().zip(passed) {
        assert_eq!(b, v[k].parse::<bool>().unwrap(), "{prefix}");
    }
    [
        0,
        usize::from(status == "unconverged"),
        passed[0] as usize,
        passed[1] as usize,
        passed[2] as usize,
    ]
}

fn main() {
    let mut scales = BTreeMap::new();
    let mut units = BTreeMap::new();
    for file in [
        "CROSSED",
        "MIXED",
        "RESPONSE",
        "ORDER",
        "DRIVE",
        "AXIS",
        "PHASE",
        "REPAIR",
        "ADMISSION",
        "WEAK",
        "LONGITUDINAL",
        "IDENTIFICATION",
        "MULTIPEAK",
        "SIDEBAND",
        "PHYSICAL",
        "WEAK_LIMITS",
        "CHAIN",
        "UNIT_TRANSFER",
    ] {
        for l in read(&format!("research/manifests/{file}_DESIGN.csv"))
            .lines()
            .skip(1)
        {
            let d = l.split(',').collect::<Vec<_>>();
            if file == "UNIT_TRANSFER" {
                assert!(
                    units
                        .insert(d[0].to_owned(), num(d[12]) / (0.05 * num(d[11])))
                        .is_none()
                );
            }
            assert!(
                scales
                    .insert(d[0].to_string(), num(d[3]).abs().max(num(d[4]).abs()))
                    .is_none()
            );
        }
    }
    let batch = match std::env::args().nth(1).as_deref() {
        None => 0,
        Some("transport") => 1,
        Some("increment") => 2,
        Some("consensus") => 3,
        Some("resolution") => 4,
        Some("routing") => 5,
        Some("axis") => 6,
        Some("phase") => 7,
        Some("repair") => 8,
        Some("admission") => 9,
        Some("weak") => 10,
        Some("longitudinal") => 11,
        Some("identification") => 12,
        Some("multipeak") => 13,
        Some("sideband") => 14,
        Some("physical") => 15,
        Some("limits") => 16,
        Some("chain") => 17,
        Some("transfer") => 20,
        _ => panic!("unknown audit"),
    };
    let transport = batch != 0;
    let phase = if transport { "P5" } else { "P4" };
    if transport {
        let mut designs = read("research/manifests/REUSE_DESIGN.csv");
        if batch >= 5 {
            for row in read("research/manifests/ROUTING_DESIGN.csv")
                .lines()
                .skip(1)
            {
                designs.push_str(row);
                designs.push('\n');
            }
        }
        if batch >= 4 {
            for row in read("research/manifests/RESOLUTION_DESIGN.csv")
                .lines()
                .skip(1)
            {
                designs.push_str(row);
                designs.push('\n');
            }
        }
        if batch >= 3 {
            for row in read("research/manifests/CONSENSUS_DESIGN.csv")
                .lines()
                .skip(1)
            {
                designs.push_str(row);
                designs.push('\n');
            }
        }
        if batch >= 2 {
            for row in read("research/manifests/INCREMENT_DESIGN.csv")
                .lines()
                .skip(1)
            {
                designs.push_str(row);
                designs.push('\n');
            }
        }
        for l in designs.lines().skip(1) {
            let d = l.split(',').collect::<Vec<_>>();
            assert!(scales.insert(d[0].to_owned(), scales[d[1]]).is_none());
        }
    }
    let mut ledger = BTreeMap::new();
    for line in read("research/EXPERIMENTS.jsonl")
        .lines()
        .filter(|l| l.contains(&format!("\"{phase}-SIM-")))
    {
        let r: Value = serde_json::from_str(line).unwrap();
        let run = r["id"].as_str().unwrap();
        if !run.starts_with(&format!("{phase}-SIM-"))
            || (transport
                && r["version"]
                    != [
                        "", "0.0.96", "0.0.97", "0.0.98", "0.0.99", "0.0.100", "0.0.101",
                        "0.0.102", "0.0.103", "0.0.104", "0.0.105", "0.0.107", "0.0.109",
                        "0.0.111", "0.0.113", "0.0.115", "0.0.118", "0.0.120", "", "", "0.0.123",
                    ][batch])
        {
            continue;
        }
        assert_eq!(read(&format!("results/{run}/run.json")).trim(), line);
        assert!(ledger.insert(run.to_string(), r).is_none());
    }
    assert_eq!(
        ledger.len(),
        [
            51, 10, 14, 18, 14, 16, 16, 16, 16, 16, 16, 22, 30, 36, 58, 60, 40, 12, 0, 0, 96
        ][batch]
    );
    let mut seen = BTreeSet::new();
    println!("batch,source,n,positions,refused,unconverged,pass_10,pass_5,pass_1");
    let batches: &[&str] = if batch == 20 {
        &["UNIT_TRANSFER"]
    } else if batch == 17 {
        &["CHAIN"]
    } else if batch == 16 {
        &["WEAK_LIMITS"]
    } else if batch == 15 {
        &["PHYSICAL"]
    } else if batch == 14 {
        &["SIDEBAND"]
    } else if batch == 13 {
        &["MULTIPEAK"]
    } else if batch == 12 {
        &["IDENTIFICATION"]
    } else if batch == 11 {
        &["LONGITUDINAL"]
    } else if batch == 10 {
        &["WEAK"]
    } else if batch == 9 {
        &["ADMISSION"]
    } else if batch == 8 {
        &["REPAIR"]
    } else if batch == 7 {
        &["PHASE"]
    } else if batch == 6 {
        &["AXIS"]
    } else if batch == 5 {
        &["ROUTING"]
    } else if batch == 4 {
        &["RESOLUTION"]
    } else if batch == 3 {
        &["CONSENSUS"]
    } else if batch == 2 {
        &["INCREMENT"]
    } else if transport {
        &["TRANSPORT"]
    } else {
        &[
            "CROSSED_DISCOVERY",
            "PRESSURE_SCALES",
            "MIXED_DISCOVERY",
            "SCALE_RECOVERY",
            "RESPONSE_SELECTION",
            "PROBE_ORDER",
        ]
    };
    for (i, file) in batches.iter().enumerate() {
        let freeze = read(&format!(
            "research/manifests/{phase}_SIM_{:02}.json",
            i + batch.max(1)
        ))
        .replace("\r\n", "\n");
        let pin = digest(&freeze);
        let csv = read(&format!("research/manifests/{file}.csv"));
        let mut lines = csv.lines();
        let header = lines.next().unwrap().split(',').collect::<Vec<_>>();
        let mut table = BTreeMap::new();
        let mut runs = BTreeMap::new();
        for line in lines {
            let parts = line.split(',').collect::<Vec<_>>();
            assert_eq!(parts.len(), header.len());
            let row = header
                .iter()
                .copied()
                .zip(parts)
                .collect::<BTreeMap<_, _>>();
            let run = row["run"];
            let source = row["source"];
            let n = row["n"].parse::<usize>().unwrap();
            assert!(seen.insert((run.to_owned(), n, row["method"].to_owned())));
            runs.entry(run)
                .or_insert_with(Vec::new)
                .push(line.split_once(',').unwrap().1);
            assert_eq!(ledger[run]["case"], source);
            let counts = check(
                &row,
                !transport && i < 2,
                scales[source],
                units.get(source).copied(),
            );
            let totals = table.entry((source, n)).or_insert([0; 6]);
            totals[0] += 1;
            for (x, y) in totals[1..].iter_mut().zip(counts) {
                *x += y;
            }
        }
        for (run, body) in runs {
            let r = ledger.remove(run).unwrap();
            assert_eq!(r["exit"], 0);
            assert!(r["failure"].is_null());
            assert_eq!(r["freeze_sha256"], pin);
            assert_eq!(r["rows"], body.len());
            assert_eq!(r["rows"], r["expected"]);
            let raw = read(&format!("results/{run}/trials.csv"));
            assert_eq!(digest(&raw), r["stdout_sha256"]);
            assert_eq!(raw.lines().skip(1).collect::<Vec<_>>(), body);
        }
        for ((source, n), [count, refused, unfinished, ten, five, one]) in table {
            let expected = if !transport {
                [9, 11, 9, 11, 15, 20][i]
            } else if batch == 20 {
                5
            } else if batch == 17 {
                10
            } else if batch == 16 {
                7
            } else if batch == 15 {
                6
            } else if batch == 14 {
                8
            } else if batch == 13 {
                12
            } else if batch == 12 {
                56
            } else if batch == 11 {
                51
            } else if batch == 10 {
                46
            } else if batch == 9 {
                42
            } else if batch == 8 {
                38
            } else if batch == 7 {
                33
            } else if batch == 6 {
                29
            } else if batch == 5 {
                25
            } else if batch == 4 {
                22
            } else if batch == 3 {
                19
            } else if batch == 2 {
                15
            } else if source.starts_with('G') {
                12
            } else {
                20
            };
            assert_eq!(count, expected);
            println!("{file},{source},{n},{count},{refused},{unfinished},{ten},{five},{one}");
        }
    }
    assert!(ledger.is_empty());
    assert_eq!(
        seen.len(),
        [
            1363, 272, 420, 684, 616, 800, 928, 1056, 1216, 1344, 1472, 2244, 3360, 864, 928, 720,
            560, 240, 0, 0, 960
        ][batch]
    );
}
