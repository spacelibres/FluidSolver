//! 仅核查本项目单块、无分解的 OpenFOAM v2412 ASCII 档。见 research/CAVITY_NATIVE.md。
use fluid_data::{D16, SteadyRe, cavity_grid::Grid};
use std::{fs, io, path::Path};

#[path = "native_cavity/bands.rs"]
mod bands;
#[path = "native_cavity/convection.rs"]
mod convection;
#[path = "native_cavity/grid_study.rs"]
mod grid_study;
#[path = "native_cavity/restart.rs"]
mod restart;

type Result<T> = io::Result<T>;

fn bad() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "方腔格式、拓扑或数值异常")
}

fn require(ok: bool) -> Result<()> {
    if ok { Ok(()) } else { Err(bad()) }
}
fn finite(s: &str) -> Result<f64> {
    s.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(bad)
}

fn vector(s: &str) -> Result<[f64; 3]> {
    let mut parts = s
        .strip_prefix('(')
        .and_then(|v| v.strip_suffix(')'))
        .ok_or_else(bad)?
        .split_whitespace();
    let mut v = [0.; 3];
    for x in &mut v {
        *x = finite(parts.next().ok_or_else(bad)?)?;
    }
    require(parts.next().is_none())?;
    Ok(v)
}

// 只接受字典内固定布局，不支持 include、表达式或二进制。
struct Lines<'a>(std::vec::IntoIter<&'a str>);
impl<'a> Lines<'a> {
    fn new(s: &'a str, name: &str, class: &str) -> Result<Self> {
        let (_, head) = s.split_once("FoamFile").ok_or_else(bad)?;
        let (meta, body) = head.split_once('}').ok_or_else(bad)?;
        let mut input = Self::body(meta);
        input.expect("{")?;
        input.expect("version 2.0;")?;
        input.expect("format ascii;")?;
        input.expect("arch \"LSB;label=32;scalar=64\";")?;
        for (key, value) in [("class", class), ("object", name)] {
            let rows: Vec<_> = meta
                .lines()
                .map(str::trim)
                .filter(|l| l.starts_with(key))
                .collect();
            require(rows.len() == 1 && rows[0].split_whitespace().eq([key, &format!("{value};")]))?;
        }
        Ok(Self::body(body))
    }
    fn body(s: &'a str) -> Self {
        Self(
            s.lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with("//"))
                .collect::<Vec<_>>()
                .into_iter(),
        )
    }
    fn line(&mut self) -> Result<&'a str> {
        self.0.next().ok_or_else(bad)
    }
    fn expect(&mut self, want: &str) -> Result<()> {
        require(self.line()?.split_whitespace().eq(want.split_whitespace()))
    }
    fn list<T>(&mut self, count: usize, parse: impl Fn(&str) -> Result<T>) -> Result<Vec<T>> {
        self.expect(&count.to_string())?;
        self.expect("(")?;
        let mut rows = Vec::with_capacity(count);
        for _ in 0..count {
            rows.push(parse(self.line()?)?);
        }
        self.expect(")")?;
        Ok(rows)
    }
    fn end(mut self) -> Result<()> {
        require(self.0.next().is_none())
    }
}

fn xyz(i: usize, n: usize) -> [usize; 3] {
    [i % n, i / n % n, i / (n * n)]
}
fn index([x, y, z]: [usize; 3], n: usize) -> usize {
    x + n * (y + n * z)
}

struct Mesh {
    n: usize,
    owner: Vec<usize>,
    other: Vec<usize>,
}

fn label(s: &str) -> Result<usize> {
    s.parse().map_err(|_| bad())
}
fn face(s: &str) -> Result<[usize; 4]> {
    let ids = s
        .strip_prefix("4(")
        .and_then(|v| v.strip_suffix(')'))
        .ok_or_else(bad)?;
    ids.split_whitespace()
        .map(label)
        .collect::<Result<Vec<_>>>()?
        .try_into()
        .map_err(|_| bad())
}

