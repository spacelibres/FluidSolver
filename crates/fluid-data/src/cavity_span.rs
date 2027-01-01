//! D16 离线表示诊断。每个目标场参与最优投影，结果不能作为预测。
use crate::{
    CavityCase, D16, SteadyRe,
    cavity_grid::{Grid, Sum},
    invalid,
};
use std::{array, io};
const TOL: f64 = 1e-9;
type Matrix = [[f64; 4]; 4];

fn check(x: f64) -> io::Result<f64> {
    if x.is_finite() && x.abs() < TOL {
        Ok(x.abs())
    } else {
        Err(invalid(format!("核验余差异常 {x:e}")))
    }
}

fn dot(x: &[f64], y: &[f64], w: &[f64]) -> f64 {
    assert_eq!(x.len(), w.len());
    assert_eq!(y.len(), w.len());
    let mut sum = Sum::default();
    for ((a, b), v) in x.iter().zip(y).zip(w) {
        sum.add(*a * *b * *v);
    }
    sum.value
}
fn diff(x: &[f64], y: &[f64]) -> Vec<f64> {
    x.iter().zip(y).map(|(a, b)| a - b).collect()
}
fn subtract(x: &mut [f64], c: f64, y: &[f64]) {
    for (a, b) in x.iter_mut().zip(y) {
        *a -= c * b;
    }
}

struct Fit {
    residual: Vec<f64>,
    relative: f64,
    cross_error: f64,
    ortho_error: f64,
    identity_error: f64,
}

// 第一条路径显式正交化。第二条路径以末场为原点，解二元正规方程。
fn fit([a, b, c]: [&[f64]; 3], target: &[f64], w: &[f64]) -> io::Result<Fit> {
    if w.is_empty()
        || w.iter().any(|v| !v.is_finite() || *v <= 0.)
        || [a, b, c, target]
            .iter()
            .any(|v| v.len() != w.len() || v.iter().any(|x| !x.is_finite()))
    {
        return Err(invalid("不相容的样本或权重"));
    }
    let norm = |x: &[f64]| dot(x, x, w).sqrt();
    let scale = norm(target);
    if !scale.is_finite() || scale <= 0. {
        return Err(invalid("目标范数为零或非有限"));
    }
    let mut q = diff(b, a);
    let mut r = diff(c, a);
    let qn = norm(&q);
    let rn = norm(&r);
    if qn <= 0. || rn <= 0. {
        return Err(invalid("样本重复"));
    }
    for x in &mut q {
        *x /= qn;
    }
    for _ in 0..2 {
        let h = dot(&r, &q, w);
        subtract(&mut r, h, &q);
    }
    let d = norm(&r);
    if d <= 1e-10 * rn {
        return Err(invalid("样本近共线"));
    }
    for x in &mut r {
        *x /= d;
    }
    let mut ortho_error = 0_f64;
    for err in [dot(&q, &q, w) - 1., dot(&r, &r, w) - 1., dot(&q, &r, w)] {
        ortho_error = ortho_error.max(check(err)?);
    }
    let mut residual = diff(target, a);
    let h = dot(&residual, &q, w);
    let k = dot(&residual, &r, w);
    subtract(&mut residual, h, &q);
    subtract(&mut residual, k, &r);
    for v in [&q, &r] {
        ortho_error = ortho_error.max(check(dot(&residual, v, w) / scale)?);
    }
    let relative = norm(&residual) / scale;
    let projected = diff(target, &residual);
    // 仿射投影的直角边使用平面内原点 a，不把平面误当作过零子空间。
    let from_a = diff(target, a);
    let projected_a = diff(&projected, a);
    let identity_error = check(
        (dot(&from_a, &from_a, w)
            - dot(&projected_a, &projected_a, w)
            - dot(&residual, &residual, w))
            / (scale * scale),
    )?;

    let v = diff(b, c);
    let u = diff(a, c);
    let mut other = diff(target, c);
    let (vv, uv, uu) = (dot(&v, &v, w), dot(&u, &v, w), dot(&u, &u, w));
    let (vy, uy) = (dot(&other, &v, w), dot(&other, &u, w));
    let det = vv * uu - uv * uv;
    if !det.is_finite() || det <= 1e-12 * vv * uu {
        return Err(invalid("正规方程退化"));
    }
    subtract(&mut other, (vy * uu - uy * uv) / det, &v);
    subtract(&mut other, (uy * vv - vy * uv) / det, &u);
    let cross_error =
        check(relative - norm(&other) / scale)?.max(check(norm(&diff(&other, &residual)) / scale)?);
    Ok(Fit {
        residual,
        relative,
        cross_error,
        ortho_error,
        identity_error,
    })
}

