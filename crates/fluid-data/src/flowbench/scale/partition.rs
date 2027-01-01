//! 按共同中心分解未归一化的动量残差平方和。固定 s=1, b=1, a/h=127。
use super::{Fields, cube, indices, invalid, terms};
use std::io;

#[derive(Debug, Default, Clone, Copy)]
pub struct Region {
    pub count: usize,
    pub sum: f64,
    pub peak: f64,
    pub at: Option<[usize; 3]>,
}
impl Region {
    fn add(&mut self, pos: [usize; 3], z: f64) {
        self.count += 1;
        self.sum += z;
        if self.at.is_none() || z > self.peak {
            self.peak = z;
            self.at = Some(pos);
        }
    }
}

#[derive(Debug, Default)]
pub struct Bucket {
    pub a: Region,
    pub b_sum: f64,
}

#[derive(Debug, Default)]
pub struct Partition {
    /// 原分区、棋盘距离档、X0 换算档。
    pub buckets: [[[Bucket; 6]; 6]; 4],
    pub b_total: f64,
    /// 块中心、块内非中心、未覆盖高端余层、其余未覆盖点。
    pub groups: [Region; 4],
    pub outer: Region,
    pub total: Region,
    pub mean_energy: f64,
    pub scatter: f64,
}
fn close(x: f64, y: f64) -> bool {
    x.is_finite() && y.is_finite() && (x - y).abs() <= x.abs() * 1e-9
}
fn norm2(v: [f64; 3]) -> f64 {
    v.iter().map(|x| x * x).sum()
}

pub(super) fn partition(
    f: &Fields,
    n: usize,
    centers: &[usize],
    blocks: &[usize],
    distance: &[u8],
) -> io::Result<Partition> {
    let mut p = Partition::default();
    let mut labels = vec![None; n * n * n];
    let residual = |i| terms(f, n, i, 1).map(|[c, g, v]| c + g - 127. * v);
    for &i in blocks {
        let mut rows = [[0.; 3]; 125];
        let mut mean = [0.; 3];
        for (row, j) in rows.iter_mut().zip(cube(i, n, 5)) {
            if labels[j].replace(usize::from(i != j)).is_some() {
                return Err(invalid("重复覆盖"));
            }
            *row = residual(j);
            for (s, x) in mean.iter_mut().zip(*row) {
                *s += x;
            }
        }
        let mean = mean.map(|x| x / 125.);
        p.mean_energy += 125. * norm2(mean);
        for v in rows {
            p.scatter += norm2(std::array::from_fn(|k| v[k] - mean[k]));
        }
    }
    let end = (n - 9) / 5 * 5 + 2;
    for &i in centers {
        let pos = indices(i, n);
        let label = labels[i].unwrap_or_else(|| if pos.iter().any(|&x| x > end) { 2 } else { 3 });
        let t = terms(f, n, i, 1);
        let z = norm2(t.map(|[c, g, v]| c + g - 127. * v));
        let b = norm2(t.map(|[c, _, v]| c - 63.5 * v));
        let d = super::neighborhood::band(f64::from(distance[i]));
        let x = super::neighborhood::band(f64::from(f[0][i]) * 63.5);
        let bucket = &mut p.buckets[label][d][x];
        bucket.a.add(pos, z);
        bucket.b_sum += b;
        p.b_total += b;
        p.groups[label].add(pos, z);
        p.total.add(pos, z);
        if pos.iter().any(|&x| x == 8 || x == n - 9) {
            p.outer.add(pos, z);
        }
    }
    for (region, grid) in p.groups.iter().zip(&p.buckets) {
        let bins = grid.iter().flatten();
        if region.count != bins.clone().map(|b| b.a.count).sum::<usize>()
            || !close(region.sum, bins.map(|b| b.a.sum).sum())
        {
            return Err(invalid("邻域分组不符"));
        }
    }
    if !close(
        p.b_total,
        p.buckets.iter().flatten().flatten().map(|b| b.b_sum).sum(),
    ) || centers.windows(2).any(|w| w[0] >= w[1])
        || p.groups[0].count != blocks.len()
        || p.groups[1].count != 124 * blocks.len()
        || p.groups.iter().map(|g| g.count).sum::<usize>() != centers.len()
        || !close(p.total.sum, p.groups.iter().map(|g| g.sum).sum())
        || !close(p.groups[0].sum + p.groups[1].sum, p.mean_energy + p.scatter)
    {
        return Err(invalid("覆盖或平方和分解不符"));
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flowbench::scale::{blocks, interior};
    #[test]
    fn known_variance_and_missing_high_edge() {
        let n = 23;
        let mut f: Fields = std::array::from_fn(|_| vec![1.; n * n * n]);
        for (j, x) in f[5].iter_mut().enumerate() {
            *x = indices(j, n)[0].pow(2) as f32;
        }
        let centers = interior(&f[0], n);
        let whole = blocks(&centers, n);
        let distance = super::super::neighborhood::distances(&f[0], n);
        let p = partition(&f, n, &centers, &whole, &distance).unwrap();
        assert_eq!(p.b_total, 0.);
        assert_eq!(p.buckets[1][5][5].a.count, 124);
        assert_eq!(p.groups.map(|r| r.count), [1, 124, 218, 0]);
        assert_eq!(p.outer.count, 218);
        assert_eq!(p.mean_energy, 125. * 400.);
        assert_eq!(p.scatter, 125. * 8.);
        assert_eq!(p.total.peak, 28. * 28.);
        assert!(partition(&f, n, &centers, &[whole[0]; 2], &distance).is_err());
        assert!(partition(&f, n, &centers[1..], &whole, &distance).is_err());
    }
}
