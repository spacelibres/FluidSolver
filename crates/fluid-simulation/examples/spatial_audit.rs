//! Compare native face velocities and cell pressures on shared control volumes.
use fluid_simulation::{BoxFlow, Field};
use std::io::{self, Write};

fn index([x, y, z]: [usize; 3], n: usize) -> usize {
    x + n * (y + n * z)
}
fn xyz(i: usize, n: usize) -> [usize; 3] {
    [i % n, i / n % n, i / (n * n)]
}

fn gap(a: &Field, b: &Field) -> [f64; 2] {
    assert_eq!(a.len(), b.len());
    let mut largest = [0.0_f64; 2];
    for (x, y) in a.iter().zip(b) {
        for k in 0..4 {
            let j = usize::from(k == 3);
            let d = (x[k] - y[k]).abs();
            assert!(d.is_finite());
            largest[j] = largest[j].max(d);
        }
    }
    largest
}
fn restrict(f: &Field, n: usize, m: usize) -> Field {
    assert!(m > 0 && n.is_multiple_of(m) && f.len() == n.pow(3));
    let mut out = vec![[0.; 4]; m.pow(3)];
    let r = n / m;
    for (i, q) in f.iter().enumerate() {
        let coord = xyz(i, n);
        let c = &mut out[index(coord.map(|x| x / r), m)];
        for k in 0..3 {
            if coord[k] % r == r - 1 {
                c[k] += q[k] / r.pow(2) as f64;
            }
        }
        c[3] += q[3] / r.pow(3) as f64;
    }
    out
}
fn divergence(f: &Field, n: usize, i: usize) -> f64 {
    let mut total = 0.;
    for (a, h) in [1, n, n * n].into_iter().enumerate() {
        let previous = if (i / h).is_multiple_of(n) {
            i + (n - 1) * h
        } else {
            i - h
        };
        total += f[i][a] - f[previous][a];
    }
    total * n as f64
}
fn consistency(f: &Field, n: usize, c: &Field, m: usize) -> f64 {
    let r = n / m;
    let mut worst = 0.0_f64;
    for i in 0..m.pow(3) {
        let origin = xyz(i, m).map(|x| r * x);
        let mut sum = 0.;
        for j in 0..r.pow(3) {
            let delta = xyz(j, r);
            let cell = std::array::from_fn(|k| origin[k] + delta[k]);
            sum += divergence(f, n, index(cell, n));
        }
        let err = (divergence(c, m, i) - sum / r.pow(3) as f64).abs();
        assert!(err.is_finite());
        worst = worst.max(err);
    }
    worst
}
fn merge(w: &mut impl Write, f: &Field, n: usize, m: usize) -> io::Result<Field> {
    let c = restrict(f, n, m);
    let d = consistency(f, n, &c, m);
    assert!(d <= 1e-12);
    writeln!(w, "div,{n},{m},{d:e}")?;
    Ok(c)
}

