//! Fixed-support comparisons for two previously specified calibration families.
use super::{Path, Reference, Result, Schedule, centered, index, read_run, require, xyz};

type Cell = [f64; 4];
type Field = Vec<Cell>;

fn field(u: &[[f64; 3]], p: &[f64]) -> Result<Field> {
    require(u.len() == p.len())?;
    let (p, _) = centered(p, &vec![1.; p.len()])?;
    u.iter()
        .zip(p)
        .map(|(&[x, y, z], q)| {
            let row = [x, y, z, q];
            require(row.iter().all(|v| v.is_finite()))?;
            Ok(row)
        })
        .collect()
}

fn restrict(v: &[Cell], n: usize, r: usize) -> Result<Field> {
    require(matches!(r, 1 | 2 | 4) && (1..=48).contains(&n) && v.len() == (n * r).pow(3))?;
    let mut out = vec![[0.; 4]; n.pow(3)];
    for (i, row) in v.iter().enumerate() {
        let j = index(xyz(i, n * r).map(|k| k / r), n);
        for (a, b) in out[j].iter_mut().zip(row) {
            *a += b / r.pow(3) as f64;
            require(a.is_finite())?;
        }
    }
    Ok(out)
}

fn edge([x, y, z]: [usize; 3], n: usize) -> bool {
    let w = n / 4;
    y >= n - w && (x < w || x >= n - w || z < w || z >= n - w)
}

#[derive(Default, Clone, Copy)]
struct Pair {
    aa: f64,
    bb: f64,
    ab: f64,
}

impl Pair {
    fn push(&mut self, a: f64, b: f64) {
        self.aa += a * a;
        self.bb += b * b;
        self.ab += a * b;
    }
    fn metrics(self, count: usize) -> Result<[f64; 4]> {
        require(count > 0 && self.aa > 0. && self.bb > 0.)?;
        let m = count as f64;
        let v = [
            (self.aa / m).sqrt(),
            (self.bb / m).sqrt(),
            (self.bb / self.aa).sqrt(),
            (self.ab / self.aa.sqrt()) / self.bb.sqrt(),
        ];
        require(v.iter().all(|s| s.is_finite()) && v[3].abs() <= 1. + 1e-12)?;
        Ok(v)
    }
}

fn compare(label: &str, n: usize, [x, y, z]: [&[Cell]; 3]) -> Result<()> {
    require(matches!(n, 8 | 12) && [x, y, z].iter().all(|a| a.len() == n.pow(3)))?;
    let mut pairs = [[Pair::default(); 2]; 3];
    let mut counts = [0; 3];
    for i in 0..x.len() {
        for region in [0, if edge(xyz(i, n), n) { 1 } else { 2 }] {
            counts[region] += 1;
            for j in 0..4 {
                pairs[region][usize::from(j == 3)].push(y[i][j] - x[i][j], z[i][j] - y[i][j]);
            }
        }
    }
    for ((group, row), size) in ["all", "edge", "rest"].into_iter().zip(pairs).zip(counts) {
        for (name, pair) in ["U", "p"].into_iter().zip(row) {
            let [left, right, ratio, cos] = pair.metrics(size)?;
            println!("{label},{n},{group},{size},{name},{left},{right},{ratio},{cos}");
        }
    }
    Ok(())
}

// Recompute fine differences before restriction. Each coarse cell covers 4³ cells.
fn decomposition(local: &[Cell], other: &[Cell], n: usize) -> Result<[[f64; 3]; 2]> {
    require(local.len() == other.len())?;
    let delta: Field = local
        .iter()
        .zip(other)
        .map(|(x, y)| std::array::from_fn(|k| y[k] - x[k]))
        .collect();
    let means = restrict(&delta, n, 4)?;
    let mut sums = [[0.; 3]; 2];
    for (i, row) in delta.iter().enumerate() {
        let mean = means[index(xyz(i, n * 4).map(|k| k / 4), n)];
        for k in 0..4 {
            let s = &mut sums[usize::from(k == 3)];
            s[0] += row[k].powi(2);
            s[1] += mean[k].powi(2);
            s[2] += (row[k] - mean[k]).powi(2);
        }
    }
    for [total, blocks, within] in sums {
        require(
            [total, blocks, within].iter().all(|x| x.is_finite())
                && (total - blocks - within).abs() <= 1e-10 * total,
        )?;
    }
    Ok(sums)
}

