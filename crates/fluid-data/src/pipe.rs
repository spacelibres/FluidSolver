//! D15 固定的六个四面体网格，仅供几何和积分校准。
use crate::invalid;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::{self, Read},
    path::Path,
};

type P = [f64; 3];
const R: f64 = 0.001;
const L: f64 = 0.002;
const Q: f64 = std::f64::consts::PI * R * R / 2.;
const INPUTS: [(&str, &str); 7] = [
    (
        "cylinder_refsys.dat",
        "a010983e889606ab534ef7b110632676200d4d10111aad6d31319ef1d3eeb12f",
    ),
    (
        "meshes_with_boundary_layers/cylinder_layer_comsol_100um.xml",
        "22be4ba212d1fa5ee90b528b869bfb8831fa0025884e829c201e6c59135aca54",
    ),
    (
        "meshes_with_boundary_layers/cylinder_layer_comsol_200um.xml",
        "3e496ed09f1aba9a6d31f62fae6bc6ac85e46852bda789103c9c04359909655c",
    ),
    (
        "meshes_with_boundary_layers/cylinder_layer_comsol_300um.xml",
        "e23ee80eba427262b3afe88500b17da5534c11a107a2eda8079fb1ef7293571f",
    ),
    (
        "uniform_meshes/cylinder_comsol_100um.xml",
        "793f639583b7c42672d96f0a0471104eaf8933b310a6af36a1372e5b1bbfc84f",
    ),
    (
        "uniform_meshes/cylinder_comsol_200um.xml",
        "060710654a3b9a0d46509ceb4dcc7b54a4b9605e255fce80f5ea1faf06f6bc8d",
    ),
    (
        "uniform_meshes/cylinder_comsol_300um.xml",
        "d202a90f163e412a473e7944d54e07e738b8dce4dd8eb9d1bd2b54955d690546",
    ),
];

struct Grid {
    p: Vec<P>,
    cells: Vec<[usize; 4]>,
}
fn parse(text: &str) -> io::Result<Grid> {
    let doc = roxmltree::Document::parse(text).map_err(invalid)?;
    let root = doc.root_element();
    fn child<'a, 'b>(
        node: roxmltree::Node<'a, 'b>,
        name: &str,
    ) -> io::Result<roxmltree::Node<'a, 'b>> {
        let mut it = node
            .children()
            .filter(|n| n.is_element() && n.has_tag_name(name));
        let result = it.next().ok_or_else(|| invalid("网格缺少必要节点"))?;
        if it.next().is_some() {
            return Err(invalid("网格节点重复"));
        }
        Ok(result)
    }
    let mesh = child(root, "mesh")?;
    if !root.has_tag_name("dolfin")
        || mesh.attribute("celltype") != Some("tetrahedron")
        || mesh.attribute("dim") != Some("3")
    {
        return Err(invalid("非三维四面体"));
    }
    let points = child(mesh, "vertices")?;
    let cells = child(mesh, "cells")?;
    let integer = |node: roxmltree::Node<'_, '_>, name: &str| {
        node.attribute(name)
            .unwrap_or("")
            .parse::<usize>()
            .map_err(invalid)
    };
    let mut p = Vec::new();
    for v in points.children().filter(|n| n.is_element()) {
        if !v.has_tag_name("vertex") || integer(v, "index")? != p.len() {
            return Err(invalid("点号不连续"));
        }
        let at = |k| v.attribute(k).unwrap_or("").parse::<f64>().map_err(invalid);
        let xyz = [at("x")?, at("y")?, at("z")?];
        if xyz.iter().any(|x| !x.is_finite()) {
            return Err(invalid("坐标非有限"));
        }
        p.push(xyz);
    }
    let mut t = Vec::new();
    for v in cells.children().filter(|n| n.is_element()) {
        if !v.has_tag_name("tetrahedron") || integer(v, "index")? != t.len() {
            return Err(invalid("四面体编号不连续"));
        }
        t.push([
            integer(v, "v0")?,
            integer(v, "v1")?,
            integer(v, "v2")?,
            integer(v, "v3")?,
        ]);
    }
    if t.is_empty() || integer(points, "size")? != p.len() || integer(cells, "size")? != t.len() {
        return Err(invalid("网格大小不符"));
    }
    Ok(Grid { p, cells: t })
}

fn sub(a: P, b: P) -> P {
    std::array::from_fn(|k| a[k] - b[k])
}
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross([x, y, z]: P, [a, b, c]: P) -> P {
    [y * c - z * b, z * a - x * c, x * b - y * a]
}
fn area([a, b, c]: [P; 3]) -> P {
    cross(sub(b, a), sub(c, a)).map(|v| v * 0.5)
}
fn speed(p: P) -> f64 {
    1. - (p[0] * p[0] + p[1] * p[1]) / (R * R)
}

