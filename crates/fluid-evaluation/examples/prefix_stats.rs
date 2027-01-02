//! Rebuild per-round and jointly feasible prefix lengths from public records.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs};
fn file(name: &str) -> String {
    fs::read_to_string(format!("research/manifests/{name}"))
        .unwrap()
        .replace("\r\n", "\n")
}
fn hash(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}
fn int(s: &str) -> u64 {
    s.parse().unwrap()
}
fn number(s: &str) -> f64 {
    let v = s.parse::<f64>().unwrap();
    assert!(v.is_finite());
    v
}

fn selected(hits: &[[bool; 5]], slot: usize) -> (Option<usize>, usize) {
    let mut best = None;
    let mut returns = 0;
    let mut missed = false;
    for (k, mask) in hits.iter().enumerate() {
        let reached = if slot == 0 {
            mask.iter().all(|x| *x)
        } else {
            mask[slot - 1]
        };
        if reached {
            if missed {
                returns += 1;
            }
            best = Some(k);
        }
        missed = !reached;
    }
    (best, returns)
}

fn verify_stop(hits: &[[bool; 5]]) {
    assert!((2..=129).contains(&hits.len()));
    let mut misses = 0;
    for row in hits {
        assert!(misses < 2, "continued after two complete misses");
        misses = if row.contains(&true) { 0 } else { misses + 1 };
    }
    assert!(misses == 2 || hits.len() == 129, "early stop");
}