impl Mesh {
    fn read(dir: &Path, n: usize) -> Result<Self> {
        require(matches!(n, 8 | 12 | 16 | 24 | 32 | 48))?;
        let d = dir.join("constant/polyMesh");
        let total = 3 * (n + 1) * n * n;
        let inner = 3 * (n - 1) * n * n;
        let labels = |name: &str, count| -> Result<Vec<usize>> {
            let s = fs::read_to_string(d.join(name))?;
            let mut f = Lines::new(&s, name, "labelList")?;
            let v = f.list(count, label)?;
            f.end()?;
            Ok(v)
        };
        let mesh = Self {
            n,
            owner: labels("owner", total)?,
            other: labels("neighbour", inner)?,
        };
        let s = fs::read_to_string(d.join("points"))?;
        let mut f = Lines::new(&s, "points", "vectorField")?;
        let points = f.list((n + 1).pow(3), vector)?;
        f.end()?;
        for (i, v) in points.iter().enumerate() {
            for (x, k) in v.iter().zip(xyz(i, n + 1)) {
                require((x - k as f64 / n as f64).abs() <= 1e-13)?;
            }
        }
        let s = fs::read_to_string(d.join("faces"))?;
        let mut f = Lines::new(&s, "faces", "faceList")?;
        let faces = f.list(total, face)?;
        f.end()?;
        mesh.validate(&faces)?;
        let s = fs::read_to_string(d.join("boundary"))?;
        let mut f = Lines::new(&s, "boundary", "polyBoundaryMesh")?;
        f.expect("2")?;
        f.expect("(")?;
        for (name, count, start) in [("lid", n * n, inner), ("fixed", 5 * n * n, inner + n * n)] {
            f.expect(name)?;
            f.expect("{")?;
            f.expect("type wall;")?;
            f.expect("inGroups 1(wall);")?;
            f.expect(&format!("nFaces {count};"))?;
            f.expect(&format!("startFace {start};"))?;
            f.expect("}")?;
        }
        f.expect(")")?;
        f.end()?;
        Ok(mesh)
    }

    // 枚举每个 owner 六个面的有向四角。允许循环换起点，不允许反转。
    fn validate(&self, faces: &[[usize; 4]]) -> Result<()> {
        let n = self.n;
        let mut seen = vec![0u8; n.pow(3)];
        for (i, ids) in faces.iter().enumerate() {
            let a = self.owner[i];
            require(a < seen.len() && ids.iter().all(|&j| j < (n + 1).pow(3)))?;
            let p = xyz(a, n);
            let mut corners = ids.map(|j| xyz(j, n + 1));
            let axis = (0..3)
                .find(|&d| corners.iter().all(|q| q[d] == corners[0][d]))
                .ok_or_else(bad)?;
            let pos = usize::from(corners[0][axis] > p[axis]);
            let mut q = p;
            q[axis] += pos;
            let b = (axis + 2 - pos) % 3;
            let c = (axis + 1 + pos) % 3;
            let j = corners.iter().position(|v| *v == q).ok_or_else(bad)?;
            corners.rotate_left(j);
            q[b] += 1;
            require(corners[1] == q)?;
            q[c] += 1;
            require(corners[2] == q)?;
            q[b] -= 1;
            require(corners[3] == q)?;
            let slot = 2 * axis + pos;
            require(seen[a] & (1 << slot) == 0)?;
            seen[a] |= 1 << slot;
            if let Some(&other) = self.other.get(i) {
                require(
                    pos == 1
                        && p[axis] + 1 < n
                        && other == a + n.pow(axis as u32)
                        && seen[other] & (1 << (slot - 1)) == 0,
                )?;
                seen[other] |= 1 << (slot - 1);
            } else {
                require(
                    p[axis] == pos * (n - 1)
                        && (i < self.other.len() + n * n) == (axis == 1 && pos == 1),
                )?;
            }
        }
        require(seen.iter().all(|&v| v == 63))
    }

    fn balance(&self, phi: &[f64]) -> Result<Balance> {
        require(phi.len() == self.owner.len() && phi.iter().all(|v| v.is_finite()))?;
        let mut net = vec![0.; self.n.pow(3)];
        for (i, &q) in phi.iter().enumerate() {
            net[self.owner[i]] += q;
            if let Some(&j) = self.other.get(i) {
                net[j] -= q;
            }
        }
        let wall = &phi[self.other.len()..];
        let scale = net.len() as f64;
        let peak = |v: &[f64]| v.iter().map(|x| x.abs()).fold(0., f64::max);
        let rms = (net.iter().map(|v| v * v).sum::<f64>() * scale).sqrt();
        let max = peak(&net) * scale;
        let sum = wall.iter().sum::<f64>();
        require(rms.is_finite() && max.is_finite() && sum.is_finite())?;
        Ok(Balance {
            rms,
            max,
            wall_count: wall.iter().filter(|&&v| v != 0.).count(),
            wall_peak: peak(wall),
            sum,
        })
    }
}

