//! Prefix-only decisions and separate retrospective checks.
use fluid_simulation::{Field, ScaledBox};

const WIDTH: usize = 25;
const BLOCKS: usize = 72;
const SLACK: u64 = 4096;
const CAP: u64 = 100_000_000;
const OPTIONS: [u64; 7] = [1, 2, 4, 8, 16, 32, 64];

#[derive(Clone, Copy, Debug)]
enum Prep {
    Rest,
    Driven,
    Pause,
}

fn diff(a: &Field, b: &Field) -> [f64; 2] {
    assert_eq!(a.len(), b.len());
    let mut peak = [0.0_f64; 2];
    for (x, y) in a.iter().zip(b) {
        for k in 0..4 {
            let j = usize::from(k == 3);
            peak[j] = peak[j].max((x[k] - y[k]).abs());
        }
    }
    peak
}
fn units(x: f64) -> u64 {
    assert!(x.is_finite() && (0.0..=64.).contains(&x));
    (x * 1e12).ceil() as u64 + 1
}

struct Trace {
    blocks: Vec<[u64; 2]>,
    // Max difference to endpoint from this boundary onward. Audit only.
    error: Vec<[f64; 2]>,
}
fn simulate(id: usize, s: f64, prep: Prep, a: f64) -> Trace {
    let mut env = ScaledBox::new(s);
    let mut states = Vec::<Field>::new();
    let mut peaks = [0.0_f64; 3];
    for t in 1..=600 + WIDTH * BLOCKS {
        let amp = if t > 600 {
            a
        } else {
            match prep {
                Prep::Rest => 0.,
                Prep::Pause if t > 100 => 0.,
                _ => 0.4,
            }
        };
        let state = env.advance(amp);
        if t > 600 {
            states.push(state.to_vec());
        }
        for (m, v) in peaks.iter_mut().zip(env.quality()) {
            *m = m.max(v);
        }
    }
    assert!(peaks[0] <= 2. && peaks[1] <= 1e-10 && peaks[2] <= 1e-10);
    let end = states.last().unwrap();
    for k in 0..4 {
        assert!(end.iter().any(|p| p[k].abs() > 1e-10));
    }
    let mut blocks = vec![[0u64; 2]; BLOCKS];
    for (i, pair) in states.windows(2).enumerate() {
        for (j, d) in diff(&pair[0], &pair[1]).into_iter().enumerate() {
            blocks[(i + 1) / WIDTH][j] += units(d);
        }
    }
    let mut error = vec![[0.; 2]; BLOCKS];
    let mut peak = [0.0_f64; 2];
    for (i, f) in states.iter().enumerate().rev() {
        for (m, d) in peak.iter_mut().zip(diff(f, end)) {
            *m = m.max(d);
        }
        if (i + 1) % WIDTH == 0 {
            error[i / WIDTH] = peak;
        }
    }
    let [u, p] = error[BLOCKS - 5];
    assert!(u <= 1e-6 && p <= 1e-6);
    println!(
        "case,{id},{s},{prep:?},{a},{:e},{:e},{:e},{u:e},{p:e}",
        peaks[0], peaks[1], peaks[2]
    );
    for (k, [v, w]) in blocks.iter().enumerate() {
        println!(
            "block,{id},{},{v},{w},{:e},{:e}",
            k + 1,
            error[k][0],
            error[k][1]
        );
    }
    Trace { blocks, error }
}
fn falling(x: u64, y: u64, b: u64) -> bool {
    (b + 1) * y <= b * x + SLACK
}
fn allowance(last: u64, b: u64, remaining: usize) -> u64 {
    b * last + SLACK * remaining as u64
}
fn eligible(prefix: &[[u64; 2]], field: usize, b: u64) -> bool {
    let n = prefix.len();
    (5..BLOCKS).contains(&n)
        && allowance(prefix[n - 1][field], b, BLOCKS - n) <= CAP
        && prefix[n - 4..]
            .windows(2)
            .all(|p| falling(p[0][field], p[1][field], b))
}
fn first(blocks: &[[u64; 2]], rules: &[(usize, u64)]) -> Option<usize> {
    (1..=blocks.len()).find(|&n| rules.iter().all(|&(j, b)| eligible(&blocks[..n], j, b)))
}

