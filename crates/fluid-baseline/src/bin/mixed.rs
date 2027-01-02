//! A physical interface only. The observer sees neither scenario parameters nor target fields.
use fluid_baseline::{BoxGrid, State, Vector, read_force};
use std::{
    env,
    fmt::Write as _,
    io::{self, Read, Write},
    process::{Command, Stdio},
};
#[path = "measure/session.rs"]
mod session;

thread_local! { static TIMED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
// Suppress only textual trace I/O in the timing process.
macro_rules! eprintln {
    ($($t:tt)*) => { if !$crate::TIMED.get() { std::eprintln!($($t)*); } };
}
#[path = "mixed/axis.rs"]
mod axis;
#[path = "mixed/phase.rs"]
mod phase;
#[path = "mixed/policy.rs"]
mod policy;
#[path = "mixed/response.rs"]
mod response;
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
fn bounds(d: f64) -> Trial<f64> {
    if !(d > 0. && d < 4.) {
        return Err("range");
    }
    let q = (d.sqrt() / 2.).asin();
    Ok(q.sin() / q)
}
fn subtract_line_mean(n: usize, j: usize, p: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let stride = [1, n, n * n][j];
    let mut means = vec![0.; p.len()];
    for start in (0..p.len()).filter(|i| (i / stride).is_multiple_of(n)) {
        let mean = (0..n).map(|k| p[start + k * stride]).sum::<f64>() / n as f64;
        for k in 0..n {
            means[start + k * stride] = mean;
        }
    }
    let part = p.iter().zip(&means).map(|(v, m)| v - m).collect();
    (part, means)
}
fn scale_pair(p: &[f64], n: usize, w: &Witness) -> Trial<(f64, Option<f64>)> {
    if w.delta <= 1e-8 {
        bounds(w.a)?;
        eprintln!("scales,{:e},,0", w.a);
        return Ok((w.a, None));
    }
    let mut x = vec![];
    let mut y = vec![];
    let mut z = vec![];
    for j in 0..3 {
        let a = bend(p, n, j);
        let b = bend(&a, n, j);
        let c = bend(&b, n, j);
        x.extend(a);
        y.extend(b);
        z.extend(c);
    }
    let (i, j) = (w.base, w.other);
    let d = x[i] * y[j] - x[j] * y[i];
    let strength = x[largest(&x)].abs() * y[largest(&y)].abs();
    let scale = z[largest(&z)].abs();
    if !d.is_finite() || !strength.is_finite() || z.iter().any(|v| !v.is_finite()) {
        return Err("nonfinite");
    }
    if d.abs() <= 1e-10 * strength || scale <= 1e-14 {
        return Err("rank");
    }
    let s = (x[i] * z[j] - x[j] * z[i]) / d;
    let t = (y[i] * z[j] - y[j] * z[i]) / d;
    let errors: Vec<_> = (0..x.len()).map(|k| z[k] - s * y[k] + t * x[k]).collect();
    if errors.iter().any(|v| !v.is_finite()) {
        return Err("nonfinite");
    }
    let mismatch = errors[largest(&errors)].abs() / scale;
    eprintln!("recurrence,{s:e},{t:e},{mismatch:e}");
    if mismatch > 1e-7 {
        return Err("residual");
    }
    let disc = s * s - 4. * t;
    if !disc.is_finite() || disc <= 1e-12 {
        return Err("rank");
    }
    let a = (s - disc.sqrt()) * 0.5;
    let b = (s + disc.sqrt()) * 0.5;
    bounds(a)?;
    bounds(b)?;
    eprintln!("scales,{a:e},{b:e},{mismatch:e}");
    Ok((a, Some(b)))
}
fn pair(n: usize, p: &[f64], w: &Witness, repeat: bool) -> Trial<Vec<f64>> {
    let (a, second) = scale_pair(p, n, w)?;
    let mut out = vec![0.; p.len()];
    let mut rest = p.to_owned();
    for j in 0..3 {
        let (v, next) = subtract_line_mean(n, j, if repeat { p } else { &rest });
        rest = next;
        let fa = bounds(a)?;
        if let Some(b) = second {
            let fb = bounds(b)?;
            let tv = bend(&v, n, j);
            for i in 0..p.len() {
                let first = (b * v[i] - tv[i]) / (b - a);
                out[i] += fa * first + fb * (v[i] - first);
            }
        } else {
            for (x, y) in out.iter_mut().zip(v) {
                *x += fa * y;
            }
        }
    }
    if out.iter().any(|v| !v.is_finite()) {
        return Err("nonfinite");
    }
    Ok(out)
}
fn recover(mode: &str, n: usize, p: &[f64]) -> Trial<Vec<f64>> {
    if response::accepts(mode) {
        return response::learn(mode, n, p);
    }
    let w = inspect(p, n)?;
    eprintln!("witness,{},{},{:e},{:e}", w.base, w.other, w.a, w.delta);
    if matches!(mode, "pair" | "repeat") {
        return pair(n, p, &w, mode == "repeat");
    }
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
fn timed(stamp: u128, method: &str, mode: &str) -> Trial<()> {
    if !matches!(
        method,
        "locked" | "repair" | "admit" | "defer" | "instant" | "flood"
    ) {
        return Err("method");
    }
    TIMED.set(true);
    let result = session::run(stamp, mode, |n, f, start| {
        let (status, field) = match phase::solve(n, f, method) {
            Ok(mut field) => {
                let mean = field.iter().map(|r| r[3]).sum::<f64>() / field.len() as f64;
                for row in &mut field {
                    row[3] -= mean;
                }
                ("predicted", field)
            }
            Err("rank") => ("refused-rank", vec![]),
            Err("residual") => ("refused-residual", vec![]),
            Err(_) => return Err(fluid_baseline::Error::Drift),
        };
        Ok((
            start,
            status,
            fluid_baseline::Output {
                field,
                windows: vec![],
            },
        ))
    });
    TIMED.set(false);
    result.map_err(|_| "timing")
}
fn run() -> Trial<()> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let options: Vec<_> = env::args().skip(1).collect();
    let (mode, unit): (&str, f64) = match options.as_slice() {
        [flag, method, mode] if flag == "--timed" => return timed(stamp, method, mode),
        [mode] => (mode, 1.0),
        [mode, value] if mode == "carry-physical" => {
            let v = value.parse::<f64>().map_err(|_| "unit")?;
            if v <= 0. || !(v * v).is_normal() {
                return Err("unit");
            }
            ("carry", v)
        }
        _ => return Err("option"),
    };
    run_mode(mode, unit)
}

fn run_mode(mode: &str, unit: f64) -> Trial<()> {
    if !phase::accepts(mode)
        && !axis::accepts(mode)
        && !policy::accepts(mode)
        && !response::accepts(mode)
        && !matches!(mode, "pivot" | "guard" | "pair" | "repeat")
    {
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
    let pos = if phase::accepts(mode) {
        if unit == 1. {
            phase::solve(n, &f, mode)?
        } else {
            phase::solve_in_units(n, &f, mode, unit)?
        }
    } else {
        let split = if axis::accepts(mode) {
            Some(axis::split(n, &f, mode)?)
        } else {
            None
        };
        let drive = split.as_ref().map_or(f.as_slice(), |(u, _)| u.as_slice());
        let mut pos = original(n, drive, 1.)?;
        let neg = original(n, drive, -1.)?;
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
        let corrected = if let Some((_, p)) = split {
            p
        } else {
            let z = BoxGrid::new(n)
                .map_err(|_| "geometry")?
                .prefix(&f, 0)
                .map_err(|_| "static")?;
            let offset = z.iter().map(|v| v[3]).sum::<f64>() / z.len() as f64;
            let p: Vec<_> = z.iter().map(|v| v[3] - offset).collect();
            if policy::accepts(mode) {
                policy::predict(mode, n, &p, &f)?
            } else {
                recover(mode, n, &p)?
            }
        };
        for (i, x) in pos.iter_mut().enumerate() {
            x[3] = (x[3] + neg[i][3]) * 0.5 + corrected[i];
        }
        pos
    };
    let mean = pos.iter().map(|r| r[3]).sum::<f64>() / pos.len() as f64;
    if !mean.is_finite() {
        return Err("nonfinite");
    }
    let mut output = String::from("n,i,j,k,u,v,w,p\n");
    for (i, [u, v, w, h]) in pos.iter().enumerate() {
        let pressure = (h - mean) * (unit * unit);
        if !pressure.is_finite() {
            return Err("nonfinite");
        }
        writeln!(
            output,
            "{n},{},{},{},{u:e},{v:e},{w:e},{:e}",
            i % n,
            i / n % n,
            i / n / n,
            pressure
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
    fn lines_rebuild_without_double_counting() {
        let n = 4usize;
        let p: Vec<_> = (0..64)
            .map(|i| ((i % 4 + i / 4 % 4) % 4) as f64 - 1.5)
            .collect();
        let (v, x) = subtract_line_mean(n, 0, &p);
        let (s, y) = subtract_line_mean(n, 1, &x);
        assert_eq!(v, p);
        assert_eq!(s, vec![0.; 64]);
        assert_eq!(y, vec![0.; 64]);
    }
    #[test]
    fn rejects_bad_rates() {
        for x in [-0.1, 0., 4., f64::NAN] {
            assert_eq!(bounds(x), Err("range"));
        }
    }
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
