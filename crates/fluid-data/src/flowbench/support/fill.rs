//! D02 已见组负距离、非零压力位置的重复值与逐对检验。
pub use super::compare::Pair;
use super::{
    Coverage, N, Prefixes, ROOT, check_regimes, compare::compare, invalid, io, outside, radius,
    validate,
};
use std::{collections::HashMap, hash::Hash, path::Path};

#[derive(Debug)]
pub struct Sample {
    pub re: u16,
    pub positive: usize,
    pub distinct: usize,
    pub peak_count: usize,
    pub median_abs: f32,
    pub max_abs: f32,
    pub low: usize,
    pub high: usize,
    pub reject_constant: bool,
}

#[derive(Debug)]
pub struct Group {
    pub deep: bool,
    pub n: usize,
    pub distinct: usize,
    pub peak_count: usize,
    pub fixed: usize,
    pub matched: usize,
    pub samples: Vec<Sample>,
    pub pairs: Vec<Pair>,
}

// 比较整个序列，而非哈希值。以排序和散列表两路核验频数。
fn frequencies<T: Copy + Ord + Hash>(data: &mut [T]) -> io::Result<(usize, usize)> {
    let mut counts = HashMap::new();
    for &x in data.iter() {
        *counts.entry(x).or_insert(0usize) += 1;
    }
    data.sort_unstable();
    let distinct = counts.len();
    let mut peak = 0;
    for run in data.chunk_by(|a, b| a == b) {
        if counts.remove(&run[0]) != Some(run.len()) {
            return Err(invalid("重复值计数不符"));
        }
        peak = peak.max(run.len());
    }
    if !counts.is_empty() || peak == 0 {
        return Err(invalid("频数表残留或无样本"));
    }
    Ok((distinct, peak))
}

fn sample(re: u16, p: &[f32], at: &[usize]) -> io::Result<Sample> {
    let mut bits: Vec<_> = at.iter().map(|&i| p[i].to_bits()).collect();
    let (distinct, peak_count) = frequencies(&mut bits)?;
    let (mut low, mut high) = (at[0], at[0]);
    for &i in at {
        if p[i] < p[low] {
            low = i;
        }
        if p[i] > p[high] {
            high = i;
        }
    }
    let mut abs: Vec<_> = at.iter().map(|&i| p[i].abs()).collect();
    abs.sort_unstable_by(f32::total_cmp);
    Ok(Sample {
        re,
        low,
        high,
        distinct,
        peak_count,
        median_abs: abs[(at.len() - 1) / 2],
        max_abs: abs[at.len() - 1],
        positive: at.iter().filter(|&&i| p[i] > 0.).count(),
        reject_constant: p[low].next_up() < p[high].next_down(),
    })
}

type Signature = [u32; 10];

fn group(sdf: &[f32], fields: &[Vec<f32>], re: &[f32], deep: bool) -> io::Result<Group> {
    let at: Vec<_> = (0..sdf.len())
        .filter(|&i| sdf[i] < 0. && fields[0][i] != 0. && (!deep || outside(sdf[i], radius(i), 8)))
        .collect();
    if at.len() != if deep { 24416 } else { 70640 } {
        return Err(invalid("负区选点数变化"));
    }
    let key = |i: usize| -> Signature { std::array::from_fn(|j| fields[j][i].to_bits()) };
    let mut keys: Vec<_> = at.iter().copied().map(key).collect();
    let (distinct, peak_count) = frequencies(&mut keys)?;
    let fixed = keys.iter().filter(|s| s.iter().all(|&x| x == s[0])).count();
    let mut hits: HashMap<_, _> = keys.iter().map(|&s| (s, false)).collect();
    for (i, &d) in sdf.iter().enumerate() {
        if d > 0.
            && let Some(found) = hits.get_mut(&key(i))
        {
            *found = true;
        }
    }
    let matched = keys.iter().filter(|&s| hits[s]).count();
    let mut samples = Vec::new();
    let mut pairs = Vec::new();
    for (j, p) in fields.iter().enumerate() {
        let s = sample(re[j] as u16, p, &at)?;
        for k in j + 1..fields.len() {
            let mut pair = compare(p, &fields[k], &at, s.low, s.high)?;
            pair.p = s.re;
            pair.q = re[k] as u16;
            pairs.push(pair);
        }
        samples.push(s);
    }
    Ok(Group {
        deep,
        n: at.len(),
        distinct,
        peak_count,
        fixed,
        matched,
        samples,
        pairs,
    })
}

pub(super) struct Input {
    pub sdf: Vec<f32>,
    pub fields: Vec<Vec<f32>>,
    pub regimes: Vec<f32>,
}

pub(super) fn read(root: &Path) -> io::Result<Input> {
    let mut reader = Prefixes::open(&root.join(ROOT), Coverage::FirstGroup)?;
    let mut fields: Vec<Vec<f32>> = Vec::new();
    let mut sdf = None;
    let mut regimes = Vec::new();
    for _ in 0..10 {
        let mut f = reader.next_case()?;
        let re = f[1][0];
        let original = sdf.get_or_insert_with(|| f[0].clone());
        if f[0].len() != N.pow(3)
            || f[0]
                .iter()
                .zip(original.iter())
                .any(|(x, y)| x.to_bits() != y.to_bits())
            || re.fract() != 0.
            || f[1].iter().any(|&v| v != re)
        {
            return Err(invalid("D02 原始几何或工况变化"));
        }
        for (i, &p) in f[5].iter().enumerate() {
            validate(original[i], p, i)?;
            if fields
                .first()
                .is_some_and(|old| (old[i] == 0.) != (p == 0.))
            {
                return Err(invalid("压力非零位置变化"));
            }
        }
        fields.push(std::mem::take(&mut f[5]));
        regimes.push(re);
    }
    check_regimes(&regimes)?;
    let sdf = sdf.ok_or_else(|| invalid("无 D02 首组几何"))?;
    Ok(Input {
        sdf,
        fields,
        regimes,
    })
}

pub fn audit_at(root: &Path) -> io::Result<[Group; 2]> {
    let Input {
        sdf,
        fields,
        regimes,
    } = read(root)?;
    Ok([
        group(&sdf, &fields, &regimes, false)?,
        group(&sdf, &fields, &regimes, true)?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repeat_sign_and_first_extrema() {
        let mut s = [[3, 1], [1, 3], [3, 1], [1, 3], [3, 1]];
        assert_eq!(frequencies(&mut s).unwrap(), (2, 3));
        assert!(frequencies::<u32>(&mut []).is_err());
        let a = sample(20, &[1., -3., 1., 2., 2.], &[0, 1, 2, 3, 4]).unwrap();
        assert_eq!(
            (a.low, a.high, a.positive, a.distinct, a.peak_count),
            (1, 3, 4, 3, 2)
        );
        assert_eq!((a.median_abs, a.max_abs), (2., 3.));
        assert!(a.reject_constant);
        assert!(
            !sample(20, &[1., 1f32.next_up()], &[0, 1])
                .unwrap()
                .reject_constant
        );
    }
}
