//! Cross shape and directional oscillations. Diagnostics follow all three updates.
use super::dynamics::{DT, Vector, max_div_on, slope, step_on};
use super::{EPS, measure};
use std::f64::consts::PI;
#[derive(Clone, Copy)]
struct BoxCase {
    n: usize,
    length: Vector,
    m: Vector,
}

impl BoxCase {
    fn angle(self, i: usize) -> Vector {
        let n = self.n;
        std::array::from_fn(|a| {
            (2. * PI * self.m[a]) * ((i / [1, n, n * n][a] % n) as f64 + 0.5) / n as f64
        })
    }
    fn apply(self, i: usize) -> Vector {
        let t = self.angle(i);
        std::array::from_fn(|a| {
            let mut face = t;
            let k = 2. * PI * self.m[a] / self.length[a];
            face[a] += PI * self.m[a] / self.n as f64;
            let [x, y, z] = face;
            0.17 * k
                * match a {
                    0 => x.cos() * y.cos() * z.sin(),
                    1 => -x.sin() * y.sin() * z.sin(),
                    _ => x.sin() * y.cos() * z.cos(),
                }
        })
    }
    fn reference(self, i: usize, w: Vector, attenuation: Vector) -> f64 {
        let c = self.angle(i).map(f64::cos);
        [(0, 1, 0.12), (1, 2, 0.025), (0, 2, 0.03)]
            .into_iter()
            .map(|(i, j, p)| {
                p * c[i] * c[j] * attenuation[i] * attenuation[j] * 2. * w[i] * w[j]
                    / (w[i] * w[i] + w[j] * w[j])
            })
            .sum()
    }
}
fn mixture(w: Vector, g: Vector) -> f64 {
    let weights = w.map(|v| v * v);
    weights.into_iter().zip(g).map(|(k, x)| k * x).sum::<f64>() / weights.iter().sum::<f64>()
}
fn run(c: BoxCase, label: &str) -> (f64, bool, bool) {
    let BoxCase { n, length, m } = c;
    let count = n.pow(3);
    let mut u = Vec::with_capacity(count);
    let mut phi = Vec::with_capacity(count);
    for i in 0..count {
        let angles = c.angle(i);
        let [x, y, z] = angles.map(f64::sin);
        u.push([0.3 * y - 0.2 * z, 0.4 * x + 0.1 * z, -0.15 * x + 0.25 * y]);
        phi.push(0.17 * x * angles[1].cos() * z);
    }
    let grad: Vec<Vector> = (0..count)
        .map(|i| std::array::from_fn(|a| slope(n, &phi, i, a) / length[a]))
        .collect();
    let body: Vec<_> = (0..count).map(|i| c.apply(i)).collect();
    let base = step_on(n, &u, &vec![[0.; 3]; count], length);
    let forced = step_on(n, &u, &body, length);
    let exact = step_on(n, &u, &grad, length);
    let mut pass = max_div_on(n, &u, length) <= EPS;
    for (name, s) in [("base", &base), ("body", &forced), ("face", &exact)] {
        let mean = s.pressure.iter().sum::<f64>() / count as f64;
        let speed = s
            .velocity
            .iter()
            .flatten()
            .map(|x| x.abs())
            .fold(0., f64::max);
        let div = max_div_on(n, &s.velocity, length);
        let acc = max_div_on(n, &s.acceleration, length);
        println!("quality,{label},{n},{name},{speed:e},{mean:e},{div:e},{acc:e}");
        pass &= s
            .velocity
            .iter()
            .chain(&s.acceleration)
            .flatten()
            .all(|v| v.is_finite())
            && speed <= 2.
            && mean.abs() <= EPS
            && div <= EPS
            && acc <= 1e-8;
    }

    let q = m.map(|v| PI * v / n as f64);
    let w = std::array::from_fn(|a| 2. * n as f64 * q[a].sin() / length[a]);
    let k = std::array::from_fn(|a| 2. * PI * m[a] / length[a]);
    let g = q.map(|t| t / t.sin());
    let mix = mixture(w, g);
    let mut largest = [0.0_f64; 3];
    let mut change = [0.0_f64; 2];
    let mut mismatch = [0.0_f64; 2];
    let mut ss = 0.;
    let mut db = Vec::with_capacity(count);
    let mut reference = Vec::with_capacity(count);
    for (i, v) in u.iter().enumerate() {
        let mut row = format!("field,{label},{n},{i}");
        for vec in [
            v,
            &base.velocity[i],
            &forced.velocity[i],
            &exact.velocity[i],
        ] {
            for x in vec {
                row.push_str(&format!(",{x:e}"));
            }
        }
        let (p, b, e) = (base.pressure[i], forced.pressure[i], exact.pressure[i]);
        println!("{row},{p:e},{b:e},{e:e}");
        db.push(b - p);
        reference.push(c.reference(i, k, [1.; 3]));
        for (j, d) in [
            p - c.reference(i, w, q.map(f64::cos)),
            b - p - mix * phi[i],
            e - p - phi[i],
        ]
        .into_iter()
        .enumerate()
        {
            assert!(d.is_finite());
            largest[j] = largest[j].max(d.abs());
        }
        for (a, factor) in g.iter().enumerate() {
            let predicted = (factor - mix) * grad[i][a];
            for (j, (s, target)) in [(&forced, predicted), (&exact, 0.)].into_iter().enumerate() {
                let found = (s.velocity[i][a] - base.velocity[i][a]) / DT;
                change[j] = change[j].max(found.abs());
                mismatch[j] = mismatch[j].max((found - target).abs());
                if j == 0 {
                    ss += found * found;
                }
            }
        }
    }
    let rms = (ss / (3 * count) as f64).sqrt();
    let p_rel = measure(&base.pressure, &reference, 1.)[2];
    let d_rel = measure(&db, &phi, 1.)[2];
    let [a, b, d] = largest;
    let [x, y] = change;
    let [err, zero] = mismatch;
    println!("pressure,{label},{n},{mix:e},{p_rel:e},{d_rel:e},{a:e},{b:e},{d:e}");
    println!("response,{label},{n},{x:e},{y:e},{rms:e},{err:e},{zero:e}");
    pass &= largest.iter().all(|v| *v <= EPS)
        && mismatch.iter().all(|v| *v <= 1e-9)
        && y <= 1e-9
        && (x > 1e-9) == (label == "mixed");
    (rms, pass, n != 32 || (p_rel <= 0.05 && d_rel <= 0.05))
}
pub(super) fn experiment(stretch: bool) {
    let length = if stretch { [0.5, 1., 2.] } else { [1.; 3] };
    let (mut predicted, mut accuracy) = (true, true);
    println!("shape,{},{},{}", length[0], length[1], length[2]);
    for (label, m) in [("equal", [1.; 3]), ("mixed", [1., 2., 3.])] {
        let mut previous = None;
        for n in [8, 16, 32] {
            let (r, pass, ok) = run(BoxCase { n, length, m }, label);
            predicted &= pass;
            accuracy &= ok;
            if label == "mixed" {
                if let Some(old) = previous {
                    let order = f64::log2(old / r);
                    println!("order,{label},{n},{order:e}");
                    predicted &= old > r && (n != 32 || (1.5..=2.5).contains(&order));
                }
                previous = Some(r);
            }
        }
    }
    println!("decision,{predicted},{accuracy}");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mix_respects_weight_and_permutation() {
        let a = mixture([1., 2., 3.], [1., 2., 3.]);
        assert_eq!(a, 36. / 14.);
        assert_eq!(a, mixture([3., 1., 2.], [3., 1., 2.]));
        assert_eq!(mixture([1., 2., 3.], [4.; 3]), 4.);
    }
    #[test]
    fn potential_on_unequal_box() {
        let lengths = [0.5, 1., 2.];
        let mut p = vec![0.; 64];
        p[2] = 0.5;
        p[51] = -0.5;
        let f: Vec<_> = (0..64)
            .map(|i| std::array::from_fn(|a| slope(4, &p, i, a) / lengths[a]))
            .collect();
        let s = step_on(4, &[[0.; 3]; 64], &f, lengths);
        assert!(
            s.pressure
                .iter()
                .zip(p)
                .all(|(x, y)| (x - y).abs() <= 1e-12)
        );
        assert!(s.acceleration.iter().flatten().all(|x| x.abs() <= 1e-12));
    }
}
