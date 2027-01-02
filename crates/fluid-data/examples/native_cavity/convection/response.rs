//! 所有区域共用全域压力基准。投影只描述场差方向，不输出调参场。
use super::super::{Result, require, xyz};
use super::N;

#[derive(Default, Clone, Copy)]
struct Sum {
    value: f64,
    carry: f64,
}
impl Sum {
    fn add(&mut self, x: f64) {
        let y = x - self.carry;
        let t = self.value + y;
        self.carry = (t - self.value) - y;
        self.value = t;
    }
}

#[derive(Default)]
struct Moments {
    volume: Sum,
    e: Sum,
    d: Sum,
    b: Sum,
    r: Sum,
}
impl Moments {
    fn add<const K: usize>(&mut self, w: f64, target: [f64; K], base: [f64; K], alt: [f64; K]) {
        self.volume.add(w);
        for j in 0..K {
            let e = target[j] - base[j];
            let d = alt[j] - base[j];
            self.e.add(w * e * e);
            self.d.add(w * d * d);
            self.b.add(w * e * d);
            self.r.add(w * (target[j] - alt[j]).powi(2));
        }
    }

    fn check(&self) -> Result<()> {
        require(self.volume.value > 0. && self.volume.value.is_finite())?;
        close(
            self.r.value,
            self.e.value + self.d.value - 2. * self.b.value,
        )
    }
    fn terms(&self) -> [f64; 5] {
        [
            self.volume.value,
            self.e.value,
            self.d.value,
            self.b.value,
            self.r.value,
        ]
    }
    fn optimal(&self) -> Result<Option<f64>> {
        if self.d.value == 0. {
            return Ok(None);
        }
        let t = self.b.value / self.d.value;
        require(t.is_finite())?;
        Ok(Some(t))
    }
    fn ratio(&self, num: f64) -> Result<Option<f64>> {
        if self.e.value == 0. {
            return Ok(None);
        }
        let r = num / self.e.value;
        require(r.is_finite())?;
        Ok(Some(r))
    }
}

fn close(a: f64, b: f64) -> Result<()> {
    require(a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-12)
}

fn edge([x, y, z]: [usize; 3]) -> bool {
    let w = N / 8;
    y >= N - w && (!(w..N - w).contains(&x) || !(w..N - w).contains(&z))
}

pub(super) struct Report {
    sums: Moments,
    best: Option<f64>,
    ratio: Option<f64>,
    remaining: Option<f64>,
}

impl Report {
    pub(super) fn half(&self) -> bool {
        self.ratio.is_some_and(|r| r <= 0.5)
    }
    pub(super) fn row(&self) -> String {
        let [w, e, d, b, r] = self.sums.terms();
        let show = |x: Option<f64>| x.map_or(String::from("NA"), |v| v.to_string());
        format!(
            "{w},{e},{d},{b},{r},{},{},{},{},{}",
            (e / w).sqrt(),
            (r / w).sqrt(),
            show(self.ratio),
            show(self.best),
            show(self.remaining)
        )
    }
}

fn summarize<const K: usize>(
    w: &[f64],
    target: &[[f64; K]],
    base: &[[f64; K]],
    alt: &[[f64; K]],
    region: impl Fn(usize) -> bool,
) -> Result<Report> {
    let mut sums = Moments::default();
    for (i, &v) in w.iter().enumerate() {
        if region(i) {
            sums.add(v, target[i], base[i], alt[i]);
        }
    }
    sums.check()?;
    let best = sums.optimal()?;
    let remaining = if let Some(t) = best {
        let mut loss = Sum::default();
        for (i, &v) in w.iter().enumerate() {
            if region(i) {
                for j in 0..K {
                    let e = target[i][j] - base[i][j];
                    let d = alt[i][j] - base[i][j];
                    loss.add(v * (-t).mul_add(d, e).powi(2));
                }
            }
        }
        close(loss.value, sums.e.value - t * sums.b.value)?;
        sums.ratio(loss.value)?
    } else {
        None
    };
    let ratio = sums.ratio(sums.r.value)?;
    Ok(Report {
        sums,
        best,
        ratio,
        remaining,
    })
}

