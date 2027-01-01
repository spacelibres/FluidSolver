//! 固定版 D02 首组。原始字段只在本地用于尺度诊断。
use super::{Coverage, Fields, N, Prefixes, ROOT, check_regimes, indices, invalid};
use std::io;

pub mod balance;
mod neighborhood;
pub use neighborhood::BANDS;
mod partition;
pub use partition::{Bucket, Partition, Region};

pub const STEPS: [f64; 2] = [2. / 128., 2. / 127.];
pub const STRIDES: [usize; 3] = [1, 2, 4];
pub const VISCOSITY: [f64; 2] = [1., 2.];
pub const PRESSURE: [f64; 3] = [-1., 0., 1.];

#[derive(Debug, Default)]
pub struct Axis {
    pub edges: usize,
    pub max_jump: f64,
    pub violations: [usize; 2],
}
#[derive(Debug)]
pub struct Geometry {
    pub axes: [Axis; 3],
    pub centers: usize,
    pub quartiles: [f64; 3],
}

// 用相邻 Float32 的较大间隔包围末次舍入。有限端点缺邻居则拒绝。
fn radius(x: f32) -> io::Result<f64> {
    let lo = x.next_down();
    let hi = x.next_up();
    if !lo.is_finite() || !hi.is_finite() {
        return Err(invalid("末次舍入界缺少相邻有限数"));
    }
    let x = f64::from(x);
    Ok((x - f64::from(lo)).max(f64::from(hi) - x))
}

impl Axis {
    fn observe(&mut self, x: f32, y: f32) -> io::Result<()> {
        let jump = (f64::from(x) - f64::from(y)).abs();
        self.edges += 1;
        self.max_jump = self.max_jump.max(jump);
        let slack = (radius(x)? + radius(y)?).next_up();
        for (count, h) in self.violations.iter_mut().zip(STEPS) {
            if jump.next_down() > (h.next_up() + slack).next_up() {
                *count += 1;
            }
        }
        Ok(())
    }
}

fn geometry(sdf: &[f32], n: usize) -> io::Result<Geometry> {
    let mut axes = [Axis::default(), Axis::default(), Axis::default()];
    let mut norms = Vec::new();
    for (i, &x) in sdf.iter().enumerate() {
        if x <= 0. {
            continue;
        }
        let pos = indices(i, n);
        let mut valid = true;
        let mut g = 0.;
        for (axis, d) in [n * n, n, 1].into_iter().enumerate() {
            if pos[axis] + 1 >= n || sdf[i + d] <= 0. {
                valid = false;
                continue;
            }
            axes[axis].observe(x, sdf[i + d])?;
            if pos[axis] == 0 || sdf[i - d] <= 0. {
                valid = false;
                continue;
            }
            g += ((f64::from(sdf[i + d]) - f64::from(sdf[i - d])) * 0.5).powi(2);
        }
        if valid {
            norms.push(g.sqrt());
        }
    }
    if norms.is_empty() {
        return Err(invalid("无正区梯度中心"));
    }
    norms.sort_unstable_by(f64::total_cmp);
    let centers = norms.len();
    let quartiles = [1, 2, 3].map(|k| norms[(centers - 1) * k / 4]);
    Ok(Geometry {
        axes,
        centers,
        quartiles,
    })
}

#[derive(Debug)]
pub struct Gauge {
    pub points: usize,
    pub zeros: usize,
    pub anchor: Option<[usize; 3]>,
    pub sum: [f64; 2],
}
fn gauge(sdf: &[f32], pressure: &[f32], n: usize) -> io::Result<Gauge> {
    let mut points = 0;
    let mut zeros = 0;
    let mut anchor = None;
    let mut sum = [0_f64; 2];
    for (i, (&s, &p)) in sdf.iter().zip(pressure).enumerate() {
        if s <= 0. {
            continue;
        }
        points += 1;
        if p == 0. {
            zeros += 1;
            anchor = Some(indices(i, n));
        }
        let r = radius(p)?;
        let x = f64::from(p);
        sum[0] = (sum[0] + (x - r).next_down()).next_down();
        sum[1] = (sum[1] + (x + r).next_up()).next_up();
    }
    if zeros != 1 {
        anchor = None;
    }
    if points == 0 || !sum.iter().all(|v| v.is_finite()) {
        return Err(invalid("正区压力和异常"));
    }
    Ok(Gauge {
        points,
        zeros,
        anchor,
        sum,
    })
}