fn triangle([a, b, c]: [P; 3]) -> [f64; 3] {
    let mean = std::array::from_fn(|i| (a[i] + b[i] + c[i]) / 3.);
    let mut mid = 0.;
    for (u, v) in [(a, b), (b, c), (c, a)] {
        mid += speed(std::array::from_fn(|i| (u[i] + v[i]) * 0.5)) / 3.;
    }
    let mut moment = 0.;
    for i in 0..2 {
        moment += a[i].powi(2) + b[i].powi(2) + c[i].powi(2) + (a[i] + b[i] + c[i]).powi(2);
    }
    [mid, 1. - moment / (12. * R * R), speed(mean)]
}

fn connected(adj: &[Vec<usize>]) -> bool {
    if adj.is_empty() {
        return false;
    }
    let mut visited = vec![false; adj.len()];
    let mut stack = vec![0];
    while let Some(i) = stack.pop() {
        if !visited[i] {
            visited[i] = true;
            stack.extend(&adj[i]);
        }
    }
    visited.into_iter().all(|v| v)
}

type Face = [usize; 3];
struct Topology {
    faces: Vec<Face>,
    volume: f64,
    quality: f64,
    thin: usize,
}

fn topology(g: &Grid) -> io::Result<Topology> {
    let mut owners = BTreeMap::new();
    let mut adjacent = vec![vec![]; g.cells.len()];
    let mut volume = 0.;
    let mut thin = 0;
    let mut quality = f64::INFINITY;
    let mut used = vec![false; g.p.len()];
    for (i, &ids) in g.cells.iter().enumerate() {
        for k in ids {
            *used.get_mut(k).ok_or_else(|| invalid("顶点越界"))? = true;
        }
        let p = ids.map(|k| g.p[k]);
        let [a, b, c, d] = p;
        let v = dot(sub(d, a), cross(sub(b, a), sub(c, a))) / 6.;
        if !v.is_finite() || v <= 0. {
            return Err(invalid("非正体积"));
        }
        volume += v;
        let mut sum = 0.;
        for k in 0..4 {
            for &other in &p[..k] {
                let e = sub(p[k], other);
                sum += dot(e, e);
            }
        }
        let q = 12. * (3. * v).cbrt().powi(2) / sum;
        quality = quality.min(q);
        thin += usize::from(q < 0.1);
        let [a, b, c, d] = ids;
        for mut face in [[b, c, d], [a, d, c], [a, b, d], [a, c, b]] {
            let offset = if face[0] < face[1] && face[0] < face[2] {
                0
            } else if face[1] < face[2] {
                1
            } else {
                2
            };
            face.rotate_left(offset);
            let mut key = face;
            key.sort_unstable();
            let forward = face == key;
            if let Some(entry) = owners.get_mut(&key) {
                let (j, dir, paired): &mut (usize, bool, bool) = entry;
                if *paired || *dir == forward {
                    return Err(invalid("多重或同向共享面"));
                }
                *paired = true;
                adjacent[i].push(*j);
                adjacent[*j].push(i);
            } else {
                owners.insert(key, (i, forward, false));
            }
        }
    }
    if used.contains(&false) || !connected(&adjacent) {
        return Err(invalid("空点或体网格不连通"));
    }
    let mut faces = Vec::new();
    let mut edges = BTreeMap::new();
    let mut boundary: Vec<Vec<usize>> = Vec::new();
    for (mut face, (_, forward, paired)) in owners {
        if paired {
            continue;
        }
        if !forward {
            face.swap(1, 2);
        }
        let i = faces.len();
        faces.push(face);
        boundary.push(Vec::new());
        for k in 0..3 {
            let (a, b) = (face[k], face[(k + 1) % 3]);
            let key = (a.min(b), a.max(b));
            let dir = a < b;
            if let Some(entry) = edges.get_mut(&key) {
                let (j, prev, done): &mut (usize, bool, bool) = entry;
                if *prev == dir || *done {
                    return Err(invalid("边界非流形边或方向冲突"));
                }
                *done = true;
                boundary[i].push(*j);
                boundary[*j].push(i);
            } else {
                edges.insert(key, (i, dir, false));
            }
        }
    }
    if edges.values().any(|v| !v.2) || !connected(&boundary) {
        return Err(invalid("表面开口或不连通"));
    }
    Ok(Topology {
        faces,
        volume,
        quality,
        thin,
    })
}

#[derive(Debug)]
pub struct Report {
    pub name: &'static str,
    pub cells: usize,
    pub volume: f64,
    pub quality: f64,
    pub thin: usize,
    pub faces: [usize; 3],
    pub closure: f64,
    pub volume_error: f64,
    pub flux_error: f64,
    pub exact: [f64; 2],
    pub centroid: [f64; 2],
    pub wall: [f64; 2],
}

