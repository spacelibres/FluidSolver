//! Offline reference and development driver. Never linked by the predictors.
use fluid_evaluation::{Field, Grid, balance, compare, format_field, read_field};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    env,
    f64::consts::TAU,
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};
const DESIGN: &str = include_str!("../../../research/manifests/CROSSED_DESIGN.csv");
const METHODS: [&str; 11] = [
    "b1-128", "b1-256", "b2-128", "b2-256", "b2-512", "b3", "r1", "r2", "r3", "r3-split", "r3-sum",
];
fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
struct Fixture {
    grid: Grid,
    force: Vec<[f64; 3]>,
    exact: Field,
    potential: Vec<f64>,
    payload: String,
    scale: f64,
}
fn physical(x: &[&str], n: usize) -> Fixture {
    let grid = Grid::new(n).unwrap();
    let [a, b, c, phi, theta, k, h, l, psi] =
        [3, 4, 5, 6, 7, 8, 9, 10, 12].map(|i: usize| x[i].parse::<f64>().unwrap());
    let [s, t, r] = match x[2] {
        "xyz" => [0, 1, 2],
        "yzx" => [1, 2, 0],
        "zxy" => [2, 0, 1],
        _ => panic!("axes"),
    };
    assert!(2. * k.max(l) < n as f64);
    let diag = match x[11] {
        "axial" => false,
        "diagonal" => true,
        _ => panic!("mode"),
    };
    let mut force = vec![];
    let mut exact = vec![];
    let mut potential = vec![];
    let mut payload = "n,i,j,k,fx,fy,fz\n".to_owned();
    let kk = k * TAU;
    let ll = l * TAU;
    let step = 1. / n as f64;
    for i in 0..n.pow(3) {
        let ijk = [i % n, i / n % n, i / n / n];
        let pos = ijk.map(|v| (v as f64 + 0.5) * step);
        let xx = kk * pos[s] + theta;
        let yy = kk * pos[t] + phi;
        let (sx, cx) = xx.sin_cos();
        let (sy, cy) = yy.sin_cos();
        let phase = ll * (pos[r] + if diag { pos[s] } else { 0. }) + psi;
        let pot = h * phase.sin();
        let mut row = [0.; 4];
        row[s] = a * cy;
        row[t] = b * cx;
        row[r] = c * (a * sy - b * sx);
        row[3] = a * b * sx * sy + pot;
        let independent = a * b * ((xx - yy).cos() - (xx + yy).cos()) * 0.5 + pot;
        assert!((row[3] - independent).abs() <= 1e-12);
        let conv = [
            -kk * a * sy * row[t],
            -kk * b * sx * row[s],
            c * kk * (a * cy * row[t] - b * cx * row[s]),
        ];
        let cross = [kk * a * b * cx * sy, kk * a * b * sx * cy, 0.];
        let mut f = [0.; 3];
        for (j, axis) in [s, t, r].into_iter().enumerate() {
            let active = axis == r || (axis == s && diag);
            let grad = if active {
                h * ll * (phase + ll * step * 0.5).cos()
            } else {
                0.
            };
            f[axis] = 0.05 * kk.powi(2) * row[axis] + grad;
            let mut face = pos;
            face[axis] += step / 2.;
            let w = ll * (face[r] + if diag { face[s] } else { 0. }) + psi;
            let derived = conv[j]
                + cross[j]
                + 0.05 * kk * kk * row[axis]
                + if active { h * ll * w.cos() } else { 0. };
            assert!((f[axis] - derived).abs() <= 1e-12);
        }
        let [x, y, z] = f;
        let line = format!("{n},{},{},{},{x:e},{y:e},{z:e}", ijk[0], ijk[1], ijk[2]);
        for (v, d) in f.iter().zip(line.split(',').skip(4)) {
            assert_eq!(v.to_bits(), d.parse::<f64>().unwrap().to_bits());
        }
        payload.push_str(&line);
        payload.push('\n');
        exact.push(row);
        force.push(f);
        potential.push(pot);
    }
    let state = balance(&grid, &force, &exact).unwrap();
    assert!(
        state.divergence.peak <= 1e-12
            && state.velocity_mean.iter().all(|v| v.abs() <= 1e-12)
            && state.original_pressure_mean.abs() <= 1e-12
    );
    for j in 0..3 {
        assert!(force.iter().map(|v| v[j]).sum::<f64>().abs() / force.len() as f64 <= 1e-12);
    }
    Fixture {
        grid,
        exact,
        force,
        potential,
        payload,
        scale: a.abs().max(b.abs()),
    }
}
fn run(dir: &Path, case: &Fixture, id: &str, method: &str) {
    let n = case.grid.n;
    let binary = if method.starts_with('b') {
        "fluid-baseline.exe"
    } else {
        "probe.exe"
    };
    let exe = env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join(binary);
    let mut child = Command::new(fs::canonicalize("tmp/limit.exe").unwrap())
        .current_dir(dir.join("blank"))
        .env_clear()
        .env("SystemRoot", env::var_os("SystemRoot").unwrap())
        .arg(exe)
        .arg(method)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(case.payload.as_bytes())
        .unwrap();
    let raw = child.wait_with_output().unwrap();
    let log = String::from_utf8(raw.stderr).unwrap();
    fs::write(dir.join(format!("{method}.log")), &log).unwrap();
    fs::write(dir.join(format!("{method}.csv")), &raw.stdout).unwrap();
    let cost: Vec<_> = log
        .split_whitespace()
        .filter_map(|s| s.split_once('=').map(|v| v.1))
        .collect();
    assert_eq!(cost.len(), 3, "{log}");
    assert!(
        cost[0].parse::<f64>().unwrap() <= 180.
            && cost[2].parse::<u64>().unwrap() <= 5 * 1024 * 1024 * 1024
            && raw.stdout.len() <= 64 * 1024 * 1024
    );
    let digest = hash(&raw.stdout);
    let mut cols = vec![
        id.to_string(),
        n.to_string(),
        method.to_string(),
        hash(case.payload.as_bytes()),
        digest,
        cost[0].to_owned(),
        cost[1].to_owned(),
        cost[2].to_owned(),
    ];
    if !raw.status.success() {
        assert!(
            raw.stdout.is_empty()
                && (log.contains("failed,Domain") || log.contains("Error: Domain")),
            "unexpected failure {log}"
        );
        cols.push("domain-rejected".into());
        cols.resize(30, String::new());
        println!("{}", cols.join(","));
        return;
    }
    let status = log.lines().find_map(|s| s.strip_prefix("status,")).unwrap();
    assert!(matches!(
        status,
        "predicted" | "structural" | "steady" | "unconverged"
    ));
    let field = read_field(&case.grid, std::str::from_utf8(&raw.stdout).unwrap()).unwrap();
    let observed = balance(&case.grid, &case.force, &field).unwrap();
    let reference = balance(&case.grid, &case.force, &case.exact).unwrap();
    let cmp = compare(&case.grid, &field, &case.exact, case.scale).unwrap();
    let p = &cmp.fields[3];
    let u = &cmp.fields[4];
    assert_eq!(p.field, "pressure");
    assert_eq!(u.field, "velocity");
    let phys = observed.divergence.peak <= 1e-10
        && observed.velocity_mean.iter().all(|v| v.abs() <= 1e-10)
        && observed.momentum.rms <= 1.1 * reference.momentum.rms + 1e-8
        && observed.momentum.peak <= 1.1 * reference.momentum.peak + 1e-8
        && observed.energy_gap.abs() <= 1.1 * reference.energy_gap.abs() + 1e-8
        && observed.seam_links_checked == 6 * n * n;
    let passed = [0.10, 0.05, 0.01].map(|tol| {
        phys && status != "unconverged"
            && [u, p].iter().all(|m| {
                !m.summary.floor_active
                    && m.summary.relative < tol
                    && m.gradient.scaled <= 2. * tol
                    && m.rotation.scaled <= 2. * tol
            })
    });
    let error_minus_potential = field
        .iter()
        .zip(&case.exact)
        .zip(&case.potential)
        .map(|((a, b), h)| (a[3] - cmp.predicted_gauge - (b[3] - cmp.reference_gauge) - h).abs())
        .fold(0., f64::max);
    let report = json!({"source":id,"n":n,"method":method,"scope":"development","status":status,
        "physics":phys,"passed":passed,"comparison":cmp,"reference":reference,"observed":observed,
        "momentum_map":observed.momentum_map,"divergence_map":observed.divergence_map,
        "ref_momentum_map":reference.momentum_map,"ref_divergence_map":reference.divergence_map});
    let report = serde_json::to_vec(&report).unwrap();
    fs::write(dir.join(format!("{method}.json")), &report).unwrap();
    cols.push(status.to_string());
    cols.extend(
        [
            u.summary.relative,
            p.summary.relative,
            u.gradient.scaled,
            u.rotation.scaled,
            p.gradient.scaled,
            p.rotation.scaled,
            observed.divergence.peak,
            observed.momentum.rms,
            reference.momentum.rms,
            observed.momentum.peak,
            reference.momentum.peak,
            observed.energy_gap,
            reference.energy_gap,
            error_minus_potential,
        ]
        .map(|v| format!("{v:e}")),
    );
    cols.push(phys.to_string());
    cols.extend(passed.map(|v| v.to_string()));
    let diagnostics = log
        .lines()
        .find_map(|v| v.strip_prefix("diagnosis,"))
        .unwrap_or(",");
    cols.extend(diagnostics.split(',').map(str::to_string));
    cols.push(hash(&report));
    assert_eq!(cols.len(), 30);
    println!("{}", cols.join(","));
}
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let [id, folder] = args.as_slice() else {
        panic!("case id, new results folder")
    };
    let spec = DESIGN
        .lines()
        .skip(1)
        .map(|l| l.split(',').collect::<Vec<_>>())
        .find(|v| v[0] == id && matches!(v[1], "discovery" | "check"))
        .expect("unregistered case");
    let folder = fs::canonicalize(folder).unwrap();
    println!(
        "source,n,method,input_sha256,field_sha256,wall_s,cpu_s,peak_bytes,status,rel_u,rel_p,grad_u,rot_u,grad_p,rot_p,div_peak,momentum_rms,reference_rms,momentum_peak,reference_peak,energy,reference_energy,error_minus_potential_peak,physics,pass_10,pass_5,pass_1,diagnostic,defect,assessment_sha256"
    );
    for size in spec[13].split('|') {
        let dir = folder.join(size);
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("blank")).unwrap();
        let n = size.parse::<usize>().unwrap();
        let case = physical(&spec, n);
        fs::write(dir.join("force.csv"), &case.payload).unwrap();
        fs::write(
            dir.join("exact.csv"),
            format_field(&case.grid, &case.exact).unwrap(),
        )
        .unwrap();
        for method in METHODS {
            run(&dir, &case, id, method);
        }
        assert!(fs::read_dir(dir.join("blank")).unwrap().next().is_none());
    }
}

#[test]
fn discovery_balances_and_unchanged_velocity() {
    let rows: Vec<_> = DESIGN
        .lines()
        .skip(1)
        .map(|s| s.split(',').collect::<Vec<_>>())
        .filter(|v| v[1] == "discovery")
        .collect();
    for n in [4, 8, 16] {
        let a = physical(&rows[0], n);
        let b = physical(&rows[1], n);
        assert_ne!(a.payload, b.payload);
        for ((x, y), p) in a.exact.iter().zip(&b.exact).zip(&b.potential) {
            assert_eq!(x[..3], y[..3]);
            assert!((y[3] - x[3] - p).abs() < 1e-14);
        }
    }
}
