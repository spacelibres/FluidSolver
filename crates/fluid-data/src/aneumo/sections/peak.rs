//! 只比较已存储速度。高度包围区间是必要条件，不能把接触等同于正面积。
use super::*;
use num_bigint::BigUint;
use std::collections::BTreeSet;

#[derive(Debug)]
pub struct PeakAudit {
    pub id: usize,
    pub rate: &'static str,
    pub candidates: usize,
    pub touching_vertex: usize,
    pub missed: [usize; 3],
    pub maxima: usize,
    pub peaks_equal: bool,
    pub certified: [bool; 2],
}

// 有限 binary32 均为 2^(-149) 的整数倍。去符号后平方和以 2^(-298) 为单位。
fn squared(v: [f64; 4]) -> io::Result<BigUint> {
    let mut total = BigUint::default();
    for &component in &v[..3] {
        let x = component as f32;
        if !x.is_finite() || f64::from(x) != component {
            return Err(invalid("非 binary32 原值"));
        }
        let bits = x.to_bits();
        let exp = (bits >> 23) & 255;
        let frac = bits & 0x7fffff;
        let mantissa = if exp == 0 { frac } else { frac | (1 << 23) };
        let ticks = BigUint::from(mantissa) << exp.saturating_sub(1) as usize;
        total += &ticks * &ticks;
    }
    Ok(total)
}

fn check(
    id: usize,
    rate: &'static str,
    g: &Grid,
    a: &Raster,
    b: &Raster,
    fields: &[[f64; 4]],
) -> io::Result<PeakAudit> {
    if a.z != b.z || g.cells.len() != fields.len() {
        return Err(invalid("截面或场长不一致"));
    }
    let samples = [a, b].map(|r| r.owners.iter().flatten().copied().collect::<BTreeSet<_>>());
    let mut touching_vertex = 0;
    let mut candidates = BTreeSet::new();
    let mut values = Vec::new();
    for (index, c) in g.cells.iter().enumerate() {
        let z = |i: &usize| g.points[*i][2];
        if c.nodes.iter().any(|i| z(i) <= a.z) && c.nodes.iter().any(|i| z(i) >= a.z) {
            touching_vertex += usize::from(c.nodes.iter().any(|i| z(i) == a.z));
            candidates.insert(index);
            values.push((index, squared(fields[index])?));
        }
    }
    if samples
        .iter()
        .any(|s| s.is_empty() || !s.is_subset(&candidates))
    {
        return Err(invalid("采样集合为空或不属于截面候选"));
    }
    let max = values
        .iter()
        .map(|(_, v)| v)
        .max()
        .ok_or_else(|| invalid("无截面候选"))?;
    let maxima = values.iter().filter(|(_, v)| v == max).count();
    let mut certified = [false; 2];
    let mut peaks = Vec::new();
    for (k, seen) in samples.iter().enumerate() {
        let peak = seen
            .iter()
            .map(|&i| squared(fields[i]))
            .collect::<io::Result<Vec<_>>>()?
            .into_iter()
            .max()
            .ok_or_else(|| invalid("空采样"))?;
        // 对应 FluidMath.sampledPeak_iff_unseen。并列最大值不要求全部命中。
        certified[k] = values
            .iter()
            .filter(|(i, _)| !seen.contains(i))
            .all(|(_, v)| v <= &peak);
        if certified[k] != (&peak == max) {
            return Err(invalid("漏采上界与全量检查不一致"));
        }
        peaks.push(peak);
    }
    let n = candidates.len();
    let missed = [
        n - samples[0].len(),
        n - samples[1].len(),
        n - samples[0].union(&samples[1]).count(),
    ];
    Ok(PeakAudit {
        id,
        rate,
        candidates: n,
        touching_vertex,
        missed,
        maxima,
        peaks_equal: peaks[0] == peaks[1],
        certified,
    })
}

pub fn peak_audit() -> io::Result<Vec<PeakAudit>> {
    inspect(check)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_storage_limits_and_hidden_term() {
        let unit = BigUint::from(1u8);
        let tiny = f64::from(f32::from_bits(1));
        assert_eq!(squared([-tiny, 0., -0., 0.]).unwrap(), unit);
        assert_eq!(
            squared([f64::from(f32::MIN_POSITIVE), 0., 0., 0.]).unwrap(),
            &unit << 46usize
        );
        let large = f64::from(f32::MAX);
        let expected = ((&unit << 128usize) - (&unit << 104usize)).pow(2) << 298usize;
        assert_eq!(squared([-large, tiny, 0., 0.]).unwrap(), expected + &unit);
        assert_eq!(
            squared([3., 4., 0., 1.]).unwrap(),
            squared([-5., 0., 0., 2.]).unwrap()
        );
        assert_eq!(1. + tiny * tiny, 1.);
        assert!(squared([1., tiny, 0., 0.]).unwrap() > squared([1., 0., 0., 0.]).unwrap());
        for x in [f64::INFINITY, f64::NAN, 0.1] {
            assert!(squared([x, 0., 0., 0.]).is_err());
        }
    }

    #[test]
    fn both_resolutions_miss_an_interior_slab() {
        let (mut g, patches) = crate::aneumo::tests::cube();
        g.cells.clear();
        g.points.clear();
        // 共用相邻面顶点。中层比两组探针在 x=1/2 右侧的第一个偏移都窄。
        for x in [0., 0.5, 0.5 + 1. / 1024., 1.] {
            g.points
                .extend([[x, 0., 0.], [x, 1., 0.], [x, 0., 1.], [x, 1., 1.]]);
        }
        for i in [0, 4, 8] {
            let nodes = [0, 4, 5, 1, 2, 6, 7, 3].map(|j| i + j).to_vec();
            let faces = source::standard(12, &nodes).unwrap();
            g.cells.push(Cell { nodes, faces });
        }
        g.counts = [3, 0, 0];
        let a = Raster::locate(&g, &patches, 160).unwrap();
        let b = Raster::locate(&g, &patches, 320).unwrap();
        let mut f = [[1., 0., 0., 0.]; 3];
        f[1][0] = 5.;
        let r = check(0, "synthetic", &g, &a, &b, &f).unwrap();
        assert_eq!(r.missed, [1, 1, 1]);
        assert!(r.peaks_equal);
        assert_eq!(r.certified, [false, false]);
        f[0][0] = 5.;
        let tied = check(0, "synthetic", &g, &a, &b, &f).unwrap();
        assert_eq!(tied.maxima, 2);
        assert_eq!(tied.certified, [true, true]);
        let on_edge = Raster::locate(&g, &patches, 3).unwrap();
        assert_eq!(on_edge.owners[4], Some(1));
    }
}