struct Audit {
    bound: u64,
    actual: u64,
    broken: usize,
    error: f64,
}
fn audit(t: &Trace, n: usize, j: usize, b: u64) -> Audit {
    let bound = allowance(t.blocks[n - 1][j], b, BLOCKS - n);
    let actual = t.blocks[n..].iter().map(|v| v[j]).sum();
    let broken = t.blocks[n - 1..]
        .windows(2)
        .filter(|p| !falling(p[0][j], p[1][j], b))
        .count();
    let error = t.error[n - 1][j];
    assert!(broken > 0 || actual <= bound);
    assert!(error * 1e12 <= actual as f64);
    Audit {
        bound,
        actual,
        broken,
        error,
    }
}
fn learn(t: &[Trace], j: usize) -> Option<u64> {
    OPTIONS.into_iter().find(|&b| {
        t.iter().all(|case| {
            first(&case.blocks, &[(j, b)]).is_some_and(|n| {
                let a = audit(case, n, j, b);
                a.actual <= a.bound
            })
        })
    })
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (cases, lock) = match args.as_slice() {
        [s] if s == "discover" => (
            vec![
                (1., Prep::Rest, 0.2),
                (1., Prep::Rest, 0.4),
                (1., Prep::Rest, 0.6),
            ],
            None,
        ),
        [s, x, y] if s == "develop" => {
            let pins = [x, y].map(|v| v.parse::<u64>().unwrap());
            assert!(pins.iter().all(|v| OPTIONS.contains(v)));
            let mut c = vec![
                (4., Prep::Rest, 0.4),
                (4., Prep::Driven, 0.6),
                (4., Prep::Pause, 0.4),
            ];
            for a in [0.15, 0.35, 0.55] {
                for k in [0.75, 1.5, 3.] {
                    c.push((k, Prep::Rest, a));
                }
            }
            (c, Some(pins))
        }
        _ => panic!("discover or develop with two locked factors"),
    };
    let traces: Vec<_> = cases
        .into_iter()
        .enumerate()
        .map(|(i, (s, p, a))| simulate(i, s, p, a))
        .collect();
    let [v, p] =
        lock.unwrap_or_else(|| [0, 1].map(|j| learn(&traces, j).expect("no admissible budget")));
    println!("factors,{v},{p}");
    let mut totals = [[0usize; 4]; 3];
    for (id, t) in traces.iter().enumerate() {
        let rules = [(0, v), (1, p)];
        for (k, set) in [&rules[..1], &rules[1..], &rules[..]]
            .into_iter()
            .enumerate()
        {
            let Some(n) = first(&t.blocks, set) else {
                totals[k][0] += 1;
                println!("skip,{id},{k}");
                continue;
            };
            let mut flags = [false; 3];
            for &(j, b) in set {
                let a = audit(t, n, j, b);
                println!(
                    "check,{id},{k},{j},{n},{},{},{},{:e}",
                    a.broken, a.actual, a.bound, a.error
                );
                for (f, w) in
                    flags
                        .iter_mut()
                        .zip([a.broken > 0, a.actual > a.bound, a.error > 1e-4])
                {
                    *f |= w;
                }
            }
            for (s, failed) in totals[k][1..].iter_mut().zip(flags) {
                *s += usize::from(failed);
            }
        }
    }
    for (k, [skip, broken, over, bad]) in totals.into_iter().enumerate() {
        println!("total,{k},{skip},{broken},{over},{bad}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn late_jump_is_not_used_online() {
        let mut blocks = vec![[1, 1]; BLOCKS];
        let rules = [(0, 2), (1, 2)];
        assert_eq!(first(&blocks, &rules), Some(5));
        blocks[5][1] = CAP + 1;
        let case = Trace {
            blocks,
            error: vec![[0., 0.]; BLOCKS],
        };
        let n = first(&case.blocks, &rules).unwrap();
        assert_eq!(n, 5);
        let a = audit(&case, n, 1, 2);
        assert!(a.actual > a.bound && a.broken == 1);
    }
    #[test]
    fn first_per_field_is_not_joint() {
        let mut v = vec![[0, 0]; BLOCKS];
        v[4][1] = CAP;
        v[5][0] = CAP;
        assert_eq!(first(&v, &[(0, 1)]), Some(5));
        assert_eq!(first(&v, &[(1, 1)]), Some(8));
        assert_eq!(first(&v, &[(0, 1), (1, 1)]), Some(9));
        assert!(!eligible(&v, 0, 1));
    }
    #[test]
    fn abstain_on_unresolved() {
        let blocks = vec![[CAP, 0]; BLOCKS];
        assert!(first(&blocks, &[(0, 1)]).is_none());
        assert!(
            learn(
                &[Trace {
                    blocks,
                    error: vec![]
                }],
                0
            )
            .is_none()
        );
    }
}
