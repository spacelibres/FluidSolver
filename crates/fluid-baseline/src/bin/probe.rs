//! Development predictors. Inputs contain only native face loads and grid size.
use fluid_baseline::{BoxGrid, Error, State, Vector, read_force};
use std::{
    env,
    f64::consts::TAU,
    io::{self, Read, Write},
};

fn adjacent(n: usize, i: usize, a: usize, d: usize) -> usize {
    let s = [1, n, n * n][a];
    let x = i / s % n;
    i - x * s + (x + d) % n * s
}
fn difference(a: &[State], b: &[State]) -> Vec<Vector> {
    a.iter()
        .zip(b)
        .map(|(x, y)| std::array::from_fn(|j| x[j] - y[j]))
        .collect()
}
fn dot(a: &[Vector], b: &[Vector]) -> f64 {
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .map(|(x, y)| x * y)
        .sum()
}
fn temporal(n: usize, f: &[Vector]) -> Result<Vec<State>, Error> {
    let g = BoxGrid::new(n)?;
    let [z, a, b, c] = [
        g.prefix(f, 0)?,
        g.prefix(f, 1)?,
        g.prefix(f, 2)?,
        g.prefix(f, 3)?,
    ];
    let d1 = difference(&a, &z);
    let d2 = difference(&b, &a);
    let d3 = difference(&c, &b);
    let energy = dot(&d1, &d1);
    if energy <= 1e-24 {
        return Err(Error::Domain);
    }
    let r = dot(&d1, &d2) / energy;
    let delta = d2
        .iter()
        .flatten()
        .zip(d3.iter().flatten())
        .map(|(x, y)| (y - r * x).powi(2))
        .sum::<f64>()
        .sqrt()
        / dot(&d2, &d2).sqrt().max(1e-14);
    eprintln!("diagnosis,{r:e},{delta:e}");
    if !(0.0..1. - 1e-8).contains(&r) || !delta.is_finite() || delta > 1e-8 {
        return Err(Error::Domain);
    }
    Ok(a.iter()
        .zip(z)
        .map(|(x, y)| {
            [
                x[0] / (1. - r),
                x[1] / (1. - r),
                x[2] / (1. - r),
                y[3] + (x[3] - y[3]) / (1. - r).powi(2),
            ]
        })
        .collect())
}
fn lines(n: usize, f: &[Vector]) -> Vec<State> {
    let mut out = vec![[0.; 4]; f.len()];
    let h = TAU / n as f64;
    for (a, stride) in [1, n, n * n].into_iter().enumerate() {
        for start in (0..f.len()).filter(|i| i / stride % n == 0) {
            let mean = (0..n).map(|k| f[start + k * stride][a]).sum::<f64>() / n as f64;
            for k in 0..n {
                let i = start + k * stride;
                out[i][a] = mean / (0.05 * TAU * TAU);
                out[i][3] +=
                    (f[adjacent(n, i, a, n - 1)][a] - f[i][a]) / (2. * TAU * (h / 2.).sin());
            }
        }
    }
    for i in 0..out.len() {
        let slope = |a, b: usize| {
            (out[adjacent(n, i, b, 1)][a] - out[adjacent(n, i, b, n - 1)][a]) / (2. * h.sin())
        };
        let mut p = 0.;
        for a in 0..3 {
            for b in a + 1..3 {
                p += slope(a, b) * slope(b, a);
            }
        }
        out[i][3] += p;
    }
    out
}
fn frequency(n: usize, s: &[Vector]) -> Result<f64, Error> {
    let norm = dot(s, s);
    if norm <= 1e-24 {
        return Err(Error::Domain);
    }
    let mut jump = 0.;
    for (i, row) in s.iter().enumerate() {
        for a in 0..3 {
            for (x, y) in row.iter().zip(s[adjacent(n, i, a, 1)]) {
                jump += (x - y).powi(2);
            }
        }
    }
    let lambda = jump / norm;
    if !(lambda > 0. && lambda < 4.) {
        return Err(Error::Domain);
    }
    let q = (lambda.sqrt() / 2.).asin();
    if q.cos().powi(2) <= 1e-8 {
        return Err(Error::Domain);
    }
    Ok(q)
}
#[derive(Clone, Copy)]
enum Transfer {
    Shared,
    Directional,
    Combined,
}
fn static_scale(n: usize, p: &[State], q: f64, policy: Transfer) -> Result<f64, Error> {
    if matches!(policy, Transfer::Shared) {
        return Ok(q);
    }
    let mean = p.iter().map(|x| x[3]).sum::<f64>() / p.len() as f64;
    let size = p.iter().map(|x| (x[3] - mean).powi(2)).sum::<f64>();
    if size <= 1e-24 {
        return Ok(q);
    }
    let rates: [f64; 3] = std::array::from_fn(|a| {
        p.iter()
            .enumerate()
            .map(|(i, x)| (x[3] - p[adjacent(n, i, a, 1)][3]).powi(2))
            .sum::<f64>()
            / size
    });
    let rate = match policy {
        Transfer::Directional => rates.into_iter().fold(0., f64::max),
        Transfer::Combined => rates.iter().sum(),
        Transfer::Shared => unreachable!(),
    };
    eprintln!(
        "rates,{:e},{:e},{:e},{rate:e}",
        rates[0], rates[1], rates[2]
    );
    if !(rate > 0. && rate <= 4. + 1e-12) {
        return Err(Error::Domain);
    }
    if (rate - 4.).abs() <= 1e-12 {
        eprintln!("boundary,nyquist");
        return Ok(TAU / 4.);
    }
    Ok((rate.sqrt() / 2.).asin())
}
fn reverse(n: usize, f: &[Vector], policy: Transfer) -> Result<Vec<State>, Error> {
    let g = BoxGrid::new(n)?;
    let p0 = g.prefix(f, 0)?;
    let first = g.prefix(f, 1)?;
    let s: Vec<Vector> = first
        .iter()
        .map(|r| std::array::from_fn(|a| 128. * r[a]))
        .collect();
    let q = frequency(n, &s)?;
    let wave = 2. * n as f64 * q;
    let pressure_q = static_scale(n, &p0, q, policy)?;
    eprintln!("pressure_wave,{:e}", 2. * n as f64 * pressure_q / TAU);
    let u: Vec<_> = s
        .iter()
        .map(|v| v.map(|x| x / (0.05 * wave.powi(2))))
        .collect();
    let kick = |factor: f64| {
        g.prefix(
            &u.iter().map(|v| v.map(|x| x * factor)).collect::<Vec<_>>(),
            1,
        )
    };
    let hi = kick(128.)?;
    let lo = kick(-128.)?;
    let mut defect = 0_f64;
    let mut out = Vec::with_capacity(u.len());
    for (i, &[x, y, z]) in u.iter().enumerate() {
        defect = defect.max((hi[i][3] - lo[i][3]).abs());
        let pressure = (hi[i][3] + lo[i][3]) / (2. * q.cos().powi(2))
            + p0[i][3] * pressure_q.sin() / pressure_q;
        out.push([x, y, z, pressure]);
    }
    eprintln!("diagnosis,{:e},{defect:e}", wave / TAU);
    Ok(out)
}