struct Balance {
    rms: f64,
    max: f64,
    wall_count: usize,
    wall_peak: f64,
    sum: f64,
}
impl Balance {
    fn passes(&self) -> bool {
        self.wall_count == 0 && self.max <= 1e-7
    }
}

fn field<T>(
    dir: &Path,
    name: &str,
    class: &str,
    dims: &str,
    count: usize,
    parse: impl Fn(&str) -> Result<T>,
) -> Result<Vec<T>> {
    let s = fs::read_to_string(dir.join(name))?;
    let mut f = Lines::new(&s, name, class)?;
    f.expect(&format!("dimensions [{dims}];"))?;
    let vector = name == "U";
    f.expect(if vector {
        "internalField nonuniform List<vector>"
    } else {
        "internalField nonuniform List<scalar>"
    })?;
    let v = f.list(count, parse)?;
    f.expect(";")?;
    f.expect("boundaryField")?;
    f.expect("{")?;
    for patch in ["lid", "fixed"] {
        f.expect(patch)?;
        f.expect("{")?;
        if vector {
            f.expect("type fixedValue;")?;
            f.expect(if patch == "lid" {
                "value uniform (1 0 0);"
            } else {
                "value uniform (0 0 0);"
            })?;
        } else {
            f.expect("type zeroGradient;")?;
        }
        f.expect("}")?;
    }
    f.expect("}")?;
    f.end()?;
    Ok(v)
}

fn flux(dir: &Path, m: &Mesh) -> Result<Balance> {
    let s = fs::read_to_string(dir.join("phi"))?;
    let mut f = Lines::new(&s, "phi", "surfaceScalarField")?;
    f.expect("dimensions [0 3 -1 0 0 0 0];")?;
    f.expect("oriented oriented;")?;
    f.expect("internalField nonuniform List<scalar>")?;
    let mut v = f.list(m.other.len(), finite)?;
    f.expect(";")?;
    f.expect("boundaryField")?;
    f.expect("{")?;
    for (patch, count) in [("lid", m.n * m.n), ("fixed", 5 * m.n * m.n)] {
        f.expect(patch)?;
        f.expect("{")?;
        f.expect("type calculated;")?;
        match f.line()?.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["value", "uniform", q] => v.extend(std::iter::repeat_n(
                finite(q.strip_suffix(';').ok_or_else(bad)?)?,
                count,
            )),
            ["value", "nonuniform", "List<scalar>"] => {
                v.extend(f.list(count, finite)?);
                f.expect(";")?;
            }
            _ => return Err(bad()),
        }
        f.expect("}")?;
    }
    f.expect("}")?;
    f.end()?;
    m.balance(&v)
}
struct State {
    u: Vec<[f64; 3]>,
    p: Vec<f64>,
    balance: Balance,
}

fn centered(p: &[f64], w: &[f64]) -> Result<(Vec<f64>, f64)> {
    require(!p.is_empty() && p.len() == w.len() && w.iter().all(|&x| x.is_finite() && x > 0.))?;
    let mean = p.iter().zip(w).map(|(x, y)| x * y).sum::<f64>() / w.iter().sum::<f64>();
    require(mean.is_finite())?;
    Ok((p.iter().map(|x| x - mean).collect(), mean))
}

fn diff<const D: usize>(a: &[[f64; D]], b: &[[f64; D]], w: &[f64]) -> Result<(f64, f64)> {
    require(a.len() == b.len() && b.len() == w.len() && !a.is_empty())?;
    let (mut num, mut den) = (0., 0.);
    for ((x, y), v) in a.iter().zip(b).zip(w) {
        require(v.is_finite() && *v > 0.)?;
        for j in 0..D {
            num += v * (x[j] - y[j]).powi(2);
            den += v * y[j].powi(2);
        }
    }
    let rms = (num / w.iter().sum::<f64>()).sqrt();
    let rel = (num / den).sqrt();
    require(rms.is_finite() && rel.is_finite())?;
    Ok((rms, rel))
}

