//! 自建 Re=100 三维方腔校准。离散、适用范围与字段布局见 research/MAC_CAVITY.md。
#![forbid(unsafe_code)]
use std::{
    fs::File,
    io::{self, BufWriter, Write},
};

type Velocity = [f64; 3];
fn lambda(n: usize) -> f64 {
    if n <= 32 { 0.20 } else { 0.15 }
}
const DAMPING: f64 = 0.25;
const LIMIT: usize = 60_000;
const CHECK: usize = 50;

struct Grid {
    n: usize,
    step: [usize; 3],
    u: Vec<Velocity>,
    next: Vec<Velocity>,
    p: Vec<f64>,
    q: Vec<f64>,
}

fn error(msg: &str) -> io::Error {
    io::Error::other(msg)
}

fn divergence(u: &[Velocity], i: usize, [x, y, z]: [usize; 3]) -> f64 {
    (u[i][0] - u[i - x][0]) + (u[i][1] - u[i - y][1]) + (u[i][2] - u[i - z][2])
}

// j 是当前动量分量，d 是其正向跨距。对每个 k 方向分别构造两侧共享通量。
#[inline]
fn momentum<const J: usize>(
    u: &[Velocity],
    p: &[f64],
    i: usize,
    step: [usize; 3],
    visc: f64,
) -> f64 {
    let d = step[J];
    let center = u[i][J];
    let mut lap = 0.;
    let mut convection = 0.;
    for (k, s) in step.into_iter().enumerate() {
        let up = u[i + s][J];
        let down = u[i - s][J];
        lap += (up - center) + (down - center);
        let plus = (center + up) * (u[i][k] + u[i + d][k]);
        let minus = (down + center) * (u[i - s][k] + u[i - s + d][k]);
        convection += plus - minus;
    }
    visc * lap - 0.25 * convection - (p[i + d] - p[i])
}

impl Grid {
    fn new(n: usize) -> io::Result<Self> {
        if !matches!(n, 8 | 16 | 32 | 48 | 64) {
            return Err(error("网格限 8、16、32、48、64"));
        }
        let s = n + 2;
        let len = s * s * s;
        Ok(Self {
            n,
            step: [1, s, s * s],
            u: vec![[0.; 3]; len],
            next: vec![[0.; 3]; len],
            p: vec![0.; len],
            q: vec![0.; len],
        })
    }
    // 压力单元坐标 1..=n。u[i][k] 是单元 i 的第 k 个正向面。
    fn walls(&mut self, lid: f64) {
        let n = self.n;
        for a in 0..3 {
            let b = (a + 1) % 3;
            let c = (a + 2) % 3;
            let d = self.step[a];
            for y in 1..=n {
                for z in 1..=n {
                    let lo = y * self.step[b] + z * self.step[c];
                    let hi = lo + n * d;
                    self.u[lo][a] = 0.;
                    self.u[hi][a] = 0.;
                    for (k, x) in [(b, y), (c, z)] {
                        if x == n {
                            continue;
                        }
                        let wall = if a == 1 && k == 0 { lid } else { 0. };
                        self.u[lo][k] = -self.u[lo + d][k];
                        self.u[hi + d][k] = 2. * wall - self.u[hi][k];
                    }
                }
            }
        }
    }

    fn advance(&mut self, lid: f64) -> io::Result<()> {
        self.walls(lid);
        let n = self.n;
        let s = self.step;
        let visc = n as f64 / 100.;
        let dt = lambda(n);
        let u = &self.u;
        let q = &self.q;
        for z in 1..=n {
            for y in 1..=n {
                let base = z * s[2] + y * s[1];
                for x in 1..=n {
                    let i = base + x;
                    self.next[i] = [
                        if x < n {
                            u[i][0] + dt * momentum::<0>(u, q, i, s, visc)
                        } else {
                            0.
                        },
                        if y < n {
                            u[i][1] + dt * momentum::<1>(u, q, i, s, visc)
                        } else {
                            0.
                        },
                        if z < n {
                            u[i][2] + dt * momentum::<2>(u, q, i, s, visc)
                        } else {
                            0.
                        },
                    ];
                }
            }
        }
        std::mem::swap(&mut self.u, &mut self.next);
        let mut sum = 0.;
        for z in 1..=n {
            for y in 1..=n {
                let base = z * s[2] + y * s[1];
                for i in base + 1..=base + n {
                    let v = self.u[i];
                    if !(v[0].abs() <= 10. && v[1].abs() <= 10. && v[2].abs() <= 10.) {
                        return Err(error("速度失稳"));
                    }
                    let div = divergence(&self.u, i, s);
                    self.p[i] -= dt * div;
                    self.q[i] = self.p[i] - DAMPING * div;
                    sum += self.p[i];
                }
            }
        }
        let mean = sum / (n * n * n) as f64;
        if !mean.is_finite() {
            return Err(error("压力非有限"));
        }
        for z in 1..=n {
            for y in 1..=n {
                let base = z * s[2] + y * s[1];
                for i in base + 1..=base + n {
                    self.p[i] -= mean;
                    self.q[i] -= mean;
                }
            }
        }
        Ok(())
    }

