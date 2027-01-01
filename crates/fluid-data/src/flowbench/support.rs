//! D02 压力支撑的两个独立问题。几何界假定 X0 是末次舍入的欧氏距离，
//! 布尔覆盖只依赖相邻关系，不把这两类条件等同。
use super::{Coverage, Fields, N, Prefixes, ROOT, check_regimes, invalid};
use std::{io, path::Path};

mod compare;
pub mod fill;
pub mod layout;
mod prism;

pub const STEPS: [usize; 5] = [0, 1, 2, 4, 8];
const SCALE: usize = N * (N - 1);

fn coords(index: usize, n: usize) -> [usize; 3] {
    [index / (n * n), index / n % n, index % n]
}

fn radius(index: usize) -> usize {
    let s: usize = coords(index, N)
        .map(|i| (2 * i.max(N - 1 - i)).pow(2))
        .iter()
        .sum();
    // 先向上取整，再为每轴最多 10^-6 的内缩留一单位。
    (s - 1).isqrt() + 2
}

fn outside(sdf: f32, r: usize, k: usize) -> bool {
    // Float32 转为 Float64 精确，乘小整数后尾数仍不超过 53 位。
    -f64::from(sdf.next_up()) * SCALE as f64 > (r + 2 * N * k) as f64
}

fn corners(c: usize, n: usize) -> [usize; 8] {
    let [a, b, d] = coords(c, n);
    let side = n + 1;
    let base = (a * side + b) * side + d;
    std::array::from_fn(|k| base + (k >> 2) * side * side + ((k >> 1) & 1) * side + (k & 1))
}

fn allowed(pressure: &[f32], n: usize) -> Vec<bool> {
    let mut nodes = vec![true; (n + 1).pow(3)];
    for (index, &p) in pressure.iter().enumerate().skip(1) {
        if p == 0. {
            for v in corners(index, n) {
                nodes[v] = false;
            }
        }
    }
    nodes
}

fn covered(nodes: &[bool], index: usize, n: usize) -> bool {
    corners(index, n).iter().any(|&v| nodes[v])
}

// 独立从单元坐标枚举八个方向的相邻单元，不建立节点数组。
fn local(pressure: &[f32], index: usize, n: usize) -> bool {
    let [x, y, z] = [index / n / n, (index / n) % n, index % n];
    let neighbors = |i: usize, dir: usize| {
        if dir == 0 {
            i.saturating_sub(1)..=i
        } else {
            i..=(i + 1).min(n - 1)
        }
    };
    'corner: for k in 0..8 {
        for i in neighbors(x, k & 1) {
            for j in neighbors(y, k & 2) {
                for l in neighbors(z, k & 4) {
                    let c = l + n * (j + n * i);
                    if c != 0 && pressure[c] == 0. {
                        continue 'corner;
                    }
                }
            }
        }
        return true;
    }
    false
}

#[derive(Default, Debug)]
pub struct Report {
    pub re: u16,
    pub negative: usize,
    pub moving: usize,
    pub nonzero: usize,
    pub changed: usize,
    /// (深度存值, C 顺序线性索引)
    pub deepest: (f32, usize),
    pub shallowest_zero: (f32, usize),
    pub threshold_rejected: bool,
    pub excluded: [usize; 5],
    pub global: [usize; 5],
    /// 障碍内、外非零但无可用角点的单元数。
    pub uncovered: [usize; 2],
}

fn validate(d: f32, p: f32, index: usize) -> io::Result<()> {
    if !d.is_finite()
        || !d.next_down().is_finite()
        || d == 0.
        || !p.is_finite()
        || (index == 0 && (d < 0. || p != 0.))
        || (index != 0 && d > 0. && p == 0.)
    {
        return Err(invalid("距离、压力或正区零点不符"));
    }
    Ok(())
}