impl State {
    fn read(dir: &Path, m: &Mesh) -> Result<Self> {
        let count = m.n.pow(3);
        Ok(Self {
            u: field(dir, "U", "volVectorField", "0 1 -1 0 0 0 0", count, vector)?,
            p: field(dir, "p", "volScalarField", "0 2 -2 0 0 0 0", count, finite)?,
            balance: flux(dir, m)?,
        })
    }
    fn drift(&self, last: &Self) -> Result<(f64, f64)> {
        let w = vec![1.; self.p.len()];
        let (a, _) = centered(&self.p, &w)?;
        let (b, _) = centered(&last.p, &w)?;
        Ok((
            diff(&self.u, &last.u, &w)?.1,
            diff(a.as_chunks::<1>().0, b.as_chunks::<1>().0, &w)?.1,
        ))
    }
    fn center_min(&self, n: usize, component: usize) -> f64 {
        let mut min = f64::INFINITY;
        for i in 0..n {
            let mut v = 0.;
            for a in [n / 2 - 1, n / 2] {
                for z in [n / 2 - 1, n / 2] {
                    let p = if component == 0 { [a, i, z] } else { [i, a, z] };
                    v += self.u[index(p, n)][component] * 0.25;
                }
            }
            min = min.min(v);
        }
        min
    }
    fn compare_d16(&self) -> Result<()> {
        let Reference { u, p, w } = Reference::read()?;
        let (a, mp) = centered(&self.p, &w)?;
        let (b, md) = centered(&p, &w)?;
        let du = diff(&self.u, &u, &w)?.0;
        let dp = diff(a.as_chunks::<1>().0, b.as_chunks::<1>().0, &w)?.0;
        eprintln!("n,u_rms,p_rms,foam_mean,d16_mean\n48,{du},{dp},{mp},{md}");
        Ok(())
    }
}

struct Reference {
    u: Vec<[f64; 3]>,
    p: Vec<f64>,
    w: Vec<f64>,
}
impl Reference {
    fn read() -> Result<Self> {
        let case = D16::open()?.read_case(SteadyRe::new(100).ok_or_else(bad)?)?;
        let grid = Grid::new(&case)?;
        let mut u = Vec::new();
        let mut p = Vec::new();
        let mut w = Vec::new();
        for i in 0..48usize.pow(3) {
            let [x, y, z] = xyz(i, 48);
            let j = grid.row(x, y, z);
            u.push(case.velocity[j]);
            p.push(case.pressure[j]);
            w.push(case.cell_volumes[j]);
        }
        Ok(Self { u, p, w })
    }
}

fn residual(line: &str, field: &str) -> Result<f64> {
    let (_, s) = line.split_once("Solving for ").ok_or_else(bad)?;
    let mut parts = s.split(", ");
    require(parts.next() == Some(field))?;
    let mut read = |prefix: &str| -> Result<f64> {
        let v = finite(
            parts
                .next()
                .and_then(|s| s.strip_prefix(prefix))
                .ok_or_else(bad)?,
        )?;
        require(v >= 0.)?;
        Ok(v)
    };
    let initial = read("Initial residual = ")?;
    read("Final residual = ")?;
    label(
        parts
            .next()
            .and_then(|s| s.strip_prefix("No Iterations "))
            .ok_or_else(bad)?,
    )?;
    require(parts.next().is_none())?;
    Ok(initial)
}

fn history(log: &str, start: usize, steps: usize, window: usize) -> Result<[f64; 4]> {
    let (head, body) = log.split_once("Starting time loop").ok_or_else(bad)?;
    require(
        head.contains("Selecting turbulence model type laminar")
            && head.contains("Selecting incompressible transport model Newtonian")
            && window > 0
            && window <= steps,
    )?;
    let mut f = Lines::body(body);
    let mut peak = [0.0_f64; 4];
    for i in 1..=steps {
        f.expect(&format!("Time = {}", start + i))?;
        for (j, name) in ["Ux", "Uy", "Uz", "p"].into_iter().enumerate() {
            let v = residual(f.line()?, name)?;
            if i > steps - window {
                peak[j] = peak[j].max(v);
            }
        }
        let mut continuity = f.line()?.split(", ");
        for key in [
            "time step continuity errors : sum local = ",
            "global = ",
            "cumulative = ",
        ] {
            finite(
                continuity
                    .next()
                    .and_then(|s| s.strip_prefix(key))
                    .ok_or_else(bad)?,
            )?;
        }
        require(continuity.next().is_none())?;
        let time = f.line()?.split_whitespace().collect::<Vec<_>>();
        let ["ExecutionTime", "=", a, "s", "ClockTime", "=", b, "s"] = time.as_slice() else {
            return Err(bad());
        };
        require(finite(a)? >= 0. && finite(b)? >= 0.)?;
    }
    f.expect("End")?;
    f.end()?;
    Ok(peak)
}

