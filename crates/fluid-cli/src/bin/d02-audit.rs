//! 发现集的原始通道诊断，仅在本地新目录保存统计。
use fluid_data::flowbench::{self, Report};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

fn destination(id: &str) -> io::Result<PathBuf> {
    if !id
        .strip_prefix("P2-D02-")
        .is_some_and(|n| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "用法：d02-audit P2-D02-NNN [--group]",
        ));
    }
    Ok(Path::new("results").join(id))
}

fn optional<T: std::fmt::Display>(value: Option<T>) -> String {
    value.map(|v| v.to_string()).unwrap_or_default()
}

fn export(dir: &Path, reports: &[Report]) -> io::Result<()> {
    let mut stats = b"sample,x1,region,channel,count,zeros,ones,min,max\n".to_vec();
    let mut parity = b"sample,x1,axis,channel,pairs,sign_changes,even_rms,odd_rms\n".to_vec();
    let mut ordering = b"sample,x1,centers,a,b,c,sign_b,sign_c,r1,r2\n".to_vec();
    for (id, r) in reports.iter().enumerate() {
        let x = r.x1;
        for (label, group) in [
            "negative", "zero", "positive", "A0", "A127", "B0", "B127", "C0", "C127",
        ]
        .into_iter()
        .zip(r.layers.iter().chain(&r.faces))
        {
            for (i, s) in group.iter().enumerate() {
                let (lo, hi) = s.bounds.unzip();
                writeln!(
                    stats,
                    "{id},{x},{label},Y{i},{},{},{},{},{}",
                    s.count,
                    s.zeros,
                    s.ones,
                    optional(lo),
                    optional(hi)
                )?;
            }
        }
        for (axis, m) in ["A", "B", "C"].into_iter().zip(&r.mirrors) {
            for (ch, v) in ["X0", "Y0", "Y1", "Y2", "Y3"].into_iter().zip(m) {
                writeln!(
                    parity,
                    "{id},{x},{axis},{ch},{},{},{},{}",
                    v.pairs,
                    v.sign_changes,
                    optional(v.even_rms()),
                    optional(v.odd_rms())
                )?;
            }
        }
        for s in &r.scores {
            let [a, b, c] = s.channels;
            let [u, v] = s.signs;
            writeln!(
                ordering,
                "{id},{x},{},Y{a},Y{b},Y{c},{u},{v},{},{}",
                r.centers,
                optional(s.ratio[0]),
                optional(s.ratio[1])
            )?;
        }
    }
    fs::create_dir_all(dir.parent().expect("scoped path"))?;
    fs::create_dir(dir)?;
    for (name, data) in [
        ("regions.csv", stats.as_slice()),
        ("mirrors.csv", &parity),
        ("orders.csv", &ordering),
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
    let option = args.next();
    let group = option.as_deref() == Some(std::ffi::OsStr::new("--group"));
    let path = destination(if (option.is_none() || group) && args.next().is_none() {
        id.as_deref().and_then(|s| s.to_str()).unwrap_or_default()
    } else {
        ""
    })?;
    let reports = if group {
        flowbench::audit_first_group()?
    } else {
        flowbench::audit()?
    };
    export(&path, &reports)?;
    println!("D02 已处理 {} 例，输出到 {}", reports.len(), path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_traversal_and_wrong_dataset() {
        for name in ["P2-D16-001", "P2-D02-0001", "P2-D02-../", "P2-D02-0a1", ""] {
            assert!(destination(name).is_err());
        }
        assert_eq!(
            destination("P2-D02-012").unwrap(),
            Path::new("results").join("P2-D02-012")
        );
    }
    #[test]
    fn missing_value_differs_from_measured_zero() {
        assert_eq!(optional::<f64>(None), "");
        assert_eq!(optional(Some(0.0)), "0");
    }
}
