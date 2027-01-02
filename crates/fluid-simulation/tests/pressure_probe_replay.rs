//! Rebuild diagnostics from archived fields. Does not call the simulation or its summaries.
use std::{f64::consts::PI, fs, path::Path};

fn stats(s: &str, prefix: &str) -> Vec<f64> {
    let mut lines = s.lines().filter_map(|row| row.strip_prefix(prefix));
    let v = lines
        .next()
        .unwrap()
        .split(',')
        .map(|v| v.parse().unwrap())
        .collect();
    assert!(lines.next().is_none());
    v
}

fn audit(s: &str, n: usize, m: f64, phase: [f64; 3]) -> [f64; 2] {
    let tag = format!("field,{n},");
    let count = n.pow(3);
    let mut rows = Vec::<[f64; 15]>::with_capacity(count);
    for line in s.lines().filter_map(|v| v.strip_prefix(&tag)) {
        let (id, fields) = line.split_once(',').unwrap();
        assert_eq!(id.parse::<usize>().unwrap(), rows.len());
        let v: Vec<f64> = fields.split(',').map(|x| x.parse().unwrap()).collect();
        assert!(v.iter().all(|x| x.is_finite()));
        rows.push(v.try_into().unwrap());
    }
    assert_eq!(rows.len(), count);
    let a = [[0., 0.3, -0.2], [0.4, 0., 0.1], [-0.15, 0.25, 0.]];
    let q = m * PI / n as f64;
    let mut sums = [0.; 3];
    let mut peaks = [0.0_f64; 3];
    let mut sq = [0.; 3];
    let mut norm = [0.; 3];
    let mut discrete = [0.0_f64; 3];
    let mut dsq = [0.; 3];
    let mut accel_error = 0.0_f64;
    for (id, v) in rows.iter().enumerate() {
        let angle: [f64; 3] = std::array::from_fn(|axis| {
            let j = (id / n.pow(axis as u32)) % n;
            q * (2 * j + 1) as f64 + phase[axis]
        });
        let sin = angle.map(f64::sin);
        let cos = angle.map(f64::cos);
        let mut p = 0.;
        for i in 0..3 {
            let mut residual = 0.;
            let mut initial = 0.;
            for j in 0..3 {
                if i == j {
                    continue;
                }
                let k = 3 - i - j;
                p += 0.5 * a[i][j] * a[j][i] * cos[i] * cos[j];
                initial += a[i][j] * sin[j];
                residual += a[i][j] * a[j][k] * cos[j] * sin[k];
            }
            assert!((initial - v[i]).abs() < 1e-13);
            // Only the paths i <- j <- k with three different axes survive
            // pressure cancellation. This extra check was designed after the runs.
            let expected = -(n as f64) * (2. * q).sin() * residual
                - 0.05 * (2. * n as f64 * q.sin()).powi(2) * initial;
            for start in [3, 6, 9] {
                let d = (v[start + i] - v[i]) * 2048. - expected;
                accel_error = accel_error.max(d.abs());
                assert!((v[start + i] - v[3 + i]).abs() <= 1e-10);
                assert!(v[start + i].abs() <= 2.);
            }
        }
        let phi = 0.17 * sin[0] * cos[1] * sin[2];
        for (j, (value, exact, scale)) in [
            (v[12], p, 1. - q.sin().powi(2)),
            (v[13] - v[12], phi, q / q.sin()),
            (v[14] - v[12], phi, 1.),
        ]
        .into_iter()
        .enumerate()
        {
            sums[j] += v[12 + j];
            let err = (value - exact).abs();
            let ed = (value - scale * exact).abs();
            peaks[j] = peaks[j].max(err);
            discrete[j] = discrete[j].max(ed);
            sq[j] += err * err;
            norm[j] += exact * exact;
            dsq[j] += ed * ed;
        }
        for start in [0, 3, 6, 9] {
            let mut net = 0.;
            for (axis, stride) in [1, n, n * n].into_iter().enumerate() {
                let back = if (id / stride).is_multiple_of(n) {
                    id + stride * (n - 1)
                } else {
                    id - stride
                };
                net += v[start + axis] - rows[back][start + axis];
            }
            assert!(net.abs() * n as f64 <= 1e-10);
        }
    }
    println!("m={m} n={n} max_acceleration_difference={accel_error:e}");
    assert!(accel_error <= 1e-10);
    for (j, label) in ["base", "body", "face"].iter().enumerate() {
        let summary = stats(s, &format!("error,{n},{label},"));
        let rel = (sq[j] / norm[j]).sqrt();
        assert!(discrete[j] <= 1e-10 && (sums[j] / count as f64).abs() <= 1e-10);
        if n == 32 {
            assert!(rel <= 0.05);
        }
        let actual = [
            peaks[j],
            (sq[j] / count as f64).sqrt(),
            rel,
            discrete[j],
            (dsq[j] / count as f64).sqrt(),
        ];
        assert_eq!(summary.len(), actual.len());
        for (x, y) in actual.into_iter().zip(summary) {
            assert!((x - y).abs() < 1e-13);
        }
    }
    std::array::from_fn(|j| (sq[j] / count as f64).sqrt())
}

#[test]
#[ignore = "requires local P2-SIM-023 through 026"]
fn verify_entire_pressure_probe() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    for (id, m, phase) in [(23, 1., [0.; 3]), (25, 2., [0.31, -0.47, 0.19])] {
        let path = |j| root.join(format!("results/P2-SIM-{j:03}/sim.csv"));
        let s = fs::read_to_string(path(id)).unwrap();
        assert_eq!(s, fs::read_to_string(path(id + 1)).unwrap());
        let errors = [8, 16, 32].map(|n| audit(&s, n, m, phase));
        for pair in errors.windows(2) {
            for i in 0..2 {
                assert!((1.5..=2.5).contains(&(pair[0][i] / pair[1][i]).log2()));
            }
        }
    }
}