pub(super) fn study() -> Result<()> {
    println!("contrast,n,region,count,field,left_rms,right_rms,ratio,cos");
    for (n, ids, schedule) in [
        (8, [5, 6, 7], Schedule::FromRest),
        (12, [13, 14, 9], Schedule::Resume),
    ] {
        let load = |i: usize| -> Result<Field> {
            let side = n << i;
            let dir = format!("results/P2-FOAM-{:03}", ids[i]);
            let run = read_run(Path::new(&dir), side, schedule)?;
            require(run.pass)?;
            let s = run.final_state;
            eprintln!(
                "n={side} peak={} drift_u={} drift_p={} max_div={} wall_count={}",
                run.peak.into_iter().fold(0., f64::max),
                run.drift.0,
                run.drift.1,
                run.previous.balance.max.max(s.balance.max),
                run.previous.balance.wall_count + s.balance.wall_count
            );
            field(&s.u, &s.p)
        };
        let coarse = load(0)?;
        let mid = restrict(&load(1)?, n, 2)?;
        let high = load(2)?;
        let fine = restrict(&high, n, 4)?;
        compare("AB", n, [&coarse, &mid, &fine])?;
        if n == 12 {
            let reference = Reference::read()?;
            let other = field(&reference.u, &reference.p)?;
            compare("BC", n, [&mid, &fine, &restrict(&other, n, 4)?])?;
            for (name, [total, blocks, within]) in
                ["U", "p"].into_iter().zip(decomposition(&high, &other, n)?)
            {
                require(total > 0.)?;
                println!(
                    "C_energy,{name},total={total},blocks={blocks},within={within},retained={},rms={}",
                    blocks / total,
                    (total / high.len() as f64).sqrt()
                );
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn affine_restriction_and_subregion_counts() {
        let v: Field = (0..8usize.pow(3))
            .map(|i| {
                let [x, y, z] = xyz(i, 8).map(|j| j as f64);
                [x, y, z, x - y + z]
            })
            .collect();
        let w = restrict(&v, 4, 2).unwrap();
        assert_eq!(w[1 + 4 * 2 + 16 * 3], [2.5, 4.5, 6.5, 4.5]);
        assert_eq!(restrict(&v, 2, 4).unwrap(), restrict(&w, 2, 2).unwrap());
        assert!(restrict(&v[..511], 4, 2).is_err());
        assert!(restrict(&v, 8, 0).is_err());
        for n in [8usize, 12] {
            assert_eq!(
                (0..n.pow(3)).filter(|&i| edge(xyz(i, n), n)).count(),
                n.pow(3) * 3 / 16
            );
        }
    }
    #[test]
    fn direction_and_degenerate_inputs() {
        let mut s = Pair::default();
        s.push(1., 0.);
        assert!(s.metrics(1).is_err());
        for (a, b, c) in [(1., -2., -1.), (2., 1., 1.)] {
            let mut p = Pair::default();
            p.push(a, b);
            assert_eq!(p.metrics(1).unwrap()[3], c);
        }
        assert!(field(&[[0.; 3]], &[f64::INFINITY]).is_err());
        assert!(restrict(&[[f64::NAN; 4]], 1, 1).is_err());
    }
    #[test]
    fn pressure_gauge_and_invisible_fine_variation() {
        let u = [[0.; 3]; 2];
        assert_eq!(
            field(&u, &[1., 3.]).unwrap(),
            field(&u, &[8., 10.]).unwrap()
        );
        let v: Field = (0..64)
            .map(|i| [if i % 2 == 0 { 1. } else { -1. }, 0., 0., 2.])
            .collect();
        assert_eq!(
            decomposition(&[[0.; 4]; 64], &v, 1).unwrap(),
            [[64., 0., 64.], [256., 256., 0.]]
        );
    }
}
