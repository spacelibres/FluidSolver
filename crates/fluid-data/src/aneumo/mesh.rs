//! 闭合多面体的有向几何。共享面的两个环须反向循环等价。
use super::*;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
const TOL: f64 = 1e-9;

fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn scale(a: Point, s: f64) -> Point {
    a.map(|v| v * s)
}
pub(super) fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn norm(a: Point) -> f64 {
    dot(a, a).sqrt()
}
fn average(points: &[Point], ids: &[usize]) -> Point {
    let sum = ids.iter().fold([0.; 3], |acc, &id| add(acc, points[id]));
    scale(sum, 1. / ids.len() as f64)
}

fn edges(ring: &[usize]) -> impl Iterator<Item = (usize, usize)> + '_ {
    ring.iter()
        .copied()
        .zip(ring.iter().copied().cycle().skip(1))
}

// 以最小点号为起点，以相邻点号决定方向，不能只排序后比较集合。
pub(super) fn canonical(ring: &[usize]) -> io::Result<(Vec<usize>, bool)> {
    if ring.len() < 3 || ring.iter().enumerate().any(|(k, p)| ring[..k].contains(p)) {
        return Err(invalid("面不足三点或点号重复"));
    }
    let n = ring.len();
    let i = (0..n).min_by_key(|&i| ring[i]).unwrap();
    let forward = ring[(i + 1) % n] < ring[(i + n - 1) % n];
    Ok((
        (0..n)
            .map(|j| {
                ring[if forward {
                    (i + j) % n
                } else {
                    (i + n - j) % n
                }]
            })
            .collect(),
        forward,
    ))
}

struct Face {
    center: Point,
    vector: Point,
    area: f64,
}

fn face(points: &[Point], ring: &[usize]) -> io::Result<Face> {
    let center = average(points, ring);
    let mut vector = [0.; 3];
    let mut area = 0.;
    for (i, j) in edges(ring) {
        let tri = scale(cross(sub(points[i], center), sub(points[j], center)), 0.5);
        area += norm(tri);
        vector = add(vector, tri);
    }
    if norm(vector) == 0. || !area.is_finite() {
        return Err(invalid("退化面"));
    }
    Ok(Face {
        center,
        vector,
        area,
    })
}

struct Owner {
    cell: usize,
    forward: bool,
    paired: bool,
}

fn check_cell(
    grid: &Grid,
    cell: &Cell,
    index: usize,
    faces: &mut HashMap<Vec<usize>, Owner>,
    stats: &mut MeshStats,
    neighbors: &mut [Vec<usize>],
) -> io::Result<f64> {
    let points = &grid.points;
    let mut nodes = cell.nodes.clone();
    nodes.sort_unstable();
    if nodes.len() < 4
        || nodes.last().copied().unwrap() >= points.len()
        || nodes.windows(2).any(|p| p[0] == p[1])
    {
        return Err(invalid("单元节点异常"));
    }
    let origin = average(points, &nodes);
    let mut balance = [0.; 3];
    let mut area_sum = 0.;
    let mut volume = 0.;
    let mut links = Vec::new();
    for (f, ring) in cell.faces.iter().enumerate() {
        let (key, forward) = canonical(ring)?;
        if ring.iter().any(|id| nodes.binary_search(id).is_err()) {
            return Err(invalid("面含非本单元节点"));
        }
        for (i, j) in edges(ring) {
            links.push((i.min(j), i.max(j), i < j, f));
        }
        match faces.entry(key) {
            Entry::Vacant(e) => {
                e.insert(Owner {
                    cell: index,
                    forward,
                    paired: false,
                });
            }
            Entry::Occupied(mut e) => {
                let other = e.get_mut();
                if other.cell == index || other.paired || other.forward == forward {
                    return Err(invalid(format!(
                        "和单元 {} 的共享面重复或方向不符",
                        other.cell
                    )));
                }
                other.paired = true;
                stats.internal_faces += 1;
                neighbors[index].push(other.cell);
                neighbors[other.cell].push(index);
            }
        }
        let surface = face(points, ring)?;
        let a = norm(surface.vector);
        stats.max_warp = stats.max_warp.max(surface.area / a - 1.);
        area_sum += a;
        balance = add(balance, surface.vector);
        volume += dot(sub(surface.center, origin), surface.vector) / 3.;
    }
    links.sort_unstable();
    let (pairs, odd) = links.as_chunks::<2>();
    if !odd.is_empty() || nodes.len() + cell.faces.len() != pairs.len() + 2 {
        return Err(invalid("单元边数或欧拉示性数异常"));
    }
    let mut graph = vec![Vec::new(); cell.faces.len()];
    let mut last = None;
    for &[(i, j, d, a), (k, l, e, b)] in pairs {
        if (i, j) != (k, l) || d == e || a == b || last == Some((i, j)) {
            return Err(invalid("有向边未反向成对出现"));
        }
        graph[a].push(b);
        graph[b].push(a);
        last = Some((i, j));
    }
    if !connected(&graph)
        || nodes
            .iter()
            .any(|id| !cell.faces.iter().any(|ring| ring.contains(id)))
    {
        return Err(invalid("面壳不连通或包含游离点"));
    }
    let closure = norm(balance) / area_sum;
    if !closure.is_finite() || closure > TOL || !volume.is_finite() || volume <= 0. {
        return Err(invalid(format!("单元体积 {volume:e}，闭合差 {closure:e}")));
    }
    stats.max_closure = stats.max_closure.max(closure);
    Ok(volume)
}

