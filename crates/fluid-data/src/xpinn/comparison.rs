//! D26 仅用作校准。将两份公开场放在相同的实际位置上读取。
use super::{invalid, load_at, reference};
use crate::cavity_grid::{Grid, Sum};
use std::{io, path::Path};
const M: usize = 48;
const TOL: f64 = 1e-11;
type Value = [f64; 4];
type Index = [usize; 3];

struct Line<const K: usize> {
    start: usize,
    x: [f64; K],
    q: f64,
    weights: [f64; K],
}
impl<const K: usize> Line<K> {
    fn new(axis: &[f64], q: f64) -> io::Result<Self> {
        if !matches!(K, 2 | 4)
            || axis.len() < K
            || !q.is_finite()
            || axis.iter().any(|x| !x.is_finite())
            || axis.windows(2).any(|v| v[0] >= v[1])
            || q < axis[0]
            || q > axis[axis.len() - 1]
        {
            return Err(invalid("网格、阶数或插值区间异常"));
        }
        let start = axis
            .partition_point(|x| *x < q)
            .saturating_sub(K / 2)
            .min(axis.len() - K);
        let x: [f64; K] = std::array::from_fn(|j| axis[start + j]);
        let weights = std::array::from_fn(|j| {
            (0..K)
                .filter(|&i| i != j)
                .map(|i| (q - x[i]) / (x[j] - x[i]))
                .product()
        });
        Ok(Self {
            start,
            x,
            q,
            weights,
        })
    }
    fn newton(&self, mut f: [Value; K]) -> Value {
        for gap in 1..K {
            for i in (gap..K).rev() {
                for d in 0..4 {
                    f[i][d] = (f[i][d] - f[i - 1][d]) / (self.x[i] - self.x[i - gap]);
                }
            }
        }
        let mut out = f[K - 1];
        for i in (0..K - 1).rev() {
            for (d, v) in out.iter_mut().enumerate() {
                *v = f[i][d] + (self.q - self.x[i]) * *v;
            }
        }
        out
    }
}

fn sample<const K: usize>(
    axes: &[Vec<f64>; 3],
    q: [f64; 3],
    data: &impl Fn(Index) -> Value,
    peak: &mut f64,
) -> io::Result<Value> {
    let [x, y, z] = [
        Line::<K>::new(&axes[0], q[0])?,
        Line::new(&axes[1], q[1])?,
        Line::new(&axes[2], q[2])?,
    ];
    let mut direct = [0.; 4];
    let nested = x.newton(std::array::from_fn(|i| {
        y.newton(std::array::from_fn(|j| {
            z.newton(std::array::from_fn(|k| {
                let values = data([x.start + i, y.start + j, z.start + k]);
                let weight = x.weights[i] * y.weights[j] * z.weights[k];
                for (d, v) in direct.iter_mut().enumerate() {
                    *v += weight * values[d];
                }
                values
            }))
        }))
    }));
    for (a, b) in direct.into_iter().zip(nested) {
        let err = (a - b).abs();
        if !err.is_finite() || err > TOL {
            return Err(invalid("张量插值复核失败"));
        }
        *peak = peak.max(err);
    }
    Ok(direct)
}

#[derive(Debug)]
pub struct Profile {
    pub component: usize,
    pub coordinate: f64,
    pub d16: f64,
    pub d26: f64,
}
pub struct Reading {
    pub field: Vec<Value>,
    pub profiles: Vec<Profile>,
    pub peak: f64,
}
fn read<const K: usize>(
    target: &Grid,
    src: &super::Grid,
    li: &crate::CavityCase,
) -> io::Result<Reading> {
    let axes = src
        .axes
        .each_ref()
        .map(|a| a.iter().map(|&x| f64::from(x)).collect());
    let xp = |[i, j, k]: Index| {
        let r = src.rows[(i * super::N + j) * super::N + k];
        std::array::from_fn(|d| f64::from(src.fields[d][r]))
    };
    let original = |[i, j, k]: Index| field(li, target.row(i, j, k));
    let mut peak = 0.;
    let mut projected = Vec::with_capacity(li.cell_centers.len());
    for &q in &li.cell_centers {
        projected.push(sample::<K>(&axes, q, &xp, &mut peak)?);
    }
    let mut profiles = Vec::new();
    for component in 0..2 {
        for &coordinate in &target.centers[1 - component] {
            let mut q = [0.5; 3];
            q[1 - component] = coordinate;
            profiles.push(Profile {
                component,
                coordinate,
                d16: sample::<K>(&target.centers, q, &original, &mut peak)?[component],
                d26: sample::<K>(&axes, q, &xp, &mut peak)?[component],
            });
        }
    }
    Ok(Reading {
        field: projected,
        profiles,
        peak,
    })
}
fn field(li: &crate::CavityCase, i: usize) -> Value {
    let [u, v, w] = li.velocity[i];
    [u, v, w, li.pressure[i]]
}

