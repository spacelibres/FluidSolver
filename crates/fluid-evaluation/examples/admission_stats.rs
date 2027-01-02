//! Verify the public timing archive without access to local fields.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, env, fs};

const CONFIG: [&str; 6] = ["admit", "flood", "defer", "instant", "locked", "repair"];
fn file(name: &str) -> String {
    fs::read_to_string(format!("research/manifests/{name}"))
        .unwrap()
        .replace("\r\n", "\n")
}
fn hash(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}
fn int(x: &str) -> u64 {
    x.parse().unwrap()
}
fn seconds(x: &str) -> f64 {
    let v: f64 = x.parse().unwrap();
    assert!(v.is_finite() && v >= 0.);
    v
}
#[derive(Debug)]
struct Timing<'a> {
    round: usize,
    status: &'a str,
    pass: bool,
    ns: u64,
    calls: u64,
    check: u64,
    checks: u64,
    peak: u64,
}
type Key<'a> = (&'a str, usize, &'a str, &'a str);
type Table<'a> = BTreeMap<Key<'a>, Vec<Timing<'a>>>;

fn verify<'a>(raw: &'a str) -> Table<'a> {
    let pin = file("P5_SIM_18.json");
    let frozen: Value = serde_json::from_str(&pin).unwrap();
    let digest = hash(&pin);
    assert_eq!(
        digest,
        "54534473df83eab71403a843b869fcd538e04ad803beaf77b15fd2bf6b08416c"
    );
    let mut ledger = BTreeMap::new();
    for line in fs::read_to_string("research/EXPERIMENTS.jsonl")
        .unwrap()
        .lines()
        .filter(|x| x.contains("admission-meter"))
    {
        let r: Value = serde_json::from_str(line).unwrap();
        if r["freeze_sha256"] != digest {
            continue;
        }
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
    assert_eq!(ledger.len(), 52);
    let inputs = [file("ADMISSION.csv"), file("CHAIN.csv")];
    let mut base = BTreeMap::new();
    for (source, group) in inputs.iter().zip(["ADMISSION", "CHAIN"]) {
        let path = format!("research/manifests/{group}.csv");
        let locked = frozen["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["path"] == path)
            .unwrap();
        assert_eq!(hash(source), locked["sha256_lf"]);
        for line in source.lines().skip(1) {
            let q: Vec<_> = line.split(',').collect();
            if !q[1].starts_with(['O', 'W']) || !CONFIG.contains(&q[3]) {
                continue;
            }
            assert!(
                base.insert((q[1], q[2], q[3]), (q[0], q[10], q[33] == "true"))
                    .is_none()
            );
        }
    }
    assert_eq!(base.len(), 288);
    let mut lines = raw.lines();
    let header = lines.next().unwrap().strip_prefix("run,").unwrap();
    let mut table = Table::new();
    let mut signatures = BTreeMap::new();
    for seq in 0..52 {
        let id = format!("P5-SIM-{}", 411 + seq);
        let r = &ledger[&id];
        let block = seq % 4;
        let (phase, round, count) = match seq {
            0..20 => ("cold", 1 + seq / 4, 144),
            20..24 => ("change", 1, 72),
            _ => ("warm", 1 + (seq - 24) / 4, 72),
        };
        assert_eq!(r["case"], format!("{phase}-{round}-{block}"));
        let mut payload = format!("{header}\n");
        for job in 0..count {
            let j = match phase {
                "change" if job < 36 => (job / 6 / 2) * 4 + job / 6 % 2,
                "change" => (job / 6 - 6) * 2,
                _ => job / 6 % 12,
            };
            let mut shared = None;
            let mut elapsed = 0;
            let mut part = 0;
            loop {
                let (kind, i) = match (phase, part) {
                    ("cold", 0) if job < 72 => ("cold-one", j),
                    ("cold", 0) => ("cold-full", j),
                    ("change", 0) if job < 36 => ("pair-first", j),
                    ("change", 1) if job < 36 => ("pair-second", j + 2),
                    ("change", 0) => ("grid-first", j),
                    ("change", 1) => ("grid-rebuild", j + 1),
                    ("warm", 0) => ("prepare", j),
                    ("warm", 1) => ("ready-one", j),
                    ("warm", 2) => ("ready-batch", j),
                    _ => panic!("extra row"),
                };
                let (run, line) = lines.next().unwrap().split_once(',').unwrap();
                assert_eq!(run, id);
                payload.push_str(line);
                payload.push('\n');
                let q: Vec<_> = line.split(',').collect();
                assert_eq!(q.len(), 32);
                let n = if i % 2 == 0 { 8usize } else { 16 };
                let name = format!(
                    "{}{}",
                    if block < 2 { "O" } else { "W" },
                    (block % 2) * 6 + i / 2
                );
                let config = CONFIG[(j + job % 6 + round - 1) % 6];
                assert_eq!(int(q[0]), job as u64 + 1);
                assert_eq!(int(q[1]), round as u64);
                assert_eq!(q[2], config);
                assert_eq!(q[3], name);
                assert_eq!(q[4], n.to_string());
                assert_eq!(q[5], kind);
                let (src, status, pass) = base[&(q[3], q[4], config)];
                assert_eq!(
                    (q[30], q[6], q[31]),
                    (src, status, if pass { "true" } else { "false" })
                );
                let refused = status.starts_with("refused-");
                let points = if refused {
                    0
                } else {
                    match kind {
                        "cold-one" | "ready-one" => 1,
                        "ready-batch" => 10000,
                        _ => n.pow(3),
                    }
                };
                assert_eq!(int(q[14]), points as u64);
                assert_eq!(int(q[29]), points as u64 * 32);
                if !refused {
                    let kind_group = match kind {
                        "cold-one" | "ready-one" => "one",
                        "ready-batch" => "batch",
                        _ => "field",
                    };
                    let key = (q[3], n, config, kind_group);
                    assert_eq!(*signatures.entry(key).or_insert(q[15]), q[15]);
                }
                if refused {
                    assert_eq!((q[9], q[10], q[11], q[15]), ("0", "0", "0", "0"));
                }
                let (ns, calls, checks) = (int(q[12]), int(q[13]), int(q[11]));
                assert_eq!(ns, int(q[7]) + int(q[8]) + int(q[9]));
                assert!(
                    ns > 0
                        && calls > 0
                        && int(q[26]) <= 5 * 1024 * 1024 * 1024
                        && seconds(q[24]) <= 180.
                );
                if kind.starts_with("ready-") {
                    assert!(ns >= 100_000_000 && checks == calls);
                } else {
                    assert_eq!(calls, 1);
                    assert_eq!(checks, if refused || kind == "prepare" { 0 } else { 64 });
                }
                match shared.as_deref() {
                    Some(v) => assert_eq!(v, &q[16..27]),
                    None => shared = Some(q[16..27].to_vec()),
                }
                elapsed += ns;
                table
                    .entry((q[3], n, config, kind))
                    .or_default()
                    .push(Timing {
                        round,
                        status: q[6],
                        pass,
                        ns,
                        calls,
                        check: int(q[10]),
                        checks,
                        peak: int(q[26]),
                    });
                part += 1;
                if phase == "cold" || phase == "change" && part == 2 {
                    if phase == "cold" {
                        assert_eq!(int(q[16]), elapsed);
                    }
                    assert!(int(q[16]) >= elapsed);
                    break;
                }
                if phase == "warm" && (refused || part == 3) {
                    break;
                }
            }
        }
        assert_eq!(r["stdout_sha256"], hash(&payload));
        assert_eq!(r["rows"], payload.lines().count() - 1);
    }
    assert!(lines.next().is_none());
    table
}

fn stats(table: &Table<'_>) {
    println!(
        "source,n,method,kind,status,pass_1,repeats,min_ns,median_ns,max_ns,calls,check_per_call_ns,peak_bytes"
    );
    for ((case, n, method, kind), samples) in table {
        let expected = match *kind {
            "cold-one" | "cold-full" => 5,
            "prepare" | "ready-one" | "ready-batch" => 7,
            _ => 1,
        };
        assert_eq!(samples.len(), expected);
        let mut times = vec![];
        let (mut peak, mut checks, mut overhead, mut calls) = (0, 0, 0, 0);
        for (i, s) in samples.iter().enumerate() {
            assert_eq!(s.round, i + 1);
            peak = peak.max(s.peak);
            checks += s.checks;
            calls += s.calls;
            overhead += s.check;
            times.push(s.ns as f64 / s.calls as f64);
        }
        times.sort_by(f64::total_cmp);
        let cost = if checks > 0 {
            format!("{:.6}", overhead as f64 / checks as f64)
        } else {
            String::new()
        };
        println!(
            "{case},{n},{method},{kind},{},{},{expected},{:.6},{:.6},{:.6},{calls},{cost},{peak}",
            samples[0].status,
            samples[0].pass,
            times[0],
            times[expected / 2],
            times[expected - 1]
        );
    }
}

fn direction(reference: &[u64], candidate: &[u64]) -> &'static str {
    // Exact comparisons avoid rounding a tie into a claimed improvement.
    assert_eq!((reference.len(), candidate.len()), (5, 5));
    let mut pairs = reference.iter().zip(candidate);
    if pairs
        .clone()
        .all(|(&a, &b)| 20 * u128::from(b) > 21 * u128::from(a))
    {
        "admit"
    } else if pairs.all(|(&a, &b)| 20 * u128::from(a) > 21 * u128::from(b)) {
        "alternative"
    } else {
        "unresolved"
    }
}

