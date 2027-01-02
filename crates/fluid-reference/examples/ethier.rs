//! P2 calibration only. Values and derivatives of the transient Ethier–Steinman field.
#![forbid(unsafe_code)]
use std::{
    array::from_fn,
    io::{self, Write},
    ops::{Add, Mul},
};

const NU: f64 = 0.01;
const TOL: f64 = 1e-12;
const NAMES: [&str; 8] = [
    "pressure_energy",
    "pressure_gradient",
    "div",
    "curl",
    "laplacian",
    "time",
    "momentum",
    "direct",
];
fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid analytical calibration")
}

// The Laplacian needs the diagonal only. The last first derivative is time.
#[derive(Copy, Clone, Default)]
struct Jet {
    v: f64,
    g: [f64; 4],
    h: [f64; 3],
}

impl Jet {
    fn constant(v: f64) -> Self {
        Self {
            v,
            ..Self::default()
        }
    }
    fn axis(v: f64, i: usize) -> Self {
        let mut a = Self::constant(v);
        a.g[i] = 1.;
        a
    }
    fn chain(self, v: f64, d: f64, dd: f64) -> Self {
        Self {
            v,
            g: self.g.map(|x| d * x),
            h: from_fn(|i| dd * self.g[i] * self.g[i] + d * self.h[i]),
        }
    }
    fn exp(self) -> Self {
        let v = self.v.exp();
        self.chain(v, v, v)
    }
    fn sin(self) -> Self {
        self.chain(self.v.sin(), self.v.cos(), -self.v.sin())
    }
    fn cos(self) -> Self {
        self.chain(self.v.cos(), -self.v.sin(), -self.v.cos())
    }
    fn product(self, b: Self) -> Self {
        Self {
            v: self.v * b.v,
            g: from_fn(|i| self.g[i] * b.v + self.v * b.g[i]),
            h: from_fn(|i| self.h[i] * b.v + 2. * self.g[i] * b.g[i] + self.v * b.h[i]),
        }
    }
    fn finite(self) -> bool {
        self.v.is_finite() && self.g.into_iter().chain(self.h).all(f64::is_finite)
    }
}
impl Add for Jet {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self {
            v: self.v + b.v,
            g: from_fn(|i| self.g[i] + b.g[i]),
            h: from_fn(|i| self.h[i] + b.h[i]),
        }
    }
}
impl Mul for Jet {
    type Output = Self;
    fn mul(self, b: Self) -> Self {
        self.product(b)
    }
}

fn field(pos: [f64; 3], time: f64) -> [Jet; 4] {
    let [x, y, z] = from_fn(|i| Jet::axis(pos[i], i));
    let t = Jet::axis(time, 3);
    let [a, b, c] = [x.exp(), y.exp(), z.exp()];
    let [alpha, beta, gamma] = [y + z, z + x, x + y];
    let k = Jet::constant(-1.) * (Jet::constant(-NU) * t).exp();
    let p = Jet::constant(-0.5)
        * (Jet::constant(-2. * NU) * t).exp()
        * (a * a
            + b * b
            + c * c
            + Jet::constant(2.)
                * (b * c * gamma.sin() * beta.cos()
                    + c * a * alpha.sin() * gamma.cos()
                    + a * b * beta.sin() * alpha.cos()));
    [
        k * (a * alpha.sin() + c * gamma.cos()),
        k * (b * beta.sin() + a * alpha.cos()),
        k * (c * gamma.sin() + b * beta.cos()),
        p,
    ]
}

fn cyclic(x: [f64; 3], t: f64) -> [f64; 4] {
    let u: [f64; 3] = from_fn(|i| {
        let j = (i + 1) % 3;
        let k = (i + 2) % 3;
        -(x[i] - NU * t).exp() * (x[j] + x[k]).sin() - (x[k] - NU * t).exp() * (x[i] + x[j]).cos()
    });
    [
        u[0],
        u[1],
        u[2],
        -0.5 * u.iter().map(|v| v * v).sum::<f64>(),
    ]
}