fn interior(sdf: &[f32], n: usize) -> Vec<usize> {
    (0..sdf.len())
        .filter(|&i| {
            sdf[i] > 0.
                && indices(i, n).into_iter().all(|x| x >= 8 && x + 8 < n)
                && [n * n, n, 1]
                    .into_iter()
                    .all(|d| (1..=8).all(|s| sdf[i - d * s] > 0. && sdf[i + d * s] > 0.))
        })
        .collect()
}

#[derive(Debug, Clone, Copy)]
pub struct Candidate {
    pub h: f64,
    pub a: f64,
    pub b: f64,
    pub score: f64,
}
fn menu() -> [Candidate; 12] {
    std::array::from_fn(|i| Candidate {
        h: STEPS[i / 6],
        a: VISCOSITY[(i / 3) % 2],
        b: PRESSURE[i % 3],
        score: 0.,
    })
}

fn terms(f: &Fields, n: usize, i: usize, s: usize) -> [[f64; 3]; 3] {
    let width = s as f64;
    let mut terms = [[0.; 3]; 3];
    for (axis, d) in [n * n * s, n * s, s].into_iter().enumerate() {
        let diff = |c: usize| (f64::from(f[c][i + d]) - f64::from(f[c][i - d])) / (2. * width);
        terms[axis][1] = diff(5);
        let u = f64::from(f[axis + 2][i]);
        for (k, row) in terms.iter_mut().enumerate() {
            row[0] += u * diff(k + 2);
            let v = &f[k + 2];
            row[2] +=
                (f64::from(v[i + d]) - f64::from(v[i])) + (f64::from(v[i - d]) - f64::from(v[i]));
        }
    }
    for row in &mut terms {
        row[2] /= width * width * f64::from(f[1][i]);
    }
    terms
}

type Terms = [[f64; 3]; 3];
pub const WIDTHS: [usize; 3] = [1, 3, 5];

fn cube(i: usize, n: usize, w: usize) -> impl Iterator<Item = usize> {
    let base = i - w / 2 * (n * n + n + 1);
    (0..w).flat_map(move |x| {
        (0..w).flat_map(move |y| (0..w).map(move |z| base + x * n * n + y * n + z))
    })
}

fn blocks(centers: &[usize], n: usize) -> Vec<usize> {
    let mut valid = vec![false; n * n * n];
    for &i in centers {
        valid[i] = true;
    }
    centers
        .iter()
        .copied()
        .filter(|&i| indices(i, n).iter().all(|x| x % 5 == 0) && cube(i, n, 5).all(|j| valid[j]))
        .collect()
}

fn local(f: &Fields, n: usize, i: usize, w: usize) -> Terms {
    let mut sum = [[0.; 3]; 3];
    for j in cube(i, n, w) {
        for (target, row) in sum.iter_mut().zip(terms(f, n, j, 1)) {
            for (s, x) in target.iter_mut().zip(row) {
                *s += x;
            }
        }
    }
    sum.map(|row| row.map(|v| v / (w * w * w) as f64))
}

