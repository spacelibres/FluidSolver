//! 固定中心改变步幅。区间主路径作能量差，第二路径先因式分解再累加。
use super::super::{Candidate, STRIDES, scan};
use super::{Balance, Energy, Interval, N, check, edge, indices, interval, invalid, terms, zone};
use std::{io, path::Path};

#[derive(Default, Clone, Copy)]
struct Factors {
    effects: [Interval; 6],
    parts: [Interval; 5],
}

impl Factors {
    fn add(&mut self, values: [[Interval; 3]; 3]) {
        for [c, g, t] in values {
            let c2 = c.scale(2.);
            let t2 = t.scale(2.);
            let t3 = t.scale(3.);
            let zero = Interval::default();
            let interaction = zero - (g * t2);
            for (sum, x) in self.effects.iter_mut().zip([
                (g - t) * (c2 + g - t3),
                g * (c2 + g - t2),
                g * (c2 + g - t.scale(4.)),
                t * (t3 - c2),
                t * (t3 - c2 - g.scale(2.)),
                interaction,
            ]) {
                *sum = *sum + x;
            }
            for (sum, x) in self.parts.iter_mut().zip([
                g.square(),
                t.square().scale(3.),
                c2 * g,
                zero - c2 * t,
                interaction.scale(2.),
            ]) {
                *sum = *sum + x;
            }
        }
    }
    fn merge(self, other: Self) -> Self {
        Self {
            effects: std::array::from_fn(|i| self.effects[i] + other.effects[i]),
            parts: std::array::from_fn(|i| self.parts[i] + other.parts[i]),
        }
    }
}

#[derive(Debug)]
pub struct Finding {
    pub re: f32,
    pub stride: usize,
    pub region: &'static str,
    pub count: usize,
    pub metric: &'static str,
    pub value: f64,
    pub direct: Interval,
    pub factored: Interval,
    pub both: Interval,
}

fn intersect(value: f64, a: Interval, b: Interval) -> io::Result<Interval> {
    if !value.is_finite() || !a.contains(value) || !b.contains(value) {
        return Err(invalid("差额区间不相交或不含存值"));
    }
    Ok(Interval {
        lo: a.lo.max(b.lo),
        hi: a.hi.min(b.hi),
    })
}

fn contrasts([a, b, c, d]: [Interval; 4]) -> [Interval; 6] {
    [d - a, b - a, d - c, c - a, d - b, (d - c) - (b - a)]
}

fn findings(
    out: &mut Vec<Finding>,
    re: f32,
    stride: usize,
    region: &'static str,
    e: Energy,
    q: Factors,
) -> io::Result<()> {
    e.verify()?;
    let [a, b, c, d] = e.scores;
    let vals = [d - a, b - a, d - c, c - a, d - b, (d - c) - (b - a)];
    for (j, metric) in ["delta", "p1", "p2", "k0", "k1", "interaction"]
        .into_iter()
        .enumerate()
    {
        let value = vals[j];
        let direct = contrasts(e.bounds)[j];
        let factored = q.effects[j];
        let both = intersect(value, direct, factored)?;
        out.push(Finding {
            re,
            stride,
            region,
            count: e.count,
            metric,
            value,
            direct,
            factored,
            both,
        });
    }
    Ok(())
}

fn validate_global(e: Energy, menu: &[Candidate; 12]) -> io::Result<()> {
    let [cc, gg, tt, ..] = e.moments;
    let norm = cc.sqrt() + gg.sqrt() + 128. * tt.sqrt() / 63.5;
    for (index, (a, b)) in [(1., 0.), (1., 1.), (2., 0.), (2., 1.)]
        .into_iter()
        .enumerate()
    {
        let expected = menu
            .iter()
            .find(|v| v.a == a && v.b == b && v.h == 2. / 127.)
            .ok_or_else(|| invalid("旧系数缺失"))?
            .score;
        check(e.scores[index].sqrt() / norm, expected, expected)?;
    }
    Ok(())
}

