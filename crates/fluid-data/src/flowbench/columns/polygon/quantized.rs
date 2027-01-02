//! 先量化正 64 边形顶点，后计算到有限线段的距离。固定顶点之间保持直线。
use super::{Band, N, Polygon, Q, Report, T, UNIT, bounds, cosine, invalid, io, prism, read};
use std::path::Path;

pub mod mask;

const SIDES: usize = 64;
type Point = [i128; 2];

fn rounded(k: usize, shift: bool, reference: f64) -> io::Result<(i128, f64)> {
    let n = SIDES;
    let k = k % (2 * n);
    let c = cosine(k.min(2 * n - k), n);
    let offset = if shift { 1. } else { 0. };
    let quantize = |v: f64| f64::from((v + offset) as f32) - offset;
    // 端点是分母 2^51 的短二进制数，加 1 在 Float64 仍精确。
    let x = quantize(c.0 as f64 / (2 * T) as f64);
    let y = quantize(c.1 as f64 / (2 * T) as f64);
    let z = if k % n == n / 2 {
        0.
    } else {
        quantize(reference)
    };
    let raw = x * (UNIT as f64);
    if x != y || x != z || !raw.is_finite() || raw.fract() != 0. || raw.abs() > (127 * T) as f64 {
        return Err(invalid("顶点量化不确定或越界"));
    }
    Ok((raw as i128, z))
}

fn minus(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn dot(a: Point, b: Point) -> i128 {
    a[0] * b[0] + a[1] * b[1]
}
fn cross(a: Point, b: Point) -> i128 {
    a[0] * b[1] - a[1] * b[0]
}

struct Edge {
    a: Point,
    b: Point,
    diff: Point,
    length2: i128,
    length: Band,
}

impl Edge {
    fn new(a: Point, b: Point) -> io::Result<Self> {
        let diff = minus(b, a);
        let length2 = dot(diff, diff);
        if length2 == 0 {
            return Err(invalid("零长度侧边"));
        }
        Ok(Self {
            a,
            b,
            diff,
            length2,
            length: Band::point(length2).sqrt(),
        })
    }
    fn distance(&self, p: Point) -> (Band, i128) {
        let w = minus(p, self.a);
        let side = cross(self.diff, w);
        let t = dot(self.diff, w);
        let d = if t <= 0 || t >= self.length2 {
            let v = if t <= 0 { w } else { minus(p, self.b) };
            Band::point(dot(v, v)).sqrt()
        } else {
            let n = side.abs();
            Band(n / self.length.1, (n + self.length.0 - 1) / self.length.0)
        };
        (d, side)
    }
}

fn vertices(vertex: bool, shift: bool) -> io::Result<(Vec<Edge>, Polygon)> {
    let mut polygon = Polygon::new(SIDES, vertex);
    let mut points = Vec::new();
    for (j, v) in polygon.vertices.iter_mut().enumerate() {
        let k = 2 * j + usize::from(!vertex);
        let (x, rx) = rounded(k, shift, v.0)?;
        let (y, ry) = rounded((k + 3 * SIDES / 2) % (2 * SIDES), shift, v.1)?;
        *v = (rx, ry);
        points.push([x, y]);
    }
    let mut edges = Vec::new();
    for i in 0..SIDES {
        let j = (i + 1) % SIDES;
        let e = Edge::new(points[i], points[j])?;
        for (k, &p) in points.iter().enumerate() {
            if k != i && k != j && cross(e.diff, minus(p, e.a)) <= 0 {
                return Err(invalid("量化后不满足严格凸性"));
            }
        }
        edges.push(e);
    }
    Ok((edges, polygon))
}

fn side(edges: &[Edge], p: Point) -> io::Result<Band> {
    let mut best = Band::point(i128::MAX);
    let mut inside = true;
    for e in edges {
        let (d, sign) = e.distance(p);
        inside &= sign >= 0;
        best = best.min(d);
    }
    if best.0 <= 0 || best.1 > 1024 * T {
        return Err(invalid("平面距离符号不明或超界"));
    }
    Ok(if inside {
        Band::point(0).minus(best)
    } else {
        best
    })
}

fn strict(mid: Band, y: Band) -> bool {
    mid.0 < y.0 && y.1 < mid.1
}

#[derive(Debug, Default)]
pub struct Audit {
    pub model: Report,
    pub shift: bool,
    pub strict: usize,
    pub bit_diff: usize,
    pub first_bit: Option<usize>,
}

pub fn audit_at(root: &Path) -> io::Result<Vec<Audit>> {
    let sdf = read(root)?;
    let pos = |i: usize| (4 * i as i128 - 254) * T;
    let coord = |i: usize| (2. * i as f64 - 127.) / 127.;
    let mut rows = Vec::new();
    for vertex in [true, false] {
        for shift in [false, true] {
            let (edges, polygon) = vertices(vertex, shift)?;
            let mut r = Audit {
                shift,
                model: Report {
                    n: SIDES,
                    vertex,
                    ..Report::default()
                },
                ..Audit::default()
            };
            for i in 0..N {
                for j in 0..N {
                    let s = side(&edges, [pos(i), pos(j)])?;
                    let z = polygon.reference(coord(i), coord(j));
                    for k in 0..N {
                        let index = (i * N + j) * N + k;
                        let observed = sdf[index];
                        let y = prism(s, pos(k).abs() - 127 * T);
                        let b = coord(k).abs() - 0.5;
                        let reference = z.max(b).min(0.) + z.max(0.).hypot(b.max(0.));
                        r.model.record(index, observed, y, reference)?;
                        let mid = bounds(observed, 127, true)?.scale(T / Q);
                        r.strict += usize::from(strict(mid, y));
                        if (reference as f32).to_bits() != observed.to_bits() {
                            r.bit_diff += 1;
                            r.first_bit.get_or_insert(index);
                        }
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
    fn edge_and_reverse() {
        assert!(Edge::new([0, 0], [0, 0]).is_err());
        for (a, b) in [([0, 0], [4, 0]), ([4, 0], [0, 0])] {
            let edge = Edge::new(a, b).unwrap();
            for (p, d) in [([-3, 4], 5), ([7, 4], 5), ([2, 3], 3), ([4, 0], 0)] {
                let (v, s) = edge.distance(p);
                assert_eq!((v.0, v.1), (d, d));
                assert_eq!(s, (b[0] - a[0]) * p[1]);
            }
        }
    }
    #[test]
    fn origin_and_midpoint() {
        for shift in [false, true] {
            assert_eq!(rounded(32, shift, 1e-15).unwrap().0, 0);
            assert_eq!(rounded(64, shift, -0.5).unwrap().0, -127 * T);
            let (edges, _) = vertices(true, shift).unwrap();
            assert!(side(&edges, [0, 0]).unwrap().1 < 0);
            assert!(side(&edges, [127 * T, 0]).is_err());
        }
        let c = 0.5 * (std::f64::consts::PI / 32.).cos();
        assert_ne!(
            rounded(2, false, c).unwrap().0,
            rounded(2, true, c).unwrap().0
        );
        assert!(!strict(Band(1, 4), Band(2, 4)));
        assert!(strict(Band(1, 4), Band(2, 3)));
    }
}
