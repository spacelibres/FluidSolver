//! Compare correction traces with independently scored snapshots and the prior worker.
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
    let csv = fs::read_to_string("research/manifests/REPAIR.csv").unwrap();
    let mut table = BTreeMap::new();
    for line in csv.lines().skip(1) {
        let r = line.split(',').collect::<Vec<_>>();
        assert_eq!(r.len(), 34);
        assert!(table.insert((r[1], r[2], r[3]), r).is_none());
    }
    assert_eq!(table.len(), 1216);
    println!(
        "case,n,method,status,pass_1,rel_u,rel_p,physics,steps,initial,final,limit,max_active,proposed,peak_outside,active_trace,residual_trace,wall_s"
    );
    for (&(id, n, name), r) in &table {
        let cap = match name {
            "once" => 1,
            "twice" => 2,
            "four" => 4,
            "repair" | "locked" => 20,
            "phase" | "no-guard" | "select" => 0,
            _ => continue,
        };
        let log = artifact(r, 6, "log");
        let _ = artifact(r, 5, "csv");
        let mut details = ",".repeat(8);
        if cap > 0 {
            let steps = trace(&log);
            assert!(!steps.is_empty() && steps.len() <= cap + 1);
            let old = &table[&(id, n, "phase")];
            let prev = artifact(old, 6, "log");
            let b = prev
                .lines()
                .find_map(|l| l.strip_prefix("balance,"))
                .unwrap()
                .split(',')
                .collect::<Vec<_>>();
            assert_eq!(steps[0][1], b[0]);
            assert_eq!(steps[0][3], b[4]);
            let mut high = 0;
            let mut outside = 0_f64;
            for (i, s) in steps.iter().enumerate() {
                assert_eq!(s.len(), 7);
                assert_eq!(s[0], i.to_string());
                assert_eq!(s[6], b[5]);
                let k = s[1].parse::<usize>().unwrap();
                assert!(k <= 96);
                high = high.max(k);
                if i > 0 {
                    assert_eq!(steps[i - 1][2], s[1]);
                    assert!(value(steps[i - 1][3]) > value(b[5]));
                }
                assert!(value(s[4]) <= value(s[3]));
                assert!(value(s[5]) <= value(b[5]) * 0.01000000001);
                outside = outside.max(value(s[4]));
            }
            let end = steps.last().unwrap();
            let stop = steps.len() - 1;
            let ok = value(end[3]) <= value(end[6]);
            let status = if ok || (stop == cap && cap < 20) {
                "predicted"
            } else if stop == cap {
                "refused-residual"
            } else {
                assert!(end[2].parse::<usize>().unwrap() > 96);
                "refused-rank"
            };
            assert_eq!(r[10], status, "{id} {n} {name}");
            if cap < 20 {
                let parent = &table[&(id, n, "repair")];
                let reference = artifact(parent, 6, "log");
                let path = trace(&reference);
                assert!(path.starts_with(&steps));
                if stop + 1 == path.len() && parent[10] == "predicted" {
                    assert_eq!(r[5], parent[5]);
                }
            }
            if stop == 0 && ok {
                assert_eq!(r[5], old[5]);
            }
            let series = |pos: usize| steps.iter().map(|s| s[pos]).collect::<Vec<_>>().join("|");
            details = format!(
                "{stop},{},{},{},{high},{},{outside:e},{},{}",
                steps[0][3],
                end[3],
                end[6],
                end[2],
                series(1),
                series(3)
            );
        }
        println!(
            "{id},{n},{name},{},{},{},{},{},{details},{}",
            r[10], r[33], r[18], r[21], r[17], r[7]
        );
    }
}
