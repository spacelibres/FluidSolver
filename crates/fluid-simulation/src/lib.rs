//! Closed periodic fluid environment. No file, network or policy inputs.
use std::f64::consts::TAU;
pub type Point = [f64; 4]; // three positive-face velocities, cell pressure
pub type Field = Vec<Point>;

pub struct BoxFlow {
    n: usize,
    dt: f64,
    plus: Vec<[usize; 3]>,
    minus: Vec<[usize; 3]>,
    drive: Vec<[f64; 3]>,
    nu: f64,
    gain: f64,
    basis: Vec<Vec<f64>>,
    inverse: Vec<f64>,
    state: Field,
}

fn neighbor(i: usize, n: usize, a: usize, step: usize) -> usize {
    let s = [1, n, n * n][a];
    let q = i / s % n;
    i - q * s + (q + step) % n * s
}

impl BoxFlow {
    pub fn new(n: usize, dt: f64, amplitude: f64) -> Self {
        assert!((4..=16).contains(&n) && (0.0..=1.0).contains(&amplitude));
        assert!(dt > 0.0 && dt <= 0.01);
        let count = n.pow(3);
        let plus = (0..count)
            .map(|i| [0, 1, 2].map(|a| neighbor(i, n, a, 1)))
            .collect();
        let minus = (0..count)
            .map(|i| [0, 1, 2].map(|a| neighbor(i, n, a, n - 1)))
            .collect();
        let h = 1.0 / n as f64;
        let drive = (0..count)
            .map(|i| {
                [n, n * n, 1].map(|stride| {
                    let q = i / stride % n;
                    amplitude * (TAU * (q as f64 + 0.5) * h).sin()
                })
            })
            .collect();
        let basis = (0..n)
            .map(|k| {
                let scale = if k == 0 || 2 * k == n {
                    h.sqrt()
                } else {
                    (2.0 * h).sqrt()
                };
                (0..n)
                    .map(|x| {
                        let angle = TAU * (k * x) as f64 * h;
                        scale * if 2 * k <= n { angle.cos() } else { angle.sin() }
                    })
                    .collect()
            })
            .collect();
        let inverse = (0..count)
            .map(|i| {
                if i == 0 {
                    return 0.;
                }
                let sum: f64 = [1, n, n * n]
                    .iter()
                    .map(|s| (0.5 * TAU * (i / s % n) as f64 * h).sin().powi(2))
                    .sum();
                -h * h / (4. * sum)
            })
            .collect();
        Self {
            n,
            dt,
            plus,
            minus,
            drive,
            nu: 0.05,
            gain: 1.,
            basis,
            inverse,
            state: vec![[0.; 4]; count],
        }
    }

    fn pressure(&self, mut data: Vec<f64>) -> Vec<f64> {
        let mut buf = vec![0.; data.len()];
        for reverse in [false, true] {
            for stride in [1, self.n, self.n * self.n] {
                for (i, out) in buf.iter_mut().enumerate() {
                    let row = i / stride % self.n;
                    let offset = i - row * stride;
                    *out = (0..self.n)
                        .map(|k| {
                            let w = if reverse {
                                self.basis[k][row]
                            } else {
                                self.basis[row][k]
                            };
                            w * data[offset + stride * k]
                        })
                        .sum();
                }
                std::mem::swap(&mut data, &mut buf);
            }
            if !reverse {
                for (v, w) in data.iter_mut().zip(&self.inverse) {
                    *v *= w;
                }
            }
        }
        data
    }

    fn acceleration(&self) -> Vec<[f64; 3]> {
        let s = self.n as f64;
        let mut change = self.drive.clone();
        for v in &mut change {
            for f in v {
                *f *= self.gain;
            }
        }
        for (i, u) in self.state.iter().enumerate() {
            for (a, &ia) in self.plus[i].iter().enumerate() {
                for (b, &j) in self.plus[i].iter().enumerate() {
                    let flux = 0.25 * (u[b] + self.state[ia][b]) * (u[a] + self.state[j][a])
                        - self.nu * s * (self.state[j][a] - u[a]);
                    change[i][a] -= s * flux;
                    change[j][a] += s * flux;
                }
            }
        }
        change
    }

