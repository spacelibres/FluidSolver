use sha2::{Digest, Sha256};
use std::{f64::consts::TAU, fmt::Write, fs, path::Path};

pub type Field = Vec<[f64; 4]>;
const LIST: &str = include_str!("../../../research/manifests/STEADY_INPUTS.csv");
const PIN: &str = "514610b3f1873f7263fc7774153524632c25f5b06d8079065b6bbd72f0c23b1c";

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    OutsideCatalog,
    Integrity,
    Unreadable,
    Shape,
    BadNumber,
    NonFinite,
    Index,
    Header,
    Weight,
    Boundary,
    Force,
    Calibration,
    Arithmetic,
    InvalidScale,
}

#[derive(Clone)]
pub struct Grid {
    pub n: usize,
    pub weight: Vec<f64>,
    pub next: Vec<[usize; 3]>,
    pub prev: Vec<[usize; 3]>,
}

impl Grid {
    pub fn new(n: usize) -> Result<Self, Error> {
        if !matches!(n, 4 | 8 | 16) {
            return Err(Error::Shape);
        }
        let len = n.pow(3);
        let links = |d: usize| {
            (0..len)
                .map(|i| {
                    [1, n, n * n].map(|stride| {
                        let v = i / stride % n;
                        i - v * stride + ((v + d) % n) * stride
                    })
                })
                .collect()
        };
        Ok(Self {
            n,
            weight: vec![1. / len as f64; len],
            next: links(1),
            prev: links(n - 1),
        })
    }
    pub fn validate(&self) -> Result<(), Error> {
        let n = self.n;
        if !matches!(n, 4 | 8 | 16)
            || [self.weight.len(), self.next.len(), self.prev.len()]
                .iter()
                .any(|k| *k != n.pow(3))
        {
            return Err(Error::Shape);
        }
        for (i, w) in self.weight.iter().enumerate() {
            if *w != 1. / n.pow(3) as f64 {
                return Err(Error::Weight);
            }
            let xyz = [i % n, i / n % n, i / n / n];
            for a in 0..3 {
                for (offset, j) in [(1, self.next[i][a]), (n - 1, self.prev[i][a])] {
                    let mut pos = xyz;
                    pos[a] = (pos[a] + offset) % n;
                    if j != pos[0] + n * (pos[1] + n * pos[2]) {
                        return Err(Error::Boundary);
                    }
                }
            }
        }
        Ok(())
    }
    pub(crate) fn check<const D: usize>(&self, values: &[[f64; D]]) -> Result<(), Error> {
        self.validate()?;
        if values.len() != self.weight.len() {
            return Err(Error::Shape);
        }
        if !values.iter().flatten().all(|v| v.is_finite()) {
            return Err(Error::NonFinite);
        }
        Ok(())
    }
}

