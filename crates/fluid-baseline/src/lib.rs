//! Unit periodic box, three native face components, zero mean cell pressure.
//! This package receives physical loads only. It has no file or evaluation dependency.
mod advance;
mod pressure;
use std::f64::consts::TAU;

pub type Vector = [f64; 3];
pub type State = [f64; 4];
const NU: f64 = 0.05;
#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Shape,
    NonFinite,
    Domain,
    Config,
    Query,
    Drift,
    Format,
    Io,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Config {
    Early128,
    Early256,
    Fixed128,
    Fixed256,
    Fixed512,
    Single,
    Audit128,
    Audit256,
}
impl Config {
    pub fn parse(name: &str) -> Result<Self, Error> {
        Ok(match name {
            "b1-128" => Self::Early128,
            "b1-256" => Self::Early256,
            "b2-128" => Self::Fixed128,
            "b2-256" => Self::Fixed256,
            "b2-512" => Self::Fixed512,
            "b3" => Self::Single,
            "audit-128" => Self::Audit128,
            "audit-256" => Self::Audit256,
            _ => return Err(Error::Config),
        })
    }
}
#[derive(Debug)]
pub struct Evidence {
    pub rate: usize,
    pub step: usize,
    pub velocity_change: f64,
    pub pressure_change: f64,
    pub acceleration: f64,
}
impl Evidence {
    pub fn steady(&self) -> bool {
        self.step >= 2 * self.rate
            && self.velocity_change <= 1e-6
            && self.pressure_change <= 1e-6
            && self.acceleration <= 1e-6
    }
}
#[derive(Debug)]
pub struct Output {
    pub field: Vec<State>,
    pub windows: Vec<Evidence>,
}
impl Output {
    pub fn at(&self, index: usize) -> Result<State, Error> {
        self.field.get(index).copied().ok_or(Error::Query)
    }
    pub fn status(&self) -> &'static str {
        match self.windows.last() {
            None => "structural",
            Some(w) if w.steady() => "steady",
            Some(_) => "unconverged",
        }
    }
}

pub struct BoxGrid {
    n: usize,
    plus: Vec<[usize; 3]>,
    minus: Vec<[usize; 3]>,
}
impl BoxGrid {
    pub fn new(n: usize) -> Result<Self, Error> {
        if !matches!(n, 4 | 8 | 16) {
            return Err(Error::Shape);
        }
        let mut plus = vec![[0; 3]; n.pow(3)];
        let mut minus = plus.clone();
        for (i, entry) in plus.iter_mut().enumerate() {
            for (a, d) in [1, n, n * n].into_iter().enumerate() {
                let j = if i / d % n == n - 1 {
                    i - (n - 1) * d
                } else {
                    i + d
                };
                entry[a] = j;
                minus[j][a] = i;
            }
        }
        Ok(Self { n, plus, minus })
    }
    /// Diagnostic fixed-work prefix only. It is too short to establish a steady state.
    pub fn prefix(&self, force: &[Vector], steps: usize) -> Result<Vec<State>, Error> {
        if steps > 128 {
            return Err(Error::Config);
        }
        if force.len() != self.plus.len() {
            return Err(Error::Shape);
        }
        if !force.iter().flatten().all(|x| x.is_finite()) {
            return Err(Error::NonFinite);
        }
        Ok(advance::solve(self, force, Config::Fixed128, Some(steps))?.field)
    }
    pub fn solve(&self, f: &[Vector], config: Config) -> Result<Output, Error> {
        if f.len() != self.plus.len() {
            return Err(Error::Shape);
        }
        if !f.iter().flatten().all(|x| x.is_finite()) {
            return Err(Error::NonFinite);
        }
        match config {
            Config::Single => self.single(f),
            _ => advance::solve(self, f, config, None),
        }
    }
    // A single transverse harmonic with matching handedness has curl 2π times itself.
    // Check the load rather than identifying a problem by its label or amplitude.
    fn single(&self, f: &[Vector]) -> Result<Output, Error> {
        let h = TAU / self.n as f64;
        let scale = f.iter().flatten().fold(0_f64, |m, x| m.max(x.abs()));
        if scale == 0. || !scale.is_normal() {
            return Err(Error::Domain);
        }
        let mut field = Vec::with_capacity(f.len());
        for (i, v) in f.iter().enumerate() {
            let mut row = [0.; 4];
            for a in 0..3 {
                let b = (a + 1) % 3;
                let c = (a + 2) % 3;
                let d = |axis: usize, component: usize| {
                    f[self.plus[i][axis]][component] / scale
                        - f[self.minus[i][axis]][component] / scale
                };
                let center = v[a] / scale;
                let lambda = 4. * (h * 0.5).sin().powi(2);
                let bend = |axis: usize| {
                    2. * center
                        - f[self.plus[i][axis]][a] / scale
                        - f[self.minus[i][axis]][a] / scale
                };
                let defects = [
                    f[self.plus[i][a]][a] / scale - center,
                    bend(b) + bend(c) - lambda * center,
                    d(b, c) - d(c, b) - 2. * h.sin() * center,
                ];
                if defects.iter().any(|x| x.abs() > 1e-11) {
                    return Err(Error::Domain);
                }
                row[a] = v[a] / (NU * TAU.powi(2));
                row[3] -= 0.5 * row[a] * row[a];
            }
            field.push(row);
        }
        let offset = field.iter().map(|r| r[3]).sum::<f64>() / field.len() as f64;
        if !offset.is_finite() || offset == 0. {
            return Err(Error::NonFinite);
        }
        for r in &mut field {
            r[3] -= offset;
        }
        Ok(Output {
            field,
            windows: vec![],
        })
    }
}

pub fn read_force(text: &str) -> Result<(usize, Vec<Vector>), Error> {
    let mut lines = text.lines();
    if lines.next() != Some("n,i,j,k,fx,fy,fz") {
        return Err(Error::Format);
    }
    let mut n = 0;
    let mut force = Vec::new();
    for (index, line) in lines.enumerate() {
        let mut parts = line.split(',');
        let mut integer = || {
            parts
                .next()
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or(Error::Format)
        };
        let size = integer()?;
        if index == 0 {
            n = size;
        }
        if !matches!(n, 4 | 8 | 16)
            || n != size
            || index >= n.pow(3)
            || [integer()?, integer()?, integer()?] != [index % n, index / n % n, index / n / n]
        {
            return Err(Error::Shape);
        }
        let mut row = [0.; 3];
        for x in &mut row {
            *x = parts
                .next()
                .and_then(|s| s.parse::<f64>().ok())
                .ok_or(Error::Format)?;
        }
        if parts.next().is_some() {
            return Err(Error::Format);
        }
        if !row.iter().all(|x| x.is_finite()) {
            return Err(Error::NonFinite);
        }
        force.push(row);
    }
    if n == 0 || force.len() != n.pow(3) {
        return Err(Error::Shape);
    }
    Ok((n, force))
}
