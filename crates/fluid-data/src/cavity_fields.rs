//! D16 单元中心场的发现性诊断，见 research/D16_AUDIT.md。

use crate::{
    CavityCase,
    cavity_grid::{Grid, Sum},
    invalid,
};
use std::io;

/// 中心剖面的中心坐标（m）与两种插值的速度（m/s）。
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub coordinate: f64,
    pub linear: f64,
    pub cubic: f64,
}

/// z=0.5 m 线性插值。坐标用 m，速度用 m/s，两种运动学压力用 m²/s²。
#[derive(Clone, Copy, Debug)]
pub struct Pixel {
    pub x: f64,
    pub y: f64,
    pub u: f64,
    pub v: f64,
    pub w: f64,
    pub p: f64,
    pub p_zero: f64,
}

#[derive(Debug)]
pub struct Analysis {
    /// 按源单元行号排列的 [原运动学压力, 体积加权去均值压力]，m²/s²。
    pub pressures: Vec<[f64; 2]>,
    /// 依次为 u(y)、v(x)、w(z)，沿实际中心坐标递增。
    pub profiles: [Vec<Sample>; 3],
    /// 从 y 最低层开始逐行存储，行内 x 递增。
    pub slice: Vec<Pixel>,
    /// 量纲沿用 SI。散度以 s⁻¹ 计，净通量以 m³/s 计。
    pub metrics: Vec<(&'static str, f64)>,
}

/// 在同一工况上核对 D16 网格、插值并统计场量。
pub fn analyse(case: &CavityCase) -> io::Result<Analysis> {
    analyse_grid(case, &Grid::new(case)?)
}

fn analyse_grid(case: &CavityCase, grid: &Grid) -> io::Result<Analysis> {
    let mean = |pressure: &[f64]| {
        let mut sum = Sum::default();
        for (&p, &volume) in pressure.iter().zip(&case.cell_volumes) {
            sum.add(p * volume);
        }
        sum.value / grid.stats.total_volume
    };
    let offset = mean(&case.pressure);
    let centered: Vec<_> = case.pressure.iter().map(|p| p - offset).collect();
    let mut metrics = vec![
        ("pressure_mean", offset),
        ("pressure_zero_mean", mean(&centered)),
    ];
    diagnostics(case, grid, &mut metrics);
    let (slice, deltas) = midplane(case, grid, &centered)?;
    metrics.extend(
        [
            "slice_u_max_delta",
            "slice_v_max_delta",
            "slice_w_max_delta",
            "slice_p_max_delta",
        ]
        .into_iter()
        .zip(deltas),
    );
    let profiles = [0, 1, 2].map(|component| profile(case, grid, component));
    for (label, line) in [
        "profile_u_max_delta",
        "profile_v_max_delta",
        "profile_w_max_delta",
    ]
    .into_iter()
    .zip(&profiles)
    {
        let mut delta = 0.0_f64;
        for point in line {
            let error = (point.linear - point.cubic).abs();
            if !error.is_finite() {
                return Err(invalid("中心剖面插值出现非有限值"));
            }
            delta = delta.max(error);
        }
        metrics.push((label, delta));
    }
    for pixel in &slice {
        if ![pixel.u, pixel.v, pixel.w, pixel.p, pixel.p_zero]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(invalid("中心切片插值出现非有限值"));
        }
    }
    for (name, value) in &metrics {
        if !value.is_finite() {
            return Err(invalid(format!("{name} 统计量出现非有限值")));
        }
    }
    Ok(Analysis {
        pressures: case
            .pressure
            .iter()
            .zip(centered)
            .map(|(&p, q)| [p, q])
            .collect(),
        profiles,
        slice,
        metrics,
    })
}