fn scan(f: &Fields, first: &[bool]) -> io::Result<Report> {
    let pressure = &f[5];
    let nodes = allowed(pressure, N);
    let mut r = Report {
        re: f[1][0] as u16,
        shallowest_zero: (f32::INFINITY, 0),
        ..Report::default()
    };
    let max_r = radius(0);
    for (i, (&d, &p)) in f[0].iter().zip(pressure).enumerate() {
        validate(d, p, i)?;
        if p != 0. {
            let found = covered(&nodes, i, N);
            if d < 0. && found != local(pressure, i, N) {
                return Err(invalid("两种节点覆盖判定不符"));
            }
            r.uncovered[usize::from(d > 0.)] += usize::from(!found);
        }
        if d > 0. {
            continue;
        }
        r.negative += 1;
        r.moving += usize::from(f[2..5].iter().any(|v| v[i] != 0.));
        r.changed += usize::from(first[i] != (p != 0.));
        if p == 0. {
            if -d < r.shallowest_zero.0 {
                r.shallowest_zero = (-d, i);
            }
            continue;
        }
        r.nonzero += 1;
        if -d > r.deepest.0 {
            r.deepest = (-d, i);
        }
        let bound = radius(i);
        if bound > max_r {
            return Err(invalid("角点距离超出全域上界"));
        }
        for (j, k) in STEPS.into_iter().enumerate() {
            r.excluded[j] += usize::from(outside(d, bound, k));
            r.global[j] += usize::from(outside(d, max_r, k));
        }
    }
    if r.nonzero == 0 || r.nonzero == r.negative {
        return Err(invalid("缺少负区压力零值或非零对照"));
    }
    r.threshold_rejected = r.deepest.0.next_down() > r.shallowest_zero.0.next_up();
    Ok(r)
}

pub fn audit_at(root: &Path) -> io::Result<Vec<Report>> {
    let mut reader = Prefixes::open(&root.join(ROOT), Coverage::FirstGroup)?;
    let mut sdf = None;
    let mut first = None;
    let mut regimes = Vec::new();
    let mut reports = Vec::new();
    for _ in 0..Coverage::FirstGroup.count() {
        let f = reader.next_case()?;
        let original = sdf.get_or_insert_with(|| f[0].clone());
        let re = f[1][0];
        if f[0]
            .iter()
            .zip(original)
            .any(|(x, y)| x.to_bits() != y.to_bits())
            || re.fract() != 0.
            || f[1].iter().any(|&x| x != re)
        {
            return Err(invalid("D02 几何或工况变化"));
        }
        regimes.push(re);
        let flags = first.get_or_insert_with(|| f[5].iter().map(|&p| p != 0.).collect::<Vec<_>>());
        reports.push(scan(&f, flags)?);
    }
    check_regimes(&regimes)?;
    Ok(reports)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_rounds_outward_and_equality_is_not_excluded() {
        assert_eq!(radius(0), 441);
        assert_eq!(radius(N.pow(3) - 1), 441);
        assert_eq!(radius(63 * (N * N + N + 1)), 223);
        assert!(!outside((-0.5f32).next_down(), SCALE / 2, 0));
        assert!(outside((-0.5f32).next_down().next_down(), SCALE / 2, 0));
        assert!(!outside(-0.5, SCALE / 2 - 256, 1));
        for (d, p, i) in [
            (0., 3., 1),
            (1., 0., 1),
            (-1., 0., 0),
            (1., 2., 0),
            (f32::NAN, 1., 1),
            (-1., f32::INFINITY, 1),
        ] {
            assert!(validate(d, p, i).is_err());
        }
    }

    #[test]
    fn exhaustive_three_slabs_and_all_four_node_masks() {
        // 每层常数。取任一固定横截单元，将每个端面四角活跃性取或，
        // 得到一维必要条件。将同层全部节点设为同值则足够。
        for pattern in 0..8 {
            let mut p = [0.; 27];
            let mut brute = false;
            for mask in 0..16 {
                let mut output = 0;
                for x in 0..3 {
                    if mask & (3 << x) != 0 {
                        output |= 1 << x;
                    }
                }
                brute |= output == pattern;
            }
            for (i, q) in p.iter_mut().enumerate() {
                if pattern & (1 << (i / 9)) != 0 {
                    *q = 1.;
                }
            }
            p[0] = 0.;
            let nodes = allowed(&p, 3);
            let ok = (0..27).all(|i| p[i] == 0. || covered(&nodes, i, 3));
            assert_eq!(ok, brute);
            for i in 0..27 {
                assert_eq!(covered(&nodes, i, 3), local(&p, i, 3));
            }
        }
    }

    #[test]
    fn interior_singleton_has_no_shared_corner() {
        let mut p = [0.; 27];
        p[13] = 1.;
        assert!(!covered(&allowed(&p, 3), 13, 3));
        p[26] = 1.;
        assert!(covered(&allowed(&p, 3), 26, 3));
        // 唯一可行角还接触原点。规范覆盖例外必须生效。
        for i in [1, 3, 4, 9, 10, 12] {
            p[i] = 1.;
        }
        assert!(covered(&allowed(&p, 3), 13, 3));
    }
}