pub fn audit_at(root: &Path) -> io::Result<Vec<Finding>> {
    let mut out = Vec::new();
    let mut totals = Vec::new();
    let report = scan(root, |f, centers, distance, old| {
        for stride in STRIDES {
            let re = f[1][0];
            let mut sample = Balance {
                re,
                zones: Default::default(),
                edge: Default::default(),
            };
            let mut q = [Factors::default(); 4];
            for &i in centers {
                let z = zone(f[0][i], distance[i])?;
                let values = interval::components(f, N, i, stride)?;
                let bounds = interval::energies(values);
                let point = terms(f, N, i, stride);
                sample.zones[z].add(point, bounds)?;
                q[z].add(values);
                if edge(indices(i, N)) {
                    sample.edge[z].add(point, bounds)?;
                    q[3].add(values);
                }
            }
            if sample.zones.map(|s| s.count) != [37144, 47848, 967168]
                || sample.edge.map(|s| s.count) != [0, 0, 26624]
            {
                return Err(invalid("固定中心分区改变"));
            }
            if stride == 1 {
                sample.verify(old)?;
            }
            let [inner, shell, far] = sample.zones;
            let near = sample.near();
            let wide = q[0].merge(q[1]);
            let all = sample.total();
            totals.push(all);
            for (region, e, factors) in [
                ("inner", inner, q[0]),
                ("shell", shell, q[1]),
                ("far", far, q[2]),
                ("near", near, wide),
                ("all", all, wide.merge(q[2])),
                ("edge_far", sample.edge[2], q[3]),
            ] {
                findings(&mut out, re, stride, region, e, factors)?;
            }
            for (j, metric) in [
                "omit_gg",
                "omit_3tt",
                "omit_2cg",
                "omit_neg2ct",
                "omit_neg4gt",
            ]
            .into_iter()
            .enumerate()
            {
                let value = near.gap() - shell.gap_terms()[j];
                let direct = contrasts(near.bounds)[0] - q[1].parts[j];
                let mut factored = q[0].effects[0];
                for (i, term) in q[1].parts.iter().enumerate() {
                    if i != j {
                        factored = factored + *term;
                    }
                }
                let both = intersect(value, direct, factored)?;
                out.push(Finding {
                    re,
                    stride,
                    region: "near",
                    count: near.count,
                    metric,
                    value,
                    direct,
                    factored,
                    both,
                });
            }
        }
        Ok(())
    })?;
    if totals.len() != 30 || report.samples.len() != 10 {
        return Err(invalid("工况未覆盖"));
    }
    for (e, menu) in totals
        .into_iter()
        .zip(report.samples.iter().flat_map(|r| &r.scores))
    {
        validate_global(e, menu)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_quadratic_and_pressure_across_strides() {
        let n = 9;
        let mut f: super::super::Fields = std::array::from_fn(|_| vec![0.; n * n * n]);
        for i in 0..n * n * n {
            let [x, y, _] = indices(i, n);
            f[1][i] = 127.;
            f[2][i] = (y * y) as f32;
            f[3][i] = 1.;
            f[5][i] = -(x as f32) * 3.;
        }
        let i = n * n * n / 2;
        for s in STRIDES {
            let point = terms(&f, n, i, s);
            assert_eq!(point[0], [8., -3., 2. / 127.]);
            let bounds = interval::components(&f, n, i, s).unwrap();
            let mut q = Factors::default();
            q.add(bounds);
            let mut e = Energy::default();
            e.add(point, interval::energies(bounds)).unwrap();
            assert_eq!(e.scores, [49., 16., 36., 9.]);
            let mut out = vec![];
            findings(&mut out, 127., s, "made", e, q).unwrap();
            for (row, v) in out.iter().zip([-40., -33., -27., -13., -7., 6.]) {
                assert!(row.both.contains(v));
            }
            for (row, v) in q.parts.iter().zip([9., 3., -48., -16., 12.]) {
                assert!(row.contains(v));
            }
        }
        for s in [0, 3, 8] {
            assert!(interval::components(&f, n, i, s).is_err());
        }
        assert!(interval::components(&f, n, 1, 2).is_err());
    }
    #[test]
    fn cannot_decide_overlap_or_inconsistent_bounds() {
        let x = Interval { lo: -1., hi: 1. };
        let y = Interval { lo: 0., hi: 2. };
        assert!(intersect(0., x, y).unwrap().contains(0.));
        assert!(intersect(0., x, Interval { lo: 2., hi: 3. }).is_err());
        assert!(intersect(f64::NAN, x, y).is_err());
    }
}