fn spectrum(gram: Matrix) -> io::Result<([f64; 4], f64)> {
    let trace: f64 = (0..4).map(|i| gram[i][i]).sum();
    if !trace.is_finite() || trace <= 0. {
        return Err(invalid("没有有限的工况变化"));
    }
    let mut a = gram.map(|row| row.map(|x| x / trace));
    let mut vectors: Matrix = array::from_fn(|i| array::from_fn(|j| f64::from(i == j)));
    for _ in 0..32 {
        for i in 0..3 {
            for j in i + 1..4 {
                let off = a[i][j];
                if off.abs() <= 1e-16 {
                    continue;
                }
                let theta = 0.5 * (2. * off).atan2(a[j][j] - a[i][i]);
                let (s, c) = theta.sin_cos();
                let rotate = |row: &mut [f64; 4]| {
                    let (x, y) = (row[i], row[j]);
                    row[i] = c * x - s * y;
                    row[j] = s * x + c * y;
                };
                for row in &mut vectors {
                    rotate(row);
                }
                for row in &mut a {
                    rotate(row);
                }
                let (left, right) = a.split_at_mut(j);
                for (x, y) in left[i].iter_mut().zip(&mut right[0]) {
                    (*x, *y) = (c * *x - s * *y, s * *x + c * *y);
                }
            }
        }
    }
    let mut error = 0_f64;
    let mut fractions: [f64; 4] = array::from_fn(|i| a[i][i]);
    for (i, &lambda) in fractions.iter().enumerate() {
        let col: [f64; 4] = array::from_fn(|k| vectors[k][i]);
        let mut e2 = 0.;
        for j in 0..4 {
            let residual = dot(&gram[j], &col, &[1.; 4]) / trace - lambda * col[j];
            e2 += residual * residual;
            let other: [f64; 4] = array::from_fn(|k| vectors[k][j]);
            check(dot(&col, &other, &[1.; 4]) - f64::from(i == j))?;
        }
        error = error.max(check(e2.sqrt())?);
        if lambda < -1e-12 {
            return Err(invalid("Gram 矩阵有显著负特征值"));
        }
    }
    fractions.sort_by(|x, y| y.total_cmp(x));
    check(fractions.iter().sum::<f64>() - 1.)?;
    check(fractions[3])?;
    Ok((fractions, error))
}
fn gram(fields: &[Vec<f64>; 4], w: &[f64]) -> Matrix {
    let mean: Vec<f64> = (0..w.len())
        .map(|i| fields.iter().map(|x| x[i]).sum::<f64>() / 4.)
        .collect();
    let deltas = fields.each_ref().map(|x| diff(x, &mean));
    array::from_fn(|i| array::from_fn(|j| dot(&deltas[i], &deltas[j], w)))
}

struct Pair {
    a: usize,
    b: usize,
    weight: f64,
    lid: bool,
    nominal: bool,
    midpoint: bool,
}
fn pairs(grid: &Grid, n: usize) -> io::Result<Vec<Pair>> {
    let mut faces = Vec::new();
    for i in 0..n {
        for j in 0..n {
            for k in 0..n {
                let here = [i, j, k];
                for axis in 0..3 {
                    if here[axis] + 1 == n {
                        continue;
                    }
                    let mut near = here;
                    near[axis] += 1;
                    let width = |d: usize| grid.edges[d][here[d] + 1] - grid.edges[d][here[d]];
                    let area = width((axis + 1) % 3) * width((axis + 2) % 3);
                    let distance = grid.centers[axis][near[axis]] - grid.centers[axis][here[axis]];
                    let center_y = 0.5 * (grid.centers[1][j] + grid.centers[1][near[1]]);
                    let y = if axis == 1 {
                        grid.edges[1][j + 1]
                    } else {
                        grid.centers[1][j]
                    };
                    if distance <= 0. || area <= 0. || !(area / distance).is_finite() {
                        return Err(invalid("面距离或面积异常"));
                    }
                    faces.push(Pair {
                        a: grid.row(i, j, k),
                        b: grid.row(near[0], near[1], near[2]),
                        weight: area / distance,
                        lid: y >= 23. / 24.,
                        nominal: (j + near[1] + 1) * 12 >= 23 * n,
                        midpoint: center_y >= 23. / 24.,
                    });
                }
            }
        }
    }
    if faces.len() != grid.stats.internal_faces {
        return Err(invalid("内面数不符"));
    }
    Ok(faces)
}

