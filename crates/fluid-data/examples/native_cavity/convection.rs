//! 固定校正后的点表和原始 1200 步存档，只改变对流插值项。
use super::{
    Mesh, Path, Result, State, bad, fs, require,
    restart::{COPY, planar, save},
};
use super::{Reference, Run, Schedule, centered, read_run};
use sha2::{Digest, Sha256};
#[path = "convection/response.rs"]
mod response;

const N: usize = 48;
const POINTS: &str = "constant/polyMesh/points";
const CONTROL: &str = "system/controlDict";
const SCHEMES: &str = "system/fvSchemes";
const PHI: &str = "div(phi,U) bounded Gauss linearUpwind grad(U);";

fn scheme(kind: &str) -> Result<&'static str> {
    match kind {
        "L" => Ok("linearUpwind grad(U)"),
        "U" => Ok("upwind"),
        "C" => Ok("linear"),
        _ => Err(bad()),
    }
}

fn change(raw: String, old: &str, new: &str) -> Result<String> {
    require(raw.lines().filter(|s| s.trim() == old).count() == 1 && raw.matches(old).count() == 1)?;
    Ok(raw.replacen(old, new, 1))
}

fn config(raw: String, path: &str, kind: &str) -> Result<String> {
    let term = scheme(kind)?;
    match path {
        CONTROL => change(
            change(raw, "endTime 1400;", "endTime 2400;")?,
            "purgeWrite 0;",
            "purgeWrite 2;",
        ),
        SCHEMES => change(raw, PHI, &format!("div(phi,U) bounded Gauss {term};")),
        _ => Err(bad()),
    }
}

fn inputs() -> impl Iterator<Item = &'static str> {
    COPY.into_iter().chain([CONTROL, POINTS])
}

pub(super) fn prepare(source: &Path, dest: &Path, kind: &str) -> Result<()> {
    scheme(kind)?;
    let src = source.join("case");
    require(planar(&fs::read_to_string(src.join(POINTS))?, N)?.1 == 0)?;
    let mesh = Mesh::read(&src, N)?;
    State::read(&src.join("1200"), &mesh)?;
    let mut files = Vec::new();
    for path in inputs() {
        let src_file = src.join(path);
        let data = match path {
            CONTROL | SCHEMES => config(fs::read_to_string(src_file)?, path, kind)?.into_bytes(),
            _ => fs::read(src_file)?,
        };
        files.push((path, data));
    }
    fs::create_dir(dest)?;
    for (path, bytes) in files {
        save(&dest.join("case"), path, &bytes)?;
        println!("{kind},{path},{:x}", Sha256::digest(&bytes));
    }
    Ok(())
}

fn verify_inputs(src: &Path, d: &Path, kind: &str) -> Result<()> {
    for path in inputs() {
        if matches!(path, CONTROL | SCHEMES) {
            let original = fs::read_to_string(src.join(path))?;
            require(config(original, path, kind)? == fs::read_to_string(d.join(path))?)?;
        } else {
            require(fs::read(src.join(path))? == fs::read(d.join(path))?)?;
        }
    }
    Ok(())
}

fn load(source: &Path, dir: &Path, kind: &str) -> Result<Run> {
    verify_inputs(&source.join("case"), &dir.join("case"), kind)?;
    read_run(dir, N, Schedule::Convection)
}

pub(super) fn study(source: &Path, [l, u, c]: [&Path; 3]) -> Result<()> {
    require(planar(&fs::read_to_string(source.join("case").join(POINTS))?, N)?.1 == 0)?;
    let base = load(source, l, "L")?;
    let reference = Reference::read()?;
    let w = &reference.w;
    let (p, _) = centered(&reference.p, w)?;
    let (b, _) = centered(&base.final_state.p, w)?;
    let mut lines = Vec::new();
    for (name, dir) in [("U", u), ("C", c)] {
        let alt = load(source, dir, name)?;
        let (q, _) = centered(&alt.final_state.p, w)?;
        let v = response::measure(w, &reference.u, &base.final_state.u, &alt.final_state.u)?;
        let pressure = response::measure(
            w,
            p.as_chunks::<1>().0,
            b.as_chunks::<1>().0,
            q.as_chunks::<1>().0,
        )?;
        let both = if !base.pass || !alt.pass {
            "diagnostic"
        } else if v[0].half() && pressure[0].half() {
            "yes"
        } else {
            "no"
        };
        for (field, rows) in [("velocity", v), ("pressure", pressure)] {
            for (area, row) in ["all", "edge", "rest"].into_iter().zip(rows) {
                lines.push(format!(
                    "{name},{field},{area},{},{},{},{}",
                    base.pass,
                    alt.pass,
                    both,
                    row.row()
                ));
            }
        }
    }
    println!(
        "variant,field,region,baseline_pass,variant_pass,both_halved_global,volume,E,D,B,R,baseline_rms,variant_rms,R_over_E,optimal_t,min_fraction"
    );
    for line in lines {
        println!("{line}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_interpolation_and_stop_are_variable() {
        let line = format!("    {PHI}\r\n");
        assert_eq!(config(line.clone(), SCHEMES, "L").unwrap(), line);
        assert_eq!(
            config(line.clone(), SCHEMES, "U").unwrap(),
            "    div(phi,U) bounded Gauss upwind;\r\n"
        );
        assert_eq!(
            config(line.clone(), SCHEMES, "C").unwrap(),
            "    div(phi,U) bounded Gauss linear;\r\n"
        );
        assert!(config(line.repeat(2), SCHEMES, "U").is_err());
        assert!(config(line, SCHEMES, "other").is_err());
        let cfg = "endTime 1400;\npurgeWrite 0;";
        let alt = config(cfg.into(), CONTROL, "C").unwrap();
        assert_eq!(alt, "endTime 2400;\npurgeWrite 2;");
        assert!(config(alt, CONTROL, "C").is_err());
        assert_eq!(inputs().count(), 17);
    }
}
