//! 在新的本地运行目录中重建 D16 四个发现工况的诊断记录。
mod figure;
use fluid_data::{
    D16, SteadyRe,
    cavity_fields::{Analysis, analyse},
};
use std::{
    fs,
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
};

fn run_path(id: &str) -> io::Result<PathBuf> {
    if !id
        .strip_prefix("P2-D16-")
        .is_some_and(|s| s.len() == 3 && s.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "用法：d16-report P2-D16-NNN，NNN 为三位数字",
        ));
    }
    Ok(Path::new("results").join(id))
}

// 固定速度域 [0,1]，平方根拉伸可见低速区。VI 预设 01，surface → primary → deep。
fn colour(speed: f64) -> String {
    let t = speed.sqrt() * 2.0;
    let (a, b, f) = if t <= 1.0 {
        ([241., 245., 249.], [0., 123., 255.], t)
    } else {
        ([0., 123., 255.], [13., 23., 33.], t - 1.)
    };
    let [r, g, b] = [0, 1, 2].map(|i| (a[i] + (b[i] - a[i]) * f).round() as u8);
    format!("#{r:02X}{g:02X}{b:02X}")
}

struct Run {
    re: u32,
    fields: Analysis,
}

fn export(dir: &Path, runs: &[Run]) -> io::Result<()> {
    let mut profiles = b"re,profile,coordinate_m,linear_m_s,cubic_m_s\n".to_vec();
    let mut metrics = b"re,metric,value\n".to_vec();
    let mut slice = b"re,x_m,y_m,z_m,u_m_s,v_m_s,w_m_s,p_m2_s2,p_zero_m2_s2\n".to_vec();
    for Run { re, fields } in runs {
        for (name, value) in &fields.metrics {
            writeln!(metrics, "{re},{name},{value}")?;
        }
        for (name, line) in ["u_y", "v_x", "w_z"].iter().zip(&fields.profiles) {
            for s in line {
                writeln!(
                    profiles,
                    "{re},{name},{},{},{}",
                    s.coordinate, s.linear, s.cubic
                )?;
            }
        }
        for p in &fields.slice {
            writeln!(
                slice,
                "{re},{},{},0.5,{},{},{},{},{}",
                p.x, p.y, p.u, p.v, p.w, p.p, p.p_zero
            )?;
        }
    }
    let chart = figure::render(runs)?;
    // 先完成所有工况检查，再独占新目录。磁盘异常时不发布完成标记。
    fs::create_dir_all(dir.parent().expect("scoped path"))?;
    fs::create_dir(dir)?;
    let mut pressure = BufWriter::new(fs::File::create_new(dir.join("pressure.csv"))?);
    writeln!(pressure, "re,source_row,p_m2_s2,p_zero_m2_s2")?;
    for Run { re, fields } in runs {
        for (row, [p, zero]) in fields.pressures.iter().enumerate() {
            writeln!(pressure, "{re},{row},{p},{zero}")?;
        }
    }
    pressure.flush()?;
    pressure.get_ref().sync_all()?;
    drop(pressure);
    for (name, bytes) in [
        ("profiles.csv", profiles.as_slice()),
        ("metrics.csv", &metrics),
        ("slice.csv", &slice),
        ("cavity.svg", chart.as_bytes()),
        ("COMPLETE.tmp", env!("CARGO_PKG_VERSION").as_bytes()),
    ] {
        let mut file = fs::File::create_new(dir.join(name))?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }
    fs::rename(dir.join("COMPLETE.tmp"), dir.join("COMPLETE"))
}

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    let dir = run_path(if args.next().is_none() {
        first
            .as_deref()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
    } else {
        ""
    })?;
    let file = D16::open()?;
    let mut runs = Vec::new();
    for re in SteadyRe::ALL {
        let case = file.read_case(re)?;
        runs.push(Run {
            re: re.value(),
            fields: analyse(&case)?,
        });
    }
    export(&dir, &runs)?;
    println!("已核验 {} 组方腔数据，输出到 {}", runs.len(), dir.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_new_scoped_run_id() {
        for s in [
            "",
            "../X",
            "P2-D16-000/other",
            "P2-D16-12",
            "P2-D16-0x1",
            "C:",
        ] {
            assert!(run_path(s).is_err());
        }
        assert_eq!(
            run_path("P2-D16-019").unwrap(),
            Path::new("results").join("P2-D16-019")
        );
    }

    #[test]
    fn colour_scale_endpoints_and_monotone_ramp() {
        assert_eq!(colour(0.0), "#F1F5F9");
        assert_eq!(colour(1.0), "#0D1721");
        assert_eq!(colour(0.25), "#007BFF");
        let codes: Vec<_> = (0..=100).map(|i| colour(i as f64 / 100.0)).collect();
        for pair in codes.windows(2) {
            let lightness = |s: &str| {
                [1, 3, 5]
                    .iter()
                    .zip([0.2126, 0.7152, 0.0722])
                    .map(|(&idx, w)| {
                        let c =
                            f64::from(u8::from_str_radix(&s[idx..idx + 2], 16).unwrap()) / 255.0;
                        w * if c <= 0.04045 {
                            c / 12.92
                        } else {
                            ((c + 0.055) / 1.055).powf(2.4)
                        }
                    })
                    .sum::<f64>()
            };
            assert!(lightness(&pair[0]) > lightness(&pair[1]));
        }
    }
}
