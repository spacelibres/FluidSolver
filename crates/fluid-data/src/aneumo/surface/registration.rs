//! 原轴原点下，逐个不同外壁点到每个 STL 的单向距离。
use super::{Archive, Key, ROOT, invalid, load};
use crate::aneumo::RATES;
use num_bigint::BigUint;
use std::{collections::BTreeMap, io, path::Path};
mod distance;
use distance::{Bounds, Face, Tree};

const LIMIT: i64 = 2_000_000_000_000_000_000;
pub const UNIT: u64 = (1u64 << 32) * 5u64.pow(13);
pub const CONTROL_TENTHS: [i128; 4] = [10_000, 1_000, 100, 1]; // 相对于主尺度，再除以十
fn project(x: f64) -> io::Result<i64> {
    let z = x * 4294967296.;
    if z.fract() != 0. || z.abs() > 2_000_000_000. {
        return Err(invalid("外壁坐标不在可精确转换范围内"));
    }
    let k = (z as i64) * 5i64.pow(13);
    if k.abs() > LIMIT {
        return Err(invalid("外壁超出定点界"));
    }
    Ok(k)
}
fn surface_point(p: Key) -> io::Result<Key> {
    let mut out = [0; 3];
    for (k, v) in p.into_iter().enumerate() {
        out[k] = v
            .checked_mul(1 << 19)
            .filter(|&x| (-LIMIT..=LIMIT).contains(&x))
            .ok_or_else(|| invalid("表面超出定点界"))?;
    }
    Ok(out)
}
fn wall(root: &Path, id: usize) -> io::Result<BTreeMap<Key, i128>> {
    let archive = Archive::open(&root.join(ROOT), id)?;
    let first = archive.case(id, RATES[0], true)?;
    for rate in &RATES[1..] {
        if archive.case(id, rate, false)?.fingerprint != first.fingerprint {
            return Err(invalid("同编号几何摘要变化"));
        }
    }
    let wall = &first.patches[2];
    let mut points = BTreeMap::new();
    for &i in wall.polygons.iter().flatten() {
        let mut key = [0; 3];
        let mut radius = 0;
        for (k, x) in wall.points[i].into_iter().enumerate() {
            let v = x as f32;
            if f64::from(v) != x {
                return Err(invalid("坐标不是原始 Float32"));
            }
            let z = project(x)?;
            key[k] = z;
            radius += i128::from(
                (z - project(v.next_down().into())?).max(project(v.next_up().into())? - z),
            );
        }
        points.insert(key, radius);
    }
    Ok(points)
}

// 各控制倍率按十分之一表示，求最大单轴间隔后再向下取整。
fn separation(w: Bounds, s: Bounds, ratio: i128) -> i128 {
    let mut gap = 0;
    for k in 0..3 {
        gap = gap
            .max(10 * i128::from(w.lo[k]) - ratio * i128::from(s.hi[k]))
            .max(ratio * i128::from(s.lo[k]) - 10 * i128::from(w.hi[k]));
    }
    gap / 10
}
#[derive(Debug, Clone, Copy)]
pub struct Span {
    pub lo: i128,
    pub hi: i128,
}
#[derive(Debug)]
pub struct Score {
    pub n: usize,
    pub checked: usize,
    pub rms: Span,
    pub trimmed: Span,
    pub quantiles: [Span; 3],
    pub control_min: [i128; 4],
    pub own_closer: usize,
    pub other_closer: usize,
}
fn rms(v: &[i128]) -> io::Result<i128> {
    let squares: BigUint = v.iter().map(|&x| BigUint::from(x as u128).pow(2)).sum();
    (squares / v.len()).sqrt().try_into().map_err(invalid)
}
fn summarize(
    series: &[Span],
    own: &[Span],
    checked: usize,
    control_min: [i128; 4],
) -> io::Result<Score> {
    let n = series.len();
    if n == 0 || n != own.len() {
        return Err(invalid("外壁样本数不符"));
    }
    let mut lo: Vec<_> = series.iter().map(|b| b.lo).collect();
    let mut hi: Vec<_> = series.iter().map(|b| b.hi).collect();
    lo.sort_unstable();
    hi.sort_unstable();
    let keep = (95 * n).div_ceil(100);
    let metric = |k| -> io::Result<Span> {
        Ok(Span {
            lo: rms(&lo[..k])?,
            hi: rms(&hi[..k])? + 1,
        })
    };
    let quantiles = [n.div_ceil(2), keep, n].map(|k| Span {
        lo: lo[k - 1],
        hi: hi[k - 1],
    });
    let mut own_closer = 0;
    let mut other_closer = 0;
    for (s, o) in series.iter().zip(own) {
        own_closer += usize::from(o.hi < s.lo);
        other_closer += usize::from(s.hi < o.lo);
    }
    Ok(Score {
        n,
        checked,
        rms: metric(n)?,
        trimmed: metric(keep)?,
        quantiles,
        control_min,
        own_closer,
        other_closer,
    })
}