fn budgets(table: &Table<'_>) {
    println!(
        "source,n,method,status,pass_1,within_5,every_round,ratio_1,ratio_2,ratio_3,ratio_4,ratio_5,min_ratio,median_ratio,max_ratio,faster"
    );
    for (&(case, n, method, kind), rows) in table {
        if kind != "cold-full" {
            continue;
        }
        let control = &table[&(case, n, "admit", kind)];
        assert_eq!((rows.len(), control.len()), (5, 5));
        let mut within = 0;
        let mut ratios = vec![];
        let mut x = vec![];
        let mut y = vec![];
        for (a, b) in control.iter().zip(rows) {
            assert_eq!(a.round, b.round);
            assert!(a.pass);
            if !b.pass {
                continue;
            }
            within += usize::from(b.ns <= a.ns);
            ratios.push(b.ns as f64 / a.ns as f64);
            x.push(a.ns);
            y.push(b.ns);
        }
        let details = if rows[0].pass {
            let rounds = ratios
                .iter()
                .map(|x| format!("{x:.12}"))
                .collect::<Vec<_>>()
                .join(",");
            ratios.sort_by(f64::total_cmp);
            let label = if method == "admit" {
                "reference"
            } else {
                direction(&x, &y)
            };
            format!(
                "{rounds},{:.12},{:.12},{:.12},{label}",
                ratios[0], ratios[2], ratios[4]
            )
        } else {
            assert!(ratios.is_empty());
            ",,,,,,,,ineligible".into()
        };
        println!(
            "{case},{n},{method},{},{},{within},{},{details}",
            rows[0].status,
            rows[0].pass,
            within == 5
        );
    }
}

