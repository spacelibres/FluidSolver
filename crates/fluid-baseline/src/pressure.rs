//! Periodic cell constraint. For angle θ=2πki/n, columns cos θ+sin θ
//! are orthogonal with squared norm n. A periodic second difference
//! multiplies a column by -4 sin²(πk/n). The zero mode fixes the gauge.
use std::f64::consts::PI;
pub(super) struct Pressure {
    n: usize,
    table: Vec<f64>,
    factor: Vec<f64>,
    tmp: Vec<f64>,
}

impl Pressure {
    pub fn new(n: usize) -> Self {
        let size = n * n * n;
        let table = (0..n * n)
            .map(|i| {
                let (s, c) = (2. * PI * ((i / n) * (i % n)) as f64 / n as f64).sin_cos();
                s + c
            })
            .collect();
        let eigen = |k: usize| -4. * (n as f64 * (PI * k as f64 / n as f64).sin()).powi(2);
        let factor = (0..size)
            .map(|i| {
                if i == 0 {
                    0.
                } else {
                    1. / (size as f64 * (eigen(i % n) + eigen(i / n % n) + eigen(i / n / n)))
                }
            })
            .collect();
        Self {
            n,
            table,
            factor,
            tmp: vec![0.; size],
        }
    }
    pub fn solve(&mut self, data: &mut [f64]) {
        let n = self.n;
        // Move the transformed axis to the end. After three passes axes are restored.
        let project = |src: &[f64], dst: &mut [f64]| {
            for (basis, block) in self.table.chunks_exact(n).zip(dst.chunks_exact_mut(n * n)) {
                for (row, value) in src.chunks_exact(n).zip(block) {
                    *value = basis.iter().zip(row).map(|(x, y)| x * y).sum();
                }
            }
        };
        project(data, &mut self.tmp);
        project(&self.tmp, data);
        project(data, &mut self.tmp);
        for (x, f) in self.tmp.iter_mut().zip(&self.factor) {
            *x *= f;
        }
        project(&self.tmp, data);
        project(data, &mut self.tmp);
        project(&self.tmp, data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inverts_nonconstant_pressure_with_fixed_mean() {
        for n in [4usize, 8, 16] {
            let mut data: Vec<_> = (0..n.pow(3))
                .map(|i| ((i * 31 + 17) % 47) as f64 - 22.)
                .collect();
            let target = data.clone();
            let mean = target.iter().sum::<f64>() / target.len() as f64;
            Pressure::new(n).solve(&mut data);
            assert!(data.iter().sum::<f64>().abs() / (data.len() as f64) < 1e-12);
            for (i, x) in data.iter().enumerate() {
                let mut lap = 0.;
                for stride in [1, n, n * n] {
                    let base = i - i / stride % n * stride;
                    let adj = |shift: usize| data[base + (i / stride + shift) % n * stride];
                    lap += adj(1) + adj(n - 1) - 2. * x;
                }
                assert!((lap * (n * n) as f64 - (target[i] - mean)).abs() < 1e-10);
            }
        }
    }
}
