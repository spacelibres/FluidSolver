//! Development diagnostics. Accepts only a split and two discrete cutoff exponents.
use fluid_simulation::{BoxFlow, Field, Point};
use std::io::{self, Write};

fn gap(a: &[Point], b: &[Point]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .flatten()
        .zip(b.iter().flatten())
        .map(|(x, y)| (x - y).abs())
        .fold(0., f64::max)
}
struct Trace {
    step: f64,
    delta: Vec<f64>,
    future: Vec<f64>,
}
fn envelope(v: &mut [f64]) {
    let mut peak = 0.0_f64;
    for d in v.iter_mut().rev() {
        peak = peak.max(*d);
        *d = peak;
    }
}
fn record(
    id: usize,
    n: usize,
    frequency: usize,
    amp: f64,
    out: &mut impl Write,
) -> io::Result<Trace> {
    let step = 1. / frequency as f64;
    let mut world = BoxFlow::new(n, step, amp);
    let mut fields: Vec<Field> = Vec::new();
    let mut quality = Vec::new();
    for _ in 0..12 * frequency {
        fields.push(world.advance().to_vec());
        let q = world.quality();
        assert!(q[0] <= 2. && q[1] <= 1e-10 && q[2] <= 1e-10, "{id} {q:?}");
        quality.push(q);
    }
    let end = fields.last().unwrap();
    for k in 0..4 {
        assert!(end.iter().any(|v| v[k].abs() > 1e-10));
    }
    let mut future: Vec<_> = fields.iter().map(|v| gap(v, end)).collect();
    envelope(&mut future);
    let tail = future[11 * frequency - 1];
    assert!(tail <= 1e-6, "unresolved tail {id} {tail}");
    let delta: Vec<_> = fields.windows(2).map(|v| gap(&v[0], &v[1])).collect();
    let mut peaks = [0.0_f64; 3];
    for (j, &[speed, div, mean]) in quality.iter().enumerate() {
        for (x, y) in peaks.iter_mut().zip([speed, div, mean]) {
            *x = x.max(y);
        }
        let d = if j == 0 {
            String::new()
        } else {
            format!("{:e}", delta[j - 1])
        };
        writeln!(
            out,
            "frame,{id},{},{d},{:e},{speed:e},{div:e},{mean:e}",
            j + 1,
            future[j]
        )?;
    }
    for (i, [x, y, z, p]) in end.iter().enumerate() {
        writeln!(out, "end,{id},{i},{x:e},{y:e},{z:e},{p:e}")?;
    }
    writeln!(
        out,
        "case,{id},{n},{frequency},{amp},{tail:e},{:e},{:e},{:e}",
        peaks[0], peaks[1], peaks[2]
    )?;
    Ok(Trace {
        step,
        delta,
        future,
    })
}

impl Trace {
    fn first(&self, rate: bool, power: i32) -> Option<(usize, f64)> {
        let cutoff = 10.0_f64.powi(power);
        let dt = if rate { self.step } else { 1. };
        let index = self.delta.iter().position(|d| *d / dt <= cutoff)?;
        Some((index + 2, self.future[index + 1]))
    }
}
fn select(traces: &[Trace], rate: bool) -> Option<i32> {
    (-8..=-1)
        .filter_map(|power| {
            let total = traces.iter().try_fold(0, |sum, t| {
                let (step, drift) = t.first(rate, power)?;
                (drift <= 1e-4).then_some(sum + step)
            })?;
            Some((total, power))
        })
        .min()
        .map(|(_, p)| p)
}
fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (cases, locked) = match args.as_slice() {
        [s] if s == "discover" => (vec![(6, 100, 0.2), (6, 100, 0.4), (6, 100, 0.6)], None),
        [s, a, b] if s == "develop" => {
            let pins = [a, b].map(|v| v.parse::<i32>().unwrap());
            assert!(pins.iter().all(|p| (-8..=-1).contains(p)));
            (
                vec![
                    (6, 400, 0.2),
                    (6, 400, 0.4),
                    (6, 400, 0.6),
                    (8, 200, 0.3),
                    (8, 200, 0.5),
                ],
                Some(pins),
            )
        }
        _ => panic!("expected discover or develop with two frozen exponents"),
    };
    let mut traces = Vec::new();
    for (id, (n, f, a)) in cases.into_iter().enumerate() {
        traces.push(record(id, n, f, a, &mut out)?);
    }
    let [a, b] = locked.unwrap_or_else(|| {
        [false, true].map(|rate| select(&traces, rate).expect("no admissible threshold"))
    });
    writeln!(out, "cutoffs,{a},{b}")?;
    for (id, t) in traces.iter().enumerate() {
        for (rate, power) in [(false, a), (true, b)] {
            let name = if rate { "rate" } else { "delta" };
            match t.first(rate, power) {
                Some((i, d)) => writeln!(
                    out,
                    "decision,{id},{name},{i},{},{d:e},{}",
                    i as f64 * t.step,
                    if d <= 1e-4 { "valid" } else { "early" }
                )?,
                None => writeln!(out, "decision,{id},{name},,,,abstain")?,
            }
        }
    }
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn future_excursion_invalidates_first_crossing() {
        let mut future = vec![1., 0., 0.1, 0.];
        envelope(&mut future);
        let t = Trace {
            step: 0.25,
            delta: vec![0., 0.1, 0.1],
            future,
        };
        assert_eq!(t.first(false, -4), Some((2, 0.1)));
        assert_eq!(select(&[t], true), None);
    }
    #[test]
    fn tie_and_abstention() {
        let t = Trace {
            step: 0.25,
            delta: vec![1e-3],
            future: vec![0.1, 0.],
        };
        assert!(t.first(true, -3).is_none());
        assert_eq!(select(&[t], true), Some(-2));
    }
}
