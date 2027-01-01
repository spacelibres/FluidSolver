//! 检验跨工况的加法偏移和共同模板。整数只复核每组各判据的首个反例。
use super::{invalid, io};
use crate::flowbench::scale::balance::Interval;
use num_bigint::BigInt;

#[derive(Default, Debug)]
pub struct Pair {
    pub p: u16,
    pub q: u16,
    pub flips: usize,
    pub shift: usize,
    pub template: usize,
    pub first_shift: Option<usize>,
    pub first_template: Option<usize>,
}

// 按 Float32 精确格点换算，含次正规数。输入邻数已由 stored 检查。
fn units(v: f32) -> BigInt {
    let bits = v.to_bits();
    let e = (bits >> 23) & 255;
    let m = (bits & 0x7fffff) | (u32::from(e != 0) << 23);
    BigInt::from(if bits >> 31 == 0 {
        i64::from(m)
    } else {
        -i64::from(m)
    }) << (e.saturating_sub(1) as usize)
}

type Range = [BigInt; 2];

fn delta(x: f32, y: f32) -> Range {
    [
        units(x.next_down()) - units(y.next_up()),
        units(x.next_up()) - units(y.next_down()),
    ]
}

fn product(u: &Range, v: &Range) -> Range {
    let mut p = [&u[0] * &v[0], &u[0] * &v[1], &u[1] * &v[0], &u[1] * &v[1]];
    p.sort_unstable();
    let [lo, _, _, hi] = p;
    [lo, hi]
}

fn record(
    test: Interval,
    index: usize,
    count: &mut usize,
    first: &mut Option<usize>,
    exact: impl FnOnce() -> (Range, Range),
) -> io::Result<()> {
    if !test.lo.is_finite() || !test.hi.is_finite() || test.lo > test.hi {
        return Err(invalid("压差区间无效"));
    }
    if test.contains(0.) {
        return Ok(());
    }
    if first.is_none() {
        let (l, r) = exact();
        if !((test.lo > 0. && l[0] > r[1]) || (test.hi < 0. && l[1] < r[0])) {
            return Err(invalid("整数端点不支持压差反例"));
        }
        *first = Some(index);
    }
    *count += 1;
    Ok(())
}

pub(super) fn compare(p: &[f32], q: &[f32], at: &[usize], a: usize, b: usize) -> io::Result<Pair> {
    let mut r = Pair::default();
    let pa = Interval::stored(p[a])?;
    let qa = Interval::stored(q[a])?;
    let pb = Interval::stored(p[b])? - pa;
    let qb = Interval::stored(q[b])? - qa;
    for &i in at {
        let x = Interval::stored(p[i])? - pa;
        let y = Interval::stored(q[i])? - qa;
        r.flips += usize::from((p[i] > 0.) != (q[i] > 0.));
        record(x - y, i, &mut r.shift, &mut r.first_shift, || {
            (delta(p[i], p[a]), delta(q[i], q[a]))
        })?;
        record(
            x * qb - y * pb,
            i,
            &mut r.template,
            &mut r.first_template,
            || {
                (
                    product(&delta(p[i], p[a]), &delta(q[b], q[a])),
                    product(&delta(q[i], q[a]), &delta(p[b], p[a])),
                )
            },
        )?;
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shifts_scales_and_single_change() {
        let p = [1., 2., 3., 4.];
        let run = |q: &[f32]| compare(&p, q, &[0, 1, 2, 3], 0, 3).unwrap();
        let shift = run(&[6., 7., 8., 9.]);
        assert_eq!((shift.shift, shift.template), (0, 0));
        let rev = run(&[-3., -5., -7., -9.]);
        assert_eq!((rev.shift, rev.template, rev.flips), (3, 0, 4));
        assert_eq!(run(&[2.; 4]).template, 0);
        let one = run(&[6., 7., 8.25, 9.]);
        assert_eq!((one.first_template, one.first_shift), (Some(2), Some(2)));
        assert_eq!(run(&[6., 7., 8f32.next_up(), 9.]).shift, 0);
        assert!(compare(&p, &[1., 2., f32::MAX, 4.], &[2], 0, 3).is_err());
        assert_eq!(units(-f32::from_bits(1)), BigInt::from(-1));
        assert_eq!(units(1.), BigInt::from(1) << 149usize);
    }
}
