//! Evaluation-only design: push source cells to destinations, independently of the worker.
use super::{Case, TAU, balance};
use std::fmt::Write;

pub(super) fn transform(mut case: Case, spec: &[&str]) -> Case {
    let n = case.grid.n;
    let turn = spec[2].parse::<usize>().unwrap();
    let delta = [3, 4, 5].map(|j| spec[j].parse::<usize>().unwrap());
    assert!(turn < 3 && delta.iter().all(|&x| x < n));
    let h = spec[7].parse::<f64>().unwrap();
    let mut assigned = vec![false; n.pow(3)];
    let mut f = vec![[0.; 3]; n.pow(3)];
    let mut u = vec![[0.; 4]; n.pow(3)];
    for from in 0..f.len() {
        let coord = [from % n, from / n % n, from / n / n];
        let mut xyz = [0; 3];
        for j in 0..3 {
            xyz[(j + turn) % 3] = (coord[j] + n - delta[j]) % n;
        }
        let dest = xyz[0] + n * xyz[1] + n * n * xyz[2];
        assert!(!assigned[dest]);
        assigned[dest] = true;
        for j in 0..3 {
            f[dest][(j + turn) % 3] = case.force[from][j];
            u[dest][(j + turn) % 3] = case.target[from][j];
        }
        u[dest][3] = case.target[from][3];
    }
    assert!(assigned.into_iter().all(|v| v));
    let mut raw = String::from("n,i,j,k,fx,fy,fz\n");
    for (i, (force, field)) in f.iter_mut().zip(&mut u).enumerate() {
        let z = i / n / n;
        let center = TAU * (z as f64 + 0.5) / n as f64;
        let face = TAU * (z + 1) as f64 / n as f64;
        match spec[6] {
            "none" => assert_eq!(h, 0.),
            "cos" => {
                field[3] += h * center.cos();
                if z + 1 != n {
                    force[2] -= h * TAU * face.sin();
                }
            }
            "shear" => {} // change in the parent velocity was applied before translation
            "x1" | "y3" | "xz2" | "xy3" | "mixed" | "x3" | "xyz2" => {
                let terms: &[(usize, usize, f64, f64)] = match spec[6] {
                    "x1" => &[(1, 1, 1., 0.37)],
                    "x3" => &[(1, 3, 1., -0.23)],
                    "xyz2" => &[(7, 2, 1., 0.64)],
                    "y3" => &[(2, 3, 1., -0.58)],
                    "xz2" => &[(5, 2, 1., 0.72)],
                    "xy3" => &[(3, 3, 1., -0.81)],
                    _ => &[(1, 1, 1., 0.37), (2, 3, 0.5, -0.58)],
                };
                let position = [i % n, i / n % n, z];
                for &(mask, m, ratio, phase) in terms {
                    let k = TAU * m as f64;
                    let coord = (0..3)
                        .filter(|j| mask & (1 << j) != 0)
                        .map(|j| (position[j] as f64 + 0.5) / n as f64)
                        .sum::<f64>();
                    field[3] += h * ratio * (k * coord + phase).cos();
                    for (j, v) in force.iter_mut().enumerate() {
                        if mask & (1 << j) != 0 {
                            *v -= k * h * ratio * (k * (coord + 0.5 / n as f64) + phase).sin();
                        }
                    }
                }
            }
            "alias" => {
                // The two derivatives cancel exactly at every native face.
                let k = (n + 1) as f64;
                assert!((face.sin() - (k * face).sin()).abs() < 1e-12);
                let perturb = h * (center.cos() - (k * center).cos() / k);
                assert!((perturb - h * (1. + 1. / k) * center.cos()).abs() < 1e-14);
                field[3] += perturb;
            }
            _ => panic!("addition"),
        }
        let [x, y, w] = *force;
        writeln!(raw, "{n},{},{},{z},{x:e},{y:e},{w:e}", i % n, i / n % n).unwrap();
    }
    let health = balance(&case.grid, &f, &u).unwrap();
    assert!(health.original_pressure_mean.abs() < 1e-12 && health.divergence.peak < 1e-12);
    case.force = f;
    case.target = u;
    case.input = raw;
    case
}