fn scores(f: &Fields, n: usize, centers: &[usize], s: usize) -> io::Result<[Candidate; 12]> {
    evaluate(centers.iter().map(|&i| terms(f, n, i, s)))
}
fn evaluate(points: impl Iterator<Item = Terms>) -> io::Result<[Candidate; 12]> {
    let mut rows = menu();
    let mut squares = [0_f64; 3];
    let weights = rows.map(|r| r.a / r.h);
    for point in points {
        for [c, g, v] in point {
            squares[0] += c * c;
            squares[1] += g * g;
            squares[2] += v * v;
            for (r, &k) in rows.iter_mut().zip(&weights) {
                let residual = c + r.b * g - k * v;
                r.score += residual * residual;
            }
        }
    }
    let [c, g, v] = squares.map(f64::sqrt);
    let denom = c + g + 128. * v;
    if !denom.is_finite() || denom == 0. {
        return Err(invalid("无动量尺度"));
    }
    for r in &mut rows {
        r.score = r.score.sqrt() / denom;
        if !r.score.is_finite() {
            return Err(invalid("动量残差非有限"));
        }
    }
    Ok(rows)
}

#[derive(Debug)]
pub struct Sample {
    pub re: f32,
    pub partition: Partition,
    pub gauge: Gauge,
    pub scores: [[Candidate; 12]; 3],
    pub local: [[Candidate; 12]; 3],
}
#[derive(Debug)]
pub struct Report {
    pub geometry: Geometry,
    pub centers: usize,
    pub samples: Vec<Sample>,
    pub blocks: usize,
}

pub fn audit_at(root: &std::path::Path) -> io::Result<Report> {
    scan(root, |_, _, _, _| Ok(()))
}