// 偶数分辨率网格的中间 N 层。N=2 和 N=4 分别给出线性与三次权重。
fn weights<const N: usize>(centers: &[f64]) -> [(usize, f64); N] {
    let start = (centers.len() - N) / 2;
    std::array::from_fn(|offset| {
        let i = start + offset;
        let mut w = 1.0;
        for j in start..start + N {
            if i != j {
                w *= (0.5 - centers[j]) / (centers[i] - centers[j]);
            }
        }
        (i, w)
    })
}

fn midplane(
    case: &CavityCase,
    grid: &Grid,
    centered: &[f64],
) -> io::Result<(Vec<Pixel>, [f64; 4])> {
    let [(k0, w0), (k1, w1)] = weights(&grid.centers[2]);
    let cubic = weights::<4>(&grid.centers[2]);
    let mut deltas = [0.0_f64; 4];
    let mut slice = Vec::with_capacity(grid.centers[0].len().pow(2));
    for (j, &y) in grid.centers[1].iter().enumerate() {
        for (i, &x) in grid.centers[0].iter().enumerate() {
            let a = grid.row(i, j, k0);
            let b = grid.row(i, j, k1);
            let [u, v, w] = [0, 1, 2].map(|d| w0 * case.velocity[a][d] + w1 * case.velocity[b][d]);
            let p = w0 * case.pressure[a] + w1 * case.pressure[b];
            let mut sums: [Sum; 4] = Default::default();
            for (k, weight) in cubic {
                let row = grid.row(i, j, k);
                let [cx, cy, cz] = case.velocity[row];
                for (sum, value) in sums.iter_mut().zip([cx, cy, cz, case.pressure[row]]) {
                    sum.add(weight * value);
                }
            }
            for (d, value) in [u, v, w, p].into_iter().enumerate() {
                let delta = (value - sums[d].value).abs();
                if !delta.is_finite() {
                    return Err(invalid("中面插值差出现非有限值"));
                }
                deltas[d] = deltas[d].max(delta);
            }
            slice.push(Pixel {
                x,
                y,
                u,
                v,
                w,
                p,
                p_zero: w0 * centered[a] + w1 * centered[b],
            });
        }
    }
    Ok((slice, deltas))
}

fn profile(case: &CavityCase, grid: &Grid, component: usize) -> Vec<Sample> {
    let axis = [1, 0, 2][component];
    let a = (axis + 1) % 3;
    let b = (axis + 2) % 3;
    let linear = [a, b].map(|d| weights::<2>(&grid.centers[d]));
    let cubic = [a, b].map(|d| weights::<4>(&grid.centers[d]));
    let mut line = Vec::new();
    for (pos, &coordinate) in grid.centers[axis].iter().enumerate() {
        let interpolate = |wa: &[(usize, f64)], wb: &[(usize, f64)]| {
            let mut cell = [0; 3];
            cell[axis] = pos;
            let mut value = Sum::default();
            for &(ia, u) in wa {
                cell[a] = ia;
                for &(ib, v) in wb {
                    cell[b] = ib;
                    let [i, j, k] = cell;
                    value.add(u * v * case.velocity[grid.row(i, j, k)][component]);
                }
            }
            value.value
        };
        line.push(Sample {
            coordinate,
            linear: interpolate(&linear[0], &linear[1]),
            cubic: interpolate(&cubic[0], &cubic[1]),
        });
    }
    line
}

#[derive(Default)]
struct Rms {
    squares: Sum,
    weights: Sum,
}

impl Rms {
    fn add_squared(&mut self, squared: f64, weight: f64) {
        self.squares.add(weight * squared);
        self.weights.add(weight);
    }

    fn value(&self) -> f64 {
        (self.squares.value / self.weights.value).sqrt()
    }
}

fn cells(n: usize) -> impl Iterator<Item = [usize; 3]> {
    (0..n.pow(3)).map(move |q| [q % n, q / n % n, q / (n * n)])
}

