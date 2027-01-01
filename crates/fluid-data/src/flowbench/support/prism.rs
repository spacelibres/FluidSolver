//! 核对给定坐标下的轴向直积体。截面为中心层存值，不拟合半径。
use super::{N, invalid, io};
use crate::flowbench::scale::balance::Interval;

#[derive(Debug, Default)]
pub struct Prism {
    pub axis: usize,
    pub denominator: usize,
    pub cap_samples: usize,
    pub height_lo: f64,
    pub height_hi: f64,
    pub center_bad: usize,
    pub flat_bad: usize,
    pub corner_bad: usize,
    pub corner_count: usize,
    pub relaxed_bad: usize,
    pub largest: f64,
    pub cylinder_bad: usize,
    pub boundary: usize,
    pub cylinder_inside: usize,
}

fn twice_offset(i: usize) -> usize {
    2 * (2 * i).abs_diff(N - 1)
}

// 所有计算先乘以 2d，端盖为小整数；Float32 邻数乘 254 或 256 精确。
fn scaled(x: f32, scale: f64) -> io::Result<Interval> {
    let r = Interval::stored(x)?;
    if r.lo <= 0. && r.hi >= 0. {
        return Err(invalid("距离区间符号未定"));
    }
    Ok(Interval {
        lo: r.lo * scale,
        hi: r.hi * scale,
    })
}

fn disjoint(x: Interval, y: Interval) -> bool {
    x.lo > y.hi || y.lo > x.hi
}

fn half_height(line: &[f32; N], d: usize) -> io::Result<(usize, f64, f64)> {
    if line[63] >= 0. {
        return Err(invalid("中心不在负区"));
    }
    let mut h = Interval {
        lo: 0.,
        hi: f64::INFINITY,
    };
    let mut count = 0;
    for (i, &value) in line.iter().enumerate() {
        let p = scaled(value, (2 * d) as f64)?;
        if p.lo > 0. {
            let x = twice_offset(i) as f64;
            let sample = Interval { lo: x, hi: x } - p;
            h.lo = h.lo.max(sample.lo);
            h.hi = h.hi.min(sample.hi);
            count += 1;
        }
    }
    if count == 0 {
        return Err(invalid("无端盖外侧对照"));
    }
    Ok((count, h.lo, h.hi))
}

fn compare(side: Interval, cap: f64, y: Interval) -> bool {
    if side.lo > 0. && cap > 0. {
        let b = Interval { lo: cap, hi: cap };
        y.hi < 0. || disjoint(side * side + b * b, y * y)
    } else {
        disjoint(
            Interval {
                lo: side.lo.max(cap),
                hi: side.hi.max(cap),
            },
            y,
        )
    }
}

pub(super) fn audit(sdf: &[f32], axis: usize, d: usize) -> io::Result<Prism> {
    let step = [N * N, N, 1][axis];
    let cross = [N * N, N, 1];
    let base = |i: usize, j: usize| i * cross[(axis + 1) % 3] + j * cross[(axis + 2) % 3];
    let line = std::array::from_fn(|k| sdf[base(63, 63) + k * step]);
    let (cap_samples, height_lo, height_hi) = half_height(&line, d)?;
    let mut r = Prism {
        axis,
        denominator: d,
        cap_samples,
        height_lo,
        height_hi,
        ..Prism::default()
    };
    let scale = (2 * d) as f64;
    let mut disk = 0;
    let mut cap_count = 0;
    for i in 0..N {
        cap_count += usize::from(twice_offset(i) < d);
        for j in 0..N {
            let start = base(i, j);
            let mid = sdf[start + 63 * step];
            let s = scaled(mid, scale)?;
            let m = f64::from(mid) * scale;
            let radial = twice_offset(i).pow(2) + twice_offset(j).pow(2);
            disk += usize::from(radial < d * d);
            for k in 0..N {
                let v = sdf[start + k * step];
                let y = scaled(v, scale)?;
                let off = twice_offset(k);
                let sign = radial.max(off * off).cmp(&(d * d));
                r.boundary += usize::from(sign.is_eq());
                r.cylinder_inside += usize::from(sign.is_lt());
                r.cylinder_bad += usize::from(sign.is_eq() || (v < 0.) != sign.is_lt());
                let cap = off as f64 - d as f64;
                if k == 63 {
                    r.center_bad += usize::from(s.hi < cap);
                    continue;
                }
                let bad = usize::from(compare(s, cap, y));
                let predicted = if m > 0. && cap > 0. {
                    r.corner_count += 1;
                    r.corner_bad += bad;
                    (m * m + cap * cap).sqrt()
                } else {
                    r.flat_bad += bad;
                    m.max(cap)
                };
                let diff = (predicted / scale - f64::from(v)).abs();
                r.largest = r.largest.max(diff);
                r.relaxed_bad += usize::from(diff > 2e-6);
            }
        }
    }
    if r.cylinder_inside != disk * cap_count {
        return Err(invalid("柱体分层计数不符"));
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cap_clipping_and_corner_sign() {
        let at = |v| scaled(v, 1.).unwrap();
        assert!(!compare(at(-4.), -2., at(-2.)));
        assert!(compare(at(-4.), -2., at(-3.)));
        assert!(!compare(at(3.), 4., at(5.)));
        assert!(compare(at(3.), 4., at(-5.)));
        assert!(compare(at(3.), 4., at(4.9)));
        assert!(scaled(0., 254.).is_err());
    }
    #[test]
    fn cap_scan_rejects_wrong_denominator() {
        let line = std::array::from_fn(|i| ((twice_offset(i) as f64 - 127.) / 254.) as f32);
        let (n, l, h) = half_height(&line, 127).unwrap();
        assert!(n == 64 && l <= 127. && h >= 127.);
        let (_, l, h) = half_height(&line, 128).unwrap();
        assert!(l > h);
        assert!(half_height(&[-1.; N], 127).is_err());
    }
}