fn simulate(
    w: &mut impl Write,
    n: usize,
    frequency: usize,
    amp: f64,
    prep: Option<f64>,
) -> io::Result<Field> {
    let mut world = BoxFlow::new(n, 1. / frequency as f64, prep.unwrap_or(amp));
    let mut tail = Vec::new();
    let warm = if prep.is_some() { 4 * frequency } else { 0 };
    let mut peaks = [0.0_f64; 3];
    for step in 1..=warm + 12 * frequency {
        if warm > 0 && step == warm + 1 {
            world.retarget(amp);
        }
        let state = world.advance();
        if step >= warm + 11 * frequency {
            tail.push(state.to_vec());
        }
        let q = world.quality();
        assert!(
            q[0] <= 2. && q[1] <= 1e-10 && q[2] <= 1e-10,
            "{n} {step} {q:?}"
        );
        for (x, y) in peaks.iter_mut().zip(q) {
            *x = x.max(y);
        }
    }
    assert_eq!(tail.len(), frequency + 1);
    let end = tail.pop().unwrap();
    let mut drift = [0.0_f64; 2];
    for f in &tail {
        for (x, y) in drift.iter_mut().zip(gap(f, &end)) {
            *x = x.max(y);
        }
    }
    let initial = prep.unwrap_or(0.);
    writeln!(
        w,
        "state,{amp},{n},{frequency},{initial},{:e},{:e},{:e},{:e},{:e}",
        peaks[0], peaks[1], peaks[2], drift[0], drift[1]
    )?;
    assert!(
        drift.into_iter().all(|v| v <= 1e-6),
        "{n} {amp} {initial} {drift:?}"
    );
    for k in 0..4 {
        assert!(end.iter().any(|x| x[k].abs() > 1e-10));
    }
    for (i, [u, v, b, p]) in end.iter().enumerate() {
        writeln!(
            w,
            "field,{amp},{n},{frequency},{initial},{i},{u:e},{v:e},{b:e},{p:e}"
        )?;
    }
    Ok(end)
}
fn main() -> io::Result<()> {
    let (amp, other) = match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [a] if a == "low" => (0.2, 0.6),
        [a] if a == "high" => (0.6, 0.2),
        _ => panic!("expected low or high"),
    };
    let mut w = io::BufWriter::new(io::stdout().lock());
    let mut states = vec![];
    for n in [4, 8, 16] {
        let cold = simulate(&mut w, n, 256, amp, None)?;
        let warm = simulate(&mut w, n, 256, amp, Some(other))?;
        let [u, p] = gap(&cold, &warm);
        writeln!(w, "history,{n},{u:e},{p:e}")?;
        states.push(cold);
    }
    let half = simulate(&mut w, 16, 512, amp, None)?;
    let [u, p] = gap(&states[2], &half);
    writeln!(w, "time,16,{u:e},{p:e}")?;
    let from8 = merge(&mut w, &states[1], 8, 4)?;
    let direct = merge(&mut w, &states[2], 16, 4)?;
    let to8 = merge(&mut w, &states[2], 16, 8)?;
    let twice = merge(&mut w, &to8, 8, 4)?;
    let [u, p] = gap(&twice, &direct);
    assert!(u <= 1e-12 && p <= 1e-12);
    writeln!(w, "path,{u:e},{p:e}")?;
    let initial = gap(&states[0], &from8);
    let refined = gap(&from8, &direct);
    let native = gap(&states[1], &to8);
    for k in 0..2 {
        let (a, b, c) = (initial[k], refined[k], native[k]);
        let order = if b > 0. && a > 0. {
            (a / b).log2().to_string()
        } else {
            String::from("NA")
        };
        writeln!(w, "space,{k},{a:e},{b:e},{c:e},{order}")?;
    }
    w.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn constant_and_alternating() {
        let mut f = vec![[1., 2., 3., 4.]; 64];
        assert_eq!(restrict(&f, 4, 2), vec![[1., 2., 3., 4.]; 8]);
        for (i, p) in f.iter_mut().enumerate() {
            p[3] = if i % 2 == 0 { 1. } else { -1. };
            p[1] = p[3];
        }
        assert!(restrict(&f, 4, 2).iter().all(|p| p[3] == 0. && p[1] == 0.));
    }
    #[test]
    fn normal_coordinate_and_wrong_face() {
        let f = (0..64)
            .map(|i| {
                [
                    (i % 4) as f64,
                    (i / 4 % 4) as f64,
                    (i / 16) as f64,
                    i as f64,
                ]
            })
            .collect();
        let mut g = restrict(&f, 4, 2);
        assert_eq!(g[0], [1., 1., 1., 10.5]);
        assert_eq!(g[1], [3., 1., 1., 12.5]);
        assert_eq!(g[7], [3., 3., 3., 52.5]);
        assert_eq!(consistency(&f, 4, &g, 2), 0.);
        g[0][2] = 0.;
        assert_eq!(consistency(&f, 4, &g, 2), 2.);
    }
    #[test]
    fn retains_velocity_across_switch() {
        let mut env = BoxFlow::new(4, 1. / 256., 0.6);
        for _ in 0..100 {
            env.advance();
        }
        let q = env.quality();
        env.retarget(0.2);
        assert!(q[0] > 0.);
        assert_eq!(q, env.quality());
    }
}
