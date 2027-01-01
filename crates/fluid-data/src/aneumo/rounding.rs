//! 固定面序与面速度定义下，估计最后一次 binary32 最近舍入能够解释的净差。
//! 每个输入单位为 2^(-150)，两个量相乘时单位也相乘，不重舍入。
use super::*;
use num_bigint::BigInt;

#[derive(Default, Debug)]
struct Ball {
    mid: BigInt,
    rad: BigInt,
}
impl Ball {
    fn input(x: f64) -> io::Result<Self> {
        let f = x as f32;
        if !x.is_finite() || f64::from(f) != x {
            return Err(invalid("非有限值或不是 binary32"));
        }
        let bits = f.to_bits();
        let e = ((bits >> 23) & 255) as usize;
        let m = bits & ((1 << 23) - 1);
        let mut mid = if e == 0 {
            BigInt::from(m) << 1usize
        } else {
            BigInt::from(m | (1 << 23)) << e
        };
        if bits >> 31 != 0 {
            mid = -mid;
        }
        Ok(Self {
            mid,
            rad: BigInt::from(1) << e.saturating_sub(1),
        })
    }
    fn add(&mut self, other: &Self) {
        self.mid += &other.mid;
        self.rad += &other.rad;
    }
    fn sub(&self, other: &Self) -> Self {
        Self {
            mid: &self.mid - &other.mid,
            rad: &self.rad + &other.rad,
        }
    }
    fn mul(&self, other: &Self) -> Self {
        Self {
            mid: &self.mid * &other.mid,
            rad: &self.rad * BigInt::from(other.mid.magnitude() + other.rad.magnitude())
                + BigInt::from(self.mid.magnitude().clone()) * &other.rad,
        }
    }
    fn excludes_zero(&self) -> bool {
        self.mid.magnitude() > self.rad.magnitude()
    }
}
type V = [Ball; 3];
fn input(v: Point) -> io::Result<V> {
    Ok([Ball::input(v[0])?, Ball::input(v[1])?, Ball::input(v[2])?])
}
fn edge(a: &V, b: &V) -> V {
    std::array::from_fn(|i| a[i].sub(&b[i]))
}
fn triple(u: &V, e: &V, f: &V) -> Ball {
    let mut sum = Ball::default();
    for (i, component) in u.iter().enumerate() {
        let j = (i + 1) % 3;
        let k = (i + 2) % 3;
        let cross = e[j].mul(&f[k]).sub(&e[k].mul(&f[j]));
        sum.add(&component.mul(&cross));
    }
    sum
}
fn patch_sum(geometry: &Patch, values: &Patch) -> io::Result<Ball> {
    if geometry.polygons.len() != values.u.len() {
        return Err(invalid("面数不一致"));
    }
    let points = geometry
        .points
        .iter()
        .copied()
        .map(input)
        .collect::<io::Result<Vec<_>>>()?;
    let mut total = Ball::default();
    for (ring, &v) in geometry.polygons.iter().zip(&values.u) {
        if ring.len() < 3 || ring.iter().any(|&i| i >= points.len()) {
            return Err(invalid("面顶点无效"));
        }
        let u = input(v)?;
        let origin = &points[ring[0]];
        for pair in ring[1..].windows(2) {
            total.add(&triple(
                &u,
                &edge(&points[pair[0]], origin),
                &edge(&points[pair[1]], origin),
            ));
        }
    }
    Ok(total)
}

/// 中心和半径以 2^(-451) 为共同单位，包含三角面积的 1/2 因子。
pub struct ResultRow {
    pub id: usize,
    pub rate: &'static str,
    pub imbalance: f64,
    pub bound: f64,
    pub max_patch_difference: f64,
    pub excludes_zero: bool,
    pub signed_ticks: BigInt,
    pub radius_ticks: BigInt,
}

pub struct Audit {
    pub rows: Vec<ResultRow>,
    pub npy_rows: usize,
    pub unequal_npy_scalars: usize,
    pub unequal_mesh_coordinates: usize,
    pub patch_coordinates: [usize; 3],
    pub mesh_imbalance: Vec<f64>,
}

// 只用于与既有数值重建对照及报告。是否排除零始终用整数判定。
fn approximate(value: &BigInt) -> io::Result<f64> {
    let x = value.to_string().parse::<f64>().map_err(invalid)? * 2_f64.powi(-451);
    if !x.is_finite() {
        return Err(invalid("报告范围溢出"));
    }
    Ok(x)
}

pub fn audit() -> io::Result<Audit> {
    audit_at(std::path::Path::new("."))
}

