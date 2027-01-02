//! Learn an observation scale and a detection floor from static interventions.
//! No trial identifiers, input generation parameters, or target fields are available.
use super::Trial;
use fluid_baseline::BoxGrid;
use std::f64::consts::{FRAC_PI_2, TAU};

pub(super) fn accepts(mode: &str) -> bool {
    matches!(mode, "learn" | "coarse" | "unit" | "all")
}

pub(super) fn dot(x: &[f64], y: &[f64]) -> f64 {
    x.iter().zip(y).map(|(a, b)| a * b).sum()
}

struct Sensor {
    wave: [Vec<f64>; 2],
    gain: f64,
}

pub(super) fn excite(grid: &BoxGrid, n: usize, m: usize, phase: f64) -> Trial<(Vec<f64>, f64)> {
    let k = TAU * m as f64;
    let force = (0..n.pow(3))
        .map(|i| {
            let x = (i % n + 1) as f64 / n as f64;
            [k * (k * x + phase).cos(), 0., 0.]
        })
        .collect::<Vec<_>>();
    let state = grid.prefix(&force, 0).map_err(|_| "range")?;
    let mut shape = state[..n].iter().map(|s| s[3]).collect::<Vec<_>>();
    let mean = shape.iter().sum::<f64>() / n as f64;
    for p in &mut shape {
        *p -= mean;
    }
    let length = dot(&shape, &shape).sqrt();
    if !length.is_finite() || length < 1e-14 {
        return Err("weak");
    }
    for p in &mut shape {
        *p /= length;
    }
    Ok((shape, length * (2. / n as f64).sqrt()))
}

fn calibrate(n: usize) -> Trial<(Vec<Sensor>, f64)> {
    let grid = BoxGrid::new(n).map_err(|_| "range")?;
    let mut sensors: Vec<Sensor> = Vec::new();
    let mut leakage = f64::EPSILON;
    for m in 1..n / 2 {
        let (a, g) = excite(&grid, n, m, 0.)?;
        let (b, h) = excite(&grid, n, m, FRAC_PI_2)?;
        leakage = leakage.max(dot(&a, &b).abs()).max((g - h).abs() / g);
        for other in &sensors {
            for q in &other.wave {
                leakage = leakage.max(dot(&a, q).abs()).max(dot(&b, q).abs());
            }
        }
        sensors.push(Sensor {
            wave: [a, b],
            gain: (g + h) / 2.,
        });
    }
    let floor = 128. * leakage;
    if !floor.is_finite() || floor >= 1e-8 {
        return Err("rank");
    }
    Ok((sensors, floor))
}

pub(super) fn learn(mode: &str, n: usize, p: &[f64]) -> Trial<Vec<f64>> {
    if !accepts(mode)
        || !matches!(n, 8 | 16)
        || p.len() != n.pow(3)
        || p.iter().any(|x| !x.is_finite())
    {
        return Err("range");
    }
    let mean = p.iter().sum::<f64>() / p.len() as f64;
    let mut tail = p.iter().map(|x| x - mean).collect::<Vec<_>>();
    let size = dot(&tail, &tail).sqrt();
    if !size.is_finite() || size <= 1e-14 * (p.len() as f64).sqrt() {
        return Err("weak");
    }
    let (sensors, floor) = calibrate(n)?;
    let threshold = match mode {
        "coarse" => 1e-5,
        "all" => 0.,
        _ => floor,
    };
    let mut parts = vec![vec![0.; p.len()]; sensors.len()];
    // Each variation belongs to the first axis along which its line mean vanishes.
    for step in [1, n, n * n] {
        let mut line = vec![0.; n];
        for start in (0..p.len()).filter(|i| i / step % n == 0) {
            for (t, x) in line.iter_mut().enumerate() {
                *x = tail[start + t * step];
            }
            let avg = line.iter().sum::<f64>() / n as f64;
            for (t, x) in line.iter_mut().enumerate() {
                tail[start + t * step] = avg;
                *x -= avg;
            }
            for (sensor, part) in sensors.iter().zip(&mut parts) {
                for shape in &sensor.wave {
                    let a = dot(&line, shape);
                    for (t, v) in shape.iter().enumerate() {
                        part[start + t * step] += a * v;
                    }
                }
            }
        }
    }
    let mut output = vec![0.; p.len()];
    let mut loss = p.iter().map(|v| v - mean).collect::<Vec<_>>();
    let mut count = 0;
    for (i, (sensor, part)) in sensors.iter().zip(parts).enumerate() {
        let ratio = dot(&part, &part).sqrt() / size;
        let keep = mode == "all" || ratio > threshold;
        eprintln!("sensor,{},{:e},{ratio:e},{keep}", i + 1, sensor.gain);
        if keep {
            count += 1;
            let divisor = if mode == "unit" { 1. } else { sensor.gain };
            for ((value, err), u) in output.iter_mut().zip(&mut loss).zip(part) {
                *value += u / divisor;
                *err -= u;
            }
        }
    }
    let residual = dot(&loss, &loss).sqrt() / size;
    eprintln!("selection,{count},{floor:e},{threshold:e},{residual:e}");
    if count == 0
        || !residual.is_finite()
        || residual > 1e-8
        || output.iter().any(|x| !x.is_finite())
    {
        return Err("residual");
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_drives_have_distinct_responses() {
        for n in [8, 16] {
            let (s, floor) = calibrate(n).unwrap();
            assert_eq!(s.len(), n / 2 - 1);
            assert!(floor > 0. && floor < 1e-8);
            assert!(s.windows(2).all(|a| a[1].gain > a[0].gain));
        }
    }
    #[test]
    fn reject_degenerate_and_invalid() {
        assert_eq!(learn("learn", 8, &[1.; 512]), Err("weak"));
        assert_eq!(learn("learn", 8, &[f64::NAN; 512]), Err("range"));
        assert_eq!(learn("learn", 4, &[0.; 64]), Err("range"));
        assert_eq!(learn("learn", 8, &[0.; 511]), Err("range"));
    }
    #[test]
    fn unresolved_alternation_is_not_delivered() {
        let alternating = (0..512)
            .map(|i| if i % 2 == 0 { 1. } else { -1. })
            .collect::<Vec<_>>();
        assert_eq!(learn("learn", 8, &alternating), Err("residual"));
    }
}