fn connected(graph: &[Vec<usize>]) -> bool {
    if graph.is_empty() {
        return false;
    }
    let mut seen = vec![false; graph.len()];
    let mut pending = vec![0];
    while let Some(f) = pending.pop() {
        if !seen[f] {
            seen[f] = true;
            pending.extend(graph[f].iter().copied());
        }
    }
    !seen.contains(&false)
}

pub(super) fn build(grid: &Grid, patches: &[Patch; 3]) -> io::Result<Geometry> {
    if grid.cells.is_empty() || grid.points.is_empty() {
        return Err(invalid("空网格"));
    }
    let mut stats = MeshStats {
        min_volume: f64::INFINITY,
        counts: grid.counts,
        ..MeshStats::default()
    };
    let mut faces = HashMap::new();
    let mut used = vec![false; grid.points.len()];
    let mut neighbors = vec![Vec::new(); grid.cells.len()];
    for (i, cell) in grid.cells.iter().enumerate() {
        let v = check_cell(grid, cell, i, &mut faces, &mut stats, &mut neighbors)
            .map_err(|e| invalid(format!("单元 {i}：{e}")))?;
        stats.min_volume = stats.min_volume.min(v);
        stats.max_volume = stats.max_volume.max(v);
        stats.total += v;
        for &p in &cell.nodes {
            used[p] = true;
        }
    }
    // 只使用 connectivity 指向的节点。未引用的坐标单列，不能参与匹配或积分。
    if !connected(&neighbors) {
        return Err(invalid("体单元未按共享面连成一个域"));
    }
    stats.inactive = used.iter().filter(|&&v| !v).count();
    faces.retain(|_, v| !v.paired);
    stats.boundary_faces = faces.len();
    let mut ids = HashMap::new();
    for (i, &p) in grid.points.iter().enumerate() {
        if used[i] && ids.insert(p.map(f64::to_bits), i).is_some() {
            return Err(invalid("存在坐标相同的体网格节点"));
        }
    }
    let mut normals: [Vec<Point>; 3] = Default::default();
    // 直接在 VTP 的独立点表上，以另一个原点累加三角形有向四面体体积。
    stats.coincident_inactive = grid
        .points
        .iter()
        .enumerate()
        .filter(|(i, p)| !used[*i] && ids.contains_key(&p.map(f64::to_bits)))
        .count();
    let reference = grid.points[grid.cells[0].nodes[0]];
    for (d, patch) in patches.iter().enumerate() {
        let global: Vec<_> = patch
            .points
            .iter()
            .map(|p| {
                ids.get(&p.map(f64::to_bits))
                    .copied()
                    .ok_or_else(|| invalid("边界点在体网格中不存在"))
            })
            .collect::<io::Result<_>>()?;
        for ring in &patch.polygons {
            let mapped = ring
                .iter()
                .map(|&i| global.get(i).copied().ok_or_else(|| invalid("边界点越界")))
                .collect::<io::Result<Vec<_>>>()?;
            let (key, forward) = canonical(&mapped)?;
            let owner = faces
                .remove(&key)
                .ok_or_else(|| invalid("边界面重复或不属于外表面"))?;
            if owner.forward != forward {
                return Err(invalid("边界面方向与体单元不一致"));
            }
            let surface = face(&patch.points, ring)?;
            stats.areas[d] += surface.area;
            normals[d].push(surface.vector);
            let h = sub(surface.center, reference);
            for (i, j) in edges(ring) {
                let a = sub(patch.points[i], reference);
                let b = sub(patch.points[j], reference);
                stats.exterior += dot(h, cross(a, b)) / 6.;
            }
        }
    }
    if !faces.is_empty() {
        return Err(invalid(format!("缺少 {} 个边界面", faces.len())));
    }
    let error = (stats.total - stats.exterior).abs() / stats.total;
    if !error.is_finite() || error > TOL {
        return Err(invalid(format!("外表面体积相对差 {error:e}")));
    }
    Ok(Geometry { stats, normals })
}
