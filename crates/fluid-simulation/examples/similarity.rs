//! Counterfactual probes with a frozen local cutoff. No field files as inputs.
use fluid_simulation::{Field, ScaledBox};
const CUT: f64 = 1e-4;
const STEPS: usize = 1800;

#[derive(Clone, Copy, Debug)]
enum Drive {
    Constant,
    Switch,
    Pause,
}
impl Drive {
    fn amplitude(self, step: usize) -> f64 {
        match self {
            Self::Switch if step > 500 => 0.6,
            Self::Pause if (101..=600).contains(&step) => 0.,
            _ => 0.4,
        }
    }
    fn last_change(self) -> usize {
        (2..=STEPS)
            .rev()
            .find(|&t| self.amplitude(t) != self.amplitude(t - 1))
            .unwrap_or(1)
    }
}
fn gap(a: &Field, b: &Field, s: f64) -> f64 {
    assert_eq!(a.len(), b.len());
    let mut m = 0.0_f64;
    for (x, y) in a.iter().zip(b) {
        for k in 0..4 {
            m = m.max((x[k] - y[k]).abs() / if k == 3 { s * s } else { s });
        }
    }
    m
}
fn run(d: Drive, s: f64) -> Vec<Field> {
    let mut env = ScaledBox::new(s);
    let mut peaks = [0.0_f64; 3];
    let fields: Vec<_> = (1..=STEPS)
        .map(|t| {
            let f = env.advance(d.amplitude(t)).to_vec();
            for (a, b) in peaks.iter_mut().zip(env.quality()) {
                *a = a.max(b);
            }
            f
        })
        .collect();
    assert!(peaks[0] <= 2. && peaks[1] <= 1e-10 && peaks[2] <= 1e-10);
    let end = fields.last().unwrap();
    for k in 0..4 {
        assert!(end.iter().any(|v| v[k].abs() > 1e-10));
    }
    let tail = |scale| {
        fields[STEPS - 101..]
            .iter()
            .map(|f| gap(f, end, scale))
            .fold(0., f64::max)
    };
    let (e, r) = (tail(1.), tail(s));
    assert!(e <= 1e-6 && r <= 1e-6);
    println!(
        "quality,{d:?},{s},{:e},{:e},{:e},{e:e},{r:e}",
        peaks[0], peaks[1], peaks[2]
    );
    fields
}
fn matches(reference: &[Field], scaled: &[Field], s: f64) -> f64 {
    let mut peak = 0.0_f64;
    assert_eq!(reference.len(), scaled.len());
    for (a, b) in reference.iter().zip(scaled) {
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b) {
            for k in 0..4 {
                let q = if k == 3 { s * s } else { s };
                peak = peak.max((x[k] - y[k] / q).abs());
            }
        }
    }
    peak
}
fn crossings(f: &[Field], d: Drive, s: f64) -> [Option<usize>; 3] {
    let mut first = [None; 3];
    let last = d.last_change();
    for (j, pair) in f.windows(2).enumerate() {
        let step = j + 2;
        let absolute = gap(&pair[0], &pair[1], 1.) / (0.01 / s);
        let scaled = gap(&pair[0], &pair[1], s) / 0.01;
        if absolute <= CUT {
            first[0].get_or_insert(step);
        }
        if scaled <= CUT {
            first[1].get_or_insert(step);
            if step > last {
                first[2].get_or_insert(step);
            }
        }
    }
    first
}
fn report(f: &[Field], d: Drive, s: f64) {
    let end = f.last().unwrap();
    for (j, trigger) in crossings(f, d, s).into_iter().enumerate() {
        let m = j + 1;
        if let Some(i) = trigger {
            let error = |unit| {
                f[i - 1..]
                    .iter()
                    .map(|state| gap(state, end, unit))
                    .fold(0., f64::max)
            };
            let (e, n) = (error(1.), error(s));
            println!(
                "decision,{d:?},{s},{m},{i},{e:e},{n:e},{},{}",
                e <= CUT,
                n <= CUT
            );
        } else {
            println!("decision,{d:?},{s},{m},abstain");
        }
    }
}
fn main() {
    let constant = run(Drive::Constant, 1.);
    for drive in [Drive::Constant, Drive::Switch, Drive::Pause] {
        let base = match drive {
            Drive::Constant => None,
            _ => Some(run(drive, 1.)),
        };
        let reference = base.as_ref().unwrap_or(&constant);
        if let Some(f) = &base {
            let t = match drive {
                Drive::Switch => 500,
                Drive::Pause => 100,
                _ => unreachable!(),
            };
            assert_eq!(constant[..t], f[..t]);
            assert!(gap(&constant[t], &f[t], 1.) > 1e-6);
        }
        report(reference, drive, 1.);
        for s in [0.25, 0.5, 2., 4.] {
            let f = run(drive, s);
            let peak = matches(reference, &f, s);
            assert!(peak <= 1e-10);
            println!("pair,{drive:?},{s},{peak:e}");
            report(&f, drive, s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pressure_has_two_scale_factors() {
        let a = vec![[1., 2., 3., 4.]];
        let b = vec![[2., 4., 6., 16.]];
        assert_eq!(matches(&[a.clone()], &[b], 2.), 0.);
        assert_eq!(gap(&a, &vec![[1., 2., 3., 0.]], 2.), 1.);
    }
    #[test]
    fn ignore_first_frame_after_switch() {
        let f = vec![vec![[0.; 4]]; STEPS];
        assert_eq!(
            crossings(&f, Drive::Switch, 1.),
            [Some(2), Some(2), Some(502)]
        );
        assert_eq!(crossings(&f, Drive::Pause, 1.)[2], Some(602));
        assert_eq!(crossings(&f[..601], Drive::Pause, 1.)[2], None);
    }
    #[test]
    #[should_panic]
    fn reject_bad_amplitude() {
        ScaledBox::new(1.).advance(f64::NAN);
    }
}
