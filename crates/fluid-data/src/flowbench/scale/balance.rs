//! 对四个指定的单步动量表达式做同中心对照，仅用于首组诊断。
use super::{Fields, N, Partition, indices, invalid, terms};
use std::{io, path::Path};
mod interval;
pub mod strides;
pub use interval::Interval;

#[derive(Clone, Copy, Debug, Default)]
pub struct Energy {
    pub count: usize,
    /// C², G², T², 2CG, 2CT, 2GT。
    pub moments: [f64; 6],
    /// E(1,0), E(1,1), E(2,0), E(2,1)。
    pub scores: [f64; 4],
    pub bounds: [Interval; 4],
}

fn check(actual: f64, expected: f64, scale: f64) -> io::Result<()> {
    if !scale.is_finite()
        || !actual.is_finite()
        || !expected.is_finite()
        || (actual - expected).abs() > 1e-9 * scale
    {
        return Err(invalid("动量分解不闭合"));
    }
    Ok(())
}

impl Energy {
    fn add(&mut self, values: super::Terms, bounds: [Interval; 4]) -> io::Result<()> {
        let mut local = [0.; 4];
        for [c, g, v] in values {
            let t = 63.5 * v;
            for (s, x) in self.moments.iter_mut().zip([
                c * c,
                g * g,
                t * t,
                2. * c * g,
                2. * c * t,
                2. * g * t,
            ]) {
                *s += x;
            }
            for (s, x) in local
                .iter_mut()
                .zip([c - t, c + g - t, c - 2. * t, c + g - 2. * t])
            {
                *s += x * x;
            }
        }
        for (j, b) in bounds.into_iter().enumerate() {
            if !b.contains(local[j]) {
                return Err(invalid("中心能量超出包围区间"));
            }
            self.scores[j] += local[j];
            self.bounds[j] = self.bounds[j] + b;
        }
        self.count += 1;
        Ok(())
    }

    fn merged(mut self, other: Self) -> Self {
        self.count += other.count;
        for (x, y) in self.moments.iter_mut().zip(other.moments) {
            *x += y;
        }
        for (x, y) in self.scores.iter_mut().zip(other.scores) {
            *x += y;
        }
        for (x, y) in self.bounds.iter_mut().zip(other.bounds) {
            *x = *x + y;
        }
        self
    }

    /// Δ 中五项的带符号贡献，C² 已相消。
    pub fn gap_terms(&self) -> [f64; 5] {
        let [_, gg, tt, cg, ct, gt] = self.moments;
        [gg, 3. * tt, cg, -ct, -2. * gt]
    }

    pub fn gap(&self) -> f64 {
        self.scores[3] - self.scores[0]
    }

    fn verify(&self) -> io::Result<()> {
        let [cc, gg, tt, cg, ct, gt] = self.moments;
        let mut scale = 0.;
        for (j, (k, b)) in [(1., 0.), (1., 1.), (2., 0.), (2., 1.)]
            .into_iter()
            .enumerate()
        {
            let pieces = [cc, b * gg, k * k * tt, b * cg, -k * ct, -b * k * gt];
            let size = pieces.iter().map(|v| v.abs()).sum();
            check(self.scores[j], pieces.iter().sum(), size)?;
            if !self.bounds[j].contains(self.scores[j]) {
                return Err(invalid("区域能量超出包围区间"));
            }
            scale += size;
        }
        let [u, v, w, x] = self.scores;
        check(self.gap(), self.gap_terms().iter().sum(), scale)?;
        check((x - w) - (v - u), -gt, scale)
    }
}