    pub fn advance(&mut self) -> &[Point] {
        let mut r = self.acceleration();
        let s = self.n as f64;
        for (v, u) in r.iter_mut().zip(&self.state) {
            for a in 0..3 {
                v[a] += u[a] / self.dt;
            }
        }
        let div = (0..r.len())
            .map(|i| {
                s * (0..3)
                    .map(|a| r[i][a] - r[self.minus[i][a]][a])
                    .sum::<f64>()
            })
            .collect();
        let p = self.pressure(div);
        for (i, u) in self.state.iter_mut().enumerate() {
            for a in 0..3 {
                u[a] = self.dt * (r[i][a] - s * (p[self.plus[i][a]] - p[i]));
            }
            u[3] = p[i];
        }
        &self.state
    }

    pub fn quality(&self) -> [f64; 3] {
        let mut sums = [0.; 4];
        let mut speed = 0.0_f64;
        let mut divergence = 0.0_f64;
        for (i, u) in self.state.iter().enumerate() {
            let mut net = 0.;
            for (a, &v) in u.iter().enumerate() {
                assert!(v.is_finite());
                sums[a] += v;
                if a < 3 {
                    speed = speed.max(v.abs());
                    net += v - self.state[self.minus[i][a]][a];
                }
            }
            divergence = divergence.max(net.abs() * self.n as f64);
        }
        let mean = sums.into_iter().map(f64::abs).fold(0., f64::max) / self.state.len() as f64;
        [speed, divergence, mean]
    }
}

/// Matched physical intervention on the fixed six-cell-per-axis box.
/// The input to advance is the *current* drive, never a future field.
pub struct ScaledBox {
    flow: BoxFlow,
    scale: f64,
}
impl ScaledBox {
    pub fn new(scale: f64) -> Self {
        assert!([0.25, 0.5, 0.75, 1., 1.5, 2., 3., 4.].contains(&scale));
        let mut flow = BoxFlow::new(6, 0.01, 1.);
        flow.dt /= scale;
        flow.nu *= scale;
        Self { flow, scale }
    }
    pub fn advance(&mut self, amplitude: f64) -> &[Point] {
        assert!((0.0..=0.6).contains(&amplitude));
        self.flow.gain = self.scale * self.scale * amplitude;
        self.flow.advance()
    }
    pub fn quality(&self) -> [f64; 3] {
        self.flow.quality()
    }
}

/// Reassign only the periodic forcing, keeping the state and the clock.
impl BoxFlow {
    pub fn retarget(&mut self, amplitude: f64) {
        self.drive = Self::new(self.n, self.dt, amplitude).drive;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn zero_drive_and_disturbed_face() {
        let mut env = BoxFlow::new(6, 0.01, 0.);
        assert!(env.advance().iter().all(|p| *p == [0.; 4]));
        env.state[0][0] = 0.25;
        assert_eq!(env.quality()[1], 1.5);
        env.advance();
        assert!(env.quality()[1] < 1e-12);
    }
    #[test]
    fn pressure_recovers_arbitrary_mean_free_field() {
        for n in [5, 6, 8] {
            let env = BoxFlow::new(n, 0.01, 0.);
            let mut p: Vec<_> = (0..n * n * n)
                .map(|i| ((37 * i + 13) % 53) as f64)
                .collect();
            let mean = p.iter().sum::<f64>() / p.len() as f64;
            for v in &mut p {
                *v -= mean;
            }
            // Independently enumerate neighbors with wrapped coordinates.
            let mut rhs = vec![];
            for z in 0..n {
                for y in 0..n {
                    for x in 0..n {
                        let get = |i, j, k| p[(i % n) + n * ((j % n) + n * (k % n))];
                        rhs.push(
                            (get(x + 1, y, z)
                                + get(x + n - 1, y, z)
                                + get(x, y + 1, z)
                                + get(x, y + n - 1, z)
                                + get(x, y, z + 1)
                                + get(x, y, z + n - 1)
                                - 6. * get(x, y, z))
                                * (n * n) as f64,
                        );
                    }
                }
            }
            for (a, b) in env.pressure(rhs).iter().zip(p) {
                assert!((a - b).abs() < 1e-11);
            }
        }
    }
    #[test]
    fn paired_flux_and_pressure_response() {
        let mut env = BoxFlow::new(6, 0.01, 0.4);
        for _ in 0..10 {
            env.advance();
        }
        for a in 0..3 {
            let net: f64 = env.acceleration().iter().map(|r| r[a]).sum();
            assert!(net.abs() < 1e-11);
        }
        assert!(env.state.iter().any(|v| v[3].abs() > 1e-10));
    }
}
