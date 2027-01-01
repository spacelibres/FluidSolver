//! P2 本地切片。每个工况输出 CSV 与内嵌标志的 SVG，拒绝覆盖已存在的运行。
mod figure;
use fluid_data::{
    aneumo, flowbench,
    section::{Check, Plane, Section},
};
use std::{
    fs,
    io::{self, BufWriter, Write},
    path::Path,
};

fn export(dir: &Path, p: &Plane, tag: &str, caption: &str, limit: f64) -> io::Result<()> {
    fs::create_dir(dir)?;
    let mut csv = BufWriter::new(fs::File::create_new(dir.join("slice.csv"))?);
    let mut profile = Vec::new();
    let n = p.xy[0].len();
    let header = b"i,j,x,y,z,sdf,valid,source_index,u,v,w,p\n";
    csv.write_all(header)?;
    profile.write_all(header)?;
    let mut line = Vec::new();
    for (k, r) in p.pixels.iter().enumerate() {
        let (i, j) = (k % n, k / n);
        line.clear();
        write!(line, "{i},{j},{},{},{},", p.xy[0][i], p.xy[1][j], p.z)?;
        if let Some(s) = &p.sdf {
            write!(line, "{}", s[k])?;
        }
        if let Some(r) = r {
            let [u, v, w, pressure] = r.values;
            writeln!(line, ",1,{},{u},{v},{w},{pressure}", r.index)?;
        } else {
            writeln!(line, ",0,,,,,")?;
        }
        csv.write_all(&line)?;
        if j == p.row {
            profile.write_all(&line)?;
        }
    }
    csv.flush()?;
    fs::write(dir.join("profile.csv"), profile)?;
    fs::write(
        dir.join("figure.svg"),
        figure::render(p, tag, caption, limit)?,
    )
}

fn run(dir: &Path, source: &str, cases: &[Section]) -> io::Result<()> {
    let peak = cases
        .iter()
        .map(|s| s.stats().map(|v| v.max_speed))
        .collect::<io::Result<Vec<_>>>()?;
    let mut summary = Vec::new();
    writeln!(
        summary,
        "case,group,condition,z,row,count,distinct,fraction,mean_speed,peak,fine_count,fine_distinct,fine_fraction,fine_mean_speed,fine_peak,paired,mask_disagree,u_diff,v_diff,w_sum,p_diff,w_diff"
    )?;
    for (i, s) in cases.iter().enumerate() {
        let p = &s.plane;
        let r = s.stats()?;
        write!(
            summary,
            "{i},{},{},{},{},{},{},{},{},{}",
            s.group,
            s.condition,
            p.z,
            p.row,
            r.count,
            r.distinct,
            r.fraction,
            r.mean_speed,
            r.max_speed
        )?;
        let limit = cases
            .iter()
            .zip(&peak)
            .filter(|(v, _)| v.group == s.group)
            .map(|(v, &speed)| match &v.check {
                Check::Finer(_) => speed,
                Check::Mirror { upper, .. } => upper
                    .pixels
                    .iter()
                    .flatten()
                    .map(|v| v.speed())
                    .fold(speed, f64::max),
            })
            .fold(0., f64::max);
        let path = dir.join(format!("{i:02}"));
        let tag = format!("FLUIDSOLVER   /   {source}   /   {i:02}");
        match &s.check {
            Check::Finer(f) => {
                writeln!(
                    summary,
                    ",{},{},{},{},{},,,,,,,",
                    f.count, f.distinct, f.fraction, f.mean_speed, f.max_speed
                )?;
                let warning = if s.group == 2 && matches!(s.condition.as_str(), "0.00375" | "0.004")
                {
                    "    ·    通量异常"
                } else {
                    ""
                };
                export(
                    &path,
                    p,
                    &tag,
                    &format!("网格 {}    /    m = {}{warning}", s.group, s.condition),
                    limit,
                )?;
            }
            Check::Mirror {
                upper,
                paired,
                unequal_mask,
                rms: [u, v, w, pd, wd],
            } => {
                writeln!(
                    summary,
                    ",,,,,,{paired},{unequal_mask},{u},{v},{w},{pd},{wd}"
                )?;
                fs::create_dir(&path)?;
                for plane in [p, upper] {
                    export(
                        &path.join(format!("z{}", plane.z)),
                        plane,
                        &tag,
                        &format!("首组    /    Re = {}", s.condition),
                        limit,
                    )?;
                }
            }
        }
    }
    fs::write(dir.join("summary.csv"), summary)?;
    fs::write(
        dir.join("COMPLETE"),
        format!("{} {} {}\n", env!("CARGO_PKG_VERSION"), source, cases.len()),
    )
}

fn main() -> io::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let bad = || {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "用法：sections P2-D01-NNN 或 P2-D02-NNN",
        )
    };
    let [id] = args.as_slice() else {
        return Err(bad());
    };
    let (prefix, digits) = id.rsplit_once('-').ok_or_else(bad)?;
    if digits.len() != 3
        || !digits.bytes().all(|b| b.is_ascii_digit())
        || !matches!(prefix, "P2-D01" | "P2-D02")
    {
        return Err(bad());
    }
    let dir = Path::new("results").join(id);
    fs::create_dir_all("results")?;
    fs::create_dir(&dir)?;
    match prefix {
        "P2-D01" => run(&dir, "D01", &aneumo::sections()?),
        _ => run(&dir, "D02", &flowbench::sections()?),
    }
}
