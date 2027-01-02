//! Development interactions only. No predictions or assessment code are inputs.
use super::dynamics::{State, Vector, max_div_on, step_on};
use std::f64::consts::TAU;
type Wave = ([u32; 3], f64, f64);

fn force(x: Vector, l: Vector, terms: &[Wave]) -> Vector {
    let mut result = [0.; 3];
    for &(m, phase, amplitude) in terms {
        let k: Vector = std::array::from_fn(|a| TAU * f64::from(m[a]) / l[a]);
        let [u, v, w] = [k[0] * x[0] + phase, k[1] * x[1], k[2] * x[2]];
        result[0] += amplitude * k[0] * u.cos() * v.cos() * w.sin();
        result[1] -= amplitude * k[1] * u.sin() * v.sin() * w.sin();
        result[2] += amplitude * k[2] * u.sin() * v.cos() * w.cos();
    }
    result
}
fn position(n: usize, l: Vector, i: usize) -> Vector {
    std::array::from_fn(|a| l[a] * ((i / [1, n, n * n][a] % n) as f64 + 0.5) / n as f64)
}
fn initial(n: usize, l: Vector, i: usize) -> Vector {
    let x = position(n, l, i);
    let [u, v, w] = [
        (2. * TAU * x[0] / l[0] + 0.23).sin(),
        (TAU * x[1] / l[1] - 0.37).sin(),
        (3. * TAU * x[2] / l[2] + 0.41).sin(),
    ];
    [0.3 * v - 0.2 * w, 0.4 * u + 0.1 * w, -0.15 * u + 0.25 * v]
}
fn drive(n: usize, l: Vector, i: usize, terms: &[Wave]) -> Vector {
    let x = position(n, l, i);
    std::array::from_fn(|a| {
        let mut face = x;
        face[a] += 0.5 * l[a] / n as f64;
        force(face, l, terms)[a]
    })
}
fn quality(label: &str, n: usize, l: Vector, s: &State) -> bool {
    let peak = s
        .velocity
        .iter()
        .flatten()
        .map(|v| v.abs())
        .fold(0., f64::max);
    let mean = s.pressure.iter().sum::<f64>() / s.pressure.len() as f64;
    let div = max_div_on(n, &s.velocity, l);
    let residual = max_div_on(n, &s.acceleration, l);
    let finite = s
        .velocity
        .iter()
        .chain(&s.acceleration)
        .flatten()
        .chain(&s.pressure)
        .all(|x| x.is_finite());
    println!("quality,{n},{label},{peak:e},{mean:e},{div:e},{residual:e},{finite}");
    finite && peak <= 2. && mean.abs() <= 1e-10 && div <= 1e-10 && residual <= 1e-8
}
pub(super) fn collect(beta: bool) {
    let l = if beta {
        [2., 0.8, 0.625]
    } else {
        [1.5, 1., 2. / 3.]
    };
    let a = ([1, 2, 4], 0., 0.13);
    let b = ([2, 3, 1], 0., 0.09);
    let shifted = ([1, 2, 4], TAU / 3., 0.09);
    let equal = ([2, 2, 2], 0., 0.13);
    let modes: [(&str, &[Wave]); 4] = [
        ("equal", &[equal]),
        ("single", &[a]),
        ("separate", &[a, b]),
        ("shared", &[a, shifted]),
    ];
    println!("shape,{},{},{}", l[0], l[1], l[2]);
    let mut valid = true;
    for n in [12_usize, 16, 24] {
        let count = n.pow(3);
        let u: Vec<_> = (0..count).map(|i| initial(n, l, i)).collect();
        valid &= max_div_on(n, &u, l) <= 1e-10;
        let base = step_on(n, &u, &vec![[0.; 3]; count], l);
        valid &= quality("base", n, l, &base);
        for (name, terms) in modes {
            let load: Vec<_> = (0..count).map(|i| drive(n, l, i, terms)).collect();
            let result = step_on(n, &u, &load, l);
            valid &= quality(name, n, l, &result);
            for (i, v) in u.iter().enumerate() {
                let mut row = format!("field,{n},{name},{i}");
                for vec in [v, &base.velocity[i], &result.velocity[i]] {
                    for x in vec {
                        row.push_str(&format!(",{x:e}"));
                    }
                }
                println!("{row},{:e},{:e}", base.pressure[i], result.pressure[i]);
            }
        }
    }
    println!("quality_pass,{valid}");
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn force_axis_and_phase() {
        let wave = ([1, 2, 4], 0., 0.13);
        let l = [2., 0.8, 0.625];
        let x = [0., 0., l[2] / 16.];
        let v = force(x, l, &[wave]);
        assert!((v[0] - 0.13 * TAU / l[0]).abs() < 1e-13);
        assert_eq!(v[1], 0.);
        assert_eq!(v[2], 0.);
        let shifted = ([1, 2, 4], TAU / 3., 0.09);
        let both = force(x, l, &[wave, shifted]);
        assert!((both[0] - (0.13 - 0.045) * TAU / l[0]).abs() < 1e-13);
    }
    #[test]
    fn velocities_are_periodic_and_solenoidal() {
        let l = [1.5, 1., 2. / 3.];
        let u: Vec<_> = (0..12_usize.pow(3)).map(|j| initial(12, l, j)).collect();
        assert_eq!(max_div_on(12, &u, l), 0.);
        let a = ([1, 2, 4], 0., 0.13);
        let b = ([2, 3, 1], 0., 0.09);
        let f = force([0.11, 0.07, 0.02], l, &[a, b]);
        let g = force([0.11 + l[0], 0.07 + l[1], 0.02 + l[2]], l, &[a, b]);
        assert!(f.into_iter().zip(g).all(|(x, y)| (x - y).abs() < 1e-12));
    }
}
