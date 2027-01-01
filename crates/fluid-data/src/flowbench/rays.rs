//! D02 发现集。逐列检验共享面平均与给定端面条件的联合假设。
use super::{
    Coverage, Fields, N, Prefixes, ROOT, check_regimes, invalid, scale::balance::Interval,
};
use num_bigint::BigInt;
use std::{io, path::Path};

// 以 2^-149 为单位。Float32 尾数至多 24 位，每桶至多累加 254 项，
// 桶内最多左移 85 位，合计最多 117 位。跨桶合并后再乘二。
#[derive(Default)]
struct Sum([i128; 3]);
impl Sum {
    fn add(&mut self, x: f32) {
        let bits = x.to_bits();
        let e = (bits >> 23) & 255;
        let m = i128::from((bits & 0x7fffff) | (u32::from(e != 0) << 23));
        let shift = e.saturating_sub(1) as usize;
        self.0[shift / 86] += (if bits >> 31 == 0 { m } else { -m }) << (shift % 86);
    }
    fn exact(self) -> BigInt {
        let [a, b, c] = self.0;
        (((BigInt::from(c) << 86usize) + b) << 86usize) + a
    }
}

// floor(x × 2^149)，负数右移向负无穷舍入。只接受有限数。
fn floor_units(x: f64) -> BigInt {
    let bits = x.to_bits();
    let e = ((bits >> 52) & 2047) as i32;
    let m = (bits & ((1 << 52) - 1)) | (u64::from(e != 0) << 52);
    let v = if x < 0. {
        -BigInt::from(m)
    } else {
        BigInt::from(m)
    };
    let shift = e.max(1) - 1023 - 52 + 149;
    if shift >= 0 {
        v << shift
    } else {
        v >> (-shift)
    }
}

struct Decision {
    // 有符号最近端点，触零为 0。
    gap: BigInt,
    undecided: bool,
}
fn decide(line: &[f32], lid: bool) -> io::Result<Decision> {
    if line.len() != N {
        return Err(invalid("需要完整的 128 项单元列"));
    }
    let (mut lo, mut hi) = (Sum::default(), Sum::default());
    let mut alt = Interval::default();
    for pair in line.as_chunks::<2>().0 {
        let (a, b) = (pair[0], pair[1]);
        alt = alt + (Interval::stored(a)? - Interval::stored(b)?);
        lo.add(a.next_down());
        lo.add(-b.next_up());
        hi.add(a.next_up());
        hi.add(-b.next_down());
    }
    let target = if lid { -1. } else { 0. };
    let bound = (alt + alt)
        - Interval {
            lo: target,
            hi: target,
        };
    let offset = BigInt::from(u8::from(lid)) << 149usize;
    let l = (lo.exact() << 1usize) + &offset;
    let h = (hi.exact() << 1usize) + offset;
    classify(l, h, bound)
}

fn classify(l: BigInt, h: BigInt, bound: Interval) -> io::Result<Decision> {
    if !bound.lo.is_finite()
        || !bound.hi.is_finite()
        || l > h
        || -floor_units(-bound.lo) > l
        || floor_units(bound.hi) < h
    {
        return Err(invalid("浮点包络未覆盖精确区间"));
    }
    let gap = if l > BigInt::ZERO {
        l
    } else if h < BigInt::ZERO {
        h
    } else {
        BigInt::ZERO
    };
    Ok(Decision {
        gap,
        undecided: bound.contains(0.),
    })
}

#[derive(Clone, Default, Debug)]
pub struct Report {
    pub re: u16,
    pub axis: usize,
    pub component: usize,
    pub far: bool,
    pub count: usize,
    pub positive: usize,
    pub negative: usize,
    pub robust: usize,
    pub float_unknown: usize,
    pub at: [usize; 2],
    peak: BigInt,
}
impl Report {
    /// g 的整数分子，分母为 2^149。
    pub fn numerator(&self) -> &BigInt {
        &self.peak
    }
    fn record(&mut self, d: &Decision, at: [usize; 2], tolerance: &BigInt) {
        self.positive += usize::from(d.gap > BigInt::ZERO);
        self.negative += usize::from(d.gap < BigInt::ZERO);
        self.float_unknown += usize::from(d.undecided);
        let abs = d.gap.magnitude();
        self.robust += usize::from(abs > tolerance.magnitude());
        if self.count == 0 || abs > self.peak.magnitude() {
            self.peak = BigInt::from(abs.clone());
            self.at = at;
        }
        self.count += 1;
    }
}

mod overwrite;

type TestLine = fn(&[f32], bool) -> io::Result<Decision>;