fn parse<const D: usize>(line: &str) -> Result<[f64; D], Error> {
    let mut parts = line.split(',');
    let mut out = [0.; D];
    for v in &mut out {
        *v = parts
            .next()
            .ok_or(Error::Shape)?
            .parse::<f64>()
            .map_err(|_| Error::BadNumber)?;
        if !v.is_finite() {
            return Err(Error::NonFinite);
        }
    }
    if parts.next().is_some() {
        return Err(Error::Shape);
    }
    Ok(out)
}
fn io_row(n: usize, i: usize) -> String {
    format!("{n},{},{},{},", i % n, i / n % n, i / n / n)
}
fn read<const D: usize>(grid: &Grid, text: &str, head: &str) -> Result<Vec<[f64; D]>, Error> {
    grid.validate()?;
    let mut rows = text.lines();
    if rows.next() != Some(head) {
        return Err(Error::Header);
    }
    let mut out = Vec::with_capacity(grid.n.pow(3));
    for i in 0..grid.n.pow(3) {
        let line = rows.next().ok_or(Error::Shape)?;
        let tail = line.strip_prefix(&io_row(grid.n, i)).ok_or(Error::Index)?;
        out.push(parse(tail)?);
    }
    if rows.next().is_some() {
        return Err(Error::Shape);
    }
    Ok(out)
}
pub fn read_field(g: &Grid, s: &str) -> Result<Field, Error> {
    read(g, s, "n,i,j,k,u,v,w,p")
}
pub fn format_field(g: &Grid, v: &[[f64; 4]]) -> Result<String, Error> {
    g.check(v)?;
    let mut s = String::from("n,i,j,k,u,v,w,p\n");
    for (i, [x, y, z, p]) in v.iter().enumerate() {
        writeln!(s, "{}{x:e},{y:e},{z:e},{p:e}", io_row(g.n, i)).unwrap();
    }
    Ok(s)
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn checked(path: &Path, pin: &str, size: Option<usize>) -> Result<String, Error> {
    let bytes = fs::read(path).map_err(|_| Error::Unreadable)?;
    if size.is_some_and(|n| bytes.len() != n) || digest(&bytes) != pin {
        return Err(Error::Integrity);
    }
    String::from_utf8(bytes).map_err(|_| Error::Header)
}

pub struct Case {
    pub grid: Grid,
    pub amp: f64,
    pub force: Vec<[f64; 3]>,
    pub exact: Field,
    pub discrete: Field,
    source: String,
    parent_digest: String,
}
impl Case {
    pub fn load(root: &Path, source: &str, n: usize) -> Result<Self, Error> {
        if digest(LIST.replace("\r\n", "\n").as_bytes()) != PIN {
            return Err(Error::Integrity);
        }
        let amp = match source {
            "P2-SIM-039" => 0.05,
            "P2-SIM-041" => 0.12,
            _ => return Err(Error::OutsideCatalog),
        };
        let grid = Grid::new(n)?;
        let line = LIST
            .lines()
            .skip(1)
            .map(|s| s.split(',').collect::<Vec<_>>())
            .find(|v| v.len() == 10 && v[0] == source && v[2] == n.to_string())
            .ok_or(Error::OutsideCatalog)?;
        if line[3..7] != ["256", "rest", "development-only", "false"]
            || line[7] != format!("results/{source}/force-{n}.csv")
        {
            return Err(Error::OutsideCatalog);
        }
        let raw = checked(
            &root.join(line[7]),
            line[9],
            Some(line[8].parse().map_err(|_| Error::Integrity)?),
        )?;
        let force = read::<3>(&grid, &raw, "n,i,j,k,fx,fy,fz")?;
        let mut exact = Vec::new();
        let mut discrete = Vec::new();
        let q = TAU / (2. * n as f64);
        let gamma = (q / q.sin()).powi(2);
        for (index, load) in force.iter().enumerate() {
            let xyz = [index % n, index / n % n, index / n / n];
            let t: [f64; 3] = std::array::from_fn(|a| {
                TAU * (xyz[a] as f64 + 0.5) / n as f64 + [0.17, -0.29, 0.43][a]
            });
            let [x, y, z] = t.map(f64::sin);
            let [a, b, c] = t.map(f64::cos);
            let [u, v, w] = [z + b, x + c, y + a].map(|r| amp * r);
            let pressure = -amp * amp * (z * b + x * c + y * a);
            let kinetic = (3. * amp * amp - u * u - v * v - w * w) * 0.5;
            if (kinetic - pressure).abs() > 1e-13 {
                return Err(Error::Calibration);
            }
            for (actual, speed) in load.iter().zip([u, v, w]) {
                if (*actual - 0.05 * TAU * TAU * speed).abs() > 1e-13 {
                    return Err(Error::Force);
                }
            }
            exact.push([u, v, w, pressure]);
            discrete.push([
                gamma * u,
                gamma * v,
                gamma * w,
                (gamma * q.cos()).powi(2) * pressure,
            ]);
        }
        Ok(Self {
            grid,
            amp,
            force,
            exact,
            discrete,
            source: source.into(),
            parent_digest: line[1].into(),
        })
    }
    /// Offline calibration only. Never used to construct a prediction.
    pub fn endpoint(&self, root: &Path) -> Result<Field, Error> {
        let path = root.join("results").join(&self.source).join("sim.csv");
        let raw = checked(&path, &self.parent_digest, None)?;
        let n = self.grid.n;
        let key = format!("start,{},{n},256,rest", self.amp);
        if raw.lines().filter(|s| *s == key).count() != 1 {
            return Err(Error::Integrity);
        }
        let mut lines = raw.lines().skip_while(|s| *s != key).skip(1);
        for j in 0..=12 {
            let frame = parse::<5>(
                lines
                    .next()
                    .and_then(|s| s.strip_prefix(&format!("frame,{j},")))
                    .ok_or(Error::Shape)?,
            )?;
            if j == 0 && (frame[0] != 0. || frame[3] != 0.) {
                return Err(Error::Calibration);
            }
        }
        let mut out = Vec::new();
        for (i, f) in self.force.iter().enumerate() {
            let row = parse::<7>(
                lines
                    .next()
                    .and_then(|s| s.strip_prefix(&format!("end,{i},")))
                    .ok_or(Error::Index)?,
            )?;
            if row[4..] != *f {
                return Err(Error::Force);
            }
            out.push([row[0], row[1], row[2], row[3]]);
        }
        if !lines.next().is_some_and(|s| s.starts_with("quality,"))
            || lines.next() != Some(format!("terminal,{n},256,rest,true").as_str())
        {
            return Err(Error::Calibration);
        }
        Ok(out)
    }
}