fn diagnostics(case: &CavityCase, grid: &Grid, metrics: &mut Vec<(&'static str, f64)>) {
    let n = grid.centers[0].len();
    let z = &grid.centers[2];
    let mirror_error = z
        .iter()
        .zip(z.iter().rev())
        .map(|(a, b)| (a + b - 1.0).abs())
        .fold(0.0, f64::max);
    let mut velocity = Rms::default();
    let mut pressure = Rms::default();
    for [i, j, k] in cells(n) {
        let row = grid.row(i, j, k);
        let opposite = grid.row(i, j, n - 1 - k);
        let volume = case.cell_volumes[row];
        let [u, v, w] = case.velocity[row];
        let [um, vm, wm] = case.velocity[opposite];
        velocity.add_squared(
            (u - um).powi(2) + (v - vm).powi(2) + (w + wm).powi(2),
            volume,
        );
        pressure.add_squared(
            (case.pressure[row] - case.pressure[opposite]).powi(2),
            volume,
        );
    }
    metrics.extend([
        ("mirror_z_max_abs", mirror_error),
        ("mirror_velocity_rms", velocity.value()),
        ("mirror_pressure_rms", pressure.value()),
    ]);
    let (walls, flux) = face_diagnostics(case, grid);
    for (name, wall) in [
        "wall_x0_rms",
        "wall_x1_rms",
        "wall_y0_rms",
        "wall_y1_rms",
        "wall_z0_rms",
        "wall_z1_rms",
    ]
    .into_iter()
    .zip(walls)
    {
        metrics.push((name, wall.value()));
    }
    let mut net = Sum::default();
    let mut all = Rms::default();
    let mut inner = Rms::default();
    let mut maximum = 0.0_f64;
    for ijk @ [i, j, k] in cells(n) {
        let row = grid.row(i, j, k);
        let volume = case.cell_volumes[row];
        let div = flux[row] / volume;
        net.add(flux[row]);
        all.add_squared(div * div, volume);
        maximum = maximum.max(div.abs());
        if ijk.into_iter().all(|q| q > 0 && q < n - 1) {
            inner.add_squared(div * div, volume);
        }
    }
    metrics.extend([
        ("divergence_rms", all.value()),
        ("divergence_inner_rms", inner.value()),
        ("divergence_max_abs", maximum),
        ("flux_sum", net.value),
    ]);
}

/// 第一层速度偏差的面积加权统计，以及按源行号排列的单元净流出量。
fn face_diagnostics(case: &CavityCase, grid: &Grid) -> ([Rms; 6], Vec<f64>) {
    let n = grid.centers[0].len();
    let mut walls: [Rms; 6] = Default::default();
    let mut flux = vec![0.0; case.velocity.len()];
    for ijk @ [i, j, k] in cells(n) {
        let row = grid.row(i, j, k);
        let [u, v, w] = case.velocity[row];
        let width = [0, 1, 2].map(|d| grid.edges[d][ijk[d] + 1] - grid.edges[d][ijk[d]]);
        for (d, &q) in ijk.iter().enumerate() {
            let area = width[(d + 1) % 3] * width[(d + 2) % 3];
            // 各面单独检查第一层。棱角处同一个中心可对多个面贡献。
            if q == 0 || q == n - 1 {
                let face = 2 * d + usize::from(q == n - 1);
                let lid = if face == 3 { 1.0 } else { 0.0 };
                walls[face].add_squared((u - lid).powi(2) + v * v + w * w, area);
            }
            // 外壁零通量。每个内面只从低坐标一侧重建，外流为正。
            if q + 1 < n {
                let mut next = ijk;
                next[d] += 1;
                let other = grid.row(next[0], next[1], next[2]);
                let x = &grid.centers[d];
                let t = (grid.edges[d][q + 1] - x[q]) / (x[q + 1] - x[q]);
                let flow = ((1.0 - t) * case.velocity[row][d] + t * case.velocity[other][d]) * area;
                flux[row] += flow;
                flux[other] -= flow;
            }
        }
    }
    (walls, flux)
}

#[cfg(test)]
mod tests;
