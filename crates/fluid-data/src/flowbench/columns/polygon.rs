//! 正棱柱六种固定模型。整数区间作判定，独立的全周浮点投影只交叉检查和报告量级。
use super::{Band, N, Q, bounds, invalid, io, read};
use std::{f64::consts::PI, path::Path};

pub mod quantized;

const T: i128 = 1 << 50;
const UNIT: i128 = 254 * T;

impl Band {
    fn point(n: i128) -> Self {
        Self(n, n)
    }
    fn plus(self, b: Self) -> Self {
        Self(self.0 + b.0, self.1 + b.1)
    }
    fn minus(self, b: Self) -> Self {
        Self(self.0 - b.1, self.1 - b.0)
    }
    fn scale(self, k: i128) -> Self {
        debug_assert!(k >= 0);
        Self(k * self.0, k * self.1)
    }
    fn max(self, b: Self) -> Self {
        Self(self.0.max(b.0), self.1.max(b.1))
    }
    fn min(self, b: Self) -> Self {
        Self(self.0.min(b.0), self.1.min(b.1))
    }
    fn abs(self) -> Self {
        Self(self.0.max(-self.1).max(0), self.1.max(-self.0))
    }
    fn square(self) -> Self {
        let a = self.abs();
        Self(a.0 * a.0, a.1 * a.1)
    }
    fn sqrt(self) -> Self {
        let u = self.1.isqrt();
        Self(self.0.isqrt(), u + i128::from(u * u < self.1))
    }
}

// cos(kπ/n)，n 为 2 的幂。半角根式的分子含偶数因子 T。
fn cosine(k: usize, n: usize) -> Band {
    if k == 0 {
        return Band::point(T);
    }
    if 2 * k == n {
        return Band::point(0);
    }
    if 2 * k > n {
        return Band::point(0).minus(cosine(n - k, n));
    }
    let twice = cosine(k, n / 2);
    Band::point(T).plus(twice).scale(T / 2).sqrt()
}

struct Polygon {
    normals: Vec<(Band, Band)>,
    apothem: Band,
    half_edge: Band,
    vertices: Vec<(f64, f64)>,
}

impl Polygon {
    fn new(n: usize, vertex: bool) -> Self {
        assert!(n.is_power_of_two() && (4..=128).contains(&n));
        let normals = (usize::from(vertex)..=n / 2)
            .step_by(2)
            .map(|k| (cosine(k, n), cosine(n / 2 - k, n)))
            .collect();
        let vertices = (0..n)
            .map(|i| {
                let angle = PI * (2 * i + usize::from(!vertex)) as f64 / n as f64;
                (0.5 * angle.cos(), 0.5 * angle.sin())
            })
            .collect();
        Self {
            normals,
            apothem: cosine(1, n).scale(127),
            half_edge: cosine(n / 2 - 1, n).scale(127),
            vertices,
        }
    }

    fn side(&self, x: i128, y: i128) -> io::Result<Band> {
        if !(0..=254).contains(&x) || !(0..=254).contains(&y) {
            return Err(invalid("截面坐标超界"));
        }
        let mut gap = Band::point(-1024 * T);
        let mut best = Band::point(i128::MAX);
        for &(u, v) in &self.normals {
            let a = u.scale(x).plus(v.scale(y)).minus(self.apothem);
            let b = u
                .scale(y)
                .minus(v.scale(x))
                .abs()
                .minus(self.half_edge)
                .max(Band::point(0));
            gap = gap.max(a);
            best = best.min(a.square().plus(b.square()));
        }
        let distance = best.sqrt();
        if gap.0 > 0 {
            Ok(distance)
        } else if gap.1 < 0 {
            Ok(Band::point(0).minus(distance))
        } else {
            Err(invalid("侧面符号未定"))
        }
    }

    fn reference(&self, x: f64, y: f64) -> f64 {
        let mut best = f64::INFINITY;
        let mut inside = true;
        let mut prev = self.vertices[self.vertices.len() - 1];
        for &(u, v) in &self.vertices {
            let (a, b) = (u - prev.0, v - prev.1);
            let (px, py) = (x - prev.0, y - prev.1);
            inside &= a * py - b * px >= 0.;
            let h = ((px * a + py * b) / (a * a + b * b)).clamp(0., 1.);
            best = best.min((px - h * a).powi(2) + (py - h * b).powi(2));
            prev = (u, v);
        }
        if inside { -best.sqrt() } else { best.sqrt() }
    }
}

