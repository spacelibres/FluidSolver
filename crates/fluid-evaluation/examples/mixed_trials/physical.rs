//! Independent dimensional sampling for the periodic cell family.
use super::{Case, Path, TAU, Wave, build, format_field, fs, num};
use std::fmt::Write;

fn force_line(text: &mut String, n: usize, xyz: [usize; 3], f: [f64; 3]) {
    let [i, j, k] = xyz;
    let [x, y, z] = f;
    writeln!(text, "{n},{i},{j},{k},{x:e},{y:e},{z:e}").unwrap();
}

pub(super) fn sample(row: &[&str], n: usize, dir: &Path) -> Case {
    let [length, nu, a, c, phi, theta] = [11, 12, 13, 5, 6, 7].map(|j| num(row[j]));
    assert!(length > 0. && nu > 0. && a > 0.);
    let v = nu / (0.05 * length);
    let w = TAU / length;
    let axes = match row[2] {
        "xyz" => [0, 1, 2],
        "yzx" => [1, 2, 0],
        "zxy" => [2, 0, 1],
        _ => panic!("orientation"),
    };
    let waves: Vec<_> = row[14].split('|').map(|q| Wave::parse(q, n)).collect();
    // Generate normalized samples independently for consistency checks only.
    let mut case = build(row, n);
    assert!((case.scale * v - a).abs() <= 1e-14 * a);
    let mut physical = String::from("n,i,j,k,fx,fy,fz\n");
    case.input = physical.clone();
    let mut reference = Vec::new();
    for i in 0..n.pow(3) {
        let xyz = [i % n, i / n % n, i / n / n];
        let r = axes.map(|j| (xyz[j] as f64 + 0.5) * length / n as f64);
        let (x, y) = (w * r[0] + theta, w * r[1] + phi);
        let mut u = [0.; 4];
        let mut f = [0.; 3];
        u[3] = 0.25 * a * a * ((2. * x).cos() + (2. * y).cos());
        for j in 0..3 {
            let axis = axes[j];
            let mut face = r;
            face[j] += 0.5 * length / n as f64;
            let (sx, cx) = (w * face[0] + theta).sin_cos();
            let (sy, cy) = (w * face[1] + phi).sin_cos();
            let vel = [a * sx * cy, -a * cx * sy, c * a * sx * sy];
            u[axis] = vel[j];
            // Advection and pressure cancel in the plane; vertical advection vanishes.
            f[axis] = 2. * nu * w * w * vel[j];
            for wave in &waves {
                let [kx, ky, kz] = wave.direction.map(|d| f64::from(d) * w);
                assert_eq!(kz, 0.);
                let phase = wave.angle + kx * face[0] + ky * face[1];
                let h = wave.height;
                if j == 2 && row[1] != "cell-check" {
                    let k = kx.hypot(ky);
                    let b = h / (nu * k);
                    u[axis] += b * phase.sin();
                    f[axis] += h * k * phase.sin() + b * (kx * vel[0] + ky * vel[1]) * phase.cos();
                }
                if row[1] != "cell-side" {
                    f[axis] += h * [kx, ky, kz][j] * phase.cos();
                    if j == 2 {
                        u[3] += h * phase.sin();
                    }
                }
            }
        }
        force_line(&mut physical, n, xyz, f);
        reference.push(u);
        let normalized = f.map(|x| x * length / (v * v));
        let target = [0, 1, 2, 3].map(|j| u[j] / if j == 3 { v * v } else { v });
        for j in 0..3 {
            assert!((normalized[j] - case.force[i][j]).abs() < 1e-12 * case.scale);
        }
        for (j, t) in target.iter().enumerate() {
            let scale = if j == 3 {
                case.scale.powi(2)
            } else {
                case.scale
            };
            assert!((t - case.target[i][j]).abs() < 1e-12 * scale);
        }
        case.force[i] = normalized;
        case.target[i] = target;
        force_line(&mut case.input, n, xyz, normalized);
    }
    fs::write(dir.join("physical_force.csv"), physical).unwrap();
    fs::write(
        dir.join("physical_reference.csv"),
        format_field(&case.grid, &reference).unwrap(),
    )
    .unwrap();
    case
}
