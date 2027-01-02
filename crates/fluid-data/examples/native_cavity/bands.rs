//! Check grid and band dependence by traversing each coarse block explicitly.
use super::{Path, Reference, Result, Schedule, read_run, require};

type Row = [f64; 4];
fn combine(u: &[[f64; 3]], p: &[f64]) -> Vec<Row> {
    u.iter()
        .zip(p)
        .map(|(&[x, y, z], &q)| [x, y, z, q])
        .collect()
}
fn difference(mut a: Vec<Row>, b: &[Row]) -> Result<Vec<Row>> {
    require(!a.is_empty() && a.len() == b.len())?;
    let mut sum = 0.;
    for (x, y) in a.iter_mut().zip(b) {
        for j in 0..4 {
            x[j] -= y[j];
        }
        sum += x[3];
    }
    let mean = sum / a.len() as f64;
    for x in &mut a {
        x[3] -= mean;
        require(x.iter().all(|s| s.is_finite()))?;
    }
    Ok(a)
}

fn average(v: &[Row], side: usize, n: usize) -> Result<Vec<Row>> {
    require(side <= 48 && n > 1 && n <= side && side.is_multiple_of(n) && v.len() == side.pow(3))?;
    let d = side / n;
    let mut out = Vec::with_capacity(n.pow(3));
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                let mut sum = [0.; 4];
                for k in z * d..(z + 1) * d {
                    for j in y * d..(y + 1) * d {
                        let first = (k * side + j) * side + x * d;
                        for row in &v[first..first + d] {
                            for t in 0..4 {
                                sum[t] += row[t];
                            }
                        }
                    }
                }
                for s in &mut sum {
                    *s /= d.pow(3) as f64;
                    require(s.is_finite())?;
                }
                out.push(sum);
            }
        }
    }
    Ok(out)
}

fn in_band(i: usize, n: usize, w: usize) -> bool {
    let x = i % n;
    let y = i / n % n;
    let z = i / (n * n);
    n - 1 - y < w && x.min(n - 1 - x).min(z.min(n - 1 - z)) < w
}

fn energy(v: &[Row]) -> [f64; 2] {
    let mut a = [0.; 2];
    for row in v {
        for (k, x) in row.iter().enumerate() {
            a[usize::from(k == 3)] += x * x;
        }
    }
    a
}

fn regions(n: usize, w: usize, b: &[Row], c: &[Row]) -> Result<()> {
    require(n > 1 && n <= 24 && w > 0 && 2 * w <= n && b.len() == n.pow(3) && b.len() == c.len())?;
    let mut sums = [[[0.; 3]; 2]; 3];
    let mut counts = [0; 3];
    for (i, (x, y)) in b.iter().zip(c).enumerate() {
        for j in [0, if in_band(i, n, w) { 1 } else { 2 }] {
            counts[j] += 1;
            for t in 0..4 {
                let s = &mut sums[j][usize::from(t == 3)];
                s[0] += x[t] * x[t];
                s[1] += y[t] * y[t];
                s[2] += x[t] * y[t];
            }
        }
    }
    require(counts[1] == w * (n * n - (n - 2 * w).pow(2)) && counts[1] + counts[2] == counts[0])?;
    for (i, area) in ["all", "edge", "rest"].into_iter().enumerate() {
        let count = counts[i];
        for (j, name) in ["U", "p"].into_iter().enumerate() {
            let [a, b, dot] = sums[i][j];
            let left = (a / count as f64).sqrt();
            let right = (b / count as f64).sqrt();
            let ratio = right / left;
            let cos = dot / (a.sqrt() * b.sqrt());
            require(
                [left, right, ratio, cos].iter().all(|x| x.is_finite())
                    && a > 0.
                    && b > 0.
                    && cos.abs() <= 1. + 1e-12,
            )?;
            println!("{n},{w},{area},{count},{name},{left},{right},{ratio},{cos}");
        }
    }
    Ok(())
}

pub(super) fn audit() -> Result<()> {
    let load = |path: &str, n: usize| -> Result<Vec<Row>> {
        let run = read_run(Path::new(path), n, Schedule::Resume)?;
        require(run.pass)?;
        let s = run.final_state;
        Ok(combine(&s.u, &s.p))
    };
    let low = load("results/P2-FOAM-014", 24)?;
    let high = load("results/P2-FOAM-009", 48)?;
    let target = Reference::read()?;
    let delta = difference(combine(&target.u, &target.p), &high)?;
    let total = energy(&delta);
    let mut fractions = Vec::<(usize, [f64; 2])>::new();
    println!("n,w,region,count,field,left_rms,right_rms,ratio,cos");
    eprintln!("n,U,p");
    for n in (2usize..=48).filter(|&n| 48 % n == 0) {
        let c = average(&delta, 48, n)?;
        let part = energy(&c);
        let frac = std::array::from_fn(|k| part[k] * (48 / n).pow(3) as f64 / total[k]);
        for k in 0..2 {
            require(frac[k].is_finite() && frac[k] <= 1. + 1e-10)?;
            for (m, prev) in &fractions {
                require(n % m != 0 || frac[k] + 1e-10 >= prev[k])?;
            }
        }
        fractions.push((n, frac));
        eprintln!("{n},{},{}", frac[0], frac[1]);
        if 24 % n == 0 {
            let b = difference(average(&high, 48, n)?, &average(&low, 24, n)?)?;
            for w in 1..=n / 2 {
                regions(n, w, &b, &c)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn alternating_values_and_offsets() {
        let v: Vec<_> = (0..64)
            .map(|i| [if i % 2 == 0 { 1. } else { -1. }, 0., 0., 7.])
            .collect();
        let d = difference(v.clone(), &[[0.; 4]; 64]).unwrap();
        assert_eq!(average(&d, 4, 2).unwrap(), vec![[0.; 4]; 8]);
        assert_eq!(energy(&d), [64., 0.]);
        assert!(average(&v, 4, 3).is_err());
        assert!(average(&v, 4, 0).is_err());
        assert!(regions(4, 1, &v, &d).is_err());
        assert!(difference(vec![[f64::NAN; 4]], &[[0.; 4]]).is_err());
    }
    #[test]
    fn lid_and_wall_intersection() {
        for n in 2usize..=24 {
            for w in 1..=n / 2 {
                assert_eq!(
                    (0..n.pow(3)).filter(|&i| in_band(i, n, w)).count(),
                    4 * w * w * (n - w)
                );
                assert!(!in_band(0, n, w));
                assert!(in_band(n * (n - 1), n, w));
            }
        }
    }
}
