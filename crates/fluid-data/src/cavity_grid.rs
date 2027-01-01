//! D16 稳态方腔的笛卡尔索引。只接受单位立方体上的轴对齐六面体网格。

use crate::{CavityCase, invalid};
use std::io;

#[derive(Clone, Copy, Debug, Default)]
pub struct GridStats {
    pub internal_faces: usize,
    pub boundary_faces: usize,
    /// 源文件权重之和（m³）。
    pub total_volume: f64,
    /// 顶点重建的各单元体积之和（m³）。
    pub box_volume: f64,
    /// 顶点坐标与名义等距坐标的最大绝对差（m）。
    pub max_coordinate_error: f64,
    /// 单元中心坐标与重建中点的最大绝对差（m）。
    pub max_center_error: f64,
    /// 源体积与重建体积的最大绝对差（m³）。
    pub max_volume_error: f64,
    /// 相对误差分母为重建体积。
    pub max_relative_volume_error: f64,
}

/// 三个轴依次为 x、y、z。坐标均为源文件实值，单位为 m。
pub struct Grid {
    pub centers: [Vec<f64>; 3],
    pub edges: [Vec<f64>; 3],
    pub stats: GridStats,
    n: usize,
    rows: Vec<usize>,
    nodes: Vec<usize>,
}

impl Grid {
    /// 核对 D16 的 48³ 个单元以及 49³ 个顶点。
    pub fn new(case: &CavityCase) -> io::Result<Self> {
        Self::build(case, 48)
    }

    /// 按单元下标查源文件行号，各下标必须小于 48。
    pub fn row(&self, i: usize, j: usize, k: usize) -> usize {
        self.rows[index([i, j, k], self.n)]
    }

    /// 按顶点下标查源文件行号，各下标必须小于 49。
    pub fn node(&self, i: usize, j: usize, k: usize) -> usize {
        self.nodes[index([i, j, k], self.n + 1)]
    }

    pub(crate) fn build(case: &CavityCase, n: usize) -> io::Result<Self> {
        let cells = n.pow(3);
        if case.points.len() != (n + 1).pow(3)
            || [
                case.velocity.len(),
                case.pressure.len(),
                case.cell_centers.len(),
                case.cell_volumes.len(),
                case.hex_cells.len(),
            ]
            .into_iter()
            .any(|len| len != cells)
        {
            return Err(invalid("方腔网格或场的行数不符"));
        }
        case.validate()?;
        let mut grid = Self {
            n,
            edges: std::array::from_fn(|_| vec![f64::NAN; n + 1]),
            centers: std::array::from_fn(|_| vec![f64::NAN; n]),
            nodes: vec![usize::MAX; case.points.len()],
            rows: vec![usize::MAX; cells],
            stats: GridStats::default(),
        };

        // 每个槽至多写一次，槽数与源行数相同，故无空洞。所有相邻单元
        // 必须引用同一组全局角点编号，正向六面体的共享面法向相反。
        for (id, &point) in case.points.iter().enumerate() {
            let ijk = point.map(|x| (x * n as f64).round() as usize);
            for (axis, i) in ijk.into_iter().enumerate() {
                let x = point[axis];
                let error = (x - i as f64 / n as f64).abs();
                // D16 的 i/48 可按 binary32 舍入复现。单位区间最大半步为 2^-25。
                if i > n
                    || error > f64::from(f32::EPSILON) / 4.0
                    || (i == 0 || i == n) && error != 0.0
                {
                    return Err(invalid(format!("顶点 {id} 偏离单位立方体等距格点")));
                }
                register(&mut grid.edges[axis][i], x)?;
                grid.stats.max_coordinate_error = grid.stats.max_coordinate_error.max(error);
            }
            assign(&mut grid.nodes[index(ijk, n + 1)], id)?;
        }

        let mut weights = Sum::default();
        let mut boxes = Sum::default();
        for (row, &center) in case.cell_centers.iter().enumerate() {
            let ijk = center.map(|x| (x * n as f64).floor() as usize);
            let mut volume = 1.0;
            for (axis, i) in ijk.into_iter().enumerate() {
                if i >= n {
                    return Err(invalid(format!("单元 {row} 中心越界")));
                }
                let edge = &grid.edges[axis];
                let error = (center[axis] - (edge[i] + edge[i + 1]) * 0.5).abs();
                if error > 4.0 * f64::EPSILON {
                    return Err(invalid(format!("单元 {row} 中心与顶点中点不符")));
                }
                register(&mut grid.centers[axis][i], center[axis])?;
                grid.stats.max_center_error = grid.stats.max_center_error.max(error);
                volume *= edge[i + 1] - edge[i];
                // 仅从低坐标侧单元计共享面，两端各计一个外表面。
                grid.stats.internal_faces += usize::from(i + 1 < n);
                grid.stats.boundary_faces += usize::from(i == 0) + usize::from(i + 1 == n);
            }
            assign(&mut grid.rows[index(ijk, n)], row)?;
            grid.check_hex(ijk, case.hex_cells[row], row)?;
            let weight = case.cell_volumes[row];
            let error = (weight - volume).abs();
            let relative = error / volume;
            if volume <= 0.0 || relative > 8.0 * f64::EPSILON {
                return Err(invalid(format!("单元 {row} 体积与顶点重建值不符")));
            }
            grid.stats.max_volume_error = grid.stats.max_volume_error.max(error);
            grid.stats.max_relative_volume_error =
                grid.stats.max_relative_volume_error.max(relative);
            weights.add(weight);
            boxes.add(volume);
        }
        grid.stats.total_volume = weights.value;
        grid.stats.box_volume = boxes.value;
        if (weights.value - 1.0).abs() > 16.0 * f64::EPSILON
            || (boxes.value - 1.0).abs() > 16.0 * f64::EPSILON
        {
            return Err(invalid("单位立方体的体积和不符"));
        }
        Ok(grid)
    }