fn changes(raw: &str) {
    println!(
        "run,process,kind,method,source_a,n_a,source_b,n_b,both_pass,first_ns,second_ns,total_ns,mean_ns"
    );
    let mut rows = raw
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect::<Vec<_>>())
        .filter(|q| q[6].starts_with("pair-") || q[6].starts_with("grid-"));
    while let Some(a) = rows.next() {
        let b = rows.next().unwrap();
        assert_eq!(a[..4], b[..4]);
        let pass = a[32] == "true" && b[32] == "true";
        println!(
            "{},{},{},{},{},{},{},{},{pass},{},{},{},{:.1}",
            a[0],
            a[1],
            a[6].split_once('-').unwrap().0,
            a[3],
            a[4],
            a[5],
            b[4],
            b[5],
            a[13],
            b[13],
            a[17],
            int(a[17]) as f64 / 2.
        );
    }
}

// Post-hoc sensitivity only: account for recorded loading, startup and wire costs.
// Exclude the limiter wall reading, which includes polling and overlaps the components.
fn sensitivity(raw: &str) {
    let mut rows = BTreeMap::new();
    for line in raw.lines().skip(1) {
        let r: Vec<_> = line.split(',').collect();
        if r[6] != "cold-full" {
            continue;
        }
        let ns = int(r[13]);
        let extra = r[19..25].iter().map(|s| int(s)).sum::<u64>();
        let data = rows
            .entry((r[4], r[5], r[3]))
            .or_insert((r[32], Vec::new(), Vec::new()));
        assert_eq!(r[32], data.0);
        assert_eq!(int(r[2]), data.1.len() as u64 + 1);
        data.1.push(ns);
        data.2.push(ns + extra);
    }
    assert_eq!(rows.len(), 288);
    println!("source,n,method,solve_region,with_io,median_with_io_ns");
    for (&(case, n, method), (pass, times, combined)) in &rows {
        let (_, a, b) = &rows[&(case, n, "admit")];
        let mut sorted = combined.clone();
        sorted.sort_unstable();
        let (first, second) = match (method, *pass) {
            ("admit", _) => ("reference", "reference"),
            (_, "false") => ("ineligible", "ineligible"),
            _ => (direction(a, times), direction(b, combined)),
        };
        println!("{case},{n},{method},{first},{second},{}", sorted[2]);
    }
}

