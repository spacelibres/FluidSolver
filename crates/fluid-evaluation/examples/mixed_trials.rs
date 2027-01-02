//! Offline mixed-potential interaction and evaluation. No case information enters workers.
use fluid_evaluation::{Field, Grid, balance, compare, format_field, read_field};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::f64::consts::TAU;
use std::{
    env, fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

#[path = "mixed_trials/physical.rs"]
mod physical;
#[path = "mixed_trials/transport.rs"]
mod transport;
const TRANSFER: &[&str] = &[
    "b1-128", "b1-256", "b2-128", "b2-256", "b2-512", "b3", "r3-split", "learn", "fixed", "select",
    "reuse", "plane",
];
const DESIGN: &str = include_str!("../../../research/manifests/MIXED_DESIGN.csv");
const METHODS: &[&str] = &[
    "b1-128", "b1-256", "b2-128", "b2-256", "b2-512", "b3", "r3-split", "pivot", "guard", "pair",
    "repeat", "learn", "coarse", "unit", "all", "fixed", "habit", "trace", "select", "loose",
];
fn digest(x: &[u8]) -> String {
    format!("{:x}", Sha256::digest(x))
}
fn num(x: &str) -> f64 {
    x.parse().unwrap()
}
struct Case {
    grid: Grid,
    force: Vec<[f64; 3]>,
    target: Field,
    input: String,
    scale: f64,
}
struct Wave {
    direction: [i32; 3],
    wave: f64,
    height: f64,
    angle: f64,
}
impl Wave {
    fn parse(raw: &str, n: usize) -> Self {
        let fields: Vec<_> = raw.split(':').collect();
        let [axes, m, h, p] = fields.as_slice() else {
            panic!("wave")
        };
        let direction: [i32; 3] = if axes.contains('/') {
            axes.split('/')
                .map(|s| s.parse::<i32>().unwrap())
                .collect::<Vec<_>>()
                .try_into()
                .unwrap()
        } else {
            assert!(axes.len() == 3 && axes.bytes().all(|v| v == b'0' || v == b'1'));
            std::array::from_fn(|a| i32::from(axes.as_bytes()[a] == b'1'))
        };
        let k = m.parse::<usize>().unwrap();
        assert!(
            direction != [0; 3]
                && k > 0
                && direction
                    .iter()
                    .all(|v| 2 * k * (v.unsigned_abs() as usize) < n)
        );
        Self {
            direction,
            wave: TAU * k as f64,
            height: num(h),
            angle: num(p),
        }
    }
    fn phase(&self, point: [f64; 3]) -> f64 {
        self.angle
            + self.wave
                * (0..3)
                    .filter(|&i| self.direction[i] != 0)
                    .map(|i| point[i] * f64::from(self.direction[i]))
                    .sum::<f64>()
    }
}
fn build(row: &[&str], n: usize) -> Case {
    let grid = Grid::new(n).unwrap();
    let axes = match row[2] {
        "xyz" => [0, 1, 2],
        "yzx" => [1, 2, 0],
        "zxy" => [2, 0, 1],
        _ => panic!("axes"),
    };
    let [a, b, c, phi, theta, k] = [3, 4, 5, 6, 7, 8].map(|j| num(row[j]));
    assert!(k > 0. && k.fract() == 0. && 2. * k < n as f64);
    let w = TAU * k;
    let waves: Vec<_> = row[9].split('|').map(|q| Wave::parse(q, n)).collect();
    let mut input = String::from("n,i,j,k,fx,fy,fz\n");
    let mut target = vec![];
    let mut force = vec![];
    for i in 0..n.pow(3) {
        let xyz = [i % n, i / n % n, i / n / n];
        let r = axes.map(|j| (xyz[j] as f64 + 0.5) / n as f64);
        let x = w * r[0] + theta;
        let y = w * r[1] + phi;
        let u = [a * y.cos(), b * x.cos(), c * (a * y.sin() - b * x.sin())];
        let mut p = a * b * x.sin() * y.sin();
        let mut test = 0.5 * a * b * ((x - y).cos() - (x + y).cos());
        let mut field = [0.; 4];
        let mut f = [0.; 3];
        let adv = [
            -u[1] * a * w * y.sin(),
            -u[0] * b * w * x.sin(),
            c * w * (u[1] * a * y.cos() - u[0] * b * x.cos()),
        ];
        let press = [
            a * b * w * x.cos() * y.sin(),
            a * b * w * x.sin() * y.cos(),
            0.,
        ];
        let side = matches!(row[1], "cell-side" | "cell-blend");
        let cell = row[1] == "cell-check" || side;
        if cell {
            assert_eq!(a, b);
            assert!(4. * k < n as f64);
            p = 0.25 * a * a * ((2. * x).cos() + (2. * y).cos());
            test = 0.5 * a * a * (x.cos().powi(2) + y.cos().powi(2) - 1.);
        }
        let twist = row[1] == "twist-check";
        let cycle = row[1] == "cycle-check" || twist;
        let carry = row[1] == "carry-check";
        let z = w * r[2] - theta;
        let rotated = [
            a * z.sin() + c * y.cos(),
            b * x.sin() + a * z.cos(),
            c * y.sin() + b * x.cos(),
        ];
        if cycle {
            assert!(c.abs() <= a.abs().max(b.abs()));
            p = -(a * c * z.sin() * y.cos()
                + b * a * x.sin() * z.cos()
                + c * b * y.sin() * x.cos());
            test = 0.5 * (a * a + b * b + c * c - rotated.iter().map(|v| v * v).sum::<f64>());
        }
        for q in waves.iter().filter(|_| row[1] != "cell-side") {
            p += q.height * q.phase(r).sin();
            let s = q.phase(r) - q.angle;
            test += q.height * (s.sin() * q.angle.cos() + s.cos() * q.angle.sin());
        }
        assert!((p - test).abs() < 1e-12);
        field[3] = p;
        for (j, &axis) in axes.iter().enumerate() {
            field[axis] = u[j];
            let mut face = r;
            face[j] += 0.5 / n as f64;
            let mut imposed = 0.05 * w * w * u[j];
            let mut check = 0.05 * w.powi(2) * u[j] + adv[j] + press[j];
            if cell {
                let xx = w * face[0] + theta;
                let yy = w * face[1] + phi;
                let vel = [
                    a * xx.sin() * yy.cos(),
                    -a * xx.cos() * yy.sin(),
                    c * a * xx.sin() * yy.sin(),
                ];
                let dx = [
                    a * w * xx.cos() * yy.cos(),
                    a * w * xx.sin() * yy.sin(),
                    c * a * w * xx.cos() * yy.sin(),
                ];
                let dy = [
                    -a * w * xx.sin() * yy.sin(),
                    -a * w * xx.cos() * yy.cos(),
                    c * a * w * xx.sin() * yy.cos(),
                ];
                let grad = [
                    -0.5 * w * a * a * (2. * xx).sin(),
                    -0.5 * w * a * a * (2. * yy).sin(),
                    0.,
                ];
                field[axis] = vel[j];
                imposed = 0.1 * w * w * vel[j];
                check = 0.05 * 2. * w.powi(2) * vel[j] + vel[0] * dx[j] + vel[1] * dy[j] + grad[j];
            }
            if cycle {
                let dx = [0., w * b * x.cos(), -w * b * x.sin()];
                let dy = [-w * c * y.sin(), 0., w * c * y.cos()];
                let dz = [w * a * z.cos(), -w * a * z.sin(), 0.];
                let grad = [
                    w * (-b * a * x.cos() * z.cos() + c * b * y.sin() * x.sin()),
                    w * (a * c * z.sin() * y.sin() - c * b * y.cos() * x.cos()),
                    w * (-a * c * z.cos() * y.cos() + b * a * x.sin() * z.sin()),
                ];
                field[axis] = rotated[j];
                imposed = 0.05 * w * w * rotated[j];
                check = 0.05 * w.powi(2) * rotated[j]
                    + rotated[0] * dx[j]
                    + rotated[1] * dy[j]
                    + rotated[2] * dz[j]
                    + grad[j];
            }
            if carry && j == 2 {
                field[axis] = c * x.sin();
                imposed = 0.05 * w * w * field[axis] + a * c * w * y.cos() * x.cos();
                check = 0.05 * w.powi(2) * field[axis] + u[0] * c * w * x.cos();
            }
            if matches!(row[1], "chain-check" | "single-check") && j == 2 {
                assert!(b == 0. && 6. * k < n as f64);
                // Shear advection shifts the transverse index by one.
                let s = a / (0.05 * w);
                let chain = row[1] == "chain-check";
                let e = -s * c / if chain { 2. + s * s / 20. } else { 2. };
                let d = if chain { s * e / 10. } else { 0. };
                let base = c * x.sin();
                let first = e * x.cos() * y.cos();
                let second = d * x.sin() * (2. * y).cos();
                field[axis] = base + first + second;
                let dx = c * x.cos() - e * x.sin() * y.cos() + d * x.cos() * (2. * y).cos();
                check = 0.05 * w * w * (base + 2. * first + 5. * second) + a * w * y.cos() * dx;
                let tail = if chain {
                    d * x.cos() * (3. * y).cos()
                } else {
                    -e * x.sin() * (2. * y).cos()
                };
                imposed = 0.05 * w * w * base + 0.5 * a * w * (tail - e * x.sin());
            }
            if row[1] == "cancel-check" && j == 2 {
                assert!(4. * k < n as f64);
                let e = -a * c / (0.1 * w);
                field[axis] = c * x.sin() + e * x.cos() * y.cos();
                // The viscosity of the product exactly cancels the original transported term.
                imposed = 0.05 * w * w * c * x.sin()
                    - w * e * (a * x.sin() * y.cos().powi(2) + b * x.cos().powi(2) * y.sin());
                check = 0.05 * w.powi(2) * (c * x.sin() + 2. * e * x.cos() * y.cos())
                    + u[0] * w * (c * x.cos() - e * x.sin() * y.cos())
                    - u[1] * w * e * x.cos() * y.sin();
            }
            if twist {
                let xx = w * face[0] + theta;
                let yy = w * face[1] + phi;
                let zz = w * face[2] - theta;
                let vel = [
                    a * zz.sin() + c * yy.cos(),
                    b * xx.sin() + a * zz.cos(),
                    c * yy.sin() - b * xx.cos(),
                ];
                let dx = [0., w * b * xx.cos(), w * b * xx.sin()];
                let dy = [-w * c * yy.sin(), 0., w * c * yy.cos()];
                let dz = [w * a * zz.cos(), -w * a * zz.sin(), 0.];
                let grad = [
                    w * (-b * a * xx.cos() * zz.cos() + c * b * yy.sin() * xx.sin()),
                    w * (a * c * zz.sin() * yy.sin() - c * b * yy.cos() * xx.cos()),
                    w * (-a * c * zz.cos() * yy.cos() + b * a * xx.sin() * zz.sin()),
                ];
                let extra = [
                    -2. * b * xx.cos() * w * a * zz.cos(),
                    2. * b * xx.cos() * w * a * zz.sin(),
                    2. * b * w * xx.sin() * vel[0],
                ];
                field[axis] = vel[j];
                imposed = 0.05 * w * w * vel[j] + extra[j];
                check = 0.05 * w.powi(2) * vel[j]
                    + vel[0] * dx[j]
                    + vel[1] * dy[j]
                    + vel[2] * dz[j]
                    + grad[j];
            }
            if matches!(row[1], "second-check" | "both-check") && j == 2 {
                assert!(6. * k < n as f64);
                let (first, second) = if row[1] == "second-check" {
                    (0., c)
                } else {
                    (c, 0.4 * c)
                };
                let e = -a * first / (0.1 * w);
                let g = -2. * a * second / (0.25 * w);
                let y1 = first * x.sin();
                let y2 = second * (2. * x).sin();
                let m1 = e * x.cos() * y.cos();
                let m2 = g * (2. * x).cos() * y.cos();
                field[axis] = y1 + y2 + m1 + m2;
                let dx = w
                    * (first * x.cos() + 2. * second * (2. * x).cos()
                        - e * x.sin() * y.cos()
                        - 2. * g * (2. * x).sin() * y.cos());
                let dy = -w * (e * x.cos() + g * (2. * x).cos()) * y.sin();
                imposed = 0.05 * w * w * (y1 + 4. * y2)
                    - w * a * (e * x.sin() + 2. * g * (2. * x).sin()) * y.cos().powi(2)
                    + b * x.cos() * dy;
                check =
                    0.05 * w.powi(2) * (y1 + 4. * y2 + 2. * m1 + 5. * m2) + u[0] * dx + u[1] * dy;
            }
            if side && j == 2 {
                for q in &waves {
                    assert_eq!(q.direction[2], 0);
                    let [kx, ky, _] = q.direction.map(|d| q.wave * f64::from(d));
                    let m = kx.hypot(ky);
                    let h = q.height / (0.05 * m);
                    let phase = q.phase(face);
                    let ux = a * x.sin() * y.cos();
                    let uy = -a * x.cos() * y.sin();
                    let dw = h * phase.sin();
                    let df = q.height * m * phase.sin() + h * (ux * kx + uy * ky) * phase.cos();
                    let cross = 0.05 * (kx * kx + ky * ky) * dw
                        + ux * (h * kx * phase.cos())
                        + uy * (h * ky * phase.cos());
                    assert!((df - cross).abs() < 1e-13 * q.height.abs() * m);
                    field[axis] += dw;
                    imposed += df;
                    check += cross;
                }
            }
            for q in waves
                .iter()
                .filter(|q| row[1] != "cell-side" && q.direction[j] != 0)
            {
                let rate = q.wave * f64::from(q.direction[j]);
                imposed += q.height * rate * q.phase(face).cos();
                check += q.height * rate * (q.phase(r) + rate / (2. * n as f64)).cos();
            }
            assert!((imposed - check).abs() < 1e-12);
            f[axis] = imposed;
        }
        let line = format!(
            "{n},{},{},{},{:e},{:e},{:e}",
            xyz[0], xyz[1], xyz[2], f[0], f[1], f[2]
        );
        for (v, d) in f.iter().zip(line.split(',').skip(4)) {
            assert_eq!(v.to_bits(), num(d).to_bits());
        }
        input.push_str(&line);
        input.push('\n');
        target.push(field);
        force.push(f);
    }
    let health = balance(&grid, &force, &target).unwrap();
    assert!(
        health.velocity_mean.iter().all(|x| x.abs() <= 1e-12)
            && health.original_pressure_mean.abs() <= 1e-12
            && health.divergence.peak <= 1e-12
    );
    for j in 0..3 {
        assert!(force.iter().map(|v| v[j]).sum::<f64>().abs() / (force.len() as f64) < 1e-12);
    }
    Case {
        grid,
        force,
        target,
        input,
        scale: a.abs().max(b.abs()),
    }
}
fn evaluate(case: &Case, dir: &Path, method: &str, field: &Field) -> Vec<String> {
    let c = compare(&case.grid, field, &case.target, case.scale).unwrap();
    let r = balance(&case.grid, &case.force, &case.target).unwrap();
    let b = balance(&case.grid, &case.force, field).unwrap();
    let ok = b.divergence.peak <= 1e-10
        && b.velocity_mean.iter().all(|x| x.abs() <= 1e-10)
        && b.momentum.rms <= 1.1 * r.momentum.rms + 1e-8
        && b.momentum.peak <= 1.1 * r.momentum.peak + 1e-8
        && b.energy_gap.abs() <= 1.1 * r.energy_gap.abs() + 1e-8
        && b.seam_links_checked == 6 * case.grid.n.pow(2);
    let vel = &c.fields[4];
    let pres = &c.fields[3];
    assert_eq!((vel.field, pres.field), ("velocity", "pressure"));
    let details = json!({"observed":b,"reference":r,"fields":c,"physics":ok,"maps":{
        "divergence":b.divergence_map,"momentum":b.momentum_map,
        "reference_divergence":r.divergence_map,"reference_momentum":r.momentum_map}});
    let bytes = serde_json::to_vec(&details).unwrap();
    fs::write(dir.join(format!("{method}.json")), &bytes).unwrap();
    let mut result = vec![digest(&bytes), ok.to_string()];
    for m in [vel, pres] {
        assert!(!m.summary.floor_active);
        result.extend(
            [m.summary.relative, m.gradient.scaled, m.rotation.scaled].map(|q| format!("{q:e}")),
        );
    }
    result.extend(
        [
            b.divergence.peak,
            b.momentum.rms,
            r.momentum.rms,
            b.momentum.peak,
            r.momentum.peak,
            b.energy_gap,
            r.energy_gap,
        ]
        .map(|q| format!("{q:e}")),
    );
    result
}
fn invoke(dir: &Path, id: &str, case: &Case, method: &str) {
    invoke_in_units(dir, id, case, method, None);
}
fn invoke_in_units(dir: &Path, id: &str, case: &Case, method: &str, unit: Option<f64>) {
    assert_eq!(method == "carry-physical", unit.is_some());
    let base = env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    let exe = if method.starts_with('b') {
        fs::canonicalize("tmp/controls90/fluid-baseline.exe").unwrap()
    } else if method == "r3-split" {
        base.join("probe90.exe")
    } else if matches!(
        method,
        "reuse"
            | "plane"
            | "increment"
            | "raw-step"
            | "ignore"
            | "first"
            | "support"
            | "unanimous"
            | "consensus"
            | "resolution"
            | "wide"
            | "single"
            | "route"
            | "retry"
            | "limited"
    ) {
        base.join("reuse.exe")
    } else {
        base.join("mixed.exe")
    };
    let mut child = Command::new(fs::canonicalize("tmp/limit.exe").unwrap())
        .arg(exe)
        .arg(method)
        .args(unit.map(|v| v.to_string()))
        .current_dir(dir.join("blank"))
        .env_clear()
        .env("SystemRoot", env::var_os("SystemRoot").unwrap())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(case.input.as_bytes())
        .unwrap();
    let raw = child.wait_with_output().unwrap();
    let log = String::from_utf8(raw.stderr).unwrap();
    fs::write(dir.join(format!("{method}.log")), &log).unwrap();
    fs::write(dir.join(format!("{method}.csv")), &raw.stdout).unwrap();
    let cost: Vec<_> = log
        .split_whitespace()
        .filter_map(|s| s.split_once('=').map(|(_, v)| v))
        .collect();
    let [wall, cpu, peak] = cost.as_slice() else {
        panic!("{log}")
    };
    assert!(num(wall) <= 180. && num(peak) <= 5368709120. && raw.stdout.len() < 64 * 1024 * 1024);
    let reason = |s: &str| log.lines().find_map(|line| line.strip_prefix(s));
    let mut values = vec![
        id.to_owned(),
        case.grid.n.to_string(),
        method.to_owned(),
        digest(case.input.as_bytes()),
        digest(&raw.stdout),
        digest(log.as_bytes()),
    ];
    values.extend([*wall, *cpu, *peak].map(str::to_owned));
    let mut diag = reason("witness,")
        .unwrap_or(",,,")
        .split(',')
        .map(str::to_owned)
        .collect::<Vec<_>>();
    assert_eq!(diag.len(), 4);
    diag.push(reason("odd,").unwrap_or("").to_owned());
    if !raw.status.success() {
        assert!(raw.stdout.is_empty());
        let why = reason("reject,")
            .or_else(|| reason("failed,"))
            .expect("failure");
        assert!(
            matches!(
                why,
                "Domain"
                    | "incompatible"
                    | "range"
                    | "weak"
                    | "residual"
                    | "rank"
                    | "unseen"
                    | "ambiguous"
                    | "disagreement"
                    | "curl"
                    | "winding"
                    | "shape"
                    | "path"
            ),
            "{log}"
        );
        values.push(format!("refused-{why}"));
        values.extend(diag);
        values.resize(33, String::new());
    } else {
        let status = reason("status,").unwrap();
        assert!(matches!(
            status,
            "predicted" | "structural" | "steady" | "unconverged"
        ));
        values.push(status.to_string());
        values.extend(diag);
        let mut field = read_field(&case.grid, std::str::from_utf8(&raw.stdout).unwrap()).unwrap();
        if let Some(v) = unit {
            for point in &mut field {
                for u in &mut point[..3] {
                    *u /= v;
                }
                point[3] /= v * v;
            }
        }
        let m = evaluate(case, dir, method, &field);
        let gates = [0.10, 0.05, 0.01].map(|limit| {
            status != "unconverged"
                && m[1] == "true"
                && [2, 5].into_iter().all(|j| {
                    num(&m[j]) < limit
                        && num(&m[j + 1]) <= 2. * limit
                        && num(&m[j + 2]) <= 2. * limit
                })
        });
        values.extend(m);
        values.extend(gates.map(|x| x.to_string()));
    }
    assert_eq!(values.len(), 33);
    println!("{}", values.join(","));
}
fn main() {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let transfer = args.get(2).is_some_and(|s| s == "transfer");
    let chain = args.get(2).is_some_and(|s| s == "chain");
    let limits = args.get(2).is_some_and(|s| s == "limits");
    let physical_batch = args.get(2).is_some_and(|s| s == "physical");
    let sideband = args.get(2).is_some_and(|s| s == "sideband");
    let (id, out, multi) = match args.as_slice() {
        [id, out, _] if sideband && id.starts_with(['R', 'S', 'T']) => (id, out, false),
        [id, out, _] if physical_batch && id.starts_with('U') => (id, out, false),
        [id, out, _] if limits && id.starts_with('V') => (id, out, false),
        [id, out, _] if chain && id.starts_with('W') => (id, out, false),
        [id, out, _] if transfer && id.starts_with('X') => (id, out, false),
        [id, out] if !id.starts_with(['S', 'T', 'U', 'V', 'W', 'X']) => (id, out, false),
        [id, out, mode] if mode == "multi" && id.starts_with(['R', 'S']) => (id, out, true),
        _ => panic!("id folder [multi|sideband|physical|limits|chain|transfer]"),
    };
    let more = include_str!("../../../research/manifests/RESPONSE_DESIGN.csv");
    let task = include_str!("../../../research/manifests/REUSE_DESIGN.csv")
        .lines()
        .skip(1)
        .chain(
            include_str!("../../../research/manifests/INCREMENT_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/CONSENSUS_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/RESOLUTION_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/ROUTING_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .map(|l| l.split(',').collect::<Vec<_>>())
        .find(|v| v[0] == id);
    let parent = task.as_ref().map_or(id.as_str(), |v| v[1]);
    let row = DESIGN
        .lines()
        .skip(1)
        .chain(more.lines().skip(1))
        .chain(
            include_str!("../../../research/manifests/ORDER_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/DRIVE_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/AXIS_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/PHASE_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/REPAIR_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/ADMISSION_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/WEAK_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/LONGITUDINAL_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/IDENTIFICATION_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/MULTIPEAK_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/SIDEBAND_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/PHYSICAL_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/UNIT_TRANSFER_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/CHAIN_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .chain(
            include_str!("../../../research/manifests/WEAK_LIMITS_DESIGN.csv")
                .lines()
                .skip(1),
        )
        .map(|x| x.split(',').collect::<Vec<_>>())
        .find(|x| {
            x[0] == parent
                && matches!(
                    x[1],
                    "discovery"
                        | "check"
                        | "cell-check"
                        | "cell-side"
                        | "cell-blend"
                        | "cycle-check"
                        | "carry-check"
                        | "cancel-check"
                        | "twist-check"
                        | "second-check"
                        | "both-check"
                        | "chain-check"
                        | "single-check"
                )
        })
        .expect("restricted partition");
    let out = fs::canonicalize(out).unwrap();
    println!(
        "source,n,method,input_sha256,field_sha256,log_sha256,wall_s,cpu_s,peak_bytes,status,base_index,other_index,rate,defect,parity,assessment_sha256,physics,rel_u,grad_u,rot_u,rel_p,grad_p,rot_p,div_peak,rms,ref_rms,peak,ref_peak,energy,ref_energy,pass_10,pass_5,pass_1"
    );
    for size in row[10].split('|') {
        let dir = out.join(size);
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("blank")).unwrap();
        let mut parameters = row.clone();
        let coefficient;
        if let Some(spec) = &task
            && spec[6] == "shear"
        {
            coefficient = (num(row[5]) + num(spec[7])).to_string();
            parameters[5] = &coefficient;
        }
        let mut case = if physical_batch || limits || transfer {
            physical::sample(&parameters, size.parse().unwrap(), &dir)
        } else {
            build(&parameters, size.parse().unwrap())
        };
        if let Some(spec) = &task {
            assert_eq!(row[10], spec[8]);
            case = transport::transform(case, spec);
        }
        fs::write(dir.join("force.csv"), &case.input).unwrap();
        fs::write(
            dir.join("reference.csv"),
            format_field(&case.grid, &case.target).unwrap(),
        )
        .unwrap();
        if transfer {
            let v = num(row[12]) / (0.05 * num(row[11]));
            for method in ["b2-512", "b3", "return-loop", "carry", "carry-physical"] {
                invoke_in_units(
                    &dir,
                    id,
                    &case,
                    method,
                    (method == "carry-physical").then_some(v),
                );
            }
            assert!(fs::read_dir(dir.join("blank")).unwrap().next().is_none());
            continue;
        }
        if physical_batch || limits || chain {
            let methods: &[&str] = if chain {
                &[
                    "b2-512",
                    "b3",
                    "phase",
                    "locked",
                    "repair",
                    "single-admit",
                    "admit",
                    "defer",
                    "instant",
                    "flood",
                ]
            } else if limits {
                &[
                    "b2-512",
                    "b3",
                    "return-loop",
                    "fine-read",
                    "fine-write",
                    "fine-both",
                    "carry",
                ]
            } else {
                &[
                    "b2-512",
                    "b3",
                    "coupled",
                    "always-both",
                    "return-once",
                    "return-loop",
                ]
            };
            for &mode in methods {
                invoke(&dir, id, &case, mode);
            }
            assert!(fs::read_dir(dir.join("blank")).unwrap().next().is_none());
            continue;
        }
        if sideband {
            for mode in [
                "b2-512",
                "b3",
                "coupled",
                "raw-normal",
                "retain",
                "deduct",
                "always-both",
                "sideband",
            ] {
                invoke(&dir, id, &case, mode);
            }
            assert!(fs::read_dir(dir.join("blank")).unwrap().next().is_none());
            continue;
        }
        if multi {
            for mode in [
                "b2-512", "b3", "admit", "project", "no-side", "isolate", "crowd", "joined",
                "sum-all", "one-lift", "coupled", "apart",
            ] {
                invoke(&dir, id, &case, mode);
            }
            assert!(fs::read_dir(dir.join("blank")).unwrap().next().is_none());
            continue;
        }
        for m in if task.is_some() || id.starts_with(['K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R']) {
            TRANSFER
        } else {
            METHODS
        } {
            invoke(&dir, id, &case, m);
        }
        if id.starts_with(['H', 'I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R'])
            || matches!(id.as_str(), "G4" | "G5" | "G6")
        {
            for mode in ["increment", "raw-step", "ignore"] {
                invoke(&dir, id, &case, mode);
            }
        }
        if id.starts_with(['I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R'])
            || matches!(id.as_str(), "G4" | "G5" | "G6" | "H0" | "H3" | "H5" | "H6")
        {
            for mode in ["first", "support", "unanimous", "consensus"] {
                invoke(&dir, id, &case, mode);
            }
        }
        if id.starts_with(['I', 'J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R']) {
            for mode in ["resolution", "wide", "single"] {
                invoke(&dir, id, &case, mode);
            }
        }
        if id.starts_with(['J', 'K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R']) {
            for mode in ["route", "retry", "limited"] {
                invoke(&dir, id, &case, mode);
            }
        }
        if id.starts_with(['K', 'L', 'M', 'N', 'O', 'P', 'Q', 'R']) {
            for mode in ["axis", "uniform", "keep-drive", "omit-p"] {
                invoke(&dir, id, &case, mode);
            }
        }
        if id.starts_with(['L', 'M', 'N', 'O', 'P', 'Q', 'R']) {
            for mode in ["phase", "no-offset", "no-even", "no-guard"] {
                invoke(&dir, id, &case, mode);
            }
        }
        if id.starts_with(['L', 'M', 'N', 'O', 'P', 'Q', 'R']) {
            for mode in ["once", "twice", "four", "locked", "repair"] {
                invoke(&dir, id, &case, mode);
            }
        }
        if id.starts_with(['L', 'M', 'N', 'O', 'P', 'Q', 'R']) {
            for mode in ["admit", "defer", "instant", "flood"] {
                invoke(&dir, id, &case, mode);
            }
        }
        if id.starts_with(['L', 'M', 'P', 'Q', 'R']) {
            for mode in ["old-cut", "loose-cut", "free-cut", "faint"] {
                invoke(&dir, id, &case, mode);
            }
        }
        if id.starts_with(['P', 'Q', 'R']) {
            for mode in ["sift", "strict", "open-weak", "strip", "project"] {
                invoke(&dir, id, &case, mode);
            }
        }
        if id.starts_with(['Q', 'R']) {
            for mode in ["isolate", "unsteady", "no-mean", "crowd", "no-side"] {
                invoke(&dir, id, &case, mode);
            }
        }
        assert!(fs::read_dir(dir.join("blank")).unwrap().next().is_none());
    }
}
#[test]
fn potential_changes_force_and_pressure_only() {
    let rows: Vec<_> = DESIGN
        .lines()
        .skip(1)
        .take(2)
        .map(|l| l.split(',').collect::<Vec<_>>())
        .collect();
    let a = build(&rows[0], 8);
    let b = build(&rows[1], 8);
    assert_ne!(a.input, b.input);
    assert_ne!(a.target, b.target);
    for (u, v) in a.target.iter().zip(&b.target) {
        assert_eq!(u[..3], v[..3]);
    }
}
#[test]
fn signed_direction_uses_face_derivatives() {
    let q = Wave::parse("1/-2/0:1:0.01:0.25", 8);
    assert_eq!(q.direction, [1, -2, 0]);
    assert!((q.phase([0.5, 0.25, 0.68]) - 0.25).abs() < 1e-15);
    for j in 0..3 {
        let mut p = [0.21, 0.32, 0.24];
        let h = 1e-6;
        let slope = q.height * q.wave * f64::from(q.direction[j]) * q.phase(p).cos();
        p[j] += h;
        let hi = q.height * q.phase(p).sin();
        p[j] -= 2. * h;
        let lo = q.height * q.phase(p).sin();
        assert!(((hi - lo) / (2. * h) - slope).abs() < 1e-9);
    }
}
#[test]
fn transverse_drive_has_no_pressure_and_combines_with_potential() {
    let raw = include_str!("../../../research/manifests/LONGITUDINAL_DESIGN.csv");
    let rows: Vec<_> = raw
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect::<Vec<_>>())
        .collect();
    for group in rows.chunks_exact(7) {
        for n in [8, 16] {
            let base = build(&group[0], n);
            let side = build(&group[5], n);
            let blend = build(&group[6], n);
            let pure = build(&group[1], n);
            assert_ne!(base.input, side.input);
            assert_ne!(blend.input, side.input);
            assert_ne!(base.target, side.target);
            for i in 0..n.pow(3) {
                assert_eq!(base.target[i][3], side.target[i][3]);
                assert_eq!(pure.target[i][3], blend.target[i][3]);
                assert_eq!(side.target[i][..3], blend.target[i][..3]);
            }
        }
    }
}