    fn check_hex(&self, [i, j, k]: [usize; 3], ids: [i32; 8], row: usize) -> io::Result<()> {
        // VTK 0→1、0→3、0→4 构成右手正交基，其他点由这三条棱唯一确定。
        let corners = [
            [0, 0, 0],
            [1, 0, 0],
            [1, 1, 0],
            [0, 1, 0],
            [0, 0, 1],
            [1, 0, 1],
            [1, 1, 1],
            [0, 1, 1],
        ];
        let expected = corners.map(|[x, y, z]| self.node(i + x, j + y, k + z));
        let mut p = [[0_i32; 3]; 8];
        for (v, id) in ids.into_iter().enumerate() {
            let pos = expected
                .iter()
                .position(|&node| node == id as usize)
                .ok_or_else(|| invalid(format!("单元 {row} 含非本格顶点")))?;
            p[v] = corners[pos].map(|x| x as i32);
        }
        let [a, b, c] = [1, 3, 4].map(|v| std::array::from_fn::<_, 3, _>(|d| p[v][d] - p[0][d]));
        let cross = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let unit = |v: [i32; 3]| v.iter().map(|x| x.abs()).sum::<i32>() == 1;
        if !unit(a) || !unit(b) || !unit(c) || cross != c {
            return Err(invalid(format!("单元 {row} 棱或朝向不合法")));
        }
        for (v, offset) in corners.into_iter().enumerate() {
            let [x, y, z] = offset.map(|q| q as i32);
            if p[v] != std::array::from_fn(|d| p[0][d] + x * a[d] + y * b[d] + z * c[d]) {
                return Err(invalid(format!("单元 {row} 有重复顶点或扭转的面")));
            }
        }
        Ok(())
    }
}

fn index([i, j, k]: [usize; 3], n: usize) -> usize {
    assert!(i < n && j < n && k < n);
    i + n * (j + n * k)
}

fn register(slot: &mut f64, value: f64) -> io::Result<()> {
    if !slot.is_nan() && *slot != value {
        return Err(invalid("同一轴向平面坐标不一致"));
    }
    *slot = value;
    Ok(())
}

fn assign(slot: &mut usize, row: usize) -> io::Result<()> {
    if *slot != usize::MAX {
        return Err(invalid(format!("行 {row} 与行 {slot} 的格位重复")));
    }
    *slot = row;
    Ok(())
}

// Kahan 补偿求和，控制约十万项累加的舍入误差。
#[derive(Default)]
pub(crate) struct Sum {
    pub(crate) value: f64,
    correction: f64,
}