#[derive(Default)]
struct Moments {
    volume: Sum,
    // D16 或线性，D26 或三次，后者减前者
    pressure: [Sum; 3],
    speed: [Sum; 3],
    n: usize,
}
#[derive(Debug, Clone, Copy)]
pub struct Metrics {
    pub volume: f64,
    pub n: usize,
    pub pressure: [f64; 3],
    pub speed: [f64; 3],
}
impl Moments {
    fn add(&mut self, w: f64, values: [Value; 3]) {
        self.volume.add(w);
        self.n += 1;
        for (i, [u, v, z, p]) in values.into_iter().enumerate() {
            self.pressure[i].add(w * p * p);
            self.speed[i].add(w * (u * u + v * v + z * z));
        }
    }
    fn result(&self) -> io::Result<Metrics> {
        let out = Metrics {
            volume: self.volume.value,
            n: self.n,
            pressure: self.pressure.each_ref().map(|s| s.value),
            speed: self.speed.each_ref().map(|s| s.value),
        };
        if out.n == 0
            || out.volume <= 0.
            || !out.volume.is_finite()
            || out
                .pressure
                .iter()
                .chain(&out.speed)
                .any(|x| !x.is_finite())
        {
            return Err(invalid("空区域或非有限统计量"));
        }
        Ok(out)
    }
}
fn depth([x, y, z]: Index) -> usize {
    (M - 1 - y).max(x.min(M - 1 - x).min(z.min(M - 1 - z)))
}
fn center(p: &[Value], weights: &[f64], shift: f64) -> io::Result<f64> {
    if p.len() != weights.len() || p.is_empty() {
        return Err(invalid("体积与场不匹配"));
    }
    let mut volume = Sum::default();
    let mut total = Sum::default();
    for (v, &w) in p.iter().zip(weights) {
        if !w.is_finite() || w <= 0. {
            return Err(invalid("体积权重异常"));
        }
        volume.add(w);
        total.add((v[3] + shift) * w);
    }
    let mean = total.value / volume.value;
    if !mean.is_finite() {
        return Err(invalid("均压异常"));
    }
    Ok(mean)
}
fn compare(
    a: &[Value],
    b: &[Value],
    weights: &[f64],
    depths: &[usize],
    shift: f64,
) -> io::Result<[Metrics; 5]> {
    let ma = center(a, weights, shift)?;
    let mb = center(b, weights, -shift)?;
    if a.len() != depths.len() {
        return Err(invalid("边带深度缺失"));
    }
    let mut stats: [Moments; 5] = std::array::from_fn(|_| Moments::default());
    for (i, &d) in depths.iter().enumerate() {
        let mut left = a[i];
        let mut right = b[i];
        left[3] = left[3] + shift - ma;
        right[3] = right[3] - shift - mb;
        let diff = std::array::from_fn(|k| right[k] - left[k]);
        for zone in [0, if d < 6 { 1 } else { 2 }, if d < 2 { 3 } else { 4 }] {
            stats[zone].add(weights[i], [left, right, diff]);
        }
    }
    let rows = [
        stats[0].result()?,
        stats[1].result()?,
        stats[2].result()?,
        stats[3].result()?,
        stats[4].result()?,
    ];
    let full = rows[0];
    for i in [1, 3] {
        let (x, y) = (rows[i], rows[i + 1]);
        if x.n + y.n != full.n
            || (x.volume + y.volume - full.volume).abs() > TOL
            || (0..3).any(|j| {
                (x.pressure[j] + y.pressure[j] - full.pressure[j]).abs() > TOL
                    || (x.speed[j] + y.speed[j] - full.speed[j]).abs() > TOL
            })
        {
            return Err(invalid("分区不闭合"));
        }
    }
    Ok(rows)
}