    fn cells(&self) -> impl Iterator<Item = (usize, [usize; 3])> + '_ {
        let n = self.n;
        (1..=n).flat_map(move |z| {
            (1..=n).flat_map(move |y| {
                (1..=n).map(move |x| (x + y * self.step[1] + z * self.step[2], [x, y, z]))
            })
        })
    }
    fn residual(&mut self, lid: f64) -> io::Result<Residual> {
        self.walls(lid);
        let s = self.step;
        let n = self.n as f64;
        let mut r = Residual::default();
        for (i, pos) in self.cells() {
            let div = divergence(&self.u, i, s);
            r.net += div;
            r.div = r.div.max(div.abs() * n);
            r.mean += self.p[i];
            for (k, x) in pos.into_iter().enumerate() {
                let v = self.u[i][k];
                r.speed = r.speed.max(v.abs());
                r.energy += 0.125 * (v + self.u[i - s[k]][k]).powi(2);
                if x == self.n {
                    continue;
                }
                let rhs = match k {
                    0 => momentum::<0>(&self.u, &self.p, i, s, n / 100.),
                    1 => momentum::<1>(&self.u, &self.p, i, s, n / 100.),
                    _ => momentum::<2>(&self.u, &self.p, i, s, n / 100.),
                };
                if !rhs.is_finite() {
                    return Err(error("非有限动量"));
                }
                r.mom = r.mom.max(n * rhs.abs());
            }
        }
        r.net /= n * n;
        r.mean /= n.powi(3);
        r.energy /= n.powi(3);
        if ![r.div, r.net, r.mean, r.mom, r.energy, r.speed]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(error("非有限状态"));
        }
        Ok(r)
    }
    fn save(&self, mut w: impl Write) -> io::Result<()> {
        w.write_all(b"FSMAC001")?;
        w.write_all(&(self.n as u32).to_le_bytes())?;
        for (i, _) in self.cells() {
            for value in [self.p[i], self.u[i][0], self.u[i][1], self.u[i][2]] {
                w.write_all(&value.to_le_bytes())?;
            }
        }
        w.flush()
    }
}
#[derive(Default)]
struct Residual {
    div: f64,
    mom: f64,
    net: f64,
    mean: f64,
    speed: f64,
    energy: f64,
}
impl Residual {
    fn passes(&self, tol: f64) -> bool {
        self.div <= tol && self.mom <= tol && self.net.abs() <= 1e-12 && self.mean.abs() <= 1e-12
    }
}

#[derive(Default)]
struct Stops {
    counts: [usize; 2],
}
impl Stops {
    // 在同一条轨迹独立计数，即便两项同一步达标也仅各保存一次。
    fn observe(&mut self, r: &Residual) -> [bool; 2] {
        std::array::from_fn(|j| {
            let count = &mut self.counts[j];
            if *count == 3 {
                return false;
            }
            *count = if r.passes([1e-7, 1e-9][j]) {
                *count + 1
            } else {
                0
            };
            *count == 3
        })
    }
}

// 固定校准路径，无文件输入。仅在严格停机后向受限管道发送整份原生场。
fn stream_48() -> io::Result<()> {
    let mut grid = Grid::new(48)?;
    let mut stops = Stops::default();
    for step in 1..=LIMIT {
        grid.advance(1.)?;
        if step % CHECK == 0 && stops.observe(&grid.residual(1.)?)[1] {
            return grid.save(BufWriter::new(io::stdout().lock()));
        }
    }
    Err(error("步数上限，未达标"))
}

fn main() -> io::Result<()> {
    if std::env::args_os()
        .skip(1)
        .eq([std::ffi::OsStr::new("--stream-48")])
    {
        return stream_48();
    }
    let mut args = std::env::args_os().skip(1);
    let n = args
        .next()
        .and_then(|s| s.to_str()?.parse().ok())
        .ok_or_else(|| error("需要网格大小"))?;
    let file = args.next().ok_or_else(|| error("需要新的终态路径"))?;
    let tight = args.next().map(std::path::PathBuf::from);
    if args.next().is_some()
        || std::path::Path::new(&file).exists()
        || tight
            .as_ref()
            .is_some_and(|p| p.exists() || p.as_os_str() == file)
    {
        return Err(error("参数多余或输出已存在"));
    }
    let mut grid = Grid::new(n)?;
    let mut stops = Stops::default();
    println!("step,div_max,momentum_max,net_flux,mean_pressure,max_face_speed_component,energy");
    for step in 1..=LIMIT {
        grid.advance(1.)?;
        if step % CHECK != 0 {
            continue;
        }
        let r = grid.residual(1.)?;
        println!(
            "{step},{},{},{},{},{},{}",
            r.div, r.mom, r.net, r.mean, r.speed, r.energy
        );
        let [first, second] = stops.observe(&r);
        if first {
            grid.save(BufWriter::new(File::create_new(&file)?))?;
            if tight.is_none() {
                return Ok(());
            }
        }
        if second && let Some(path) = &tight {
            return grid.save(BufWriter::new(File::create_new(path)?));
        }
    }
    Err(error("步数上限，未达标"))
}

#[cfg(test)]
mod tests;