impl Sum {
    pub(crate) fn add(&mut self, term: f64) {
        let y = term - self.correction;
        let next = self.value + y;
        self.correction = (next - self.value) - y;
        self.value = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{D16, PATH, SteadyRe};

    // 单元按 z 最快遍历，顶点按 x 最快逆序存储。
    fn fixture() -> CavityCase {
        let mut case = CavityCase {
            re: SteadyRe::new(100).unwrap(),
            velocity: vec![[0.0; 3]; 8],
            pressure: vec![0.0; 8],
            cell_centers: vec![],
            cell_volumes: vec![0.125; 8],
            points: vec![],
            hex_cells: vec![],
        };
        for z in 0..3 {
            for y in 0..3 {
                for x in 0..3 {
                    case.points.push([x, y, z].map(|v| v as f64 / 2.0));
                }
            }
        }
        case.points.reverse();
        for x in 0..2 {
            for y in 0..2 {
                for z in 0..2 {
                    case.cell_centers
                        .push([x, y, z].map(|v| v as f64 / 2.0 + 0.25));
                    let start = 26 - x - 3 * y - 9 * z;
                    case.hex_cells
                        .push([0, 1, 4, 3, 9, 10, 13, 12].map(|offset| start - offset));
                }
            }
        }
        case.cell_centers.swap(1, 6);
        case.hex_cells.swap(1, 6);
        case
    }

    #[test]
    fn maps_permuted_cells_and_vertices() {
        let case = fixture();
        assert!(Grid::new(&case).is_err());
        let grid = Grid::build(&case, 2).unwrap();
        assert_eq!(grid.row(0, 0, 1), 6);
        assert_eq!(grid.row(1, 1, 0), 1);
        assert_eq!(grid.node(1, 2, 0), 19);
        assert_eq!(grid.stats.internal_faces, 12);
        assert_eq!(grid.stats.boundary_faces, 24);
        assert_eq!(grid.stats.total_volume, 1.0);
        assert_eq!(grid.stats.box_volume, 1.0);
        assert_eq!(grid.centers[0], [0.25, 0.75]);
        assert_eq!(grid.edges[2], [0.0, 0.5, 1.0]);
    }

    #[test]
    fn uses_actual_planes_within_rounding_tolerance() {
        // 同步平移中间的 x 平面及两层单元中心、修正体积，隔离名义格点判据。
        let shifted = |delta: f64| {
            let mut case = fixture();
            for point in &mut case.points {
                if point[0] == 0.5 {
                    point[0] += delta;
                }
            }
            for (p, v) in case.cell_centers.iter_mut().zip(&mut case.cell_volumes) {
                *v += if p[0] < 0.5 {
                    delta / 4.0
                } else {
                    -delta / 4.0
                };
                p[0] += delta / 2.0;
            }
            Grid::build(&case, 2)
        };
        let step = 2.0_f64.powi(-25);
        let grid = shifted(step).unwrap();
        assert_eq!(grid.edges[0][1], 0.5 + step);
        assert_eq!(grid.centers[0][0], 0.25 + step / 2.0);
        assert_eq!(grid.stats.max_coordinate_error, step);
        assert_eq!(grid.stats.max_volume_error, 0.0);
        assert!(shifted(2.0 * step).is_err());
    }

    #[test]
    fn rejects_holes_overlaps_and_bad_geometry() {
        #[track_caller]
        fn reject(change: impl FnOnce(&mut CavityCase)) {
            let mut case = fixture();
            change(&mut case);
            assert!(Grid::build(&case, 2).is_err());
        }
        reject(|c| {
            c.hex_cells.pop();
        });
        reject(|c| {
            c.points.pop();
        });
        reject(|c| c.points[0] = c.points[1]);
        reject(|c| c.points[0][0] = 1.0 - 1e-9);
        reject(|c| c.points[1][0] += 1e-10);
        reject(|c| c.points[1][0] = f64::NAN);
        reject(|c| c.points[1][0] = f64::MAX);
        reject(|c| {
            c.cell_centers[1] = c.cell_centers[0];
            c.hex_cells[1] = c.hex_cells[0];
        });
        reject(|c| c.cell_centers[0][0] += 1e-10);
        reject(|c| c.cell_centers[0][0] += f64::EPSILON);
        reject(|c| c.cell_centers[0][0] = 1.0);
        reject(|c| c.cell_centers.swap(1, 2));
        reject(|c| c.cell_volumes[0] += 1e-10);
        reject(|c| c.cell_volumes[0] = 0.0);
        reject(|c| c.hex_cells[0][1] = c.hex_cells[0][2]);
        reject(|c| c.hex_cells[0][1] = 0);
        reject(|c| c.hex_cells[0][1] = -1);
        reject(|c| c.hex_cells[0].swap(5, 6));
        reject(|c| {
            for i in 0..4 {
                c.hex_cells[0].swap(i, i + 4);
            }
        });
    }

    #[test]
    fn accepts_only_the_24_cube_rotations() {
        fn count(grid: &Grid, hex: &mut [i32; 8], fixed: usize) -> usize {
            if fixed == 8 {
                return usize::from(grid.check_hex([0; 3], *hex, 0).is_ok());
            }
            let mut total = 0;
            for i in fixed..8 {
                hex.swap(i, fixed);
                total += count(grid, hex, fixed + 1);
                hex.swap(i, fixed);
            }
            total
        }
        let mut case = fixture();
        let grid = Grid::build(&case, 2).unwrap();
        assert_eq!(count(&grid, &mut case.hex_cells[0], 0), 24);
    }

    #[test]
    #[ignore = "需要本地 D16 方腔文件"]
    fn real_mesh() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(PATH);
        let data = D16::from_bytes(std::fs::read(path).unwrap()).unwrap();
        for re in SteadyRe::ALL {
            let case = data.read_case(re).unwrap();
            let grid = Grid::new(&case).unwrap();
            println!("Re{} {:?}", re.value(), grid.stats);
            assert_eq!(grid.stats.internal_faces, 324_864);
            assert_eq!(grid.stats.boundary_faces, 13_824);
            assert_eq!(grid.stats.box_volume, 1.0);
            assert!((grid.stats.total_volume - 1.0).abs() <= f64::EPSILON);
            assert_eq!(grid.stats.max_center_error, 0.0);
            assert!(grid.stats.max_relative_volume_error < 7e-16);
            for axis in &grid.edges {
                for (i, &x) in axis.iter().enumerate() {
                    assert_eq!(x, f64::from(i as f32 / 48.0));
                }
            }
        }
    }
}
