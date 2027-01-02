//! Audit paired single-input direction choices and paired field accuracy.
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

fn centered(mut v: Vec<f64>) -> Vec<f64> {
    let avg = v.iter().sum::<f64>() / v.len() as f64;
    v.iter_mut().for_each(|x| *x -= avg);
    v
}

type Direction = [i32; 3];
fn num(x: &str) -> f64 {
    let y = x.parse::<f64>().unwrap();
    assert!(y.is_finite());
    y
}

fn force(r: &Record<'_>, n: usize) -> Vec<[f64; 3]> {
    let data = fs::read_to_string(format!("results/{}/{n}/force.csv", r[0])).unwrap();
    assert_eq!(format!("{:x}", Sha256::digest(data.as_bytes())), r[4]);
    let mut v = vec![];
    for (i, l) in data.lines().skip(1).enumerate() {
        let f = l.split(',').collect::<Vec<_>>();
        assert_eq!(f.len(), 7);
        assert_eq!(
            [0, 1, 2, 3].map(|a| f[a].parse::<usize>().unwrap()),
            [n, i % n, i / n % n, i / n / n]
        );
        v.push([4, 5, 6].map(|j| num(f[j])));
    }
    assert_eq!(v.len(), n.pow(3));
    v
}

#[derive(Default)]
struct Choice {
    proposed: usize,
    accepted: usize,
    hits: usize,
    rho: f64,
    change: f64,
    step: f64,
}
fn inspect(r: &Record<'_>, n: usize, targets: &[Direction], z: usize) -> Choice {
    if matches!(r[3], "b2-512" | "project" | "admit") {
        return Choice::default();
    }
    let s = artifact(r, 6, "log");
    let meta: Vec<_> = s.lines().filter(|l| l.starts_with("identify,")).collect();
    assert_eq!(meta.len(), 1);
    let meta: Vec<_> = meta[0].split(',').collect();
    assert_eq!(meta.len(), 7);
    assert_eq!(meta[1].parse::<usize>().unwrap(), z);
    let scale = force(r, n)
        .into_iter()
        .flatten()
        .map(f64::abs)
        .fold(0., f64::max);
    let unit = scale * f64::EPSILON;
    assert_eq!(num(meta[6]), unit);
    let step = num(meta[2]);
    if r[3] == "unsteady" {
        assert_eq!(step, 0.);
    } else {
        assert!(step >= 512. * unit && step <= 1024. * unit);
    }
    let mut modes = vec![];
    let mut hits = 0;
    let mut keys = std::collections::BTreeSet::new();
    let mut taken = 0;
    for l in s.lines().filter(|l| l.starts_with("candidate,")) {
        let f: Vec<_> = l.split(',').collect();
        assert_eq!(f.len(), 7);
        let key = [1, 2, 3].map(|j| f[j].parse::<i32>().unwrap());
        assert_eq!(key[z], 0);
        assert!(key > key.map(|v| -v));
        assert!((0..3).any(|i| i != z && key[i] % 2 == 0));
        assert!(key.iter().all(|v| v.unsigned_abs() < (n / 2) as u32));
        let peak = num(f[4]).hypot(num(f[5]));
        assert!(peak > 2. * unit);
        if let Some(last) = modes.last() {
            assert!(last >= &peak);
        }
        if f[6].parse::<bool>().unwrap() {
            assert_eq!(taken, modes.len());
            taken += 1;
            assert!(keys.insert(key));
            if targets.iter().any(|d| key == *d || key == d.map(|x| -x)) {
                hits += 1;
            }
        }
        modes.push(peak);
    }
    let expected = match r[3] {
        "no-side" => 0,
        "crowd" | "sum-all" | "one-lift" | "coupled" | "apart" | "sideband" | "retain"
        | "deduct" | "raw-normal" | "always-both" => modes.len(),
        _ => usize::from(!modes.is_empty() && (modes.len() == 1 || modes[1] <= 0.35 * modes[0])),
    };
    assert_eq!(taken, expected);
    assert_eq!(meta[4].parse::<usize>().unwrap(), modes.len());
    assert_eq!(meta[5].parse::<usize>().unwrap(), taken);
    let repair: Vec<_> = s.lines().filter(|l| l.starts_with("repair,")).collect();
    assert_eq!(repair.len(), 1);
    assert_eq!(
        repair[0]
            .split(',')
            .nth(2)
            .unwrap()
            .parse::<usize>()
            .unwrap(),
        4 + 2 * taken
    );
    let mut rho = 0.;
    let mut change = 0.;
    let steps = match r[3] {
        "sum-all" => Some(0),
        "one-lift" => Some(1),
        "apart" | "coupled" | "sideband" | "retain" | "deduct" | "raw-normal" | "always-both" => {
            Some(6)
        }
        _ => None,
    };
    let logs: Vec<_> = s
        .lines()
        .filter_map(|row| row.strip_prefix("coupling,"))
        .collect();
    assert_eq!(steps.is_some() as usize, logs.len());
    if let Some(rounds) = steps {
        let v: Vec<_> = logs[0].split(',').collect();
        assert_eq!(v[0].parse::<usize>().unwrap(), rounds);
        rho = num(v[1]);
        change = num(v[2]) / unit;
        assert!(rho >= 0. && change >= 0. && num(v[3]) > 0.);
    }
    Choice {
        proposed: modes.len(),
        accepted: taken,
        hits,
        rho,
        change,
        step,
    }
}