fn gradient(
    f: &[f64],
    channels: usize,
    faces: &[Pair],
    near_lid: fn(&Pair) -> bool,
) -> io::Result<(f64, f64)> {
    let mut total = Sum::default();
    let mut lid = Sum::default();
    for face in faces {
        let mut d2 = 0.;
        for k in 0..channels {
            d2 += (f[face.b * channels + k] - f[face.a * channels + k]).powi(2);
        }
        total.add(face.weight * d2);
        if near_lid(face) {
            lid.add(face.weight * d2);
        }
    }
    if !total.value.is_finite() {
        return Err(invalid("差商溢出"));
    }
    Ok((total.value.sqrt(), lid.value))
}

fn pressure(case: &CavityCase) -> Vec<f64> {
    let mut sum = Sum::default();
    let mut vol = Sum::default();
    for (&v, &p) in case.cell_volumes.iter().zip(&case.pressure) {
        sum.add(v * p);
        vol.add(v);
    }
    case.pressure
        .iter()
        .map(|p| p - sum.value / vol.value)
        .collect()
}

pub struct Comparison {
    pub re: u32,
    pub rms: f64,
    pub gradient: f64,
    pub lid_energy_fraction: f64,
    pub nominal_fraction: f64,
    pub relative: f64,
    pub gradient_relative: f64,
    pub cross_error: f64,
    pub ortho_error: f64,
    pub identity_error: f64,
}
pub struct Report {
    pub quantity: &'static str,
    pub fractions: [f64; 4],
    pub eigen_error: f64,
    pub faces: usize,
    pub lid_faces: usize,
    pub nominal_faces: usize,
    pub mid_disagree: usize,
    pub comparisons: Vec<Comparison>,
}

fn study(cases: &[CavityCase; 4], faces: &[Pair], velocity: bool) -> io::Result<Report> {
    let channels = if velocity { 3 } else { 1 };
    let fields = cases.each_ref().map(|c| {
        if velocity {
            c.velocity.as_flattened().to_vec()
        } else {
            pressure(c)
        }
    });
    let volume = &cases[0].cell_volumes;
    let weights: Vec<f64> = volume
        .iter()
        .flat_map(|&v| std::iter::repeat_n(v, channels))
        .collect();
    let (fractions, eigen_error) = spectrum(gram(&fields, &weights))?;
    let mut comparisons = Vec::new();
    for (j, target) in fields.iter().enumerate() {
        let mut train = fields
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != j)
            .map(|(_, v)| v.as_slice());
        let reference = fit(array::from_fn(|_| train.next().unwrap()), target, &weights)?;
        let (grad, lid) = gradient(target, channels, faces, |f| f.lid)?;
        let (_, nominal) = gradient(target, channels, faces, |f| f.nominal)?;
        if grad <= 0. {
            return Err(invalid("目标无梯度"));
        }
        let (resid_grad, _) = gradient(&reference.residual, channels, faces, |f| f.lid)?;
        comparisons.push(Comparison {
            re: cases[j].re.value(),
            rms: (dot(target, target, &weights) / volume.iter().sum::<f64>()).sqrt(),
            gradient: grad,
            lid_energy_fraction: lid / (grad * grad),
            nominal_fraction: nominal / (grad * grad),
            relative: reference.relative,
            gradient_relative: resid_grad / grad,
            cross_error: reference.cross_error,
            ortho_error: reference.ortho_error,
            identity_error: reference.identity_error,
        });
    }
    Ok(Report {
        quantity: if velocity { "U" } else { "p" },
        fractions,
        eigen_error,
        faces: faces.len(),
        lid_faces: faces.iter().filter(|f| f.lid).count(),
        nominal_faces: faces.iter().filter(|f| f.nominal).count(),
        mid_disagree: faces.iter().filter(|f| f.lid != f.midpoint).count(),
        comparisons,
    })
}