fn prism(s: Band, b: i128) -> Band {
    let cap = Band::point(b);
    if s.0 > 0 && b > 0 {
        s.square().plus(cap.square()).sqrt()
    } else {
        s.max(cap)
    }
}

#[derive(Debug, Default)]
pub struct Report {
    pub n: usize,
    pub vertex: bool,
    pub signs: usize,
    pub outside: usize,
    pub first: Option<usize>,
    pub midpoint: usize,
    pub contained: usize,
    pub relaxed: usize,
    pub max_error: f64,
    pub max_at: usize,
}

impl Report {
    fn record(&mut self, i: usize, stored: f32, y: Band, reference: f64) -> io::Result<()> {
        if !y.valid()
            || y.has(0)
            || !reference.is_finite()
            || reference < y.0 as f64 / UNIT as f64 - 1e-11
            || reference > y.1 as f64 / UNIT as f64 + 1e-11
        {
            return Err(invalid("正棱柱两路核对失败"));
        }
        let wide = bounds(stored, 127, false)?.scale(T / Q);
        let mid = bounds(stored, 127, true)?.scale(T / Q);
        let margin = UNIT >> 24;
        let relaxed = Band(mid.0 - margin, mid.1 + margin);
        self.signs += usize::from((y.0 > 0) != (stored > 0.));
        if !y.meet(wide).valid() {
            self.outside += 1;
            self.first.get_or_insert(i);
        }
        self.midpoint += usize::from(!y.meet(mid).valid());
        self.contained += usize::from(mid.has(y.0) && mid.has(y.1));
        self.relaxed += usize::from(!y.meet(relaxed).valid());
        let e = (reference - f64::from(stored)).abs();
        if e > self.max_error {
            self.max_error = e;
            self.max_at = i;
        }
        Ok(())
    }
}

pub fn audit_at(root: &Path) -> io::Result<Vec<Report>> {
    let sdf = read(root)?;
    let offset = |i: usize| 2 * (2 * i as i128 - 127).abs();
    let coord = |i: usize| (2. * i as f64 - 127.) / 127.;
    let mut rows = Vec::new();
    for n in [32, 64, 128] {
        for vertex in [true, false] {
            let p = Polygon::new(n, vertex);
            let mut r = Report {
                n,
                vertex,
                ..Report::default()
            };
            for i in 0..N {
                for j in 0..N {
                    let s = p.side(offset(i), offset(j))?;
                    let z = p.reference(coord(i), coord(j));
                    for k in 0..N {
                        let index = (i * N + j) * N + k;
                        let y = prism(s, (offset(k) - 127) * T);
                        let b = coord(k).abs() - 0.5;
                        let reference = z.max(b).min(0.) + z.max(0.).hypot(b.max(0.));
                        r.record(index, sdf[index], y, reference)?;
                    }
                }
            }
            rows.push(r);
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diamond_edge_corner_and_caps() {
        let p = Polygon::new(4, true);
        let d = p.side(0, 0).unwrap();
        assert!(d.1 < 0 && d.square().has((127 * T).pow(2) / 2));
        assert!(p.side(254, 0).unwrap().has(127 * T));
        assert!(prism(d, -10 * T).has(-10 * T));
        assert!(prism(Band::point(3 * T), 4 * T).has(5 * T));
        assert!(p.side(127, 0).is_err());
        assert!(p.side(255, 0).is_err());
        let square = Polygon::new(4, false);
        assert!(square.side(100, 100).unwrap().0 > 0);
        assert!(square.side(80, 80).unwrap().1 < 0);
    }
    #[test]
    fn half_angles_and_storage() {
        for n in [32, 64, 128] {
            for k in 0..=n / 2 {
                let a = cosine(k, n);
                let b = cosine(n / 2 - k, n);
                assert!(a.square().plus(b.square()).has(T * T));
            }
        }
        let mut r = Report::default();
        r.record(0, 0.5, Band::point(127 * T), 0.5).unwrap();
        assert_eq!(r.contained, 1);
        let edge = bounds(0.5, 127, true).unwrap().scale(T / Q).1;
        r.record(1, 0.5, Band(edge, edge + 1), edge as f64 / UNIT as f64)
            .unwrap();
        assert_eq!((r.midpoint, r.contained), (0, 1));
        assert!(r.record(2, 0.5, Band::point(127 * T), 0.6).is_err());
    }
}
