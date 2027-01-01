//! 以相邻 Float32 包围发布值。对固定的正 R 和几何独立重算整个差分模板。
use super::{Fields, invalid};
use std::{
    io,
    ops::{Add, Mul, Sub},
};

#[derive(Debug, Clone, Copy, Default)]
pub struct Interval {
    pub lo: f64,
    pub hi: f64,
}
impl Interval {
    pub(in crate::flowbench) fn stored(x: f32) -> io::Result<Self> {
        let lo = x.next_down();
        let hi = x.next_up();
        if !lo.is_finite() || !hi.is_finite() {
            return Err(invalid("缺少有限的相邻 Float32"));
        }
        Ok(Self {
            lo: lo.into(),
            hi: hi.into(),
        })
    }
    pub fn contains(self, x: f64) -> bool {
        self.lo.is_finite() && self.hi.is_finite() && self.lo <= x && x <= self.hi
    }
    fn outward(lo: f64, hi: f64) -> Self {
        Self {
            lo: lo.next_down(),
            hi: hi.next_up(),
        }
    }
    pub(super) fn scale(self, k: f64) -> Self {
        debug_assert!(k > 0.);
        Self::outward(self.lo * k, self.hi * k)
    }
    pub(super) fn square(self) -> Self {
        let a = self.lo * self.lo;
        let b = self.hi * self.hi;
        let lo = if self.lo <= 0. && self.hi >= 0. {
            0.
        } else {
            a.min(b).next_down().max(0.)
        };
        Self {
            lo,
            hi: a.max(b).next_up(),
        }
    }
}
impl Add for Interval {
    type Output = Self;
    fn add(self, r: Self) -> Self {
        Self::outward(self.lo + r.lo, self.hi + r.hi)
    }
}
impl Sub for Interval {
    type Output = Self;
    fn sub(self, r: Self) -> Self {
        Self::outward(self.lo - r.hi, self.hi - r.lo)
    }
}
impl Mul for Interval {
    type Output = Self;
    fn mul(self, r: Self) -> Self {
        let [a, b, c, d] = [
            self.lo * r.lo,
            self.lo * r.hi,
            self.hi * r.lo,
            self.hi * r.hi,
        ];
        Self::outward(a.min(b).min(c.min(d)), a.max(b).max(c.max(d)))
    }
}

pub(super) fn components(
    f: &Fields,
    n: usize,
    i: usize,
    stride: usize,
) -> io::Result<[[Interval; 3]; 3]> {
    if !matches!(stride, 1 | 2 | 4)
        || super::indices(i, n)
            .into_iter()
            .any(|x| x < stride || x + stride >= n)
    {
        return Err(invalid("差分步幅或中心越界"));
    }
    let width = stride as f64;
    let r = f64::from(f[1][i]);
    if !r.is_finite() || r <= 0. {
        return Err(invalid("雷诺数必须为有限正数"));
    }
    let read = |k: usize, j: usize| Interval::stored(f[k + 2][j]);
    let u = [read(0, i)?, read(1, i)?, read(2, i)?];
    let mut terms = [[Interval::default(); 3]; 3];
    let steps = [n * n * stride, n * stride, stride];
    for k in 0..3 {
        let mut c = Interval::default();
        let mut lap = Interval::default();
        for (speed, d) in u.into_iter().zip(steps) {
            let a = read(k, i + d)?;
            let b = read(k, i - d)?;
            c = c + speed * (a - b).scale(0.5 / width);
            lap = lap + ((a - u[k]) + (b - u[k]));
        }
        let g = (read(3, i + steps[k])? - read(3, i - steps[k])?).scale(0.5 / width);
        let denom = r * width * width;
        let t = Interval::outward(lap.lo / denom, lap.hi / denom).scale(63.5);
        terms[k] = [c, g, t];
    }
    Ok(terms)
}

pub(super) fn energies(terms: [[Interval; 3]; 3]) -> [Interval; 4] {
    let mut sum = [Interval::default(); 4];
    for [c, g, t] in terms {
        let twice = t.scale(2.);
        for (s, v) in sum
            .iter_mut()
            .zip([c - t, c + g - t, c - twice, c + g - twice])
        {
            *s = *s + v.square();
        }
    }
    sum
}

pub(super) fn scores(f: &Fields, n: usize, i: usize) -> io::Result<[Interval; 4]> {
    Ok(energies(components(f, n, i, 1)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corners_straddling_zero_and_storage_limits() {
        for (a, b) in [(-5., -2.), (-4., 3.), (0., 0.), (2., 5.)] {
            let x = Interval { lo: a, hi: b };
            let y = Interval { lo: -3., hi: 2. };
            for p in [a, b, (a + b) / 2.] {
                for q in [-3., 0., 2.] {
                    assert!((x * y).contains(p * q) && (x - y).contains(p - q));
                    assert!(x.square().contains(p * p));
                }
            }
        }
        assert_eq!(Interval { lo: -3., hi: 2. }.square().lo, 0.);
        for v in [0., f32::MIN_POSITIVE, -1., 1.] {
            let x = Interval::stored(v).unwrap();
            assert!(x.contains(v.next_down().into()) && x.contains(v.next_up().into()));
        }
        for v in [f32::NAN, f32::MAX, f32::MIN, f32::INFINITY] {
            assert!(Interval::stored(v).is_err());
        }
    }
    #[test]
    fn shear_and_perturbed_neighbors() {
        let mut f: Fields = std::array::from_fn(|_| vec![0.; 27]);
        for j in 0..27 {
            f[1][j] = 127.;
            f[2][j] = ((j / 3 % 3) as f32).powi(2);
            f[5][j] = 2. * (j / 9) as f32;
        }
        let bounds = scores(&f, 3, 13).unwrap();
        for (e, x) in bounds.into_iter().zip([1., 1., 4., 0.]) {
            assert!(e.contains(x));
        }
        // 速度及压力的非零端点扰动均在原区间内。
        f[2][16] = 4f32.next_up();
        f[5][22] = 4f32.next_down();
        let g = 0.5 * f64::from(f[5][22]);
        let t = (f64::from(f[2][16]) - 2.) * 0.5;
        for (e, x) in bounds.into_iter().zip([-t, g - t, -2. * t, g - 2. * t]) {
            assert!(e.contains(x * x));
        }
        f[1][13] = 0.;
        assert!(scores(&f, 3, 13).is_err());
    }
}
