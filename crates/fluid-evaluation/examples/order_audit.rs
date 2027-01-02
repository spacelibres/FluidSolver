//! Verify logged decisions and outputs independently of the worker.
use fluid_evaluation::{Grid, read_field};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

fn checked(file: &str, sha: &str) -> String {
    let s = fs::read_to_string(file).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(s.as_bytes())), sha);
    s
}
fn f(s: &str) -> f64 {
    let x = s.parse::<f64>().unwrap();
    assert!(x.is_finite());
    x
}
fn join(v: &[usize]) -> String {
    v.iter()
        .map(|x| x.to_string())
        .collect::<Vec<_>>()
        .join("|")
}

struct Past {
    curves: Vec<f64>,
    threshold: f64,
    groups: Vec<(usize, Vec<f64>)>,
}
impl Past {
    fn load(n: usize) -> Self {
        let records = include_str!("../../../research/manifests/PROBE_MEMORY.csv")
            .lines()
            .skip(1)
            .map(|l| l.split(',').collect::<Vec<_>>())
            .filter(|v| v[0] == n.to_string())
            .collect::<Vec<_>>();
        assert_eq!(records.len(), if n == 8 { 8 } else { 9 });
        let groups = records
            .iter()
            .map(|r| (r[1].parse().unwrap(), r[4].split('|').map(f).collect()))
            .collect();
        Self {
            curves: records[0][3].split('|').map(f).collect(),
            threshold: f(records[0][2]),
            groups,
        }
    }
    fn pick(&self, method: &str, left: &BTreeSet<usize>, drop: Option<usize>, rough: f64) -> usize {
        match method {
            "fixed" | "loose" => *left.first().unwrap(),
            "habit" => *left
                .iter()
                .min_by_key(|&&m| {
                    self.groups
                        .iter()
                        .filter(|(group, v)| Some(*group) != drop && v[m - 1] == 0.)
                        .count()
                })
                .unwrap(),
            "trace" => *left
                .iter()
                .min_by(|&&i, &&j| {
                    (self.curves[i - 1] - rough)
                        .abs()
                        .total_cmp(&(self.curves[j - 1] - rough).abs())
                })
                .unwrap(),
            _ => panic!(),
        }
    }
    fn score(&self, method: &str) -> usize {
        let mut cost = 0;
        for (group, weight) in &self.groups {
            let mut left = (1..=weight.len()).collect::<BTreeSet<_>>();
            loop {
                let size = left.iter().map(|&i| weight[i - 1]).sum::<f64>();
                if size == 0. {
                    break;
                }
                let rough = left
                    .iter()
                    .map(|&i| weight[i - 1] * self.curves[i - 1])
                    .sum::<f64>()
                    / size;
                let action = self.pick(method, &left, Some(*group), rough);
                assert!(left.remove(&action));
                cost += 2;
            }
        }
        cost
    }
}
fn main() {
    let csv = fs::read_to_string("research/manifests/PROBE_ORDER.csv").unwrap();
    let mut groups = BTreeMap::new();
    for line in csv.lines().skip(1) {
        let d = line.split(',').collect::<Vec<_>>();
        assert_eq!(d.len(), 34);
        let n = d[2].parse::<usize>().unwrap();
        let methods = groups.entry((d[0], d[1], n)).or_insert_with(BTreeMap::new);
        assert!(methods.insert(d[3], d).is_none());
    }
    assert_eq!(groups.len(), 21);
    let mut seen = BTreeSet::new();
    println!(
        "run,case,n,mode,best,executed,cv_fixed,cv_habit,cv_trace,probes,attempts,retained,residual,quiet_div,velocity_bits_equal,rel_p,pass_1"
    );
    for ((run, case, n), methods) in groups {
        assert_eq!(methods.len(), 20);
        assert!(seen.insert((case, n)));
        assert!(n == 16 || (n == 8 && !matches!(case, "E7" | "F7" | "F8")));
        let root = format!("results/{run}/{n}");
        let grid = Grid::new(n).unwrap();
        let field = |m: &str| {
            read_field(&grid, &checked(&format!("{root}/{m}.csv"), methods[m][5])).unwrap()
        };
        let log = |m: &str| checked(&format!("{root}/{m}.log"), methods[m][6]);
        let old = field("r3-split");
        let past = Past::load(n);
        let [a, b, c] = ["fixed", "habit", "trace"].map(|m| past.score(m));
        let best = if a <= b.min(c) {
            "fixed"
        } else if b <= c {
            "habit"
        } else {
            "trace"
        };
        let equal = |m: &str| {
            log(m)
                .lines()
                .filter(|l| !l.starts_with("wall="))
                .collect::<Vec<_>>()
                .join("\n")
        };
        assert_eq!(equal("select"), equal(best));
        assert_eq!(methods["select"][5], methods[best][5]);
        let expected = match case {
            "E4" | "F5" => "1|2|3",
            "F1" => "3",
            "F2" => "1",
            "F3" => "2|3",
            "F4" | "F9" => "1|3",
            "E6" | "F6" => "",
            "E7" => "1|2|3|4|6",
            "F7" => "7",
            "F8" => "4|6",
            _ => panic!(),
        };
        for mode in ["fixed", "habit", "trace", "select", "loose"] {
            let row = &methods[mode];
            let text = log(mode);
            let policy = text
                .lines()
                .find_map(|s| s.strip_prefix("policy,"))
                .unwrap()
                .split(',')
                .collect::<Vec<_>>();
            let rule = match mode {
                "loose" => "fixed",
                "select" => best,
                _ => mode,
            };
            assert_eq!(&policy[..2], &[best, rule]);
            assert_eq!(
                [2, 3, 4].map(|i| policy[i].parse::<usize>().unwrap()),
                [a, b, c]
            );
            let stop = f(policy[5]);
            assert_eq!(
                stop,
                if mode == "loose" {
                    1e-8
                } else {
                    past.threshold
                }
            );
            let mut remain = (1..n / 2).collect::<BTreeSet<_>>();
            let mut tries = Vec::new();
            let mut hits = Vec::new();
            let mut last = None;
            for note in text.lines().filter_map(|s| s.strip_prefix("attempt,")) {
                if let Some(r) = last {
                    assert!(r > stop);
                }
                let d = note.split(',').collect::<Vec<_>>();
                let i = d[0].parse::<usize>().unwrap();
                assert_eq!(i, past.pick(rule, &remain, None, f(d[1])));
                assert!(remain.remove(&i));
                tries.push(i);
                let keep = f(d[2]) > past.threshold;
                assert_eq!(keep, d[3].parse::<bool>().unwrap());
                if keep {
                    hits.push(i);
                }
                last = Some(f(d[4]));
            }
            let quiet = text
                .lines()
                .find_map(|s| s.strip_prefix("quiet,"))
                .unwrap_or("");
            if expected.is_empty() {
                assert!(tries.is_empty() && f(quiet) <= 1e-12);
            } else {
                assert!(quiet.is_empty() && last.unwrap() <= stop);
            }
            hits.sort_unstable();
            let target = if case == "F9" && mode == "loose" {
                "1"
            } else {
                expected
            };
            assert_eq!(join(&hits), target, "{case} {mode} {n}");
            assert_eq!(row[10], "predicted");
            let prediction = field(mode);
            for (x, y) in prediction.iter().zip(&old) {
                for j in 0..3 {
                    assert_eq!(x[j].to_bits(), y[j].to_bits());
                }
            }
            if mode == "select" {
                assert!(row[33] == "true" && f(row[21]) < 1e-7);
            }
            let residual = last.map(|r| format!("{r:e}")).unwrap_or_default();
            println!(
                "{run},{case},{n},{mode},{best},{rule},{a},{b},{c},{},{},{},{residual},{quiet},true,{},{}",
                2 * tries.len(),
                join(&tries),
                join(&hits),
                row[21],
                row[33]
            );
        }
    }
}
