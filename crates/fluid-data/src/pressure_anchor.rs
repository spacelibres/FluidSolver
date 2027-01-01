//! 对已存储的两个 binary64 压力场执行离线精确压差核验。
//! 需要相同单位、点序及匹配的物理域，不能由数值自动判定。
use crate::invalid;
use fluid_core::KinematicPressure;
use num_bigint::BigInt;
use std::io;

#[derive(Debug, PartialEq, Eq)]
pub struct Comparison {
    /// 相对于指定锚点不一致的位置数。只有是否为零与锚点选择无关。
    pub conflicts: usize,
    /// 第一个不符的索引。它与锚点构成一对反例。
    pub first: Option<usize>,
    /// 最大绝对压差偏差的二进制指数下取整，完全相同时为空。数值单位 m²/s²。
    pub max_floor_log2: Option<i32>,
}

// 所有有限 binary64 都是 2^(-1074) 的整数倍，包括次正规数。
// 正规数的隐藏位权重为 2^52，原始指数 E 对应左移 E-1 位。
fn ticks(x: KinematicPressure) -> BigInt {
    let bits = x.m2_per_s2().to_bits();
    let exp = ((bits >> 52) & 0x7ff) as usize;
    let frac = bits & ((1_u64 << 52) - 1);
    let magnitude = if exp == 0 {
        BigInt::from(frac)
    } else {
        BigInt::from(frac | (1_u64 << 52)) << (exp - 1)
    };
    if bits >> 63 == 0 {
        magnitude
    } else {
        -magnitude
    }
}

/// 逐项检验 p[i]−q[i] 是否等于 p[a]−q[a]，避免浮点差值先行舍入。
/// 精确域等价关系见 FluidMath.pressureDifference_all_iff_shift。
/// 本检查不对物理容差或固定压力边界能否允许平移作判断。
pub fn compare(
    p: &[KinematicPressure],
    q: &[KinematicPressure],
    anchor: usize,
) -> io::Result<Comparison> {
    if p.len() != q.len() || anchor >= p.len() {
        return Err(invalid("两场必须等长且锚点存在"));
    }
    let offset = ticks(p[anchor]) - ticks(q[anchor]);
    let mut conflicts = 0;
    let mut first = None;
    let mut max_bits = 0;
    for (i, (&x, &y)) in p.iter().zip(q).enumerate() {
        let delta = ticks(x) - ticks(y) - &offset;
        let bits = delta.bits();
        if bits > 0 {
            conflicts += 1;
            first.get_or_insert(i);
            max_bits = max_bits.max(bits);
        }
    }
    // bits ≤ 2100。最大绝对值落入 [2^k,2^(k+1))。
    Ok(Comparison {
        conflicts,
        first,
        max_floor_log2: (max_bits > 0).then(|| max_bits as i32 - 1075),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{D16, SteadyRe, cavity_fields::analyse};
    // D16 的样本范围较窄。直接乘二的整数次幂并检查可逆性，
    // 用 i128 比较每场相对锚点的有向差，不复用位分解和偏移判断。
    fn fixed(x: f64) -> i128 {
        let scale = 2_f64.powi(110);
        let y = x * scale;
        assert!(y.abs() < 2_f64.powi(124));
        assert_eq!(y.fract(), 0.);
        let n = y as i128;
        assert_eq!(n as f64 / scale, x);
        n
    }

    #[test]
    #[ignore = "需要本地 D16 发现档"]
    fn independently_compare_both_anchors() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(crate::PATH);
        let data = D16::from_bytes(std::fs::read(file).unwrap()).unwrap();
        for re in SteadyRe::ALL {
            let table = analyse(&data.read_case(re).unwrap()).unwrap().pressures;
            let field = |d: usize| {
                table
                    .iter()
                    .map(|pair| KinematicPressure::from_m2_per_s2(pair[d]).unwrap())
                    .collect::<Vec<_>>()
            };
            let (p, q) = (field(0), field(1));
            let mut equivalent = None;
            for a in [0, p.len() - 1] {
                let found = compare(&p, &q, a).unwrap();
                let [pa, qa] = table[a].map(fixed);
                let deltas = table
                    .iter()
                    .map(|&pair| {
                        let [x, y] = pair.map(fixed);
                        ((x - pa) - (y - qa)).unsigned_abs()
                    })
                    .collect::<Vec<_>>();
                assert_eq!(deltas.iter().filter(|&&v| v != 0).count(), found.conflicts);
                assert_eq!(deltas.iter().position(|&v| v != 0), found.first);
                let largest = deltas.into_iter().max().unwrap();
                assert_eq!(
                    largest.checked_ilog2().map(|k| k as i32 - 110),
                    found.max_floor_log2
                );
                assert_eq!(
                    *equivalent.get_or_insert(found.conflicts == 0),
                    found.conflicts == 0
                );
                if re.value() == 400 && a == p.len() - 1 {
                    assert_eq!(found.conflicts, 110234);
                    assert!(
                        table
                            .iter()
                            .all(|&[x, y]| x - table[a][0] == y - table[a][1])
                    );
                }
            }
        }
    }
}
