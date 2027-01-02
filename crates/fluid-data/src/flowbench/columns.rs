//! D02 首个输入距离场。纵向逐列独立求交，横向另测共半径圆柱。
use super::{Coverage, N, Prefixes, ROOT, decode, invalid};
use std::{
    io::{self, Read},
    path::Path,
};

pub mod polygon;

pub const Q: i128 = 1 << 47;
#[derive(Clone, Copy, Debug, Default)]
struct Band(i128, i128);

impl Band {
    fn valid(self) -> bool {
        self.0 <= self.1
    }
    fn meet(self, r: Self) -> Self {
        Self(self.0.max(r.0), self.1.min(r.1))
    }
    fn has(self, x: i128) -> bool {
        self.0 <= x && x <= self.1
    }
}

// 仅接受精确可表示的邻数。计算中最大的平方项不超过 (1024Q)^2。
fn bounds(v: f32, d: i128, half: bool) -> io::Result<Band> {
    let scale = (2 * d * Q) as f64;
    let exact = |x: f32| {
        let z = f64::from(x) * scale;
        if !z.is_finite() || z.abs() > (1024 * Q) as f64 || z.fract() != 0. {
            Err(invalid("距离端点超出整数模型"))
        } else {
            Ok(z as i128)
        }
    };
    let x = exact(v)?;
    let (l, u) = (exact(v.next_down())?, exact(v.next_up())?);
    if l <= 0 && u >= 0 {
        return Err(invalid("距离符号不确定"));
    }
    if !half {
        return Ok(Band(l, u));
    }
    if (l + x) % 2 != 0 || (u + x) % 2 != 0 {
        return Err(invalid("距离中点无法无损表示"));
    }
    Ok(Band((l + x) / 2, (u + x) / 2))
}

fn offset(k: usize) -> i128 {
    2 * (2 * k as i128 - 127).abs() * Q
}

fn invert(y: Band, cap: i128, positive: bool) -> Band {
    if positive {
        if y.0 <= 0 {
            return Band(1, 0);
        }
        let b = cap.max(0).pow(2);
        Band(y.0 * y.0 - b, y.1 * y.1 - b)
    } else if cap > y.1 {
        Band(1, 0)
    } else {
        Band(if cap < y.0 { y.0 } else { i128::MIN }, y.1)
    }
}

fn joint(values: &[Band; N], d: i128) -> io::Result<bool> {
    let positive = values[63].0 > 0;
    let caps: [i128; N] = std::array::from_fn(|k| offset(k) - d * Q);
    let parts: [Band; N] = std::array::from_fn(|k| invert(values[k], caps[k], positive));
    let initial = if positive {
        Band(1, i128::MAX)
    } else {
        Band(caps[63], -1)
    };
    let joint = parts.iter().copied().fold(initial, Band::meet);
    if !joint.valid() {
        // 一维闭区间全局无解应至少有一对不相交，含空区间自身。
        if parts
            .iter()
            .all(|a| a.meet(initial).valid() && parts.iter().all(|b| a.meet(*b).valid()))
        {
            return Err(invalid("未找到冲突区间"));
        }
        return Ok(false);
    }
    for (&y, b) in values.iter().zip(caps) {
        let ok = if positive {
            y.0 > 0 && Band(y.0 * y.0, y.1 * y.1).has(joint.0 + b.max(0).pow(2))
        } else {
            y.has(joint.0.max(b))
        };
        if !ok {
            return Err(invalid("整列见证回代失败"));
        }
    }
    Ok(true)
}

#[derive(Debug, Default)]
pub struct Report {
    pub d: i128,
    pub midpoint: bool,
    pub rejected: usize,
    pub first: Option<usize>,
    pub below: usize,
    pub above: usize,
    pub max_error: f64,
    pub max_at: usize,
    pub radius_lo: i128,
    pub radius_hi: i128,
    pub lo_at: usize,
    pub hi_at: usize,
    pub impossible_cap: usize,
}

impl Report {
    fn cylinder(&mut self, i: usize, y: Band, observed: f32) {
        let squared = offset(i / N).pow(2) + offset(i % N).pow(2);
        let cap = (2 - self.d) * Q;
        let r = self.d * Q;
        // 名义半径下的中层不受端盖截断。仅诊断显示值用浮点平方根。
        if y.1 + r < 0 || squared > (y.1 + r).pow(2) {
            self.above += 1;
        }
        if y.0 + r > 0 && squared < (y.0 + r).pow(2) {
            self.below += 1;
        }
        let e = ((squared as f64).sqrt() / (2 * r) as f64 - 0.5 - f64::from(observed)).abs();
        if e > self.max_error {
            self.max_error = e;
            self.max_at = i;
        }
        if cap > y.1 {
            self.impossible_cap += 1;
            return;
        }
        let lower = squared.isqrt();
        let upper = lower + i128::from(lower * lower < squared);
        if lower - y.1 > self.radius_lo {
            self.radius_lo = lower - y.1;
            self.lo_at = i;
        }
        if y.0 > cap && upper - y.0 < self.radius_hi {
            self.radius_hi = upper - y.0;
            self.hi_at = i;
        }
    }
}

