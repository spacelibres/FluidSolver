//! 两端各允许第一层均值另行覆写。内部第 1、126 项限定面均值，
//! 中间 124 项维持同一递推。测试不使用已覆写的两个值。
use super::{Decision, Interval, N, Sum, classify, invalid, io};

fn end(y: f32, wall: f32) -> io::Result<Interval> {
    let x = Interval::stored(y)?;
    let b = f64::from(wall);
    let z = x + x - Interval { lo: b, hi: b };
    Ok(Interval {
        lo: x.lo.min(z.lo),
        hi: x.hi.max(z.hi),
    })
}

// 端面内侧的第二个面均值属于 y 和 2y-b 之间。两个端点对 y 单调。
// 低侧取下界、高侧取上界并相减得到缺口下界，反之为上界。
fn add_endpoints(sum: &mut Sum, a: f32, b: f32, wall: f32, lower: bool) {
    sum.add(a);
    sum.add(-b);
    if (lower && a < 0.) || (!lower && a > 0.) {
        sum.add(a);
    }
    if (lower && b > wall) || (!lower && b < wall) {
        sum.add(-b);
        sum.add(wall);
    }
}

pub(super) fn decide(line: &[f32], lid: bool) -> io::Result<Decision> {
    if line.len() != N {
        return Err(invalid("需要包含两个外层的完整列"));
    }
    let wall = if lid { 1. } else { 0. };
    let (a, b) = (line[1], line[N - 2]);
    let mut face = end(a, 0.)?;
    let right = end(b, wall)?;
    let (mut lo, mut hi) = (Sum::default(), Sum::default());
    add_endpoints(&mut lo, a.next_down(), b.next_up(), wall, true);
    add_endpoints(&mut hi, a.next_up(), b.next_down(), wall, false);
    for (i, &value) in line[2..N - 2].iter().enumerate() {
        let y = Interval::stored(value)?;
        face = y + y - face;
        let signed = if i % 2 == 0 { -value } else { value };
        for _ in 0..2 {
            lo.add(signed.next_down());
            hi.add(signed.next_up());
        }
    }
    classify(lo.exact(), hi.exact(), face - right)
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_bigint::BigInt;

    #[test]
    fn affine_faces_remain_possible_after_writing_both_outer_cells() {
        let mut line: [f32; N] = std::array::from_fn(|i| (i as f32 + 0.5) / N as f32);
        line[0] = 0.;
        line[N - 1] = 1.;
        assert_ne!(super::super::decide(&line, true).unwrap().gap, BigInt::ZERO);
        assert_eq!(decide(&line, true).unwrap().gap, BigInt::ZERO);
        line[0] = -7.;
        line[N - 1] = 13.;
        assert_eq!(decide(&line, true).unwrap().gap, BigInt::ZERO);
    }

    #[test]
    fn exact_gap_for_pulse_and_reflection() {
        // y₂=1 使 G 为负。两个端点、123 个零值各能贡献两个最小单位。
        let mut line = [0.; N];
        line[2] = 1.;
        let gap: BigInt = (BigInt::from(2) << 149usize) - (BigInt::from(2) << 125usize) - 250;
        assert_eq!(decide(&line, false).unwrap().gap, -&gap);
        line.reverse();
        assert_eq!(decide(&line, false).unwrap().gap, gap);
    }

    #[test]
    fn wall_direction_closed_endpoints_and_parity() {
        let mut line = [0.; N];
        line[N - 2] = 0.5;
        assert_eq!(decide(&line, true).unwrap().gap, BigInt::ZERO);
        assert!(decide(&line, false).unwrap().gap < BigInt::ZERO);
        line[2] = -0.5;
        assert!(decide(&line, true).unwrap().gap > BigInt::ZERO);
        line[2] = 0.5;
        assert!(decide(&line, true).unwrap().gap < BigInt::ZERO);
        line[3] = 0.5;
        assert_eq!(decide(&line, true).unwrap().gap, BigInt::ZERO);
        line[1] = -1.;
        assert!(decide(&line, true).unwrap().gap < BigInt::ZERO);
        line[1] = 1.;
        assert!(decide(&line, true).unwrap().gap > BigInt::ZERO);
        assert!(decide(&line[1..], true).is_err());
        for i in [1, 2, N - 2] {
            let mut bad = line;
            bad[i] = f32::NAN;
            assert!(decide(&bad, true).is_err());
            bad[i] = f32::MAX;
            assert!(decide(&bad, true).is_err());
        }
    }
}