fn costs(raw: &str) {
    // Process-level quantities appear on every emitted row. Count them once.
    let mut summary = BTreeMap::<(&str, &str), Vec<f64>>::new();
    let mut seen = std::collections::BTreeSet::new();
    for line in raw.lines().skip(1) {
        let r: Vec<_> = line.split(',').collect();
        let first = seen.insert((r[0], r[1]));
        for (label, i) in [
            ("startup_ns", 19),
            ("input_file_ns", 20),
            ("receive_ns", 21),
            ("parse_ns", 22),
            ("serialize_ns", 23),
            ("send_ns", 24),
            ("wrapper_wall_s", 25),
            ("cpu_s", 26),
            ("peak_bytes", 27),
            ("empty_ns", 18),
            ("reference_ns", 28),
            ("assessment_ns", 29),
            ("matched_bytes", 30),
        ] {
            let process = i < 28;
            if !process || first {
                summary
                    .entry((if process { "process" } else { "record" }, label))
                    .or_default()
                    .push(seconds(r[i]));
            }
        }
        if r[32] == "true" && r[6] == "cold-full" {
            summary
                .entry(("delivered", "cold_check_ns"))
                .or_default()
                .push(seconds(r[11]) / seconds(r[12]));
        }
        if r[6] == "cold-full" {
            summary
                .entry((
                    if r[32] == "true" {
                        "delivered"
                    } else {
                        "refused"
                    },
                    "cold_full_ns",
                ))
                .or_default()
                .push(seconds(r[13]));
        }
    }
    assert_eq!(seen.len(), 5184);
    println!("basis,quantity,count,min,median,max,total");
    for ((basis, name), mut v) in summary {
        v.sort_by(f64::total_cmp);
        let n = v.len();
        let median = (v[n / 2] + v[(n - 1) / 2]) / 2.;
        println!(
            "{basis},{name},{n},{},{median},{},{:.9}",
            v[0],
            v[n - 1],
            v.iter().sum::<f64>()
        );
    }
}

fn main() {
    let raw = file("ADMISSION_TIME_RUNS.csv");
    let table = verify(&raw);
    match env::args().nth(1).as_deref() {
        Some("stats") => stats(&table),
        Some("budgets") => budgets(&table),
        Some("changes") => changes(&raw),
        Some("costs") => costs(&raw),
        Some("sensitivity") => sensitivity(&raw),
        _ => panic!("stats | budgets | changes | costs | sensitivity"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_tie_or_one_slow_round_defeats_a_uniform_speedup() {
        assert_eq!(direction(&[100; 5], &[105; 5]), "unresolved");
        assert_eq!(direction(&[105; 5], &[100; 5]), "unresolved");
        assert_eq!(direction(&[100; 5], &[106; 5]), "admit");
        assert_eq!(direction(&[106; 5], &[100; 5]), "alternative");
        assert_eq!(
            direction(&[100; 5], &[107, 108, 99, 115, 117]),
            "unresolved"
        );
    }
}
