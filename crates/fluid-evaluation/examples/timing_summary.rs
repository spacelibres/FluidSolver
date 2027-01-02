//! Rebuild development timing summaries from public rows. Reject partial matrices.
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
};
const ORDER: [&str; 6] = ["b1-128", "b1-256", "b2-128", "b2-256", "b2-512", "b3"];
const TIES: [&str; 6] = ["b3", "b1-256", "b1-128", "b2-128", "b2-256", "b2-512"];
const SOURCES: [&str; 2] = ["P2-SIM-039", "P2-SIM-041"];
const SIZES: [&str; 3] = ["4", "8", "16"];
type Cells<'a> = Vec<&'a str>;
fn num(x: &str) -> u64 {
    x.parse().unwrap()
}
fn fields(line: &str) -> Cells<'_> {
    line.split(',').collect()
}
fn stats(rows: &[Cells<'_>]) -> [f64; 3] {
    let mut times: Vec<_> = rows
        .iter()
        .map(|v| num(v[12]) as f64 / num(v[13]) as f64)
        .collect();
    times.sort_by(f64::total_cmp);
    [times[0], times[times.len() / 2], times[times.len() - 1]]
}
fn median_choice(scores: &BTreeMap<&str, [f64; 2]>) -> Option<(&'static str, f64)> {
    TIES.into_iter()
        .filter_map(|c| {
            let &[a, b] = scores.get(c)?;
            Some((c, (a * b).sqrt()))
        })
        .min_by(|x, y| x.1.total_cmp(&y.1))
}
fn main() {
    let what = env::args().nth(1).expect("stats | choices | changes");
    let input = fs::read_to_string("research/manifests/BASELINE_TIMING.csv").unwrap();
    let field = fs::read_to_string("research/manifests/BASELINE_FIELDS.csv").unwrap();
    let controls: BTreeMap<_, _> = field
        .lines()
        .skip(1)
        .map(fields)
        .filter(|r| ORDER.contains(&r[3]))
        .map(|r| (r[0], r))
        .collect();
    assert_eq!(controls.len(), 36);
    let mut batches = BTreeMap::<(&str, &str), Vec<Cells>>::new();
    let mut grouped = BTreeMap::<(&str, &str, &str, &str), Vec<Cells>>::new();
    let mut signatures = BTreeMap::new();
    let mut children = BTreeSet::new();
    for text in input.lines().skip(1) {
        let (id, data) = text.split_once(',').unwrap();
        let v = fields(data);
        assert_eq!(v.len(), 31);
        let case = controls.get(v[30]).unwrap();
        assert_eq!(
            [v[3], v[4], v[2], v[6]],
            [case[1], case[2], case[3], case[4]]
        );
        assert!(SOURCES.contains(&v[3]) && SIZES.contains(&v[4]));
        let (process, round) = (num(v[0]), num(v[1]));
        let (run, limit, points, group) = match v[5] {
            "cold-one" => (51 + round, 72, 1, "single"),
            "cold-full" => (51 + round, 72, num(v[4]).pow(3), "full"),
            "prepare" => (56 + round, 36, num(v[4]).pow(3), "full"),
            "ready-one" => (56 + round, 36, 1, "single"),
            "ready-batch" => (56 + round, 36, 10_000, "batch"),
            "pair-first" | "pair-second" | "grid-first" | "grid-rebuild" => {
                (64, 54, num(v[4]).pow(3), "full")
            }
            _ => panic!("kind"),
        };
        assert!(process > 0 && process <= limit && round > 0);
        assert_eq!(id, format!("P3-SIM-{run:03}"));
        assert_eq!(v[2], ORDER[((round + process - 2) % 6) as usize]);
        assert_eq!(num(v[14]), points);
        assert_eq!(num(v[29]), 32 * points);
        assert!(num(v[13]) > 0 && num(v[12]) > 0 && num(v[26]) > 0);
        assert_eq!(num(v[7]) + num(v[8]) + num(v[9]), num(v[12]));
        if v[5].starts_with("ready-") {
            assert!(num(v[12]) >= 100_000_000);
            assert_eq!(v[11], v[13]);
        } else {
            assert_eq!(v[13], "1");
        }
        if let Some(old) = signatures.insert((v[30], group), v[15]) {
            assert_eq!(old, v[15]);
        }
        assert!(children.insert((id, process, v[5])));
        batches.entry((id, v[0])).or_default().push(v.clone());
        grouped.entry((v[2], v[3], v[4], v[5])).or_default().push(v);
    }
    assert_eq!(children.len(), 1224);
    assert_eq!(batches.len(), 666);
    if what == "changes" {
        println!(
            "config,mode,parent_a,n_a,parent_b,n_b,first_ns,second_ns,total_ns,amortized_ns,peak_bytes"
        );
    }
    for ((id, _), b) in &batches {
        let a = &b[0];
        let kinds = b.iter().map(|r| r[5]).collect::<Vec<_>>();
        match *id {
            "P3-SIM-064" => {
                assert_eq!(b.len(), 2);
                let z = &b[1];
                assert_eq!(a[2], z[2]);
                assert_eq!(a[16], z[16]);
                assert_eq!(a[1], "1");
                let label = if a[5] == "pair-first" {
                    assert_eq!(kinds, ["pair-first", "pair-second"]);
                    assert_eq!([a[3], z[3]], SOURCES);
                    assert_eq!(a[4], z[4]);
                    "switch"
                } else {
                    assert_eq!(kinds, ["grid-first", "grid-rebuild"]);
                    assert_eq!(a[3], z[3]);
                    assert_eq!(num(z[4]), if a[4] == "16" { 4 } else { num(a[4]) * 2 });
                    "resize"
                };
                let total = num(a[16]);
                assert!(total >= num(a[12]) + num(z[12]));
                if what == "changes" {
                    println!(
                        "{},{label},{},{},{},{},{},{},{total},{:.1},{}",
                        a[2],
                        a[3],
                        a[4],
                        z[3],
                        z[4],
                        a[12],
                        z[12],
                        total as f64 / 2.,
                        a[26]
                    );
                }
            }
            _ if num(&id[7..]) <= 56 => {
                assert_eq!(b.len(), 1);
                assert_eq!(a[12], a[16]);
                assert_eq!(
                    a[5],
                    if num(a[0]) <= 36 {
                        "cold-one"
                    } else {
                        "cold-full"
                    }
                );
            }
            _ => {
                assert_eq!(kinds, ["prepare", "ready-one", "ready-batch"]);
                assert!(b.iter().all(|x| x[30] == a[30]));
            }
        }
    }
    if what == "stats" {
        println!(
            "config,parent,n,kind,status,rounds,points_per_call,all_calls,min_ns_per_call,median_ns_per_call,max_ns_per_call,peak_bytes"
        );
    }
    for &c in &ORDER {
        for &n in &SIZES {
            for &s in &SOURCES {
                for (k, count) in [
                    ("cold-one", 5),
                    ("cold-full", 5),
                    ("prepare", 7),
                    ("ready-one", 7),
                    ("ready-batch", 7),
                    ("grid-first", 1),
                    ("grid-rebuild", 1),
                    (
                        if s == SOURCES[0] {
                            "pair-first"
                        } else {
                            "pair-second"
                        },
                        1,
                    ),
                ] {
                    let b = &grouped[&(c, s, n, k)];
                    assert_eq!(
                        b.iter().map(|v| num(v[1])).collect::<Vec<_>>(),
                        (1..=count).collect::<Vec<_>>()
                    );
                    if what != "stats" || count == 1 {
                        continue;
                    }
                    let [lo, mid, hi] = stats(b);
                    let calls = b.iter().map(|x| num(x[13])).sum::<u64>();
                    let peak = b.iter().map(|x| num(x[26])).max().unwrap();
                    println!(
                        "{c},{s},{n},{k},{},{count},{},{calls},{lo:.6},{mid:.6},{hi:.6},{peak}",
                        b[0][6], b[0][14]
                    );
                }
            }
        }
    }
    if what == "choices" {
        println!("n,limit_percent,eligible,selected,median_039_ns,median_041_ns,geometric_mean_ns");
        for n in SIZES {
            for (j, level) in [10, 5, 1].into_iter().enumerate() {
                let mut scores = BTreeMap::new();
                for c in ORDER {
                    let pair = SOURCES.map(|s| &grouped[&(c, s, n, "cold-full")]);
                    let good = pair.iter().all(|b| {
                        let row = &controls[b[0][30]];
                        let valid = match c {
                            "b3" => row[4] == "structural",
                            _ => row[4] == "steady",
                        };
                        valid && row[23 + j] == "True"
                    });
                    if good {
                        scores.insert(c, pair.map(|b| stats(b)[1]));
                    }
                }
                if let Some((choice, time)) = median_choice(&scores) {
                    let eligible = scores.keys().copied().collect::<Vec<_>>().join("|");
                    let [a, b] = scores[choice];
                    println!("{n},{level},{eligible},{choice},{a},{b},{time:.6}");
                } else {
                    println!("{n},{level},,none,,,");
                }
            }
        }
    }
    assert!(matches!(what.as_str(), "stats" | "choices" | "changes"));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ratios_consider_both_cases_and_break_ties_in_protocol_order() {
        assert_eq!(median_choice(&BTreeMap::new()), None);
        let mut scores =
            BTreeMap::from([("b3", [2., 8.]), ("b1-128", [4., 4.]), ("b1-256", [4., 4.])]);
        assert_eq!(median_choice(&scores), Some(("b3", 4.)));
        scores.insert("b3", [1., 25.]);
        assert_eq!(median_choice(&scores), Some(("b1-256", 4.)));
    }
}
