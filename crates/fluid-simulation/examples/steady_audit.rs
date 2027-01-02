//! Offline check from the captured face and centre values. No calls into the time integrator.
use std::{f64::consts::TAU, fs, path::Path};
type Cell = [f64; 7];
type Pair = [f64; 2];
fn parse<const N: usize>(row: &str, head: &str) -> [f64; N] {
    let v: Vec<f64> = row
        .strip_prefix(head)
        .unwrap()
        .split(',')
        .map(|x| x.parse().unwrap())
        .collect();
    assert!(v.iter().all(|x| x.is_finite()));
    v.try_into().unwrap()
}
struct Run {
    field: Vec<Cell>,
    quality: [f64; 6],
    frames: Vec<[f64; 5]>,
}
fn read_run(rows: &mut std::str::Lines<'_>, n: usize, rate: usize, amp: f64, name: &str) -> Run {
    assert_eq!(
        rows.next().unwrap(),
        format!("start,{amp},{n},{rate},{name}")
    );
    let frames = (0..=12)
        .map(|j| parse(rows.next().unwrap(), &format!("frame,{j},")))
        .collect();
    let field = (0..n.pow(3))
        .map(|i| parse(rows.next().unwrap(), &format!("end,{i},")))
        .collect();
    let quality = parse(rows.next().unwrap(), "quality,");
    let [u, mean, div, tu, tp, acc] = quality;
    let ok = u <= 2. && mean <= 1e-10 && div <= 1e-10 && tu <= 1e-6 && tp <= 1e-6 && acc <= 1e-6;
    assert_eq!(
        rows.next().unwrap(),
        format!("terminal,{n},{rate},{name},{ok}")
    );
    Run {
        field,
        quality,
        frames,
    }
}

fn diff(a: &[Cell], b: &[Cell]) -> Pair {
    let mut d = [0.0_f64; 2];
    for (x, y) in a.iter().zip(b) {
        for c in 0..4 {
            let t = &mut d[usize::from(c == 3)];
            *t = t.max((x[c] - y[c]).abs());
        }
    }
    d
}

// Reconstruct the momentum balance using explicit integer coordinates,
// not the pressure solver's transform or its acceleration output.
fn residual(n: usize, f: &[Cell], paired: bool) -> Pair {
    let mut mass = 0.0_f64;
    let mut momentum = 0.0_f64;
    let h = 1. / n as f64;
    for (i, row) in f.iter().enumerate() {
        let loc = [i % n, i / n % n, i / n / n];
        let at = |offsets: &[(usize, isize)]| {
            let mut v = loc;
            for &(a, d) in offsets {
                v[a] = (v[a] as isize + d).rem_euclid(n as isize) as usize;
            }
            &f[(v[2] * n + v[1]) * n + v[0]]
        };
        let mut flux = 0.;
        for axis in 0..3 {
            flux += row[axis] - at(&[(axis, -1)])[axis];
            let mut r = row[axis + 4] - (at(&[(axis, 1)])[3] - row[3]) / h;
            for j in 0..3 {
                let plus = at(&[(j, 1)])[axis];
                let minus = at(&[(j, -1)])[axis];
                let v = if axis == j {
                    row[j]
                } else {
                    (row[j]
                        + at(&[(axis, 1)])[j]
                        + at(&[(j, -1)])[j]
                        + at(&[(j, -1), (axis, 1)])[j])
                        / 4.
                };
                let convection = if paired {
                    let right = (row[j] + at(&[(axis, 1)])[j]) * (row[axis] + plus);
                    let left =
                        (at(&[(j, -1)])[j] + at(&[(j, -1), (axis, 1)])[j]) * (minus + row[axis]);
                    (right - left) / (4. * h)
                } else {
                    v * (plus - minus) / (2. * h)
                };
                r += 0.05 * (plus - 2. * row[axis] + minus) / (h * h) - convection;
            }
            momentum = momentum.max(r.abs());
        }
        mass = mass.max((flux / h).abs());
    }
    [mass, momentum]
}

