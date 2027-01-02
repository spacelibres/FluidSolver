//! A physical interface only. The observer sees neither scenario parameters nor target fields.
use fluid_baseline::{BoxGrid, State, Vector, read_force};
use std::{
    env,
    fmt::Write as _,
    io::{self, Read, Write},
    process::{Command, Stdio},
};
type Trial<T> = Result<T, &'static str>;

fn bend(p: &[f64], n: usize, j: usize) -> Vec<f64> {
    let stride = [1, n, n * n][j];
    (0..p.len())
        .map(|i| {
            let x = i / stride % n;
            let at = |d: usize| p[i - x * stride + (x + d) % n * stride];
            (p[i] - at(1)) + (p[i] - at(n - 1))
        })
        .collect()
}
fn largest(x: &[f64]) -> usize {
    (1..x.len()).fold(
        0,
        |best, i| if x[i].abs() > x[best].abs() { i } else { best },
    )
}
struct Witness {
    base: usize,
    other: usize,
    a: f64,
    delta: f64,
}
fn inspect(p: &[f64], n: usize) -> Trial<Witness> {
    let mut x = Vec::new();
    let mut y = Vec::new();
    for j in 0..3 {
        let column = bend(p, n, j);
        y.extend(bend(&column, n, j));
        x.extend(column);
    }
    if x.iter().chain(&y).any(|v| !v.is_finite()) {
        return Err("nonfinite");
    }
    let base = largest(&x);
    let peak = y[largest(&y)].abs();
    if x[base].abs() <= 1e-14 || peak <= 1e-14 {
        return Err("weak");
    }
    let a = y[base] / x[base];
    let residual: Vec<_> = y.iter().zip(x).map(|(v, u)| v - a * u).collect();
    let other = largest(&residual);
    let delta = residual[other].abs() / peak;
    if !delta.is_finite() {
        return Err("nonfinite");
    }
    Ok(Witness {
        base,
        other,
        a,
        delta,
    })
}
fn recover(mode: &str, n: usize, p: &[f64]) -> Trial<Vec<f64>> {
    let w = inspect(p, n)?;
    eprintln!("witness,{},{},{:e},{:e}", w.base, w.other, w.a, w.delta);
    if mode == "guard" && w.delta > 1e-8 {
        return Err("incompatible");
    }
    if !(w.a > 0. && w.a < 4.) {
        return Err("range");
    }
    let q = (w.a.sqrt() * 0.5).asin();
    Ok(p.iter().map(|x| x * q.sin() / q).collect())
}
fn original(n: usize, force: &[Vector], sign: f64) -> Trial<Vec<State>> {
    let mut raw = String::from("n,i,j,k,fx,fy,fz\n");
    for (i, v) in force.iter().enumerate() {
        writeln!(
            raw,
            "{n},{},{},{},{:e},{:e},{:e}",
            i % n,
            i / n % n,
            i / n / n,
            sign * v[0],
            sign * v[1],
            sign * v[2]
        )
        .unwrap();
    }
    let path = env::current_exe()
        .map_err(|_| "path")?
        .with_file_name("probe90.exe");
    let mut child = Command::new(path)
        .arg("r3-split")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "spawn")?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(raw.as_bytes())
        .map_err(|_| "input")?;
    let out = child.wait_with_output().map_err(|_| "wait")?;
    if !out.status.success() {
        return Err("control-error");
    }
    let text = std::str::from_utf8(&out.stdout).map_err(|_| "wire")?;
    let mut lines = text.lines();
    if lines.next() != Some("n,i,j,k,u,v,w,p") {
        return Err("header");
    }
    let mut field = vec![];
    for (i, row) in lines.enumerate() {
        let mut parts = row.split(',');
        for target in [n, i % n, i / n % n, i / n / n] {
            if parts.next().and_then(|s| s.parse().ok()) != Some(target) {
                return Err("order");
            }
        }
        let mut cell = [0.; 4];
        for x in &mut cell {
            *x = parts
                .next()
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|x| x.is_finite())
                .ok_or("value")?;
        }
        if parts.next().is_some() {
            return Err("width");
        }
        field.push(cell);
    }
    if field.len() != n.pow(3) {
        return Err("length");
    }
    Ok(field)
}
fn run() -> Trial<()> {
    let options: Vec<_> = env::args().skip(1).collect();
    let [mode] = options.as_slice() else {
        return Err("option");
    };
    if !matches!(mode.as_str(), "pivot" | "guard") {
        return Err("option");
    }
    let mut text = String::new();
    io::stdin()
        .take(2_000_001)
        .read_to_string(&mut text)
        .map_err(|_| "input")?;
    if text.len() > 2_000_000 {
        return Err("input");
    }
    let (n, f) = read_force(&text).map_err(|_| "input")?;
    let z = BoxGrid::new(n)
        .map_err(|_| "geometry")?
        .prefix(&f, 0)
        .map_err(|_| "static")?;
    let offset = z.iter().map(|v| v[3]).sum::<f64>() / z.len() as f64;
    let p: Vec<_> = z.iter().map(|v| v[3] - offset).collect();
    let mut pos = original(n, &f, 1.)?;
    let neg = original(n, &f, -1.)?;
    let mut odd = 0_f64;
    for (a, b) in pos.iter().zip(&neg) {
        for j in 0..3 {
            odd = odd.max((a[j] + b[j]).abs());
        }
    }
    eprintln!("odd,{odd:e}");
    if odd > 1e-10 {
        return Err("parity");
    }
    let corrected = recover(mode, n, &p)?;
    for (i, x) in pos.iter_mut().enumerate() {
        x[3] = (x[3] + neg[i][3]) * 0.5 + corrected[i];
    }
    let mean = pos.iter().map(|r| r[3]).sum::<f64>() / pos.len() as f64;
    if !mean.is_finite() {
        return Err("nonfinite");
    }
    let mut output = String::from("n,i,j,k,u,v,w,p\n");
    for (i, [u, v, w, h]) in pos.iter().enumerate() {
        writeln!(
            output,
            "{n},{},{},{},{u:e},{v:e},{w:e},{:e}",
            i % n,
            i / n % n,
            i / n / n,
            h - mean
        )
        .unwrap();
    }
    io::stdout()
        .write_all(output.as_bytes())
        .map_err(|_| "output")?;
    eprintln!("status,predicted");
    Ok(())
}
fn main() {
    if let Err(reason) = run() {
        eprintln!("reject,{reason}");
        std::process::exit(2);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn refuses_constant_and_nonfinite() {
        assert!(inspect(&[1.; 64], 4).is_err());
        assert!(inspect(&[f64::NAN; 64], 4).is_err());
    }
    #[test]
    fn two_shapes_leave_a_witness() {
        let x: Vec<_> = (0..64).map(|i| [0., 1., 0., -1.][i % 4]).collect();
        let good = inspect(&x, 4).unwrap();
        assert_eq!((good.a, good.delta), (2., 0.));
        let mixed: Vec<_> = x
            .iter()
            .enumerate()
            .map(|(i, v)| v + if i % 2 == 0 { 0.2 } else { -0.2 })
            .collect();
        let w = inspect(&mixed, 4).unwrap();
        assert!(w.delta > 1e-8 && w.base != w.other);
        assert!(recover("guard", 4, &mixed).is_err());
    }
}
