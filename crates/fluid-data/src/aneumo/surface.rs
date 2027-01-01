//! 只接受三个已登记的 ASCII STL。用原样十位小数定点坐标比较，无容差。
use super::{ROOT, invalid, source::Archive};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::Path,
};
pub mod registration;
type Key = [i64; 3];
const PINS: [(usize, &str, &str); 3] = [
    (
        260612,
        "a9f76471e6a0eac50412b724ba262f5640936a5739efc7870e19716110a55936",
        "1b05c0a0eb80ab4b94df4e5cc644cc2d6a708b8997f6dd35783a60de8ab396d3",
    ),
    (
        264226,
        "8a3c6ef8af53d2d5b9b3e6185ef74485b87bbaa1042639fa63dbeadff97807e2",
        "ded70394f0003f6282ef32f1e9170153705d93c3e5b4603622c15f01c48df8c0",
    ),
    (
        264621,
        "cf973aad09342aeaf9ff1cee00604111d9a6b1170f839be780e498888922fe68",
        "5151d94e0a0ff082b553bce880d286449483253e007d50739d1672122b12513f",
    ),
];
fn decimal(v: &str) -> io::Result<i64> {
    let abs = v.strip_prefix('-').unwrap_or(v);
    let (a, b) = abs.split_once('.').ok_or_else(|| invalid("STL 定点格式"))?;
    if a.is_empty()
        || a.len() > 5
        || b.len() != 10
        || !a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit())
    {
        return Err(invalid("STL 数值精度或范围不符"));
    }
    let k =
        a.parse::<i64>().map_err(invalid)? * 10_000_000_000 + b.parse::<i64>().map_err(invalid)?;
    Ok(if abs == v { k } else { -k })
}
fn point(tokens: &mut std::str::SplitAsciiWhitespace<'_>) -> io::Result<Key> {
    let mut a = [0; 3];
    for x in &mut a {
        *x = decimal(tokens.next().ok_or_else(|| invalid("STL 坐标缺失"))?)?;
    }
    Ok(a)
}
fn expect(tokens: &mut std::str::SplitAsciiWhitespace<'_>, s: &str) -> io::Result<()> {
    if tokens.next() != Some(s) {
        return Err(invalid(format!("STL 期望 {s}")));
    }
    Ok(())
}
#[derive(Default)]
struct Surface {
    points: BTreeMap<Key, usize>,
    triangles: BTreeSet<[Key; 3]>,
    order: Vec<[usize; 3]>,
}
fn parse(raw: &[u8]) -> io::Result<Surface> {
    let mut t = std::str::from_utf8(raw)
        .map_err(invalid)?
        .split_ascii_whitespace();
    expect(&mut t, "solid")?;
    expect(&mut t, "WRAP")?;
    let mut s = Surface::default();
    while t.clone().next() == Some("facet") {
        expect(&mut t, "facet")?;
        expect(&mut t, "normal")?;
        point(&mut t)?;
        expect(&mut t, "outer")?;
        expect(&mut t, "loop")?;
        let mut p = [[0; 3]; 3];
        for v in &mut p {
            expect(&mut t, "vertex")?;
            *v = point(&mut t)?;
        }
        expect(&mut t, "endloop")?;
        expect(&mut t, "endfacet")?;
        // 坐标绝对值 < 10^15，差的乘积绝对值 < 4×10^30。
        let d = |i: usize, j: usize| i128::from(p[i][j] - p[0][j]);
        if (0..3).all(|j| {
            let k = (j + 1) % 3;
            d(1, j) * d(2, k) == d(1, k) * d(2, j)
        }) {
            return Err(invalid("STL 退化面"));
        }
        s.order.push(p.map(|v| {
            let id = s.points.len();
            *s.points.entry(v).or_insert(id)
        }));
        p.sort_unstable();
        if !s.triangles.insert(p) {
            return Err(invalid("STL 重复面"));
        }
    }
    expect(&mut t, "endsolid")?;
    expect(&mut t, "WRAP")?;
    if t.next().is_some() || s.order.is_empty() {
        return Err(invalid("STL 有尾项或缺面"));
    }
    Ok(s)
}

#[derive(Debug, PartialEq, Eq)]
pub struct Overlap {
    pub pair: [usize; 2],
    pub vertices: [usize; 2],
    pub triangles: [usize; 2],
    pub shared_vertices: usize,
    pub shared_triangles: usize,
    pub same_order: bool,
}

fn load(root: &Path) -> io::Result<Vec<Surface>> {
    let mut surfaces = Vec::new();
    for (i, (length, sha, content)) in PINS.into_iter().enumerate() {
        let id = i + 1;
        let archive = Archive::range(&root.join(ROOT), &format!("g{id}.stl.bin"), length, sha, 1)?;
        let raw = archive.read(&format!("{id}/Stl/{id}.stl"))?;
        if format!("{:x}", Sha256::digest(&raw)) != content {
            return Err(invalid("STL 解压摘要不符"));
        }
        surfaces.push(parse(&raw)?);
    }
    Ok(surfaces)
}

pub fn audit_at(root: &Path) -> io::Result<[Overlap; 3]> {
    let surfaces = load(root)?;
    Ok([[1, 2], [1, 3], [2, 3]].map(|pair| {
        let [a, b] = pair.map(|i| &surfaces[i - 1]);
        Overlap {
            pair,
            vertices: [a.points.len(), b.points.len()],
            triangles: [a.order.len(), b.order.len()],
            shared_vertices: a
                .points
                .keys()
                .filter(|v| b.points.contains_key(*v))
                .count(),
            shared_triangles: a.triangles.intersection(&b.triangles).count(),
            same_order: a.order == b.order,
        }
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_point_precision() {
        assert_eq!(decimal("-0.0000000000").unwrap(), 0);
        assert_eq!(decimal("-0.0000000001").unwrap(), -1);
        for v in [
            "NaN",
            "100000.0000000000",
            "1.0",
            "0.00000000001",
            "1.00000000+1",
        ] {
            assert!(decimal(v).is_err())
        }
    }
    #[test]
    fn rejects_broken_or_flat_and_preserves_exact_offsets() {
        let v = ["0.0000000000", "0.0000000001", "0.0000000002"];
        let face = |a, b, c| {
            format!(
                "solid WRAP facet normal {a} {a} {b} outer loop vertex {a} {a} {a} vertex {b} {a} {a} vertex {a} {c} {a} endloop endfacet endsolid WRAP"
            )
        };
        let f = face(v[0], v[1], v[1]);
        let p = parse(f.as_bytes()).unwrap();
        let q = parse(face(v[0], v[1], v[2]).as_bytes()).unwrap();
        assert_eq!(p.order, q.order);
        assert_eq!(p.triangles.intersection(&q.triangles).count(), 0);
        assert_eq!(p.points.len(), 3);
        assert!(parse(face(v[0], v[1], v[0]).as_bytes()).is_err());
        assert!(parse(f.replace("endloop", "").as_bytes()).is_err());
        assert!(parse(format!("{f} extra").as_bytes()).is_err());
    }
}