fn audit(values: &[f32], d: i128) -> io::Result<[Report; 2]> {
    let mut rows = [false, true].map(|midpoint| Report {
        d,
        midpoint,
        radius_hi: i128::MAX,
        ..Report::default()
    });
    let (columns, rest) = values.as_chunks::<N>();
    if !rest.is_empty() || columns.len() != N * N {
        return Err(invalid("需要完整的 128³ 输入场"));
    }
    for (i, line) in columns.iter().enumerate() {
        let mut possible = false;
        for r in &mut rows {
            let mut y = [Band::default(); N];
            for (x, &v) in y.iter_mut().zip(line) {
                *x = bounds(v, d, r.midpoint)?;
            }
            let ok = joint(&y, d)?;
            if r.midpoint && !possible && ok {
                return Err(invalid("收紧区间反增可行列"));
            }
            possible = ok;
            if !ok {
                r.rejected += 1;
                r.first.get_or_insert(i);
            }
            r.cylinder(i, y[63], line[63]);
        }
    }
    if rows[1].radius_lo < rows[0].radius_lo
        || rows[1].radius_hi > rows[0].radius_hi
        || rows[1].above < rows[0].above
        || rows[1].below < rows[0].below
    {
        return Err(invalid("圆柱区间嵌套错误"));
    }
    Ok(rows)
}

fn read(root: &Path) -> io::Result<Vec<f32>> {
    let mut stream = Prefixes::input(&root.join(ROOT), Coverage::Original)?;
    let mut bytes = vec![0; 4 * N.pow(3)];
    stream.read_exact(&mut bytes)?;
    let values = decode(&bytes)?;
    if values.iter().filter(|&&v| v < 0.).count() != 202752 {
        return Err(invalid("首例负区变化"));
    }
    // 每轴 7 位。单独反转各段 7 位相当于该轴索引改为 127-i。
    for (i, &v) in values.iter().enumerate() {
        if [127, 127 << 7, 127 << 14]
            .iter()
            .any(|&mask| values[i ^ mask] != v)
        {
            return Err(invalid("首例镜像不符"));
        }
    }
    Ok(values)
}

pub fn audit_at(root: &Path) -> io::Result<Vec<Report>> {
    let values = read(root)?;
    let mut rows = Vec::from(audit(&values, 127)?);
    rows.extend(audit(&values, 128)?);
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn individual_overlap_does_not_imply_joint_fit() {
        let mut values = std::array::from_fn(|i| {
            let cap = offset(i) - 127 * Q;
            Band(cap.max(-9 * Q), cap.max(-5 * Q))
        });
        values[61] = Band(-9 * Q, -7 * Q);
        values[62] = Band(-7 * Q, -5 * Q);
        assert!(joint(&values, 127).unwrap());
        values[62].0 += 1;
        assert!(!joint(&values, 127).unwrap());
    }
    #[test]
    fn positive_branch_and_bad_storage() {
        let mut line = std::array::from_fn(|i| {
            let t = (5 * Q).pow(2) + (offset(i) - 127 * Q).max(0).pow(2);
            let h = t.isqrt();
            Band(h, h + 1)
        });
        assert!(joint(&line, 127).unwrap());
        line[127] = Band(1, 2);
        assert!(!joint(&line, 127).unwrap());
        for x in [0., f32::NAN, f32::MAX, f32::from_bits(1)] {
            assert!(bounds(x, 127, true).is_err());
        }
        let x = bounds(-0.5, 127, true).unwrap();
        assert!(x.has(-127 * Q));
    }
    #[test]
    fn radius_bounds_and_cap_clipping() {
        let mut r = Report {
            d: 127,
            radius_hi: i128::MAX,
            ..Report::default()
        };
        let i = 63 * N + 63;
        r.cylinder(i, Band(-125 * Q, -125 * Q), -0.5);
        assert_eq!((r.above, r.below, r.impossible_cap), (1, 0, 0));
        assert_eq!(r.radius_hi, i128::MAX);
        r.cylinder(i, Band(-126 * Q, -126 * Q), -0.5);
        assert_eq!(r.impossible_cap, 1);
        r.cylinder(i, Band(-124 * Q, -124 * Q), -0.5);
        assert_eq!(r.below, 1);
        assert!(r.radius_lo > r.radius_hi);
    }
}