fn evaluate(name: &'static str, g: &Grid) -> io::Result<Report> {
    let t = topology(g)?;
    let mut balance = [0.; 3];
    let mut total_area = 0.;
    let mut exterior = 0.;
    let mut faces = [0; 3];
    let mut flux = [[0.; 3]; 3];
    let mut wall = [0_f64; 2];
    for ids in t.faces {
        let p = ids.map(|k| g.p[k]);
        let area = area(p);
        let magnitude = dot(area, area).sqrt();
        if magnitude <= 0. || !magnitude.is_finite() {
            return Err(invalid("退化边界面"));
        }
        total_area += magnitude;
        for i in 0..3 {
            balance[i] += area[i];
        }
        exterior += dot(area, p[0]) / 3.;
        let side = if p.iter().all(|v| v[2].abs() <= L * 1e-10) {
            0
        } else if p.iter().all(|v| (v[2] - L).abs() <= L * 1e-10) {
            1
        } else {
            2
        };
        if (side == 0 && area[2] >= 0.) || (side == 1 && area[2] <= 0.) {
            return Err(invalid("端面方向错误"));
        }
        faces[side] += 1;
        let avg = triangle(p);
        if side == 2 {
            for v in p {
                wall[0] = wall[0].max(speed(v).abs());
            }
            wall[1] = wall[1].max(avg[2].abs());
        }
        for (s, v) in flux[side].iter_mut().zip(avg) {
            *s += area[2] * v;
        }
    }
    let closure = dot(balance, balance).sqrt() / total_area;
    let volume_error = (exterior / t.volume - 1.).abs();
    let flux_error = (flux[0][0] + flux[1][0] + flux[2][0]).abs() / Q;
    if faces.contains(&0)
        || [closure, volume_error, flux_error]
            .iter()
            .any(|x| !x.is_finite() || *x >= 1e-9)
        || flux.iter().flatten().any(|v| !v.is_finite())
        || flux[..2].iter().any(|v| (v[0] - v[1]).abs() / Q >= 1e-11)
    {
        return Err(invalid("边界分类、闭合、体积或通量交叉核验失败"));
    }
    Ok(Report {
        name,
        cells: g.cells.len(),
        volume: t.volume,
        quality: t.quality,
        thin: t.thin,
        faces,
        closure,
        volume_error,
        flux_error,
        exact: [-flux[0][0] / Q, flux[1][0] / Q],
        centroid: [-flux[0][2] / Q, flux[1][2] / Q],
        wall,
    })
}

/// 仅接受先前独立解压并核对过的七个成员。整个批次成功后才交付。
pub fn audit_at(root: &Path) -> io::Result<Vec<Report>> {
    let root = root.join("datasets/poiseuille/14503385/computational-meshes/Poiseuille_flow");
    let mut rows = Vec::new();
    for (name, hash) in INPUTS {
        let mut bytes = Vec::new();
        std::fs::File::open(root.join(name))?
            .take(15_000_000)
            .read_to_end(&mut bytes)?;
        if bytes.len() == 15_000_000 || format!("{:x}", Sha256::digest(&bytes)) != hash {
            return Err(invalid(format!("D15 摘要不符 {name}")));
        }
        let text = std::str::from_utf8(&bytes).map_err(invalid)?;
        if name.ends_with(".dat") {
            let values = text
                .lines()
                .skip(1)
                .flat_map(str::split_whitespace)
                .map(str::parse::<f64>)
                .collect::<Result<Vec<_>, _>>()
                .map_err(invalid)?;
            if values != [0., 0., 0., 0., 0., -1., R, 0., 0., L, 0., 0., 1., R] {
                return Err(invalid("参考截面不符"));
            }
            continue;
        }
        let grid = parse(text)?;
        let r = evaluate(name, &grid).map_err(|e| invalid(format!("{name} {e}")))?;
        rows.push(r);
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tetra() -> Grid {
        Grid {
            p: vec![[0.; 3], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
            cells: vec![[0, 1, 2, 3]],
        }
    }
    #[test]
    fn signed_tetra_and_bad_cells() {
        let mut g = tetra();
        let good = topology(&g).unwrap();
        assert_eq!(good.faces.len(), 4);
        assert_eq!(good.volume, 1. / 6.);
        g.cells[0].swap(1, 2);
        assert!(topology(&g).is_err());
        g.cells[0] = [0, 1, 2, 4];
        assert!(topology(&g).is_err());
        g.cells[0] = [0, 1, 2, 2];
        assert!(topology(&g).is_err());
        let mut g = tetra();
        g.cells.push(g.cells[0]);
        assert!(topology(&g).is_err());
        let mut g = tetra();
        g.p.extend(tetra().p.into_iter().map(|p| p.map(|x| x + 2.)));
        g.cells.push([4, 5, 6, 7]);
        assert!(topology(&g).is_err());
    }
    #[test]
    fn second_moment_distinguishes_centroid() {
        let tri = [[0.; 3], [R, 0., 0.], [0., R, 0.]];
        let [a, b, c] = triangle(tri);
        assert!((a - 2. / 3.).abs() < 1e-14 && (a - b).abs() < 1e-14);
        assert!((c - 7. / 9.).abs() < 1e-14);
        assert_eq!(area(tri)[2], R * R / 2.);
        assert!(parse("<dolfin><mesh dim='2'/></dolfin>").is_err());
    }
}