/// 相对于指定的仓库根目录，输入文件仍须通过固定摘要校验。
pub fn audit_at(workspace: &std::path::Path) -> io::Result<Audit> {
    let dir = workspace.join(ROOT);
    let root = dir.as_path();
    let mut rows = Vec::new();
    let mut extra = None;
    let mut mesh_imbalance = Vec::new();
    for id in [2, 1, 3] {
        let archive = source::Archive::open(root, id)?;
        if id == 2 {
            extra = Some(source::supplement(root, &archive)?);
        }
        let mut first = archive.case(id, RATES[0], true)?;
        let grid = first.grid.take().ok_or_else(|| invalid("缺少体网格"))?;
        let geom = mesh::build(&grid, &first.patches)?;
        drop(grid);
        for rate in RATES {
            let case = archive.case(id, rate, false)?;
            if first.fingerprint != case.fingerprint {
                return Err(invalid("几何变化"));
            }
            let baseline = flux(&geom, &case.patches, rate)?;
            if let Some(ref data) = extra
                && id == 2
            {
                if case.fingerprint != data.fingerprint {
                    return Err(invalid("补段几何不对应"));
                }
                let native = flux(&data.geometry, &case.patches, rate)?;
                mesh_imbalance.push(native.q.iter().sum::<f64>().abs() / native.q[0].abs());
            }
            let mut sum = Ball::default();
            let mut max_patch_difference = 0_f64;
            let mut inlet = 0.;
            for (i, (surface, values)) in first.patches.iter().zip(&case.patches).enumerate() {
                let bound = patch_sum(surface, values)?;
                let q = approximate(&bound.mid)?;
                let diff = (q - baseline.q[i]).abs() / baseline.q[0].abs();
                if !diff.is_finite() || diff > 1e-10 {
                    return Err(invalid("边界重建复核失败"));
                }
                if i == 0 {
                    inlet = q.abs();
                }
                max_patch_difference = max_patch_difference.max(diff);
                sum.add(&bound);
            }
            rows.push(ResultRow {
                id,
                rate,
                imbalance: approximate(&sum.mid)?.abs() / inlet,
                bound: approximate(&sum.rad)? / inlet,
                max_patch_difference,
                excludes_zero: sum.excludes_zero(),
                signed_ticks: sum.mid,
                radius_ticks: sum.rad,
            });
        }
    }
    let meta = extra.ok_or_else(|| invalid("未处理补段"))?;
    Ok(Audit {
        rows,
        npy_rows: meta.rows,
        unequal_npy_scalars: meta.npy_diff,
        unequal_mesh_coordinates: meta.xyz_diff,
        patch_coordinates: meta.patch_diff,
        mesh_imbalance,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binary32_cells_include_subnormals_and_asymmetric_powers_of_two() {
        let unit = BigInt::from(1);
        for value in [0., -0.] {
            let b = Ball::input(value).unwrap();
            assert_eq!(b.mid, BigInt::default());
            assert_eq!(b.rad, unit);
        }
        let sub = Ball::input(f64::from(f32::from_bits(1))).unwrap();
        assert_eq!(sub.mid, BigInt::from(2));
        assert_eq!(sub.rad, unit);
        let normal = Ball::input(f64::from(f32::MIN_POSITIVE)).unwrap();
        assert_eq!(normal.mid, &unit << 24);
        assert_eq!(normal.rad, unit);
        let neg = Ball::input(-1.).unwrap();
        assert_eq!(neg.mid, -(&unit << 150usize));
        assert_eq!(neg.rad, &unit << 126);
        let max = Ball::input(f64::from(f32::MAX)).unwrap();
        assert_eq!(max.rad, &unit << 253);
        for x in [f64::NAN, f64::INFINITY, 1. + f64::EPSILON] {
            assert!(Ball::input(x).is_err());
        }
    }

    #[test]
    fn radius_touching_zero_is_inconclusive() {
        for n in -2_i32..=2 {
            let b = Ball {
                mid: BigInt::from(n),
                rad: BigInt::from(1),
            };
            assert_eq!(b.excludes_zero(), n.abs() > 1);
        }
    }

    #[test]
    fn exact_triple_encloses_all_perturbations_of_nine_components() {
        fn determinant([a, b, c, d, e, f, g, h, i]: [i32; 9]) -> i32 {
            a * e * i + b * f * g + c * d * h - c * e * g - b * d * i - a * f * h
        }
        let values = [3, -1, 2, 0, 7, -6, 4, 1, 0];
        let vector = |i: usize| {
            std::array::from_fn(|j| Ball {
                mid: BigInt::from(values[i + j]),
                rad: BigInt::from(1),
            })
        };
        let bound = triple(&vector(0), &vector(3), &vector(6));
        assert_eq!(bound.mid, BigInt::from(determinant(values)));
        for mut k in 0..3_i32.pow(9) {
            let v = values.map(|x| {
                let d = k % 3 - 1;
                k /= 3;
                x + d
            });
            let delta = BigInt::from(determinant(v)) - &bound.mid;
            assert!(delta.magnitude() <= bound.rad.magnitude());
        }
    }
}
