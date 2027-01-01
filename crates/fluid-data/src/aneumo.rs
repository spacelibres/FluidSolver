//! D01 的三个发现区段。用于离线核验，物理单位和谱系待查。
use super::invalid;
use std::io;
mod mesh;
pub mod rounding;
mod sections;
mod source;
pub mod surface;
pub use sections::{PeakAudit, peak_audit, sections};
#[cfg(test)]
mod tests;

type Point = [f64; 3];
struct Cell {
    nodes: Vec<usize>,
    faces: Vec<Vec<usize>>,
}
struct Grid {
    points: Vec<Point>,
    cells: Vec<Cell>,
    counts: [usize; 3],
}
struct Patch {
    points: Vec<Point>,
    polygons: Vec<Vec<usize>>,
    u: Vec<Point>,
    p: Vec<f64>,
}
const ROOT: &str = "datasets/aneumo/f801ade";
const RATES: [&str; 8] = [
    "0.001", "0.0015", "0.002", "0.0025", "0.003", "0.0035", "0.00375", "0.004",
];
const PARTS: [&str; 4] = ["internal.vtu", "inlet.vtp", "outlet.vtp", "wall.vtp"];

#[derive(Default, Debug)]
pub struct MeshStats {
    pub counts: [usize; 3],
    pub inactive: usize,
    pub coincident_inactive: usize,
    pub internal_faces: usize,
    pub boundary_faces: usize,
    pub min_volume: f64,
    pub max_volume: f64,
    pub total: f64,
    pub exterior: f64,
    pub max_closure: f64,
    pub max_warp: f64,
    /// 三组边界各自的三角形面积和。
    pub areas: [f64; 3],
}
struct Geometry {
    stats: MeshStats,
    normals: [Vec<Point>; 3],
}

pub struct Flow {
    pub label: &'static str,
    /// 外向为正，依次为入口、出口和壁面。
    pub q: [f64; 3],
    pub reverse: [usize; 2],
}

fn flux(geom: &Geometry, patches: &[Patch; 3], label: &'static str) -> io::Result<Flow> {
    let mut q = [0.; 3];
    let mut reverse = [0; 2];
    for (d, patch) in patches.iter().enumerate() {
        if patch.u.len() != geom.normals[d].len() || patch.p.len() != patch.u.len() {
            return Err(invalid("边界场尺寸不符"));
        }
        if d == 1 && patch.p.iter().any(|&v| v != 0.) {
            return Err(invalid("出口相对压力非零"));
        }
        if d == 2 && patch.u.iter().any(|&u| u != [0.; 3]) {
            return Err(invalid("壁面速度非零"));
        }
        for (&u, &a) in patch.u.iter().zip(&geom.normals[d]) {
            let local = mesh::dot(u, a);
            q[d] += local;
            if (d == 0 && local > 0.) || (d == 1 && local < 0.) {
                reverse[d] += 1;
            }
        }
    }
    if q.iter().any(|v| !v.is_finite()) || q[0] >= 0. || q[1] <= 0. {
        return Err(invalid("边界净通量或方向异常"));
    }
    Ok(Flow { label, q, reverse })
}

pub struct Report {
    pub id: usize,
    pub mesh_sha256: String,
    pub stats: MeshStats,
    pub flows: Vec<Flow>,
}

fn audit_one(root: &std::path::Path, id: usize) -> io::Result<Report> {
    let archive = source::Archive::open(root, id)?;
    let mut first = archive.case(id, RATES[0], true)?;
    let grid = first.grid.take().ok_or_else(|| invalid("缺少体网格"))?;
    let geom = mesh::build(&grid, &first.patches)?;
    drop(grid);
    let fingerprint = first.fingerprint;
    let mut flows = Vec::new();
    for rate in RATES {
        let later;
        let patches = if rate == RATES[0] {
            &first.patches
        } else {
            later = archive.case(id, rate, false)?;
            if later.fingerprint != fingerprint {
                return Err(invalid(format!("m={rate} 的网格变化，禁止复用")));
            }
            &later.patches
        };
        let flow = flux(&geom, patches, rate)?;
        flows.push(flow);
    }
    Ok(Report {
        id,
        mesh_sha256: fingerprint.iter().map(|b| format!("{b:02x}")).collect(),
        stats: geom.stats,
        flows,
    })
}

/// 只核对固定发现样本，完成三组后才返回。
pub fn audit() -> io::Result<Vec<Report>> {
    (1..=3)
        .map(|id| {
            audit_one(std::path::Path::new(ROOT), id)
                .map_err(|e| io::Error::new(e.kind(), format!("D01 编号 {id}：{e}")))
        })
        .collect()
}