// 额外检查与旧表共用同一次解码、字段身份核对和中心集合。
fn scan(
    root: &std::path::Path,
    mut inspect: impl FnMut(&Fields, &[usize], &[u8], &Partition) -> io::Result<()>,
) -> io::Result<Report> {
    let mut reader = Prefixes::open(&root.join(ROOT), Coverage::FirstGroup)?;
    let mut samples = Vec::new();
    let mut field = reader.next_case()?;
    let first = field[0].clone();
    let geometry = geometry(&first, N)?;
    let centers = interior(&first, N);
    let common = blocks(&centers, N);
    let distance = neighborhood::distances(&first, N);
    for j in 0..Coverage::FirstGroup.count() {
        if j > 0 {
            field = reader.next_case()?;
        }
        let re = field[1][0];
        if re <= 0.
            || field[1].iter().any(|&v| v != re)
            || field[0]
                .iter()
                .zip(&first)
                .any(|(x, y)| x.to_bits() != y.to_bits())
        {
            return Err(invalid("首组几何或雷诺数异常"));
        }
        let [a, b, c] = STRIDES.map(|s| scores(&field, N, &centers, s));
        let [x, y, z] = WIDTHS.map(|w| evaluate(common.iter().map(|&i| local(&field, N, i, w))));
        let partition = partition::partition(&field, N, &centers, &common, &distance)?;
        inspect(&field, &centers, &distance, &partition)?;
        samples.push(Sample {
            partition,
            local: [x?, y?, z?],
            re,
            gauge: gauge(&first, &field[5], N)?,
            scores: [a?, b?, c?],
        });
    }
    check_regimes(&samples.iter().map(|r| r.re).collect::<Vec<_>>())?;
    Ok(Report {
        geometry,
        centers: centers.len(),
        blocks: common.len(),
        samples,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn affine_distance_detects_wrong_step() {
        let n = 6;
        for (k, h) in STEPS.into_iter().enumerate() {
            let x = (0..n * n * n)
                .map(|i| (1. + indices(i, n)[1] as f64 * h) as f32)
                .collect::<Vec<_>>();
            let g = geometry(&x, n).unwrap();
            assert_eq!(g.centers, 64);
            assert!((g.quartiles[1] - h).abs() < 1e-7);
            assert_eq!(g.axes[1].violations, [k * 180, 0]);
            assert_eq!(g.axes[0].max_jump, 0.);
        }
    }
    #[test]
    fn outward_rounding_avoids_false_rejection() {
        let mut a = Axis::default();
        a.observe(1., 1.015625_f32.next_up()).unwrap();
        assert_eq!(a.violations, [0; 2]);
        a.observe(1., 1.017).unwrap();
        assert_eq!(a.violations, [1; 2]);
        assert!(a.observe(1., f32::MAX).is_err());
        assert!(radius(0.).unwrap() > 0.);
    }
    #[test]
    fn gauge_masks_and_detects_multiple_zeros() {
        let mut p = [0., 1., -1., 0., 0., 0., 0., 0.];
        let sdf = [1., 1., 1., -1., -1., -1., -1., -1.];
        let g = gauge(&sdf, &p, 2).unwrap();
        assert_eq!(g.anchor, Some([0; 3]));
        assert!(g.sum[0] < 0. && g.sum[1] > 0.);
        p[2] = 0.;
        assert_eq!(gauge(&sdf, &p, 2).unwrap().anchor, None);
        p[0] = 1.;
        let g = gauge(&sdf, &p, 2).unwrap();
        assert_eq!(g.anchor, Some([0, 1, 0]));
        assert!(g.sum[0] > 0.);
        assert!(gauge(&[-1.; 8], &p, 2).is_err());
    }
    #[test]
    fn mask_must_hold_along_entire_ray() {
        let mut sdf = vec![1.; 17usize.pow(3)];
        let center = sdf.len() / 2;
        assert_eq!(interior(&sdf, 17), [center]);
        sdf[center - 3 * 17] = 0.;
        assert!(interior(&sdf, 17).is_empty());
    }
    #[test]
    fn manufactured_shear_balance_and_pressure_shift() {
        // u = y², v=w=0, R=128, p=2x。a=2, h=2/128 满足 G=128V。
        let n = 19;
        let mut f: Fields = std::array::from_fn(|_| vec![0.; n * n * n]);
        for i in 0..n * n * n {
            let [x, y, _] = indices(i, n);
            f[0][i] = 1.;
            f[1][i] = 128.;
            f[2][i] = (y * y) as f32;
            f[5][i] = 2. * x as f32;
        }
        let centers = interior(&f[0], n);
        for s in STRIDES {
            for r in scores(&f, n, &centers, s).unwrap() {
                assert_eq!(r.score == 0., r.a == 2. && r.b == 1. && r.h == STEPS[0]);
            }
            f[5].iter_mut().for_each(|p| *p += 32.);
        }
        f[2].fill(0.);
        f[5].fill(0.);
        assert!(scores(&f, n, &centers, 1).is_err());
    }
    #[test]
    fn common_block_and_average_after_product() {
        let n = 21;
        let mut f: Fields = std::array::from_fn(|_| vec![1.; n * n * n]);
        let i = n * n * n / 2;
        assert_eq!(blocks(&interior(&f[0], n), n), [i]);
        f[0][i + 2 * n * n + 2 * n + 2] = 0.;
        assert!(blocks(&interior(&f[0], n), n).is_empty());
        // u=x², (u·D)u=2x³；中心 x=10，五点均值为 2120。
        for (j, v) in f[2].iter_mut().enumerate() {
            *v = indices(j, n)[0].pow(2) as f32;
        }
        assert_eq!(local(&f, n, i, 1), terms(&f, n, i, 1));
        assert_eq!(local(&f, n, i, 5)[0], [2120., 0., 2.]);
        assert_eq!(local(&f, n, i, 3)[0], [2040., 0., 2.]);
    }
    #[test]
    fn advective_term_and_axis_order() {
        let n = 5;
        let mut f: Fields = std::array::from_fn(|_| vec![1.; n * n * n]);
        for i in 0..n * n * n {
            let [x, y, z] = indices(i, n).map(|x| x as f32);
            f[2][i] = y;
            f[3][i] = 2. * z;
            f[4][i] = 3. * x;
            f[5][i] = x - 2. * y + 3. * z;
        }
        assert_eq!(
            terms(&f, n, 62, 2),
            [[4., 1., 0.], [12., -2., 0.], [6., 3., 0.]]
        );
    }
}
