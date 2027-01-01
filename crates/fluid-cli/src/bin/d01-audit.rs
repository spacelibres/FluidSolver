//! 在本地保存 D01 单元几何、面积、边界通量与假设密度对照。
use fluid_data::aneumo::{self, Report};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

fn destination(id: &str) -> io::Result<PathBuf> {
    if !id
        .strip_prefix("P2-D01-")
        .is_some_and(|n| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "用法：d01-audit P2-D01-NNN",
        ));
    }
    Ok(Path::new("results").join(id))
}

fn export(dir: &Path, reports: &[Report]) -> io::Result<()> {
    let mut mesh=b"id,mesh_sha256,hex,wedge,poly,inactive,coincident_inactive,internal_faces,boundary_faces,min_volume,max_volume,total,exterior,volume_relative_delta,max_closure,max_warp,inlet_area,outlet_area,wall_area\n".to_vec();
    let mut flows=b"id,m_label,q_in,q_out,q_wall,relative_imbalance,inlet_backflow_faces,outlet_backflow_faces,implied_density_if_si,relative_mass_delta_if_si_1050\n".to_vec();
    for report in reports {
        let s = &report.stats;
        let [hex, wedge, poly] = s.counts;
        let [a, b, c] = s.areas;
        let delta = (s.total - s.exterior).abs() / s.total;
        writeln!(
            mesh,
            "{},{},{hex},{wedge},{poly},{},{},{},{},{},{},{},{},{delta},{},{},{a},{b},{c}",
            report.id,
            report.mesh_sha256,
            s.inactive,
            s.coincident_inactive,
            s.internal_faces,
            s.boundary_faces,
            s.min_volume,
            s.max_volume,
            s.total,
            s.exterior,
            s.max_closure,
            s.max_warp
        )?;
        for f in &report.flows {
            let m = f.label.parse::<f64>().map_err(io::Error::other)?;
            let [qi, qo, qw] = f.q;
            let [ri, ro] = f.reverse;
            let balance = (qi + qo + qw).abs() / qi.abs();
            let rho = m / qi.abs();
            let discrepancy = (1050. * qi.abs() - m).abs() / m;
            if ![balance, rho, discrepancy].iter().all(|x| x.is_finite()) {
                return Err(io::Error::other("D01 非有限派生统计"));
            }
            writeln!(
                flows,
                "{},{},{qi},{qo},{qw},{balance},{ri},{ro},{rho},{discrepancy}",
                report.id, f.label
            )?;
        }
    }
    fs::create_dir_all(dir.parent().expect("scoped path"))?;
    fs::create_dir(dir)?;
    for (name, data) in [
        ("geometry.csv", mesh.as_slice()),
        ("flux.csv", &flows),
        ("COMPLETE.tmp", env!("CARGO_PKG_VERSION").as_bytes()),
    ] {
        let mut file = fs::File::create_new(dir.join(name))?;
        file.write_all(data)?;
        file.sync_all()?;
    }
    fs::rename(dir.join("COMPLETE.tmp"), dir.join("COMPLETE"))
}

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let id = args.next();
    let path = destination(if args.next().is_none() {
        id.as_deref().and_then(|s| s.to_str()).unwrap_or_default()
    } else {
        ""
    })?;
    let reports = aneumo::audit()?;
    export(&path, &reports)?;
    println!(
        "D01 核对 {} 个编号，输出到 {}",
        reports.len(),
        path.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restrict_to_d01_scope() {
        assert_eq!(
            destination("P2-D01-006").unwrap(),
            Path::new("results").join("P2-D01-006")
        );
        for s in ["", "P2-D02-001", "P2-D01-001/", "P2-D01-../", "P2-D01-01a"] {
            assert!(destination(s).is_err());
        }
    }
}
