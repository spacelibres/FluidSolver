//! 已见 12³、24³、48³ 算例的配对重启。只在新目录内准备输入，程序不启动外部求解器。
use super::{Mesh, Path, Result, State, bad, centered, diff, fs, require, vector, xyz};
use std::io::Write;

const N: usize = 48;
const POINTS: &str = "constant/polyMesh/points";
const CONTROL: &str = "system/controlDict";
pub(super) const COPY: [&str; 15] = [
    "constant/transportProperties",
    "constant/turbulenceProperties",
    "constant/polyMesh/boundary",
    "constant/polyMesh/faces",
    "constant/polyMesh/owner",
    "constant/polyMesh/neighbour",
    "system/blockMeshDict",
    "system/fvSchemes",
    "system/fvSolution",
    "1200/U",
    "1200/p",
    "1200/phi",
    "1200/uniform/time",
    "1200/uniform/cumulativeContErr",
    "1200/uniform/functionObjects/functionObjectProperties",
];

pub(super) fn planar(raw: &str, n: usize) -> Result<(String, usize, f64)> {
    let mut out = String::with_capacity(raw.len());
    let (mut i, mut changes, mut peak) = (0, 0, 0.0_f64);
    for line in raw.split_inclusive('\n') {
        let s = line.trim_end();
        if s.starts_with('(') && s.len() > 1 {
            let p = vector(s)?;
            let loc = xyz(i, n + 1);
            for d in 0..3 {
                require((p[d] - loc[d] as f64 / n as f64).abs() <= 1e-13)?;
            }
            i += 1;
            if loc[1] == n && p[1] != 1. {
                let mut parts = s.split(' ');
                let x = parts.next().ok_or_else(bad)?;
                let y = parts.next().ok_or_else(bad)?;
                let z = parts.next().ok_or_else(bad)?;
                require(parts.next().is_none() && !x.is_empty() && !y.is_empty() && !z.is_empty())?;
                out.push_str(x);
                out.push_str(" 1 ");
                out.push_str(z);
                out.push_str(&line[s.len()..]);
                changes += 1;
                peak = peak.max((p[1] - 1.).abs());
                continue;
            }
        }
        out.push_str(line);
    }
    require(i == (n + 1).pow(3))?;
    Ok((out, changes, peak))
}

fn control(mut raw: String) -> Result<String> {
    for (old, new) in [
        ("startTime 0;", "startTime 1200;"),
        ("endTime 1200;", "endTime 1400;"),
        ("purgeWrite 2;", "purgeWrite 0;"),
    ] {
        require(raw.lines().filter(|&s| s == old).count() == 1 && raw.matches(old).count() == 1)?;
        raw = raw.replace(old, new);
    }
    Ok(raw)
}

pub(super) fn save(root: &Path, path: &str, bytes: &[u8]) -> Result<()> {
    let file = root.join(path);
    fs::create_dir_all(file.parent().ok_or_else(bad)?)?;
    let mut out = fs::File::create_new(file)?;
    out.write_all(bytes)?;
    out.sync_all()
}

pub(super) fn prepare(source: &Path, dest: &Path, flat: bool, n: usize) -> Result<()> {
    require(matches!(n, 12 | 24 | 48))?;
    require(
        fs::read_to_string(source.join("case/system/blockMeshDict"))?
            .lines()
            .any(|line| line == format!("n {n};")),
    )?;
    let d = source.join("case");
    let mesh = Mesh::read(&d, n)?;
    State::read(&d.join("1200"), &mesh)?;
    let original = fs::read_to_string(d.join(POINTS))?;
    let (points, count, peak) = planar(&original, n)?;
    require(count > 0 && planar(&points, n)?.1 == 0)?;
    let cfg = control(fs::read_to_string(d.join(CONTROL))?)?;
    fs::create_dir(dest)?;
    let target = dest.join("case");
    for path in COPY {
        save(&target, path, &fs::read(d.join(path))?)?;
    }
    save(&target, CONTROL, cfg.as_bytes())?;
    save(
        &target,
        POINTS,
        if flat { &points } else { &original }.as_bytes(),
    )?;
    Mesh::read(&target, n)?;
    println!(
        "flat,changed,max_shift\n{flat},{},{}",
        if flat { count } else { 0 },
        if flat { peak } else { 0. }
    );
    Ok(())
}

pub(super) fn compare(a: &Path, b: &Path) -> Result<()> {
    let (x, y) = (a.join("case"), b.join("case"));
    for path in COPY.into_iter().chain([CONTROL]) {
        require(fs::read(x.join(path))? == fs::read(y.join(path))?)?;
    }
    let (expected, count, peak) = planar(&fs::read_to_string(x.join(POINTS))?, N)?;
    require(count > 0 && fs::read_to_string(y.join(POINTS))? == expected)?;
    let read = |d: &Path| State::read(&d.join("1400"), &Mesh::read(d, N)?);
    let (first, second) = (read(&x)?, read(&y)?);
    let w = vec![1.; N.pow(3)];
    let (p, _) = centered(&first.p, &w)?;
    let (q, _) = centered(&second.p, &w)?;
    let du = diff(&first.u, &second.u, &w)?.0;
    let dp = diff(p.as_chunks::<1>().0, q.as_chunks::<1>().0, &w)?.0;
    println!(
        "changed,max_shift,rms_u,rms_p,exceeds\n{count},{peak},{du},{dp},{}",
        du > 1e-8 || dp > 1e-8
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snap_only_lid_and_preserve_text() {
        let s = "8\r\n(\r\n(0 0 0)\r\n(1 0 0)\r\n(0.00 0.9999999999999999 0.0)\r\n(1 1 0)\r\n(0 0 1)\r\n(1 0 1)\r\n(0 1 1)\r\n(1 1 1)\r\n)\r\n";
        let (t, num, delta) = planar(s, 1).unwrap();
        assert_eq!(num, 1);
        assert_eq!(delta, f64::EPSILON / 2.);
        assert_eq!(t, s.replace("0.9999999999999999", "1"));
        assert_eq!(planar(&t, 1).unwrap().1, 0);
        for v in ["(1 0 0)", "(0 NaN 0)", "(0 1 0)", ""] {
            assert!(planar(&s.replace("(0 0 0)", v), 1).is_err());
        }
    }

    #[test]
    fn controls_require_an_unmodified_case() {
        let s = "startTime 0;\nendTime 1200;\npurgeWrite 2;\n";
        let modified = control(s.to_string()).unwrap();
        assert!(modified.contains("startTime 1200;"));
        assert!(control(modified).is_err());
        assert!(control(s.repeat(2)).is_err());
    }
}