pub(super) fn measure<const K: usize>(
    w: &[f64],
    target: &[[f64; K]],
    base: &[[f64; K]],
    alt: &[[f64; K]],
) -> Result<[Report; 3]> {
    require(
        K > 0
            && w.len() == N.pow(3)
            && [target, base, alt].iter().all(|x| x.len() == w.len())
            && w.iter().all(|x| x.is_finite() && *x > 0.),
    )?;
    let all = summarize(w, target, base, alt, |_| true)?;
    let band = summarize(w, target, base, alt, |i| edge(xyz(i, N)))?;
    let rest = summarize(w, target, base, alt, |i| !edge(xyz(i, N)))?;
    for ((a, b), c) in all
        .sums
        .terms()
        .into_iter()
        .zip(band.sums.terms())
        .zip(rest.sums.terms())
    {
        close(a, b + c)?;
    }
    // 独立循环，直接求变体与参考的差，不从内积反推。
    let rms = |data: &[[f64; K]]| -> f64 {
        let sq = data
            .iter()
            .zip(target)
            .zip(w)
            .map(|((u, v), weight)| {
                weight * u.iter().zip(v).map(|(a, b)| (a - b).powi(2)).sum::<f64>()
            })
            .sum::<f64>();
        (sq / w.iter().sum::<f64>()).sqrt()
    };
    close(rms(base), (all.sums.e.value / all.sums.volume.value).sqrt())?;
    close(rms(alt), (all.sums.r.value / all.sums.volume.value).sqrt())?;
    Ok([all, band, rest])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parallel_does_not_mean_an_actual_reduction() {
        let w = [1., 2.];
        let a = [[1., 0.], [2., 0.]];
        let b = [[0., 0.]; 2];
        let c = [[3., 0.], [6., 0.]];
        let s = summarize(&w, &a, &b, &c, |_| true).unwrap();
        assert_eq!(s.best, Some(1. / 3.));
        assert!(s.remaining.unwrap() < 1e-30);
        assert_eq!(s.ratio, Some(4.));
        assert!(!s.half());
        let s = summarize(&w, &a, &b, &a, |_| true).unwrap();
        assert!(s.half());
        assert_eq!(s.remaining, Some(0.));
    }
    #[test]
    fn orthogonal_opposite_and_undefined_ratios() {
        let w = [0.25, 0.75];
        let a = [[3.], [1.]];
        let z = [[0.]; 2];
        let s = summarize(&w, &a, &z, &[[1.], [-1.]], |_| true).unwrap();
        assert_eq!((s.best, s.remaining), (Some(0.), Some(1.)));
        let s = summarize(&w, &a, &z, &[[-3.], [-1.]], |_| true).unwrap();
        assert_eq!(s.best, Some(-1.));
        let s = summarize(&w, &a, &z, &z, |_| true).unwrap();
        assert!(s.best.is_none() && s.remaining.is_none());
        let s = summarize(&w, &z, &z, &a, |_| true).unwrap();
        assert!(s.ratio.is_none() && !s.half());
        assert!(summarize(&w, &a, &z, &[[f64::NAN]; 2], |_| true).is_err());
    }
    #[test]
    fn full_band_is_disjoint_and_rejects_bad_weights() {
        assert!(edge([5, 42, 10]) && edge([10, 47, 42]) && !edge([5, 41, 0]) && !edge([6, 42, 41]));
        let mut w = vec![1.; N.pow(3)];
        let a = vec![[1.]; w.len()];
        let b = vec![[0.]; w.len()];
        let r = measure(&w, &a, &b, &a).unwrap();
        assert_eq!(r[1].sums.volume.value, 6048.);
        w[1] = 0.;
        assert!(measure(&w, &a, &b, &a).is_err());
        assert!(measure(&w, &a[1..], &b, &a).is_err());
    }
}