fn scan(f: &Fields, axis: usize, component: usize, test: TestLine) -> io::Result<[Report; 2]> {
    let lid = axis == 1 && component == 0;
    let mut rows = [false, true].map(|far| Report {
        re: f[1][0] as u16,
        axis,
        component,
        far,
        ..Report::default()
    });
    // 2/1000 + 256/100000。g 是格点值，严格比较等价于超过向下取整的阈值。
    let tolerance = (BigInt::from(456) << 149usize) / 100000;
    let step = [N * N, N, 1][axis];
    for x in 1..N - 1 {
        for y in 1..N - 1 {
            let start = [x * N + y, x * N * N + y, x * N * N + y * N][axis];
            let value = &f[component + 2];
            if value[start] != 0. || value[start + (N - 1) * step] != if lid { 1. } else { 0. } {
                return Err(invalid("D02 已见外层速度变化"));
            }
            let min = (0..N)
                .map(|k| f[0][start + k * step])
                .fold(f32::INFINITY, f32::min);
            if min <= 0. {
                continue;
            }
            let line: [f32; N] = std::array::from_fn(|k| value[start + k * step]);
            let d = test(&line, lid)?;
            rows[0].record(&d, [x, y], &tolerance);
            if f64::from(min) * 63.5 > 8. {
                rows[1].record(&d, [x, y], &tolerance);
            }
        }
    }
    if rows.iter().any(|r| r.count == 0) {
        return Err(invalid("D02 缺少有效对照列"));
    }
    Ok(rows)
}

pub fn audit_at(root: &Path) -> io::Result<Vec<Report>> {
    audit(root, decide)
}

/// 复用同一取样范围，仅以内部均值和两壁不反向条件检验外层覆写。
pub fn overwrite_at(root: &Path) -> io::Result<Vec<Report>> {
    audit(root, overwrite::decide)
}

fn audit(root: &Path, test: TestLine) -> io::Result<Vec<Report>> {
    let mut reader = Prefixes::open(&root.join(ROOT), Coverage::FirstGroup)?;
    let mut rows = Vec::new();
    let mut regimes = Vec::new();
    let mut first = None;
    let mut counts = [None; 3];
    for _ in 0..Coverage::FirstGroup.count() {
        let f = reader.next_case()?;
        let re = f[1][0];
        let sdf = first.get_or_insert_with(|| f[0].clone());
        if re.fract() != 0.
            || f[1].iter().any(|&v| v != re)
            || f[0]
                .iter()
                .zip(sdf.iter())
                .any(|(x, y)| x.to_bits() != y.to_bits())
        {
            return Err(invalid("首组几何或工况不符"));
        }
        regimes.push(re);
        for (axis, expected) in counts.iter_mut().enumerate() {
            for component in 0..3 {
                let pair = scan(&f, axis, component, test)?;
                let n = [pair[0].count, pair[1].count];
                if *expected.get_or_insert(n) != n {
                    return Err(invalid("同轴列数变化"));
                }
                rows.extend(pair);
            }
        }
    }
    check_regimes(&regimes)?;
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manufactured_shared_faces_and_lid_sign() {
        let mut m = [0f32; N + 1];
        m[N] = 1.;
        m[63] = -0.25;
        let mut y: [f32; N] = std::array::from_fn(|i| (m[i] + m[i + 1]) * 0.5);
        assert_eq!(decide(&y, true).unwrap().gap, BigInt::ZERO);
        assert!(decide(&y, false).unwrap().gap < BigInt::ZERO);
        y[12] += 0.125;
        assert!(decide(&y, true).unwrap().gap > BigInt::ZERO);
        y[13] += 0.125;
        assert_eq!(decide(&y, true).unwrap().gap, BigInt::ZERO);
        assert!(decide(&y[1..], true).is_err());
        y[0] = f32::NAN;
        assert!(decide(&y, true).is_err());
        y[0] = f32::MAX;
        assert!(decide(&y, true).is_err());
    }
    #[test]
    fn exact_bins_and_outward_rounding() {
        let mut sum = Sum::default();
        for x in [f32::MAX, -1., f32::from_bits(1), -f32::MAX, -0.] {
            sum.add(x)
        }
        assert_eq!(sum.exact(), BigInt::from(1) - (BigInt::from(1) << 149usize));
        assert_eq!(floor_units(-f64::from_bits(1)), BigInt::from(-1));
        assert_eq!(floor_units(2f64.powi(-150)), BigInt::ZERO);
        assert_eq!(floor_units(-2f64.powi(-149)), BigInt::from(-1));
        let d = decide(&[0.; N], true).unwrap();
        assert_eq!(d.gap, (BigInt::from(1) << 149usize) - 256);
        assert!(!d.undecided);
        assert!(decide(&[0.; N], false).unwrap().undecided);
    }
}