pub struct Report {
    pub readings: [Reading; 2],
    pub pairs: Vec<[Metrics; 5]>,
    pub gauge_peak: f64,
}
pub fn audit_at(root: &Path) -> io::Result<Report> {
    let li = reference(root)?;
    let target = Grid::new(&li)?;
    let src = load_at(root)?;
    let mut depths = vec![usize::MAX; M.pow(3)];
    for i in 0..M {
        for j in 0..M {
            for k in 0..M {
                depths[target.row(i, j, k)] = depth([i, j, k]);
            }
        }
    }
    let first: Vec<_> = (0..depths.len()).map(|r| field(&li, r)).collect();
    let readings = [
        read::<2>(&target, &src, &li)?,
        read::<4>(&target, &src, &li)?,
    ];
    let (linear, cubic) = (&readings[0].field, &readings[1].field);
    let mut pairs = Vec::new();
    let mut gauge_peak = 0f64;
    for (a, b) in [(&first, linear), (&first, cubic), (linear, cubic)] {
        let base = compare(a, b, &li.cell_volumes, &depths, 0.)?;
        let shifted = compare(a, b, &li.cell_volumes, &depths, 1.)?;
        for (x, y) in base.iter().zip(shifted) {
            for (p, q) in x.pressure.iter().zip(y.pressure) {
                gauge_peak = gauge_peak.max((p - q).abs());
            }
        }
        if gauge_peak > TOL {
            return Err(invalid("压力平移检查失败"));
        }
        pairs.push(base);
    }
    Ok(Report {
        readings,
        pairs,
        gauge_peak,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn irregular_tensor_grid_and_edge_windows() {
        let axes = [
            vec![0., 0.1, 0.33, 0.8, 1.],
            vec![0., 0.4, 0.5, 0.7, 1.],
            vec![0., 0.2, 0.34, 0.9, 1.],
        ];
        let value = |[x, y, z]: [f64; 3]| [x - y * z, x * x * x * z * z, y * y - z, 4.];
        let f = |[i, j, k]: Index| value([axes[0][i], axes[1][j], axes[2][k]]);
        let mut peak = 0.;
        for q in [[0.01, 0.98, 0.5], [1., 0., 1.], [0.6, 0.5, 0.7]] {
            let v = sample::<4>(&axes, q, &f, &mut peak).unwrap();
            for (a, b) in v.into_iter().zip(value(q)) {
                assert!((a - b).abs() < 1e-12);
            }
            assert!((sample::<2>(&axes, q, &f, &mut peak).unwrap()[0] - value(q)[0]).abs() < 1e-12);
        }
        assert!(Line::<4>::new(&axes[0], 1.1).is_err());
        assert!(Line::<2>::new(&[1., 0.], 0.3).is_err());
        assert!(Line::<2>::new(&[0., 0.], 0.).is_err());
        assert!(sample::<4>(&axes, [0.4; 3], &|_| [f64::NAN; 4], &mut peak).is_err());
    }
    #[test]
    fn pressure_offset_nonuniform_weights_and_bands() {
        assert_eq!(depth([5, 42, 20]), 5);
        assert_eq!(depth([6, 42, 20]), 6);
        assert_eq!(depth([30, 47, 46]), 1);
        assert_eq!(depth([47, 45, 0]), 2);
        let a = [[0., 0., 0., 2.]; 3];
        let mut b = a;
        b[2][3] = 4.;
        let w = [1., 1., 2.];
        let depths = [0, 3, 7];
        let rows = compare(&a, &b, &w, &depths, 1.).unwrap();
        assert_eq!(rows[0].pressure, [0., 4., 4.]);
        assert_eq!(rows[1].pressure, [0., 2., 2.]);
        assert_eq!(rows[3].pressure, [0., 1., 1.]);
        assert_eq!(
            compare(&a, &b, &w, &depths, 0.).unwrap()[0].pressure,
            rows[0].pressure
        );
        assert!(compare(&a, &b, &[0.; 3], &depths, 0.).is_err());
        assert!(compare(&a, &b, &w, &[0; 3], 0.).is_err());
    }
}