pub fn audit_at(root: &Path) -> io::Result<Vec<(usize, usize, Score)>> {
    let mut surfaces = Vec::new();
    for s in load(root)? {
        let mut faces = Vec::new();
        for [a, b, c] in s.triangles {
            faces.push([surface_point(a)?, surface_point(b)?, surface_point(c)?]);
        }
        surfaces.push(faces);
    }
    let mut rows = Vec::new();
    for id in 1..=3 {
        let points = wall(root, id)?;
        let bounds = Bounds::new(points.keys().copied())?;
        let max_radius = *points.values().max().ok_or_else(|| invalid("缺少外壁点"))?;
        let mut samples = Vec::new();
        for faces in &surfaces {
            let mut sorted = faces.clone();
            let tree = Tree::build(&mut sorted)?;
            let controls = CONTROL_TENTHS
                .map(|ratio| (separation(bounds, tree.bounds, ratio) - max_radius).max(0));
            let mut values = Vec::with_capacity(points.len());
            let mut checked = 0;
            for (j, (&p, &radius)) in points.iter().enumerate() {
                let d2 = tree.query(p, i128::MAX)?;
                if j % 1024 == 0 || j + 1 == points.len() {
                    if d2 != exhaustive(p, faces)? {
                        return Err(invalid("包围盒与穷举不符"));
                    }
                    checked += 1;
                }
                let d = d2.isqrt();
                values.push(Span {
                    lo: (d - radius).max(0),
                    hi: d + 1 + radius,
                });
            }
            samples.push((values, checked, controls));
        }
        for (k, (v, checked, controls)) in samples.iter().enumerate() {
            rows.push((
                id,
                k + 1,
                summarize(v, &samples[id - 1].0, *checked, *controls)?,
            ));
        }
    }
    Ok(rows)
}
fn exhaustive(p: Key, faces: &[Face]) -> io::Result<i128> {
    let mut best = i128::MAX;
    for &f in faces {
        best = best.min(distance::cost(p, f)?);
    }
    Ok(best)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unit_grid_and_limits() {
        assert_eq!(
            project(0.0625).unwrap(),
            surface_point([625_000_000_000; 3]).unwrap()[0]
        );
        assert!(project(2f64.powi(-33)).is_err());
        assert!(project(f64::NAN).is_err());
        assert!(surface_point([i64::MAX; 3]).is_err());
        let a = Bounds {
            lo: [1; 3],
            hi: [2; 3],
        };
        assert_eq!(separation(a, a, 100), 8);
        assert_eq!(separation(a, a, 10), 0);
    }
    #[test]
    fn ambiguous_or_trimmed_winner() {
        let mut alt = [Span { lo: 5, hi: 6 }; 20];
        let primary = [Span { lo: 6, hi: 7 }; 20];
        alt[8] = Span { lo: 100, hi: 101 };
        let s = summarize(&alt, &primary, 0, [0; 4]).unwrap();
        assert_eq!((s.own_closer, s.other_closer), (1, 0));
        assert!(s.rms.lo > 7);
        assert_eq!(s.trimmed.lo, 5);
        assert_eq!(s.quantiles[1].hi, 6);
        assert!(summarize(&alt, &[], 0, [0; 4]).is_err());
    }
}
