//! 定点坐标的精确点到面查询，代价为最小平方距离的下取整。
use super::{Key, invalid};
use num_bigint::BigInt;
use std::io;

pub(super) type Face = [Key; 3];

// 调用前限制坐标绝对值 ≤ 2×10^18，因此向量差适合 i64，点积 ≤ 4.8×10^37。
fn sub(a: Key, b: Key) -> Key {
    std::array::from_fn(|k| a[k] - b[k])
}
fn dot(a: Key, b: Key) -> i128 {
    a.into_iter()
        .zip(b)
        .map(|(x, y)| i128::from(x) * i128::from(y))
        .sum()
}
fn quotient(n: BigInt, d: BigInt) -> io::Result<i128> {
    if n < BigInt::ZERO || d <= BigInt::ZERO {
        return Err(invalid("投影分式越界"));
    }
    (n / d).try_into().map_err(invalid)
}
fn segment(p: Key, a: Key, b: Key) -> io::Result<i128> {
    let v = sub(b, a);
    let w = sub(p, a);
    let length = dot(v, v);
    let t = dot(v, w);
    if t <= 0 {
        return Ok(dot(w, w));
    }
    if t >= length {
        let h = sub(p, b);
        return Ok(dot(h, h));
    }
    quotient(
        BigInt::from(dot(w, w)) * length - BigInt::from(t) * t,
        length.into(),
    )
}
pub(super) fn cost(p: Key, [a, b, c]: Face) -> io::Result<i128> {
    let (u, v, w) = (sub(b, a), sub(c, a), sub(p, a));
    let (uu, vv, uv, uw, vw) = (dot(u, u), dot(v, v), dot(u, v), dot(u, w), dot(v, w));
    let det = BigInt::from(uu) * vv - BigInt::from(uv) * uv;
    if det <= BigInt::ZERO {
        return Err(invalid("退化的查询三角形"));
    }
    let s = BigInt::from(vv) * uw - BigInt::from(uv) * vw;
    let t = BigInt::from(uu) * vw - BigInt::from(uv) * uw;
    if s >= BigInt::ZERO && t >= BigInt::ZERO && &s + &t <= det {
        quotient(&det * dot(w, w) - s * uw - t * vw, det)
    } else {
        Ok(segment(p, a, b)?
            .min(segment(p, b, c)?)
            .min(segment(p, c, a)?))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Bounds {
    pub lo: Key,
    pub hi: Key,
}
impl Bounds {
    pub fn new(mut points: impl Iterator<Item = Key>) -> io::Result<Self> {
        let first = points.next().ok_or_else(|| invalid("空包围盒"))?;
        let mut b = Self {
            lo: first,
            hi: first,
        };
        for p in points {
            for (k, x) in p.into_iter().enumerate() {
                b.lo[k] = b.lo[k].min(x);
                b.hi[k] = b.hi[k].max(x);
            }
        }
        Ok(b)
    }
    fn lower(&self, p: Key) -> i128 {
        let v = sub(
            p,
            std::array::from_fn(|i| p[i].clamp(self.lo[i], self.hi[i])),
        );
        dot(v, v)
    }
}
pub(super) struct Tree<'a> {
    pub bounds: Bounds,
    node: Node<'a>,
}
enum Node<'a> {
    Leaf(&'a [Face]),
    Split(Box<[Tree<'a>; 2]>),
}
impl<'a> Tree<'a> {
    pub fn build(f: &'a mut [Face]) -> io::Result<Self> {
        let bounds = Bounds::new(f.iter().flatten().copied())?;
        let node = if f.len() <= 4 {
            Node::Leaf(f)
        } else {
            let k = (0..3).max_by_key(|&k| bounds.hi[k] - bounds.lo[k]).unwrap();
            f.sort_unstable_by_key(|tri| tri.iter().map(|p| p[k]).sum::<i64>());
            let (a, b) = f.split_at_mut(f.len() / 2);
            Node::Split(Box::new([Self::build(a)?, Self::build(b)?]))
        };
        Ok(Self { bounds, node })
    }
    pub fn query(&self, p: Key, mut best: i128) -> io::Result<i128> {
        if self.bounds.lower(p) >= best {
            return Ok(best);
        }
        match &self.node {
            Node::Leaf(faces) => {
                for &face in faces.iter() {
                    if Bounds::new(face.into_iter())?.lower(p) < best {
                        best = best.min(cost(p, face)?);
                    }
                }
            }
            Node::Split(branches) => {
                let [a, b] = branches.as_ref();
                let (first, second) = if a.bounds.lower(p) <= b.bounds.lower(p) {
                    (a, b)
                } else {
                    (b, a)
                };
                best = first.query(p, best)?;
                best = second.query(p, best)?;
            }
        }
        Ok(best)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn face_edge_corner_and_fractional_projection() {
        let [a, b, c] = [[0, 0, 0], [4, 0, 0], [0, 4, 0]];
        for tri in [[a, b, c], [c, b, a], [b, c, a]] {
            assert_eq!(cost([1, 1, -3], tri).unwrap(), 9);
            assert_eq!(cost([-2, -1, 0], tri).unwrap(), 5);
            assert_eq!(cost([3, 4, 1], tri).unwrap(), 5); // 1 + 9/2
            assert_eq!(cost([2, 2, 0], tri).unwrap(), 0);
        }
        assert!(cost(a, [a, b, b]).is_err());
        assert_eq!(cost([0, 0, 2], [a, [3, 0, 3], c]).unwrap(), 2);
    }
    #[test]
    fn overlapping_boxes_must_not_hide_closer_face() {
        let far = [[0, 0, 0], [10, 0, 0], [0, 10, 0]];
        let near = [[8, 8, 1], [9, 8, 1], [8, 9, 1]];
        let mut faces = [far; 11];
        faces[8] = near;
        let tree = Tree::build(&mut faces).unwrap();
        assert_eq!(tree.query([8, 8, 0], i128::MAX).unwrap(), 1);
        assert_eq!(tree.query([3, 3, 0], i128::MAX).unwrap(), 0);
        assert!(Tree::build(&mut []).is_err());
    }
}