fn reference(n: usize, i: usize, amp: f64) -> [f64; 4] {
    let theta = [0.17, -0.29, 0.43];
    let t: [f64; 3] = std::array::from_fn(|j| {
        theta[j] + TAU * ((i / n.pow(j as u32) % n) as f64 + 0.5) / n as f64
    });
    let speed: [f64; 3] =
        std::array::from_fn(|j| amp * (t[(j + 1) % 3].cos() + t[(j + 2) % 3].sin()));
    let pressure = (3. * amp * amp - speed.iter().map(|x| x * x).sum::<f64>()) * 0.5;
    [speed[0], speed[1], speed[2], pressure]
}
struct Metrics {
    means: [f64; 4],
    relative: Pair,
    absolute: Pair,
    discrete: Pair,
    transient: Option<f64>,
    mass: f64,
    momentum: f64,
}
fn assess(run: &Run, n: usize, rate: usize, amp: f64, rest: bool, paired: bool) -> Metrics {
    let q = std::f64::consts::PI / n as f64;
    let freq = 2. * n as f64 * q.sin();
    let gamma = (TAU / freq).powi(2);
    let mut norm = [0.; 2];
    let mut sq = [0.; 2];
    let mut absolute = [0.0_f64; 2];
    let mut discrete = [0.0_f64; 2];
    let mut means = [0.; 4];
    let mut end_sq = [0.; 2];
    for (i, row) in run.field.iter().enumerate() {
        let exact = reference(n, i, amp);
        for c in 0..4 {
            let j = usize::from(c == 3);
            if j == 0 {
                assert!((row[4 + c] - 0.05 * TAU * TAU * exact[c]).abs() < 1e-13);
            }
            means[c] += row[c];
            norm[j] += exact[c].powi(2);
            end_sq[j] += row[c].powi(2);
            let e = (row[c] - exact[c]).abs();
            sq[j] += e * e;
            absolute[j] = absolute[j].max(e);
            let ratio = if j == 0 {
                gamma
            } else {
                (gamma * q.cos()).powi(2)
            };
            discrete[j] = discrete[j].max((row[c] - ratio * exact[c]).abs());
        }
    }
    let count = run.field.len() as f64;
    let means = means.map(|v| v / count);
    let relative = std::array::from_fn(|j| {
        assert!((norm[j] / count).sqrt() > 1e-12 * [amp, amp * amp][j]);
        assert!((end_sq[j] / count - run.frames[12][3 + j]).abs() < 1e-12);
        (sq[j] / norm[j]).sqrt()
    });
    let transient = rest.then(|| {
        let mut e = 0.0_f64;
        for t in [1, 4, 12] {
            let b = gamma * (1. - (1. - 0.05 * freq * freq / rate as f64).powi((rate * t) as i32));
            let prediction = [3. * (b * amp).powi(2), 0.75 * (b * amp * q.cos()).powi(4)];
            for (j, p) in prediction.iter().enumerate() {
                e = e.max((run.frames[t][3 + j] - p).abs());
            }
        }
        e
    });
    let [mass, momentum] = residual(n, &run.field, paired);
    Metrics {
        means,
        relative,
        absolute,
        discrete,
        transient,
        mass,
        momentum,
    }
}
fn original_traces(text: &str, amp: f64) -> Vec<Run> {
    let mut rows = text.lines();
    let mut out = Vec::new();
    for n in [4, 8, 16] {
        for rate in [128, 256] {
            for name in ["rest", "perturbed"] {
                out.push(read_run(&mut rows, n, rate, amp, name));
            }
        }
    }
    assert!(rows.next().is_none());
    out
}
fn check_drift(rows: &mut std::str::Lines<'_>, old: &[Run]) {
    for (j, (n, rate)) in [(4, 128), (4, 256), (8, 128), (8, 256)]
        .into_iter()
        .enumerate()
    {
        let [error, x, y, z] = parse(rows.next().unwrap(), &format!("drift,{n},{rate},"));
        let original = &old[j * 2 + 1];
        assert!((0.0..=1e-12).contains(&error));
        for (i, cell) in original.field.iter().enumerate() {
            let got: [f64; 4] = parse(rows.next().unwrap(), &format!("original,{i},"));
            for (a, b) in got.iter().zip(cell) {
                assert_eq!(a.to_bits(), b.to_bits());
            }
        }
        for (k, integral) in [x, y, z].into_iter().enumerate() {
            let mean =
                original.field.iter().map(|v| v[k]).sum::<f64>() / original.field.len() as f64;
            assert!((mean + integral).abs() < 1e-12);
        }
        eprintln!("drift,{n},{rate},{error:e},{x:e},{y:e},{z:e}");
    }
}
fn main() {
    let paired = match std::env::args().nth(1).as_deref() {
        Some("paired") => true,
        None => false,
        _ => panic!("optional: paired"),
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let load =
        |id: u32| fs::read_to_string(root.join(format!("results/P2-SIM-{id:03}/sim.csv"))).unwrap();
    println!(
        "id,n,rate,start,speed,mean,div,window_u,window_p,acc,mass,momentum,transient,discrete_u,discrete_p,rel_u,rel_p,max_u,max_p,order_u,order_p,init_u,init_p,dt_u,dt_p,mean_x,mean_y,mean_z,mean_p,pass,coarse_counterexample"
    );
    for (parent, amp) in [(35, 0.05), (37, 0.12)] {
        let id = if paired { parent + 4 } else { parent };
        let old = if paired {
            original_traces(&load(parent), amp)
        } else {
            Vec::new()
        };
        let mut index = 0;
        let s = load(id);
        assert_eq!(s, load(id + 1));
        let mut rows = s.lines();
        let mut last: [[f64; 2]; 4] = [[0.; 2]; 4];
        for n in [4, 8, 16] {
            let keys = [
                (128, "rest"),
                (128, "perturbed"),
                (256, "rest"),
                (256, "perturbed"),
            ];
            let runs = keys.map(|(rate, name)| read_run(&mut rows, n, rate, amp, name));
            for (i, (rate, name)) in keys.into_iter().enumerate() {
                let run = &runs[i];
                let m = assess(run, n, rate, amp, name == "rest", paired);
                let initial = diff(&run.field, &runs[i ^ 1].field);
                let step = diff(&run.field, &runs[i ^ 2].field);
                let [v, mean, div, tu, tp, acc] = run.quality;
                let terminal = v <= 2.
                    && mean <= 1e-10
                    && div <= 1e-10
                    && tu <= 1e-6
                    && tp <= 1e-6
                    && acc <= 1e-6;
                let mut pass = terminal
                    && m.means.iter().all(|v| v.abs() <= 1e-10)
                    && m.mass <= 1e-10
                    && m.momentum <= 1e-6
                    && m.transient.is_none_or(|v| v <= 1e-10)
                    && initial
                        .iter()
                        .chain(&step)
                        .chain(&m.discrete)
                        .all(|v| *v <= 1e-6);
                if paired {
                    let original = &old[index];
                    if original.quality[1] > 1e-10 {
                        pass &= mean * 100. <= original.quality[1];
                        eprintln!("paired,{n},{rate},{:e},{mean:e}", original.quality[1]);
                    }
                    for (x, y) in original.field.iter().zip(&run.field) {
                        assert_eq!(x[4..], y[4..]);
                    }
                    index += 1;
                }
                let orders = if n == 4 {
                    ",,".to_string()
                } else {
                    let order: [f64; 2] =
                        std::array::from_fn(|j| (last[i][j] / m.relative[j]).log2());
                    pass &= order.iter().all(|v| (1.5..=2.5).contains(v));
                    format!(",{:e},{:e}", order[0], order[1])
                };
                last[i] = m.relative;
                pass &= n != 16 || m.relative.iter().all(|v| *v < 0.02);
                let witness = n == 4 && terminal && m.relative.iter().any(|e| *e >= 0.1);
                let mut line = format!("P2-SIM-{id:03},{n},{rate},{name}");
                for x in run.quality.into_iter().chain([m.mass, m.momentum]) {
                    line.push_str(&format!(",{x:e}"));
                }
                line.push(',');
                if let Some(e) = m.transient {
                    line.push_str(&format!("{e:e}"));
                }
                for x in m.discrete.into_iter().chain(m.relative).chain(m.absolute) {
                    line.push_str(&format!(",{x:e}"));
                }
                line.push_str(&orders);
                for x in initial.into_iter().chain(step).chain(m.means) {
                    line.push_str(&format!(",{x:e}"));
                }
                println!("{line},{pass},{witness}");
            }
        }
        if paired && parent == 37 {
            check_drift(&mut rows, &old);
        }
        assert!(rows.next().is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn motionless_and_local_defects() {
        let mut cells = [[0.; 7]; 64];
        assert_eq!(residual(4, &cells, false), [0.; 2]);
        cells[0][3] = 1.;
        assert_eq!(residual(4, &cells, false), [0., 4.]);
        cells[0][3] = 0.;
        cells[63][1] = 1.;
        assert_eq!(residual(4, &cells, false)[0], 4.);
    }
    #[test]
    fn uniform_motion_has_no_interface_defect() {
        let cells = [[0.3, -0.4, 0.1, 0., 0., 0., 0.]; 64];
        assert_eq!(residual(4, &cells, true), [0., 0.]);
    }
    #[test]
    fn pressure_has_nonzero_variance() {
        let p: Vec<_> = (0..512).map(|i| reference(8, i, 1.)[3]).collect();
        assert!(p.iter().sum::<f64>().abs() < 1e-12);
        assert!((p.iter().map(|v| v * v).sum::<f64>() / 512. - 0.75).abs() < 1e-12);
    }
}
