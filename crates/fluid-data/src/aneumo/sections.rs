//! D01 只使用通过体积、连接和边界配对检查的网格。
use super::*;
use crate::section::{self, Check, Plane, Reading, Section};

mod peak;
pub use peak::{PeakAudit, peak_audit};

type Segment = [[f64; 2]; 2];

fn cut(points: &[Point], rings: &[Vec<usize>], z: f64) -> Vec<Segment> {
    let mut segments = Vec::new();
    for ring in rings {
        if ring.iter().all(|&k| points[k][2] <= z) || ring.iter().all(|&k| points[k][2] > z) {
            continue;
        }
        let mut center = [0.; 3];
        for &k in ring {
            for (s, x) in center.iter_mut().zip(points[k]) {
                *s += x;
            }
        }
        let center = center.map(|s| s / ring.len() as f64);
        for i in 0..ring.len() {
            let tri = [center, points[ring[i]], points[ring[(i + 1) % ring.len()]]];
            let mut segment = [[0.; 2]; 2];
            let mut n = 0;
            for j in 0..3 {
                let (mut a, mut b) = (tri[j], tri[(j + 1) % 3]);
                if (a[2] > z) == (b[2] > z) {
                    continue;
                }
                if a[2] > b[2] {
                    std::mem::swap(&mut a, &mut b);
                }
                let t = (z - a[2]) / (b[2] - a[2]);
                segment[n] = [0, 1].map(|k| a[k] + t * (b[k] - a[k]));
                n += 1;
            }
            if n == 2 && segment[0] != segment[1] {
                segments.push(segment);
            }
        }
    }
    segments
}

struct Raster {
    xy: [Vec<f64>; 2],
    z: f64,
    owners: Vec<Option<usize>>,
}

impl Raster {
    fn new(g: &Grid, n: usize) -> Self {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        for &id in g.cells.iter().flat_map(|c| &c.nodes) {
            for k in 0..3 {
                lo[k] = lo[k].min(g.points[id][k]);
                hi[k] = hi[k].max(g.points[id][k]);
            }
        }
        let width = (hi[0] - lo[0]).max(hi[1] - lo[1]);
        let xy = [0, 1].map(|k| {
            (0..n)
                .map(|i| (lo[k] + hi[k]) / 2. + width * ((i as f64 + 0.5) / n as f64 - 0.5))
                .collect()
        });
        Self {
            xy,
            z: (lo[2] + hi[2]) / 2.,
            owners: vec![None; n * n],
        }
    }

    // 沿轴 d 扫描，线段纵向和所得区间均为左闭右开。不同连通片分别填充。
    fn scan(
        &self,
        edges: &[Segment],
        d: usize,
        mut visit: impl FnMut(usize) -> io::Result<()>,
    ) -> io::Result<()> {
        if edges.is_empty() {
            return Ok(());
        }
        let q = 1 - d;
        let n = self.xy[d].len();
        let mut crossings = Vec::new();
        let lo = edges
            .iter()
            .flatten()
            .map(|p| p[q])
            .fold(f64::INFINITY, f64::min);
        let hi = edges
            .iter()
            .flatten()
            .map(|p| p[q])
            .fold(f64::NEG_INFINITY, f64::max);
        for j in self.xy[q].partition_point(|&a| a < lo)..self.xy[q].partition_point(|&a| a < hi) {
            let y = self.xy[q][j];
            crossings.clear();
            for &[a, b] in edges {
                if (a[q] > y) != (b[q] > y) {
                    crossings.push(a[d] + (b[d] - a[d]) * ((y - a[q]) / (b[q] - a[q])));
                }
            }
            crossings.sort_unstable_by(f64::total_cmp);
            if crossings.len() % 2 != 0 {
                return Err(invalid("奇数个截面交点"));
            }
            for pair in crossings.as_chunks::<2>().0 {
                let begin = self.xy[d].partition_point(|&a| a < pair[0]);
                let end = self.xy[d].partition_point(|&a| a < pair[1]);
                for i in begin..end {
                    visit(if d == 0 { j * n + i } else { i * n + j })?;
                }
            }
        }
        Ok(())
    }

