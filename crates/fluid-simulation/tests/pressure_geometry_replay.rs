//! Full-field audit with an additional pairwise energy prediction (SIM-P08).
use std::{f64::consts::PI, fs, path::Path};
fn summary(s: &str, prefix: &str) -> Vec<f64> {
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
fn near(x: f64, y: f64) {
    assert!((x - y).abs() < 1e-11, "{x} {y}");
}

fn check(s: &str, label: &str, n: usize, l: [f64; 3], m: [f64; 3]) -> f64 {
    let q = m.map(|v| PI * v / n as f64);
    let k: [f64; 3] = std::array::from_fn(|a| 2. * PI * m[a] / l[a]);
    let g = q.map(|v| v / v.sin());
    let w: [f64; 3] = std::array::from_fn(|a| k[a] / g[a]);
    let total = w.iter().map(|v| v * v).sum::<f64>();
    let ratio = (0..3).map(|a| k[a] * w[a]).sum::<f64>() / total;
    // Derived after the measurement. Avoid the shared multiplier and pressure field.
    let pair_energy = [(0, 1), (0, 2), (1, 2)]
        .into_iter()
        .map(|(i, j)| (w[i] * w[j] * (g[i] - g[j])).powi(2))
        .sum::<f64>();
    let forecast = 0.17 * (pair_energy / (24. * total)).sqrt();
    let mut data = Vec::<[f64; 15]>::new();
    let tag = format!("field,{label},{n},");
    for line in s.lines().filter_map(|row| row.strip_prefix(&tag)) {
        let (id, values) = line.split_once(',').unwrap();
        assert_eq!(id.parse::<usize>().unwrap(), data.len());
        let row: Vec<f64> = values.split(',').map(|v| v.parse().unwrap()).collect();
        assert!(row.iter().all(|v| v.is_finite()));
        data.push(row.try_into().unwrap());
    }
    assert_eq!(data.len(), n.pow(3));
    let mut peak = 0.0_f64;
    let mut peak_face = 0.0_f64;
    let mut residual = 0.;
    let mut norm = [0.; 2];
    let mut error = [0.; 2];
    let mut sums = [0.; 3];
    let c = [[0., 0.3, -0.2], [0.4, 0., 0.1], [-0.15, 0.25, 0.]];
    for (j, row) in data.iter().enumerate() {
        let angle: [f64; 3] =
            std::array::from_fn(|a| q[a] * (2 * (j / n.pow(a as u32) % n) + 1) as f64);
        let sine = angle.map(f64::sin);
        let cos = angle.map(f64::cos);
        let phi = 0.17 * sine[0] * cos[1] * sine[2];
        let mut p = 0.;
        let mut ph = 0.;
        let mut div = [0.; 4];
        for i in 0..3 {
            sums[i] += row[12 + i];
            near(row[i], (0..3).map(|a| c[i][a] * sine[a]).sum());
            for b in 0..3 {
                let cross = c[i][b] * c[b][i] * cos[i] * cos[b];
                p += cross / (k[i] / k[b] + k[b] / k[i]);
                ph += cross * q[i].cos() * q[b].cos() / (w[i] / w[b] + w[b] / w[i]);
            }
            let stride = n.pow(i as u32);
            let prev = if (j / stride).is_multiple_of(n) {
                j + (n - 1) * stride
            } else {
                j - stride
            };
            for (a, d) in div.iter_mut().enumerate() {
                *d += (row[3 * a + i] - data[prev][3 * a + i]) * n as f64 / l[i];
            }
            let mut term = 0.17 * w[i];
            for b in 0..3 {
                let at = angle[b] + if b == i { q[b] } else { 0. };
                term *= match (b == 1, i == b) {
                    (true, true) => -at.sin(),
                    (false, false) => at.sin(),
                    _ => at.cos(),
                };
            }
            let change = 2048. * (row[6 + i] - row[3 + i]);
            let exact = 2048. * (row[9 + i] - row[3 + i]);
            near(change, (g[i] - ratio) * term);
            peak = peak.max(change.abs());
            peak_face = peak_face.max(exact.abs());
            residual += change * change;
        }
        assert!(div.iter().all(|d| d.abs() < 1e-10));
        near(row[12], ph);
        near(row[13] - row[12], ratio * phi);
        near(row[14] - row[12], phi);
        for (a, (val, reference)) in [(row[12], p), (row[13] - row[12], phi)]
            .into_iter()
            .enumerate()
        {
            norm[a] += reference * reference;
            error[a] += (val - reference).powi(2);
        }
    }
    let rms = (residual / (3 * data.len()) as f64).sqrt();
    near(rms, forecast);
    let pressure = summary(s, &format!("pressure,{label},{n},"));
    let response = summary(s, &format!("response,{label},{n},"));
    near(pressure[0], ratio);
    for a in 0..2 {
        let e = (error[a] / norm[a]).sqrt();
        near(e, pressure[a + 1]);
        assert!(n != 32 || e <= 0.05);
    }
    assert!(
        sums.into_iter()
            .all(|v| (v / data.len() as f64).abs() <= 1e-10)
    );
    near(peak, response[0]);
    near(peak_face, response[1]);
    near(rms, response[2]);
    assert_eq!(peak > 1e-9, label == "mixed");
    assert!(peak_face <= 1e-9);
    println!(
        "{l:?} {label} {n} rms={rms:e} forecast_error={:e}",
        (rms - forecast).abs()
    );
    rms
}

#[test]
#[ignore = "requires local P2-SIM-027 through 030"]
fn full_shape_and_frequency_audit() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let file = |id: u32| root.join(format!("results/P2-SIM-{id:03}/sim.csv"));
    for (id, l) in [(27, [1.; 3]), (29, [0.5, 1., 2.])] {
        let s = fs::read_to_string(file(id)).unwrap();
        assert_eq!(s, fs::read_to_string(file(id + 1)).unwrap());
        assert_eq!(summary(&s, "shape,"), l);
        for (label, m) in [("equal", [1.; 3]), ("mixed", [1., 2., 3.])] {
            let rms = [8, 16, 32].map(|n| check(&s, label, n, l, m));
            if label == "mixed" {
                assert!(rms[0] > rms[1] && rms[1] > rms[2]);
                assert!((1.5..=2.5).contains(&(rms[1] / rms[2]).log2()));
            }
        }
    }
}