pub fn audit() -> io::Result<[Report; 2]> {
    let data = D16::open()?;
    let mut cases = Vec::new();
    for re in SteadyRe::ALL {
        cases.push(data.read_case(re)?);
    }
    let cases: [CavityCase; 4] = cases.try_into().map_err(|_| invalid("工况数错误"))?;
    let a = &cases[0];
    for b in &cases[1..] {
        if a.cell_volumes != b.cell_volumes
            || a.cell_centers != b.cell_centers
            || a.hex_cells != b.hex_cells
            || a.points != b.points
        {
            return Err(invalid("网格、索引或体积不一致"));
        }
    }
    let faces = pairs(&Grid::new(a)?, 48)?;
    Ok([study(&cases, &faces, true)?, study(&cases, &faces, false)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weighted_affine_plane_is_not_a_linear_subspace() {
        let (a, b, c) = ([0., 0., 3.], [1., 0., 3.], [0., 1., 3.]);
        let w = [1., 2., 4.];
        let r = fit([&a, &b, &c], &[2., 3., 4.], &w).unwrap();
        assert_eq!(r.residual[2], 1.);
        assert!((r.relative - 2. / 86_f64.sqrt()).abs() < 1e-12);
        assert!(fit([&a, &c, &b], &[2., 3., 3.], &w).unwrap().relative < 1e-12);
        assert!(fit([&a, &b, &b], &c, &w).is_err());
        assert!(fit([&a, &b, &c], &[0.; 3], &w).is_err());
        assert!(fit([&a, &b, &c], &c, &[1., -1., 1.]).is_err());
    }

    #[test]
    fn centered_rank_one_and_three_have_known_spectra() {
        let rank_one = [vec![1.], vec![2.], vec![3.], vec![4.]];
        let (values, _) = spectrum(gram(&rank_one, &[1.])).unwrap();
        assert!((values[0] - 1.).abs() < 1e-12);
        let full: [Vec<f64>; 4] = array::from_fn(|i| (0..4).map(|j| f64::from(i == j)).collect());
        let (values, _) = spectrum(gram(&full, &[1.; 4])).unwrap();
        for x in &values[..3] {
            assert!((x - 1. / 3.).abs() < 1e-12);
        }
        assert!(spectrum([[0.; 4]; 4]).is_err());
    }

    #[test]
    fn face_area_over_distance_and_vector_channels() {
        let edges = [
            Pair {
                a: 0,
                b: 1,
                weight: 2.,
                lid: false,
                nominal: false,
                midpoint: false,
            },
            Pair {
                a: 1,
                b: 2,
                weight: 0.5,
                lid: true,
                nominal: true,
                midpoint: true,
            },
        ];
        let (norm, lid) = gradient(&[1., 2., 4., 6., 4., 8.], 2, &edges, |f| f.lid).unwrap();
        assert_eq!(lid, 2.);
        assert!((norm * norm - 52.).abs() < 1e-12);
    }
}

#[test]
#[ignore = "需要 D16 方腔发现档"]
fn four_cases_are_not_well_represented_by_the_other_three() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(crate::PATH);
    let data = D16::from_bytes(std::fs::read(path).unwrap()).unwrap();
    let cases = SteadyRe::ALL.map(|re| data.read_case(re).unwrap());
    let faces = pairs(&Grid::new(&cases[0]).unwrap(), 48).unwrap();
    let u = study(&cases, &faces, true).unwrap();
    let p = study(&cases, &faces, false).unwrap();
    assert_eq!(
        (u.faces, u.lid_faces, u.nominal_faces, u.mid_disagree),
        (324864, 11328, 13632, 0)
    );
    assert!((u.fractions[2] - 0.01641804344671).abs() < 1e-10);
    assert!((p.fractions[2] - 0.00120342954539).abs() < 1e-10);
    for (velocity, pressure) in u.comparisons.iter().zip(&p.comparisons) {
        assert!(velocity.relative > 0.1 && pressure.relative > 0.1);
        assert!(velocity.gradient_relative > velocity.relative);
        assert!(pressure.gradient_relative < pressure.relative);
        assert!(velocity.lid_energy_fraction < velocity.nominal_fraction);
        assert!(pressure.lid_energy_fraction < pressure.nominal_fraction);
    }
}