    fn locate(g: &Grid, patches: &[Patch; 3], n: usize) -> io::Result<Self> {
        let mut r = Self::new(g, n);
        let mut owners = vec![None; n * n];
        for (id, cell) in g.cells.iter().enumerate() {
            let edges = cut(&g.points, &cell.faces, r.z);
            r.scan(&edges, 0, |i| {
                if owners[i].replace(id).is_some() {
                    return Err(invalid("同一探针命中多个单元"));
                }
                Ok(())
            })?;
        }
        let boundary = patches
            .iter()
            .flat_map(|p| cut(&p.points, &p.polygons, r.z))
            .collect::<Vec<_>>();
        let mut outside_check = vec![false; n * n];
        r.scan(&boundary, 1, |i| {
            outside_check[i] = true;
            Ok(())
        })?;
        if !outside_check.contains(&true) || owners.iter().map(Option::is_some).ne(outside_check) {
            return Err(invalid("切片为空或与外表面不符"));
        }
        r.owners = owners;
        Ok(r)
    }

    fn readings<'a>(
        &'a self,
        fields: &'a [[f64; 4]],
    ) -> impl Iterator<Item = Option<Reading>> + 'a {
        self.owners.iter().map(|s| {
            s.map(|index| Reading {
                index,
                values: fields[index],
            })
        })
    }
    fn plane(&self, fields: &[[f64; 4]]) -> Plane {
        let row = self
            .owners
            .chunks_exact(self.xy[0].len())
            .enumerate()
            .min_by_key(|(_, line)| line.iter().filter(|v| v.is_none()).count())
            .unwrap()
            .0;
        Plane {
            xy: self.xy.clone(),
            z: self.z,
            row,
            pixels: self.readings(fields).collect(),
            sdf: None,
        }
    }
}

/// 三套存档网格各生成一对定位表。工况几何或场长不一致即拒绝复用。
pub fn sections() -> io::Result<Vec<Section>> {
    inspect(|id, rate, _, coarse, fine, fields| {
        Ok(Section {
            group: id,
            condition: rate.to_owned(),
            plane: coarse.plane(fields),
            check: Check::Finer(section::stats(fine.readings(fields))?),
        })
    })
}

fn inspect<T>(
    visit: impl Fn(usize, &'static str, &Grid, &Raster, &Raster, &[[f64; 4]]) -> io::Result<T>,
) -> io::Result<Vec<T>> {
    let mut out = Vec::new();
    for id in 1..=3 {
        let archive = source::Archive::open(std::path::Path::new(ROOT), id)?;
        let first = archive.case(id, RATES[0], true)?;
        let grid = first.grid.as_ref().ok_or_else(|| invalid("无体网格"))?;
        mesh::build(grid, &first.patches)?;
        let coarse = Raster::locate(grid, &first.patches, 160)?;
        let fine = Raster::locate(grid, &first.patches, 320)?;
        for rate in RATES {
            let next;
            let case = if rate == RATES[0] {
                &first
            } else {
                next = archive.case(id, rate, false)?;
                &next
            };
            if case.fingerprint != first.fingerprint || case.fields.len() != grid.cells.len() {
                return Err(invalid("场与切片定位表不匹配"));
            }
            out.push(visit(id, rate, grid, &coarse, &fine, &case.fields)?);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cube_uses_active_vertices_and_rejects_overlap_or_missing_wall() {
        let (mut g, mut patches) = super::super::tests::cube();
        g.points.push([1000.; 3]);
        let r = Raster::locate(&g, &patches, 8).unwrap();
        assert_eq!(r.owners, vec![Some(0); 64]);
        assert_eq!(r.plane(&[[1., 2., 3., 4.]]).row, 0);
        assert_eq!(r.xy[0][0], 0.0625);
        let c = &g.cells[0];
        g.cells.push(Cell {
            nodes: c.nodes.clone(),
            faces: c.faces.clone(),
        });
        assert!(Raster::locate(&g, &patches, 8).is_err());
        g.cells.pop();
        patches[2].polygons.remove(0);
        assert!(Raster::locate(&g, &patches, 8).is_err());
    }
    #[test]
    fn half_open_and_hole() {
        let (g, _) = super::super::tests::cube();
        let r = Raster::new(&g, 4);
        let edges = [0.125, 0.375, 0.625, 0.875].map(|x| [[x, 0.], [x, 1.]]);
        let mut found = Vec::new();
        r.scan(&edges, 0, |i| {
            found.push(i);
            Ok(())
        })
        .unwrap();
        assert_eq!(found, [0, 2, 4, 6, 8, 10, 12, 14]);
        assert!(r.scan(&edges[..3], 0, |_| Ok(())).is_err());
    }
}