#[derive(Default)]
struct Audit {
    peak: [f64; 8],
    seen: usize,
    boundary: usize,
}
impl Audit {
    fn record(&mut self, key: usize, d: f64) -> io::Result<()> {
        if !d.is_finite() || d.abs() > TOL {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{} {d}", NAMES[key]),
            ));
        }
        self.peak[key] = self.peak[key].max(d.abs());
        Ok(())
    }
    fn check(&mut self, x: [f64; 3], t: f64, f: [Jet; 4]) -> io::Result<()> {
        if !f.into_iter().all(Jet::finite) {
            return Err(invalid());
        }
        let [u, v, w, p] = f;
        self.record(0, p.v + (u.v * u.v + v.v * v.v + w.v * w.v) / 2.)?;
        self.record(2, u.g[0] + v.g[1] + w.g[2])?;
        for i in 0..3 {
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            let grad = p.g[i] + (0..3).map(|m| f[m].v * f[m].g[i]).sum::<f64>();
            let adv = (0..3).map(|m| f[m].v * f[i].g[m]).sum::<f64>();
            let lap = f[i].h.iter().sum::<f64>();
            self.record(1, grad)?;
            self.record(3, f[k].g[j] - f[j].g[k] - f[i].v)?;
            self.record(4, lap + f[i].v)?;
            self.record(5, f[i].g[3] + NU * f[i].v)?;
            self.record(6, f[i].g[3] + adv + p.g[i] - NU * lap)?;
        }
        for (a, b) in f.into_iter().zip(cyclic(x, t)) {
            self.record(7, a.v - b)?;
        }
        self.seen += 1;
        self.boundary += usize::from(x.iter().any(|&s| s == 0. || s == 1.));
        Ok(())
    }
}

fn sample(n: usize, t: f64, out: &mut impl Write) -> io::Result<Audit> {
    let mut check = Audit::default();
    for k in 0..=n {
        for j in 0..=n {
            for i in 0..=n {
                let x = [i, j, k].map(|m| m as f64 / n as f64);
                let f = field(x, t);
                check.check(x, t, f)?;
                let [a, b, c] = x;
                let [u, v, w, p] = f.map(|a| a.v);
                writeln!(out, "{n},{t},{i},{j},{k},{a},{b},{c},{u},{v},{w},{p}")?;
            }
        }
    }
    if check.seen != (n + 1).pow(3) || check.boundary != check.seen - (n - 1).pow(3) {
        return Err(invalid());
    }
    Ok(check)
}
fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut total = 0;
    writeln!(out, "n,t,i,j,k,x,y,z,u,v,w,p")?;
    eprintln!("n,t,nodes,boundary,{}", NAMES.join(","));
    for n in [4, 8, 16] {
        for t in [0., 0.1] {
            let r = sample(n, t, &mut out)?;
            total += r.seen;
            eprintln!(
                "{n},{t},{},{},{}",
                r.seen,
                r.boundary,
                r.peak.map(|p| format!("{p:e}")).join(",")
            );
        }
    }
    if total != 11534 {
        return Err(invalid());
    }
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_derivative_checks() {
        let x = Jet::axis(2., 0);
        let t = Jet::axis(3., 3);
        let q = x * x * t;
        assert_eq!(q.v, 12.);
        assert_eq!(q.g, [12., 0., 0., 4.]);
        assert_eq!(q.h, [6., 0., 0.]);
        let s = (x * x).sin();
        assert!((s.h[0] - (2. * 4f64.cos() - 16. * 4f64.sin())).abs() < 1e-14);
        let e = (x * x).exp();
        assert!((e.h[0] - 18. * 4f64.exp()).abs() < 1e-12);
    }
    #[test]
    fn origin_and_asymmetric_point() {
        let f = field([0.; 3], 0.);
        assert_eq!(f.map(|a| a.v), [-1., -1., -1., -1.5]);
        let x = [0.25, 0.5, 0.75];
        let a = field(x, 0.1);
        Audit::default().check(x, 0.1, a).unwrap();
        let rotate = field([x[1], x[2], x[0]], 0.1);
        for i in 0..3 {
            assert_eq!(a[(i + 1) % 3].v, rotate[i].v);
        }
        assert!((rotate[3].v - a[3].v).abs() < TOL);
    }
    #[test]
    fn corruption_is_rejected() {
        let x = [0.25, 0.5, 0.75];
        let f = field(x, 0.1);
        let fails = |a| assert!(Audit::default().check(x, 0.1, a).is_err());
        let mut a = f;
        a[3].v = -a[3].v;
        fails(a);
        let mut a = f;
        a[0].g[3] = 0.;
        fails(a);
        let mut a = f;
        a.swap(0, 2);
        fails(a);
        let mut a = f;
        a[3].g.swap(0, 2);
        fails(a);
        let mut a = f;
        a[2].h[1] = f64::NAN;
        fails(a);
        let mut a = f;
        a[3].g[0] = f64::INFINITY;
        fails(a);
    }
    #[test]
    fn complete_closed_grid() {
        let mut bytes = Vec::new();
        let check = sample(4, 0., &mut bytes).unwrap();
        assert_eq!((check.seen, check.boundary), (125, 98));
        let s = String::from_utf8(bytes).unwrap();
        let mut lines = s.lines();
        assert_eq!(lines.next(), Some("4,0,0,0,0,0,0,0,-1,-1,-1,-1.5"));
        assert!(lines.next().unwrap().starts_with("4,0,1,0,0,0.25,0,0,"));
        assert!(lines.last().unwrap().starts_with("4,0,4,4,4,1,1,1,"));
    }
}