#[derive(Debug)]
pub struct Balance {
    pub re: f32,
    /// 内区、差集、远区。
    pub zones: [Energy; 3],
    /// 各区与顶盖边缘带的交集。与 zones 重合，不能再加到总数。
    pub edge: [Energy; 3],
}
impl Balance {
    pub fn near(&self) -> Energy {
        self.zones[0].merged(self.zones[1])
    }
    pub fn total(&self) -> Energy {
        self.near().merged(self.zones[2])
    }
    fn verify(&self, p: &Partition) -> io::Result<()> {
        let mut old = [(0, 0., 0.); 3];
        for grid in &p.buckets {
            for (d, row) in grid.iter().enumerate() {
                for (x, b) in row.iter().enumerate() {
                    let z = if x <= 2 {
                        0
                    } else if d <= 2 {
                        1
                    } else {
                        2
                    };
                    old[z].0 += b.a.count;
                    old[z].1 += b.a.sum;
                    old[z].2 += b.b_sum;
                }
            }
        }
        for ((e, h), (n, a, b)) in self.zones.iter().zip(&self.edge).zip(old) {
            if e.count != n || h.count > n {
                return Err(invalid("区域点数失配"));
            }
            check(e.scores[3], a, a)?;
            check(e.scores[0], b, b)?;
            e.verify()?;
            h.verify()?;
        }
        self.near().verify()?;
        self.total().verify()
    }
}

fn zone(sdf: f32, d: u8) -> io::Result<usize> {
    if !sdf.is_finite() || sdf <= 0. || d == 0 {
        return Err(invalid("中心不在正区"));
    }
    match (f64::from(sdf) * 63.5 <= 8., d <= 8) {
        (true, true) => Ok(0),
        (false, true) => Ok(1),
        (false, false) => Ok(2),
        (true, false) => Err(invalid("首组邻域嵌套失效")),
    }
}
fn edge([a, b, c]: [usize; 3]) -> bool {
    b >= N - 16 && [a, c].into_iter().any(|i| !(16..N - 16).contains(&i))
}
pub fn audit_at(root: &Path) -> io::Result<Vec<Balance>> {
    let mut results = Vec::new();
    super::scan(root, |f: &Fields, centers, distance, p| {
        let mut sample = Balance {
            re: f[1][0],
            zones: Default::default(),
            edge: Default::default(),
        };
        for &i in centers {
            let z = zone(f[0][i], distance[i])?;
            let point = terms(f, N, i, 1);
            let bounds = interval::scores(f, N, i)?;
            sample.zones[z].add(point, bounds)?;
            if edge(indices(i, N)) {
                sample.edge[z].add(point, bounds)?;
            }
        }
        sample.verify(p)?;
        results.push(sample);
        Ok(())
    })?;
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_edges_and_nested_bands() {
        assert!(edge([15, 112, 64]) && edge([20, 115, 112]));
        assert!(!edge([15, 111, 64]) && !edge([16, 112, 111]));
        let x = 8f32 / 63.5;
        assert_eq!(zone(x.next_down(), 8).unwrap(), 0);
        assert_eq!(zone(x.next_up(), 8).unwrap(), 1);
        assert_eq!(zone(x.next_up(), 9).unwrap(), 2);
        assert!(zone(x.next_down(), 9).is_err() && zone(f32::NAN, 8).is_err());
    }
    #[test]
    fn mixed_signs_and_corrupt_sums() {
        let mut e = Energy::default();
        // C=1，G=-3，T=2。
        let mut t = [[0.; 3]; 3];
        t[0] = [1., -3., 2. / 63.5];
        e.add(t, [Interval { lo: 0., hi: 40. }; 4]).unwrap();
        assert_eq!(e.scores, [1., 16., 9., 36.]);
        assert_eq!(e.gap_terms(), [9., 12., -6., -4., 24.]);
        e.verify().unwrap();
        let mut bad = e;
        bad.moments[5] *= -1.;
        assert!(bad.verify().is_err());
        bad = e;
        bad.bounds[1].hi = 15.;
        assert!(bad.verify().is_err());
        let sample = Balance {
            re: 10.,
            zones: [e; 3],
            edge: Default::default(),
        };
        assert!(sample.verify(&Partition::default()).is_err());
    }
}
