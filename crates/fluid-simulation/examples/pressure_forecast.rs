//! Prospective table. No file input, simulator dependency or measured trajectory.
use std::f64::consts::PI;

fn unit_energy(length: [f64; 3], m: [u32; 3], n: u32) -> f64 {
    assert!(m.iter().all(|k| *k > 0 && *k < n.div_ceil(2)));
    assert!(length.iter().all(|x| x.is_finite() && *x > 0.));
    let q = m.map(|k| PI * f64::from(k) / f64::from(n));
    let w: [f64; 3] = std::array::from_fn(|i| (2. * f64::from(n) * q[i].sin() / length[i]).powi(2));
    let g = q.map(|x| x / x.sin());
    [(0, 1), (0, 2), (1, 2)]
        .into_iter()
        .map(|(i, j)| w[i] * w[j] * (g[i] - g[j]).powi(2))
        .sum::<f64>()
        / (24. * w.iter().sum::<f64>())
}

fn predict(length: [f64; 3], n: u32) -> [(&'static str, f64, f64); 4] {
    let mag = |m| unit_energy(length, m, n).sqrt();
    let equal = 0.13 * mag([2; 3]);
    let primary = mag([1, 2, 4]);
    let a = 0.13 * primary;
    let b = 0.09 * mag([2, 3, 1]);
    let c = 0.09 * primary;
    let distinct = a.hypot(b);
    let shared = (a * a + c * c + 2. * a * c * (2. * PI / 3.).cos()).sqrt();
    [
        ("equal", equal, equal),
        ("single", a, a),
        ("separate", distinct, distinct),
        ("shared", a.hypot(c), shared),
    ]
}
fn main() {
    println!("shape,n,input,zero,independent,phase");
    for (shape, length) in [("alpha", [1.5, 1., 2. / 3.]), ("beta", [2., 0.8, 0.625])] {
        for n in [12, 16, 24] {
            for (label, i, c) in predict(length, n) {
                assert!(i.is_finite() && c.is_finite());
                println!("{shape},{n},{label},0,{i:.17e},{c:.17e}");
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_checks() {
        for l in [[1.5, 1., 2. / 3.], [2., 0.8, 0.625]] {
            for n in [12, 16, 24] {
                let p = predict(l, n);
                assert_eq!(p[0].2, 0.);
                assert!(p[1].2 > 1e-10 && p[2].2 > p[1].2 && p[3].1 - p[3].2 > 1e-10);
                let ratio = p[3].2 / p[1].2;
                assert!((ratio.powi(2) - 133. / 169.).abs() < 1e-13);
                let a = unit_energy(l, [1, 2, 4], n);
                let b = unit_energy([l[2], l[0], l[1]], [4, 1, 2], n);
                assert!((a - b).abs() < 1e-13);
            }
        }
    }
    #[test]
    #[should_panic]
    fn excludes_two_cells_per_cycle() {
        unit_energy([1.; 3], [1, 2, 4], 8);
    }
}