struct Run {
    previous: State,
    final_state: State,
    peak: [f64; 4],
    drift: (f64, f64),
    pass: bool,
    last: usize,
}

#[derive(Clone, Copy)]
enum Schedule {
    FromRest,
    Resume,
    Convection,
}

fn read_run(root: &Path, n: usize, schedule: Schedule) -> Result<Run> {
    require(
        fs::read_to_string(root.join("checkMesh.log"))?
            .lines()
            .any(|l| l.trim() == "Mesh OK."),
    )?;
    let (start, count) = match schedule {
        Schedule::FromRest => (0, 1200),
        Schedule::Resume => {
            require(matches!(n, 12 | 24 | 48))?;
            (1200, 200)
        }
        Schedule::Convection => {
            require(n == 48)?;
            (1200, 1200)
        }
    };
    let last = start + count;
    let peak = history(
        &fs::read_to_string(root.join("simpleFoam.log"))?,
        start,
        count,
        100,
    )?;
    let d = root.join("case");
    let mesh = Mesh::read(&d, n)?;
    let a = State::read(&d.join((last - 100).to_string()), &mesh)?;
    let b = State::read(&d.join(last.to_string()), &mesh)?;
    let (du, dp) = a.drift(&b)?;
    let pass = peak.iter().all(|&x| x <= 1e-7)
        && du <= 1e-6
        && dp <= 1e-6
        && a.balance.passes()
        && b.balance.passes();
    Ok(Run {
        previous: a,
        final_state: b,
        peak,
        drift: (du, dp),
        pass,
        last,
    })
}

