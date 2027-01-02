//! Verify every logged expansion decision against full residuals and controls.
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs};
type Row<'a> = Vec<&'a str>;
fn artifact(row: &Row<'_>, col: usize, ext: &str) -> String {
    let data =
        fs::read_to_string(format!("results/{}/{}/{}.{ext}", row[0], row[2], row[3])).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(data.as_bytes())), row[col]);
    data
}
fn trace(log: &str) -> Vec<Vec<&str>> {
    log.lines()
        .filter_map(|s| s.strip_prefix("repair,"))
        .map(|s| s.split(',').collect())
        .collect()
}
fn value(s: &str) -> f64 {
    let v = s.parse::<f64>().unwrap();
    assert!(v.is_finite() && v >= 0.);
    v
}
fn main() {
    let chain = std::env::args().nth(1).as_deref() == Some("chain");
    let name = if chain { "CHAIN" } else { "ADMISSION" };
    let csv = fs::read_to_string(format!("research/manifests/{name}.csv")).unwrap();
    let mut table = BTreeMap::new();
    for line in csv.lines().skip(1) {
        let r = line.split(',').collect::<Vec<_>>();
        assert_eq!(r.len(), 34);
        assert!(table.insert((r[1], r[2], r[3]), r).is_none());
    }
    assert_eq!(table.len(), if chain { 240 } else { 1344 });
    println!(
        "case,n,method,status,pass_1,rel_u,rel_p,physics,steps,initial,final,limit,max_active,expansions,last_width,proposal,decisions,inside,missing,wall_s{}",
        if chain { ",added" } else { "" }
    );
    for (&(id, n, name), r) in &table {
        let adaptive = matches!(
            name,
            "single-admit" | "admit" | "instant" | "defer" | "flood"
        );
        if !adaptive && !matches!(name, "once" | "four" | "repair" | "locked" | "phase") {
            continue;
        }
        let log = artifact(r, 6, "log");
        let _ = artifact(r, 5, "csv");
        let mut details = ",".repeat(10);
        if name != "phase" {
            let steps = trace(&log);
            let b = artifact(&table[&(id, n, "phase")], 6, "log");
            let original = b
                .lines()
                .find_map(|l| l.strip_prefix("balance,"))
                .unwrap()
                .split(',')
                .collect::<Vec<_>>();
            assert_eq!(steps[0][3], original[4]);
            let screens = log
                .lines()
                .filter_map(|l| l.strip_prefix("screen,"))
                .map(|s| s.split(',').collect::<Vec<_>>())
                .collect::<Vec<_>>();
            let mut allowed = steps[0][1].parse::<usize>().unwrap();
            let mut highest = 0;
            let mut proposal = allowed;
            let mut decisions = vec![];
            let limit = match name {
                "once" => 1,
                "four" => 4,
                _ => 20,
            };
            let stop = steps.len() - 1;
            assert!(stop <= limit);
            let mut expected = "predicted";
            let mut calls = 0;
            for (i, s) in steps.iter().enumerate() {
                assert_eq!(s.len(), 7);
                assert_eq!(s[0], i.to_string());
                let active = s[1].parse::<usize>().unwrap();
                highest = highest.max(active);
                assert!(active <= 96 && (!adaptive || active <= allowed));
                let tol = value(s[6]);
                let error = value(s[3]);
                assert_eq!(s[6], original[5]);
                assert!(value(s[4]) <= error && value(s[5]) <= 0.01000000001 * tol);
                if error <= tol || i == limit {
                    assert_eq!(stop, i);
                    if error > tol && limit == 20 {
                        expected = "refused-residual";
                    }
                    break;
                }
                let overflow = if adaptive {
                    let record = &screens[i];
                    calls += 1;
                    assert_eq!(record.len(), 4);
                    let (inside, missing) = (value(record[0]), value(record[1]));
                    assert_eq!(inside.max(missing).max(value(s[4])), error);
                    assert_eq!(allowed, record[2].parse::<usize>().unwrap());
                    proposal = record[3].parse::<usize>().unwrap();
                    assert!(proposal >= allowed && proposal.is_multiple_of(2));
                    let grow = !(name == "single-admit" && !decisions.is_empty())
                        && missing > tol
                        && match name {
                            "instant" => true,
                            "defer" => inside <= tol,
                            _ => missing > inside,
                        };
                    assert_eq!(grow, proposal > allowed);
                    if grow && proposal <= 96 {
                        decisions.push(i.to_string());
                    }
                    if proposal <= 96 {
                        allowed = proposal;
                    }
                    proposal > 96
                } else {
                    s[2].parse::<usize>().unwrap() > 96
                };
                if overflow {
                    expected = "refused-rank";
                    assert_eq!(i, stop);
                    break;
                }
                assert!(i < stop);
            }
            assert_eq!(r[10], expected, "{id} {n} {name}");
            assert_eq!(calls, screens.len());
            let ext = if adaptive {
                if decisions.is_empty() && r[10] == "predicted" {
                    let locked = &table[&(id, n, "locked")];
                    assert_eq!(r[5], locked[5]);
                }
                let history = |j: usize| screens.iter().map(|s| s[j]).collect::<Vec<_>>().join("|");
                format!(
                    "{},{allowed},{proposal},{},{},{}",
                    decisions.len(),
                    decisions.join("|"),
                    history(0),
                    history(1)
                )
            } else {
                ",,,,,".to_string()
            };
            details = format!(
                "{stop},{},{},{},{highest},{ext}",
                steps[0][3], steps[stop][3], steps[0][6]
            );
        }
        let suffix = if chain {
            let mut keys = std::collections::BTreeSet::new();
            let mut entries = vec![];
            let mut step = 0;
            let mut needed = 0;
            for line in log.lines() {
                if let Some(row) = line.strip_prefix("repair,") {
                    step = row.split(',').next().unwrap().parse::<usize>().unwrap();
                }
                if let Some(row) = line.strip_prefix("screen,") {
                    let widths = row
                        .split(',')
                        .skip(2)
                        .map(|x| x.parse::<usize>().unwrap())
                        .collect::<Vec<_>>();
                    if widths[1] <= 96 {
                        needed += widths[1] - widths[0];
                    }
                }
                if let Some(row) = line.strip_prefix("added,") {
                    let v: [i32; 3] = row
                        .split(',')
                        .map(|x| x.parse().unwrap())
                        .collect::<Vec<_>>()
                        .try_into()
                        .unwrap();
                    assert!(keys.insert((step, v)));
                    entries.push(format!("{step}:{}", row.replace(',', "/")));
                }
            }
            assert_eq!(keys.len(), needed);
            for &(i, k) in &keys {
                assert!(keys.contains(&(i, k.map(|x| -x))));
            }
            format!(",{}", entries.join("|"))
        } else {
            String::new()
        };
        println!(
            "{id},{n},{name},{},{},{},{},{},{details},{}{suffix}",
            r[10], r[33], r[18], r[21], r[17], r[7]
        );
    }
}
