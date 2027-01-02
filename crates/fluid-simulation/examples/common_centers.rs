//! Development observations at common physical cell centres. No fitted offset.
use fluid_simulation::{BoxFlow, Field};
const SIZES: [usize; 3] = [6, 10, 14];
const TOL: f64 = 1e-12;

fn slot(n: usize, x: usize, y: usize, z: usize) -> usize {
    x + n * (y + n * z)
}
fn anchor(n: usize, b: usize) -> usize {
    let r = n / 2;
    assert!(r % 2 == 1 && 2 * r == n && b < 8);
    let c = |i: usize| ((b >> i) & 1) * r + r / 2;
    slot(n, c(0), c(1), c(2))
}
fn block(n: usize, j: usize) -> usize {
    let side = |i: usize| (i % n) / (n / 2);
    side(j) + 2 * side(j / n) + 4 * side(j / n / n)
}
fn info(values: impl Iterator<Item = f64>) -> [f64; 3] {
    let (mut lo, mut hi, mut sum, mut count) = (f64::INFINITY, f64::NEG_INFINITY, 0., 0);
    for v in values {
        assert!(v.is_finite());
        lo = lo.min(v);
        hi = hi.max(v);
        sum += v;
        count += 1;
    }
    assert!(count > 0);
    [
        lo.abs().max(hi.abs()),
        (hi - lo) * 0.5,
        sum / f64::from(count),
    ]
}
type Readings = [f64; 8];
fn gap(a: Readings, b: Readings) -> [f64; 3] {
    info(a.into_iter().zip(b).map(|(x, y)| x - y))
}
fn coverage(n: usize, p: &[f64]) -> (Readings, [f64; 3]) {
    assert_eq!(p.len(), n.pow(3));
    let a = std::array::from_fn(|i| p[anchor(n, i)]);
    let full = info(p.iter().copied())[1];
    let seen = info(a.into_iter())[1];
    let radius = info(p.iter().enumerate().map(|(j, v)| v - a[block(n, j)]))[0];
    assert!(seen >= 0. && seen <= full + TOL && full <= seen + radius + TOL);
    (a, [full, seen, radius])
}
fn run(n: usize, rate: usize, amp: f64) -> Readings {
    let mut flow = BoxFlow::new(n, 1. / rate as f64, amp);
    let mut tail: Vec<Field> = Vec::with_capacity(rate + 1);
    let mut peak = [0.0_f64; 3];
    for step in 1..=12 * rate {
        let f = flow.advance();
        assert_eq!(f.len(), n.pow(3));
        assert!(f.iter().flatten().all(|v| v.is_finite()));
        if step >= 11 * rate {
            tail.push(f.to_vec());
        }
        let q = flow.quality();
        for ((v, limit), m) in q.into_iter().zip([2., 1e-10, 1e-10]).zip(&mut peak) {
            assert!(v.is_finite() && v.abs() <= limit);
            *m = m.max(v.abs());
        }
    }
    let last = tail.last().unwrap();
    let mut change = [0.0_f64; 2];
    for c in 0..4 {
        assert!(last.iter().any(|v| v[c] != 0.));
        for frame in &tail {
            for (a, b) in frame.iter().zip(last) {
                let d = &mut change[usize::from(c == 3)];
                *d = d.max((a[c] - b[c]).abs());
            }
        }
    }
    assert!(change.iter().all(|&v| v <= 1e-6));
    let [speed, div, mean] = peak;
    let [du, dp] = change;
    println!("quality,{amp},{rate},{n},{speed:e},{div:e},{mean:e},{du:e},{dp:e}");
    for (j, [u, v, w, p]) in last.iter().enumerate() {
        println!("end,{rate},{n},{j},{u:e},{v:e},{w:e},{p:e}");
    }
    let pressures: Vec<_> = last.iter().map(|v| v[3]).collect();
    let (a, [f, s, r]) = coverage(n, &pressures);
    let ratio = if f <= TOL {
        "unresolved".to_string()
    } else {
        format!("{:e}", s / f)
    };
    println!("span,{rate},{n},{f:e},{s:e},{r:e},{ratio}");
    for (i, v) in a.into_iter().enumerate() {
        println!("anchor,{rate},{n},{i},{v:e}");
    }
    a
}
fn trend(x: [Readings; 3], rate: usize) -> [f64; 2] {
    let mut gaps = [[0.; 3]; 3];
    for (i, (a, b)) in [(0, 1), (1, 2), (0, 2)].into_iter().enumerate() {
        gaps[i] = gap(x[a], x[b]);
        let [m, s, u] = gaps[i];
        println!("gap,{rate},{},{},{m:e},{s:e},{u:e}", SIZES[a], SIZES[b]);
    }
    std::array::from_fn(|k| gaps[1][k] - gaps[0][k])
}
fn label(x: f64, y: f64, b: f64) -> &'static str {
    if x.max(y) < -(b + TOL) {
        "down"
    } else if x.min(y) > b + TOL {
        "up"
    } else {
        "unresolved"
    }
}
fn main() {
    let amp = match std::env::args().nth(1).as_deref() {
        Some("low") => 0.2,
        Some("high") => 0.6,
        _ => panic!("low or high"),
    };
    let [a, b] = [256, 512].map(|rate| SIZES.map(|n| run(n, rate, amp)));
    let [da, db] = [trend(a, 256), trend(b, 512)];
    let d: [f64; 3] = std::array::from_fn(|i| gap(a[i], b[i])[0]);
    let bound = d[0] + 2. * d[1] + d[2];
    println!("time,{:e},{:e},{:e},{bound:e}", d[0], d[1], d[2]);
    for (i, name) in ["max", "half"].into_iter().enumerate() {
        let (x, y) = (da[i], db[i]);
        assert!((x - y).abs() <= bound + TOL);
        println!("trend,{name},{x:e},{y:e},{}", label(x, y, bound));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_positions_and_partition() {
        for n in SIZES {
            let mut counts = [0; 8];
            for j in 0..n.pow(3) {
                counts[block(n, j)] += 1;
            }
            assert_eq!(counts, [(n / 2).pow(3); 8]);
            for b in 0..8 {
                let j = anchor(n, b);
                assert_eq!(block(n, j), b);
                for (i, k) in [j % n, j / n % n, j / n / n].into_iter().enumerate() {
                    assert_eq!(2 * (2 * k + 1), n * (1 + 2 * ((b >> i) & 1)));
                }
            }
        }
    }
    #[test]
    fn missed_extremes_attain_bound() {
        let mut p = vec![0.; 216];
        p[0] = 1.;
        p[1] = -1.;
        assert_eq!(coverage(6, &p).1, [1., 0., 1.]);
    }
    #[test]
    fn offset_and_resolution() {
        assert_eq!(gap([3.; 8], [1.; 8]), [2., 0., 2.]);
        assert_eq!(label(-0.5, -0.7, 0.5), "unresolved");
        assert_eq!(label(1., -1., 0.), "unresolved");
        assert_eq!(label(-1., -1., 0.1), "down");
        assert_eq!(label(1., 1., 0.1), "up");
    }
}