fn audit(root: &Path, n: usize, schedule: Schedule) -> Result<()> {
    let Run {
        previous: a,
        final_state: b,
        peak,
        drift: (du, dp),
        pass,
        last,
    } = read_run(root, n, schedule)?;
    for (t, state) in [(last - 100, &a), (last, &b)] {
        let Balance {
            rms,
            max,
            wall_count,
            wall_peak,
            sum,
        } = state.balance;
        let [x, y, z, p] = peak;
        let u = state.center_min(n, 0);
        let v = state.center_min(n, 1);
        require(u.is_finite() && v.is_finite())?;
        println!(
            "{n},{t},{x},{y},{z},{p},{du},{dp},{rms},{max},{wall_count},{wall_peak},{sum},{u},{v},{},{},{pass}",
            (u + 0.21361).abs(),
            (v + 0.24971).abs()
        );
    }
    if n == 48 {
        b.compare_d16()?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let (n, path, schedule) = match args.as_slice() {
        [cmd] if cmd == "--bands" => return bands::audit(),
        [cmd] if cmd == "--grid-study" => return grid_study::study(),
        [cmd, source, l, u, c] if cmd == "--sensitivity" => {
            return convection::study(source.as_ref(), [l.as_ref(), u.as_ref(), c.as_ref()]);
        }
        [cmd, path] if cmd == "--continued" => (48, path, Schedule::Convection),
        [cmd, src, out, kind] if cmd == "--scheme" => {
            return convection::prepare(src.as_ref(), out.as_ref(), kind.to_str().ok_or_else(bad)?);
        }
        [cmd, src, out, kind] if cmd == "--prepare" && (kind == "original" || kind == "flat") => {
            return restart::prepare(src.as_ref(), out.as_ref(), kind == "flat", 48);
        }
        [cmd, n, src, out] if cmd == "--planar" => {
            return restart::prepare(
                src.as_ref(),
                out.as_ref(),
                true,
                label(n.to_str().ok_or_else(bad)?)?,
            );
        }
        [cmd, n, path] if cmd == "--resume" => {
            (label(n.to_str().ok_or_else(bad)?)?, path, Schedule::Resume)
        }
        [cmd, a, b] if cmd == "--compare" => return restart::compare(a.as_ref(), b.as_ref()),
        [cmd, path] if cmd == "--restart" => (48, path, Schedule::Resume),
        [n, path] => (
            label(n.to_str().ok_or_else(bad)?)?,
            path,
            Schedule::FromRest,
        ),
        _ => {
            return Err(io::Error::other(
                "参数为网格边数和实验目录，或使用 --prepare、--planar、--resume、--compare、--restart、--scheme、--continued、--sensitivity、--grid-study、--bands",
            ));
        }
    };
    println!(
        "n,step,max_ux,max_uy,max_uz,max_p,drift_u,drift_p,rms_div,max_div,nonzero_wall,max_wall,net_wall,min_u,min_v,gap_u,gap_v,pass"
    );
    audit(Path::new(path), n, schedule)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_cell_orientation_and_missing_face() {
        let m = Mesh {
            n: 1,
            owner: vec![0; 6],
            other: vec![],
        };
        let mut faces = [
            [2, 6, 7, 3],
            [0, 1, 5, 4],
            [0, 4, 6, 2],
            [1, 3, 7, 5],
            [0, 2, 3, 1],
            [4, 5, 7, 6],
        ];
        m.validate(&faces).unwrap();
        assert!(m.validate(&faces[..5]).is_err());
        faces[1].reverse();
        assert!(m.validate(&faces).is_err());
        faces[1] = faces[3];
        assert!(m.validate(&faces).is_err());
    }

    #[test]
    fn opposite_signs_do_not_hide_cell_errors_or_wall_flux() {
        let m = Mesh {
            n: 2,
            owner: vec![0, 0, 1],
            other: vec![1],
        };
        let a = m.balance(&[0.25, 0., 0.]).unwrap();
        assert_eq!((a.rms, a.max, a.sum), (1., 2., 0.));
        assert!(!a.passes());
        let b = m.balance(&[0.25, -0.25, 0.25]).unwrap();
        assert_eq!((b.rms, b.wall_count, b.sum), (0., 2, 0.));
        assert!(!b.passes());
        assert!(m.balance(&[0., 0., 0.]).unwrap().passes());
        assert!(m.balance(&[f64::NAN, 0., 0.]).is_err());
        assert!(m.balance(&[0., 0.]).is_err());
    }

    #[test]
    fn weighted_constant_shift_and_centerline_axes() {
        let w = [1., 2., 3.];
        let p = |a: &[f64]| centered(a, &w).unwrap().0;
        assert_eq!(p(&[0., 0., 2.]), p(&[10., 10., 12.]));
        assert!(centered(&[0.], &[0.]).is_err());
        assert!(diff(&[[1.]], &[[0.]], &[1.]).is_err());
        let m = Mesh {
            n: 2,
            owner: vec![],
            other: vec![],
        };
        let a = State {
            u: (0..8)
                .map(|i| {
                    let [x, y, z] = xyz(i, 2);
                    [(x + 3 * y + z) as f64, (4 * x + 2 * y + z) as f64, 0.]
                })
                .collect(),
            p: vec![],
            balance: m.balance(&[]).unwrap(),
        };
        assert_eq!(a.center_min(2, 0), 1.);
        assert_eq!(a.center_min(2, 1), 1.5);
    }

    #[test]
    fn log_needs_complete_ordered_steps_and_finite_residuals() {
        let mut log = String::from(
            "Selecting turbulence model type laminar\nSelecting incompressible transport model Newtonian\nStarting time loop\n",
        );
        for step in 1..=2 {
            log.push_str(&format!("Time = {step}\n"));
            for key in ["Ux", "Uy", "Uz", "p"] {
                log.push_str(&format!("solver: Solving for {key}, Initial residual = 1e-{step}, Final residual = 1e-5, No Iterations 2\n"));
            }
            log.push_str("time step continuity errors : sum local = 0, global = 0, cumulative = 0\nExecutionTime = 0 s ClockTime = 0 s\n");
        }
        assert!(history(&log, 0, 2, 1).is_err());
        log.push_str("End\n");
        assert_eq!(history(&log, 0, 2, 1).unwrap(), [0.01; 4]);
        assert_eq!(history(&log, 0, 2, 2).unwrap(), [0.1; 4]);
        let shifted = log
            .replace("Time = 1", "Time = 1201")
            .replace("Time = 2", "Time = 1202");
        assert_eq!(history(&shifted, 1200, 2, 1).unwrap(), [0.01; 4]);
        assert!(history(&shifted, 1201, 2, 1).is_err());
        assert!(history(&shifted, 1200, 3, 1).is_err());
        for (k, v) in [
            ("Uy", "Ux"),
            ("Time = 2", "Time = 1"),
            ("1e-5", "NaN"),
            ("local = 0", "local = inf"),
        ] {
            assert!(history(&log.replacen(k, v, 1), 0, 2, 1).is_err());
        }
        assert!(vector("(1 2 3 4)").is_err());
        assert!(vector("(1 -inf 0)").is_err());
        assert!(face("3(1 2 3)").is_err());
    }
}