#[path = "identification_audit/signal.rs"]
mod signal;
use signal::Signal;

fn component(signal: &Signal, n: usize, delta: &[[f64; 3]]) -> f64 {
    let k = signal.d.map(|v| TAU * f64::from(v));
    let expected = signal.height / (0.05 * k.iter().map(|v| v * v).sum::<f64>().sqrt());
    let mut x = 0.;
    let mut y = 0.;
    for (i, row) in delta.iter().enumerate() {
        let coord = [i % n, i / n % n, i / n / n];
        let phase = signal.phase
            + (0..3)
                .map(|j| k[j] * (coord[j] as f64 + 0.5) / n as f64)
                .sum::<f64>();
        x += row[signal.z] * phase.sin();
        y += row[signal.z] * phase.cos();
    }
    let scale = 2. / n.pow(3) as f64;
    (x * scale - expected).hypot(y * scale) / expected.abs()
}

fn validate(inputs: [&Record<'_>; 2], n: usize, signals: &[Signal], truth: &[[f64; 4]]) {
    let grid = Grid::new(n).unwrap();
    let [a, b] = inputs.map(|r| {
        read_field(
            &grid,
            &fs::read_to_string(format!("results/{}/{n}/reference.csv", r[0])).unwrap(),
        )
        .unwrap()
    });
    let [fa, fb] = inputs.map(|r| force(r, n));
    for (i, (v, t)) in b.iter().zip(truth).enumerate() {
        let coord = [i % n, i / n % n, i / n / n];
        let mut total = [0.; 3];
        let mut envelope = 0.;
        for s in signals {
            let k = s.d.map(|v| TAU * f64::from(v));
            let length = k.iter().map(|v| v * v).sum::<f64>().sqrt();
            let phase = s.phase
                + (0..3)
                    .map(|j| k[j] * (coord[j] as f64 + 0.5) / n as f64)
                    .sum::<f64>();
            envelope += s.height.abs() * length;
            if s.pressure {
                for j in 0..3 {
                    total[j] += k[j] * s.height * (phase + k[j] / (2. * n as f64)).cos();
                }
            }
            if s.side {
                let adv = (0..3)
                    .filter(|j| *j != s.z)
                    .map(|j| {
                        let stride = [1, n, n * n][j];
                        let back = if coord[j] == 0 {
                            i + (n - 1) * stride
                        } else {
                            i - stride
                        };
                        k[j] * (a[i][j] + a[back][j]) / (2. * (TAU / (2. * n as f64)).cos())
                    })
                    .sum::<f64>();
                total[s.z] +=
                    s.height * (length * phase.sin() + adv * phase.cos() / (0.05 * length));
            }
        }
        let check = |left: f64, right: f64, want: f64| {
            assert!(
                (right - left - want).abs() <= 3. * f64::EPSILON * left.abs() + 1e-13 * envelope
            )
        };
        for j in 0..4 {
            check(a[i][j], v[j], t[j]);
        }
        for (j, x) in total.into_iter().enumerate() {
            check(fa[i][j], fb[i][j], x);
        }
    }
}
fn pairs(log: &str, prefix: &str) -> BTreeMap<Direction, [f64; 2]> {
    let mut map = BTreeMap::new();
    for line in log.lines().filter_map(|s| s.strip_prefix(prefix)) {
        let parts: Vec<_> = line.split(',').collect();
        let key = [0, 1, 2].map(|j| parts[j].parse::<i32>().unwrap());
        assert!(key > key.map(|x| -x));
        assert!(map.insert(key, [num(parts[3]), num(parts[4])]).is_none());
    }
    map
}

fn prediction(parent: &Record<'_>, trial: &Record<'_>, targets: &[Direction], n: usize) -> String {
    let log = artifact(trial, 6, "log");
    let pred = pairs(&log, "predict,");
    let meta: Vec<_> = log
        .lines()
        .find_map(|l| l.strip_prefix("sideband,"))
        .unwrap()
        .split(',')
        .collect();
    let unit = force(trial, n)
        .into_iter()
        .flatten()
        .map(f64::abs)
        .fold(0., f64::max)
        * f64::EPSILON;
    let votes = pred.values().filter(|v| v[0].hypot(v[1]) > unit).count();
    assert_eq!(votes, meta[0].parse::<usize>().unwrap());
    let active = votes >= 2 || trial[3] == "always-both";
    assert_eq!(
        meta[1].parse::<bool>().unwrap(),
        active && trial[3] != "deduct"
    );
    assert_eq!(
        meta[2].parse::<bool>().unwrap(),
        active && trial[3] != "retain"
    );
    if !active {
        assert_eq!(trial[5], parent[5]);
    }
    let mut residuals = Vec::new();
    for (q, [x, y]) in pairs(&artifact(parent, 6, "log"), "candidate,") {
        if targets.iter().any(|d| q == *d || q == d.map(|v| -v)) {
            continue;
        }
        let [a, b] = pred.get(&q).copied().unwrap_or_default();
        let rel = (x - a).hypot(y - b) / x.hypot(y);
        let [i, j, k] = q;
        residuals.push(format!("{i}/{j}/{k}:{x:e}:{y:e}:{a:e}:{b:e}:{rel:e}"));
    }
    format!("{votes},{active},{}", residuals.join("|"))
}

fn main() {
    let study = match std::env::args().nth(1).as_deref() {
        None => false,
        Some("sideband") => true,
        _ => panic!("batch"),
    };
    let file = if study { "SIDEBAND" } else { "MULTIPEAK" };
    let csv = fs::read_to_string(format!("research/manifests/{file}.csv")).unwrap();
    let mut rows = BTreeMap::new();
    for line in csv.lines().skip(1) {
        let r: Vec<_> = line.split(',').collect();
        assert_eq!(r.len(), 34);
        assert!(rows.insert((r[1], r[2], r[3]), r).is_none());
    }
    assert_eq!(rows.len(), if study { 928 } else { 864 });
    let extra_columns = if study {
        ",coincident,missed_separable,votes,active,extra_comparison,base_jump,consistent_u"
    } else {
        ""
    };
    println!(
        "base,case,n,method,desired,base_count,proposed,accepted,missed,extra,rho,change_units,p_err,u_err,worst_err,joint,strict,wall_s,observed_bins,target_bins{extra_columns}"
    );
    let mut count = 0;
    let mut groups = vec![("IDENTIFICATION", "R", 8), ("MULTIPEAK", "S", 10)];
    if study {
        groups.push(("SIDEBAND", "T", 11));
    }
    for (file, prefix, width) in groups {
        let spec = fs::read_to_string(format!("research/manifests/{file}_DESIGN.csv")).unwrap();
        let cases: Vec<_> = spec
            .lines()
            .skip(1)
            .map(|l| l.split(',').collect::<Vec<_>>())
            .collect();
        assert_eq!(cases.len(), 2 * width);
        for (index, r) in cases.iter().enumerate() {
            let id = r[0];
            assert_eq!(id, format!("{prefix}{index}"));
            if index % width == 0 {
                continue;
            }
            let parent = &cases[index - index % width];
            assert_eq!(parent[2..9], r[2..9]);
            assert_eq!(Signal::from_row(parent).height, 0.);
            let base = parent[0];

            let signals: Vec<_> = r[9]
                .split('|')
                .map(|raw| {
                    let mut row = r.clone();
                    row[9] = raw;
                    Signal::from_row(&row)
                })
                .collect();
            let z = signals[0].z;
            let targets: Vec<_> = signals.iter().filter(|s| s.side).map(|s| s.d).collect();
            let desired = targets.len();
            for size in ["8", "16"] {
                let n = size.parse::<usize>().unwrap();
                let grid = Grid::new(n).unwrap();
                let mut truth = vec![[0.; 4]; n.pow(3)];
                let mut ps = 0.;
                let mut us = 0.;
                for s in &signals {
                    let (values, scale) = s.targets(n);
                    ps += s.height.powi(2);
                    us += scale.powi(2);
                    for (dst, src) in truth.iter_mut().zip(values) {
                        for j in 0..4 {
                            dst[j] += src[j];
                        }
                    }
                }
                validate(
                    [base, id].map(|v| &rows[&(v, size, "coupled")]),
                    n,
                    &signals,
                    &truth,
                );
                let methods: &[&str] = if study {
                    &[
                        "b2-512",
                        "coupled",
                        "raw-normal",
                        "retain",
                        "deduct",
                        "always-both",
                        "sideband",
                    ]
                } else {
                    &[
                        "b2-512", "admit", "project", "no-side", "isolate", "crowd", "joined",
                        "sum-all", "one-lift", "coupled", "apart",
                    ]
                };
                for &method in methods {
                    let a = &rows[&(base, size, method)];
                    let b = &rows[&(id, size, method)];
                    let left = inspect(a, n, &[], z);
                    let right = inspect(b, n, &targets, z);
                    let field = |q: &Record<'_>| read_field(&grid, &artifact(q, 5, "csv")).unwrap();
                    let mut delta = vec![];
                    let mut pressure = vec![];
                    let mut u = 0.;
                    for ((x, y), t) in field(a).iter().zip(field(b)).zip(&truth) {
                        let v = [0, 1, 2].map(|j| y[j] - x[j]);
                        delta.push(v);
                        for j in 0..3 {
                            u += (v[j] - t[j]).powi(2);
                        }
                        pressure.push(y[3] - x[3] - t[3]);
                    }
                    let p = centered(pressure).iter().map(|x| x * x).sum::<f64>();
                    let pe = (2. * p / (ps * n.pow(3) as f64)).sqrt();
                    let ue = (2. * u / (us * n.pow(3) as f64)).sqrt();
                    let worst = signals
                        .iter()
                        .filter(|s| s.side)
                        .map(|s| component(s, n, &delta))
                        .fold(0., f64::max);
                    assert!([pe, ue, worst].into_iter().all(f64::is_finite));
                    let joint = pe < 0.01 && ue < 0.01 && a[33] == "true" && b[33] == "true";
                    let strict = joint && worst < 0.01;
                    // Post-hoc check of the old strong component at a coincident position.
                    let mut observed = String::new();
                    let mut target = String::new();
                    if right.step > 0.
                        && left.step == right.step
                        && let Some(q) = signals
                            .iter()
                            .find(|q| q.side && q.d.iter().filter(|v| v.abs() == 1).count() == 2)
                    {
                        let k = q.d.map(|v| TAU * f64::from(v));
                        let len = k.iter().map(|v| v * v).sum::<f64>().sqrt();
                        let mut a = 0.;
                        let mut b = 0.;
                        for (i, v) in delta.iter().enumerate() {
                            let pos = [i % n, i / n % n, i / n / n];
                            let phase = (0..3)
                                .map(|j| k[j] * (pos[j] as f64 + 0.5) / n as f64)
                                .sum::<f64>();
                            a += v[z] * phase.cos();
                            b += v[z] * phase.sin();
                        }
                        observed = format!(
                            "{:e}",
                            a.hypot(b) * 0.05 * len * len / (delta.len() as f64 * right.step)
                        );
                        target = format!("{:e}", q.height.abs() * len / (2. * right.step));
                    }
                    let missed = desired - right.hits;
                    let extra = right.accepted - right.hits;
                    let mut details = String::new();
                    if study {
                        let coincident = targets
                            .iter()
                            .filter(|d| d.iter().filter(|x| x.abs() == 1).count() == 2)
                            .count();
                        let evidence =
                            if matches!(method, "sideband" | "retain" | "deduct" | "always-both") {
                                let parent = &rows[&(base, size, "coupled")];
                                prediction(parent, a, &[], n);
                                prediction(&rows[&(id, size, "coupled")], b, &targets, n)
                            } else {
                                ",,".to_string()
                            };
                        details = format!(",{coincident},{},{evidence}", missed - coincident);
                        // Post-hoc. Hold the perturbed endpoint fixed, change only
                        // the background to the same representation as that endpoint.
                        if method == "sideband" {
                            let mut chosen = ["coupled"; 2];
                            for (ix, row) in [a, b].into_iter().enumerate() {
                                let log = artifact(row, 6, "log");
                                if log.lines().any(|s| {
                                    s.starts_with("sideband,") && s.ends_with(",true,true")
                                }) {
                                    chosen[ix] = "always-both";
                                }
                                assert_eq!(row[5], rows[&(row[1], size, chosen[ix])][5]);
                            }
                            if chosen[0] != chosen[1] {
                                let common = field(&rows[&(base, size, chosen[1])]);
                                let mut jump = 0.;
                                let mut rest = 0.;
                                for (((x, h), y), t) in
                                    field(a).iter().zip(common).zip(field(b)).zip(&truth)
                                {
                                    for j in 0..3 {
                                        jump += (h[j] - x[j]).powi(2);
                                        rest += (y[j] - h[j] - t[j]).powi(2);
                                    }
                                }
                                let normalize =
                                    |loss: f64| (2. * loss / (us * n.pow(3) as f64)).sqrt();
                                let (j, r) = (normalize(jump), normalize(rest));
                                assert!((ue - j).abs() <= r + 1e-12);
                                details.push_str(&format!(",{j:e},{r:e}"));
                            } else {
                                details.push_str(",,");
                            }
                        } else {
                            details.push_str(",,");
                        }
                    }
                    println!(
                        "{base},{id},{size},{method},{desired},{},{},{},{missed},{extra},{:e},{:e},{pe:e},{ue:e},{worst:e},{joint},{strict},{},{observed},{target}{details}",
                        left.accepted,
                        right.proposed,
                        right.accepted,
                        right.rho,
                        right.change,
                        b[7]
                    );
                    count += 1;
                }
            }
        }
    }
    assert_eq!(count, if study { 728 } else { 704 });
}

#[test]
fn missing_secondary_peak_is_detected() {
    let signal = |wave| {
        Signal::from_row(&[
            "test",
            "cell-side",
            "xyz",
            "0",
            "0",
            "0",
            "0",
            "0",
            "1",
            wave,
            "8",
        ])
    };
    let a = signal("2/1/0:1:-1e-15:0.5");
    let b = signal("1/2/0:1:1e-16:-0.2");
    let field = a
        .targets(8)
        .0
        .iter()
        .map(|v| [v[0], v[1], v[2]])
        .collect::<Vec<_>>();
    assert!(component(&a, 8, &field) < 1e-13);
    assert!((component(&b, 8, &field) - 1.).abs() < 1e-13);
}