fn predict(name: &str, n: usize, f: &[Vector]) -> Result<Vec<State>, Error> {
    let mut out = match name {
        "r1" => temporal(n, f)?,
        "r2" => lines(n, f),
        "r3" => reverse(n, f, Transfer::Shared)?,
        "r3-split" => reverse(n, f, Transfer::Directional)?,
        "r3-sum" => reverse(n, f, Transfer::Combined)?,
        _ => return Err(Error::Config),
    };
    let offset = out.iter().map(|v| v[3]).sum::<f64>() / out.len() as f64;
    for row in &mut out {
        row[3] -= offset;
    }
    if !out.iter().flatten().all(|x| x.is_finite()) {
        return Err(Error::NonFinite);
    }
    Ok(out)
}
fn main() -> Result<(), Error> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [name] = args.as_slice() else {
        return Err(Error::Config);
    };
    let mut text = String::new();
    io::stdin()
        .take(2_000_001)
        .read_to_string(&mut text)
        .map_err(|_| Error::Io)?;
    if text.len() > 2_000_000 {
        return Err(Error::Shape);
    }
    let (n, f) = read_force(&text)?;
    let out = predict(name, n, &f)?;
    let mut w = io::BufWriter::new(io::stdout().lock());
    writeln!(w, "n,i,j,k,u,v,w,p").map_err(|_| Error::Io)?;
    for (i, [x, y, z, p]) in out.iter().enumerate() {
        writeln!(
            w,
            "{n},{},{},{},{x:e},{y:e},{z:e},{p:e}",
            i % n,
            i / n % n,
            i / n / n
        )
        .map_err(|_| Error::Io)?;
    }
    w.flush().map_err(|_| Error::Io)?;
    eprintln!("status,predicted");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_zero_response_and_nyquist() {
        assert!(frequency(4, &[[0.; 3]; 64]).is_err());
        let f: Vec<_> = (0..64)
            .map(|i| [0., if i % 2 == 0 { 1. } else { -1. }, 0.])
            .collect();
        assert!(frequency(4, &f).is_err());
        assert!(temporal(4, &[[0.; 3]; 64]).is_err());
    }
    #[test]
    fn directional_scaling_uses_one_copy_of_a_diagonal_frequency() {
        let n = 16usize;
        let p: Vec<_> = (0..n.pow(3))
            .map(|i| {
                [
                    0.,
                    0.,
                    0.,
                    1.25 + (TAU * (i % n + i / n % n) as f64 / n as f64).sin(),
                ]
            })
            .collect();
        let q = TAU / (2. * n as f64);
        let a = static_scale(n, &p, 0.7, Transfer::Directional).unwrap();
        let b = static_scale(n, &p, 0.7, Transfer::Combined).unwrap();
        assert!((a - q).abs() < 1e-12 && b > a);
        assert_eq!(static_scale(n, &p, 0.7, Transfer::Shared), Ok(0.7));
        assert_eq!(
            static_scale(n, &[[0.; 4]; 64], 0.7, Transfer::Directional),
            Ok(0.7)
        );
    }
    #[test]
    fn periodic_links_preserve_each_axis() {
        for n in [4usize, 8, 16] {
            for i in 0..n.pow(3) {
                for a in 0..3 {
                    let j = adjacent(n, i, a, 1);
                    assert_ne!(i, j);
                    assert_eq!(adjacent(n, j, a, n - 1), i);
                }
            }
        }
    }
}