type Row<'a> = Vec<&'a str>;
fn main() {
    let timing = file("ADMISSION_TIME_RUNS.csv");
    assert_eq!(
        hash(&timing),
        "93d8d865e63849c666c948a725c2c54a31906987af1cc3323edd37d699d81551"
    );
    let mut ceilings = BTreeMap::new();
    for line in timing.lines().skip(1) {
        let q = line.split(',').collect::<Vec<_>>();
        if q[3] == "admit" && q[6] == "cold-full" {
            assert_eq!(q[32], "true");
            assert!(ceilings.insert((q[4], q[5], q[2]), int(q[13])).is_none());
        }
    }
    assert_eq!(ceilings.len(), 240);
    let freeze = file("P5_SIM_19.json");
    let pin = hash(&freeze);
    assert_eq!(
        pin,
        "153e776c5650485e9442451800fe0b54f0cb7f56949340f29761f32c58dfaa13"
    );
    let frozen: Value = serde_json::from_str(&freeze).unwrap();
    let mut ledger = BTreeMap::new();
    for line in fs::read_to_string("research/EXPERIMENTS.jsonl")
        .unwrap()
        .lines()
        .filter(|x| x.contains(&pin))
    {
        let r: Value = serde_json::from_str(line).unwrap();
        assert_eq!(r["freeze_sha256"], pin);
        assert_eq!(r["exit"], 0);
        assert!(r["failure"].is_null());
        assert_eq!(r["worker_sha256"], frozen["worker_sha256"]);
        assert_eq!(r["executable_sha256"], frozen["driver_sha256"]);
        assert_eq!(r["limit_sha256"], frozen["limit_sha256"]);
        assert_eq!(r["base"], frozen["base"]);
        assert!(
            ledger
                .insert(r["id"].as_str().unwrap().to_owned(), r)
                .is_none()
        );
    }
    assert_eq!(ledger.len(), 49);
    let runs = file("ADMISSION_PREFIX_RUNS.csv");
    let mut lines = runs.lines();
    let header = lines.next().unwrap().strip_prefix("run,").unwrap();
    println!(
        "source,n,round,cap_ns,last_tested,max_delivered,elapsed_ns,relative_velocity,relative_pressure,divergence_peak,momentum_rms,momentum_peak,energy_gap,returns_after_miss,output_sha256_le"
    );
    for index in 0..49 {
        let id = format!("P5-SIM-{}", 463 + index);
        let receipt = &ledger[&id];
        let count = receipt["rows"].as_u64().unwrap() as usize;
        let mut payload = format!("{header}\n");
        let mut rows = Vec::<Row>::new();
        for _ in 0..count {
            let (key, line) = lines.next().unwrap().split_once(',').unwrap();
            assert_eq!(key, id);
            payload.push_str(line);
            payload.push('\n');
            let row: Row = line.split(',').collect();
            assert_eq!(row.len(), 21);
            assert_eq!(int(row[9]), int(row[6]) + int(row[7]) + int(row[8]));
            assert_eq!(row[10].parse::<bool>().unwrap(), int(row[9]) <= int(row[5]));
            assert_eq!(row[20].len(), 64);
            assert!(row[20].bytes().all(|x| x.is_ascii_hexdigit()));
            for v in &row[11..19] {
                number(v);
            }
            assert!(number(row[17]) < 180. && int(row[19]) <= 5 * 1024 * 1024 * 1024);
            rows.push(row);
        }
        assert_eq!(receipt["stdout_sha256"], hash(&payload));
        if index == 0 {
            assert_eq!(count, 72);
            let mut cursor = 0;
            for family in ["O", "W"] {
                for j in 0..12 {
                    for n in ["8", "16"] {
                        let steps: &[&str] = if family == "O" {
                            &["128", "512"]
                        } else {
                            &["512"]
                        };
                        for &step in steps {
                            let q = &rows[cursor];
                            cursor += 1;
                            assert_eq!(q[0], format!("{family}{j}"));
                            assert_eq!(q[1..4], [n, "0", step]);
                            assert_eq!(q[5], "0");
                        }
                    }
                }
            }
            continue;
        }
        let source = format!(
            "{}{}",
            if index <= 24 { "O" } else { "W" },
            (index - 1) % 24 / 2
        );
        let n = if index % 2 == 1 { "8" } else { "16" };
        assert_eq!(receipt["case"], format!("{source}-{n}"));
        assert_eq!(count % 5, 0);
        let mut hits = vec![];
        for (k, batch) in rows.as_chunks::<5>().0.iter().enumerate() {
            let mut mask = [false; 5];
            for (j, row) in batch.iter().enumerate() {
                assert_eq!(row[0], source);
                assert_eq!(row[1], n);
                assert_eq!(row[2], (j + 1).to_string());
                assert_eq!(int(row[3]), k as u64);
                assert_eq!(row[4], "unconverged");
                assert_eq!(ceilings[&(row[0], row[1], row[2])], int(row[5]));
                assert_eq!(row[20], batch[0][20]);
                assert_eq!(row[11..17], batch[0][11..17]);
                mask[j] = row[10] == "true";
            }
            hits.push(mask);
        }
        verify_stop(&hits);
        for slot in 0..=5 {
            let (pick, returns) = selected(&hits, slot);
            let (round, cap) = if slot == 0 {
                ("all", "")
            } else {
                (rows[slot - 1][2], rows[slot - 1][5])
            };
            let mut summary = vec![
                source.clone(),
                n.into(),
                round.into(),
                cap.into(),
                (hits.len() - 1).to_string(),
            ];
            let mut digest = "";
            if let Some(k) = pick {
                let q = &rows[k * 5 + slot.saturating_sub(1)];
                summary.push(k.to_string());
                summary.push(if slot == 0 {
                    String::new()
                } else {
                    q[9].into()
                });
                summary.extend(q[11..17].iter().map(|v| v.to_string()));
                digest = q[20];
            } else {
                summary.resize(13, String::new());
            }
            summary.push(returns.to_string());
            summary.push(digest.to_owned());
            assert_eq!(summary.len(), 15);
            println!("{}", summary.join(","));
        }
    }
    assert!(lines.next().is_none());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_delivery_is_distinct_from_step_zero() {
        let hits = [[true, false, false, false, false], [false; 5], [false; 5]];
        verify_stop(&hits);
        assert_eq!(selected(&hits, 0), (None, 0));
        assert_eq!(selected(&hits, 1), (Some(0), 0));
    }
    #[test]
    fn joint_step_must_pass_on_the_same_prefix() {
        let mut h = [[true; 5]; 3];
        h[1][0] = false;
        h[2][1] = false;
        assert_eq!(selected(&h, 0), (Some(0), 0));
        assert_eq!(selected(&h, 1), (Some(2), 1));
        assert_eq!(selected(&h, 2), (Some(1), 0));
    }
    #[test]
    #[should_panic(expected = "early stop")]
    fn one_miss_cannot_end_the_search() {
        verify_stop(&[[true; 5], [false; 5]]);
    }
}
