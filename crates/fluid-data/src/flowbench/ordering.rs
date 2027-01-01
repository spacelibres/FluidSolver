//! 只比较索引差值的相对抵消，不附加物理尺度。
use super::Fields;

pub struct Score {
    /// 分派给 A、B、C 的 Y 通道编号。
    pub channels: [usize; 3],
    /// 后两项的相对正负号。
    pub signs: [i8; 2],
    /// 步幅 1 和 2。分母为零时不排序。
    pub ratio: [Option<f64>; 2],
}

const SIGNS: [[i8; 2]; 4] = [[1, 1], [1, -1], [-1, 1], [-1, -1]];

#[derive(Clone, Default)]
struct Norms {
    energy: f64,
    residual: [f64; 4],
}

impl Norms {
    fn add(&mut self, a: f64, b: f64, c: f64) {
        self.energy += a * a + b * b + c * c;
        // 直接累加残差平方，避免相近的大范数相减。
        for (sum, v) in self
            .residual
            .iter_mut()
            .zip([a + b + c, a + b - c, a - b + c, a - b - c])
        {
            *sum += v * v;
        }
    }
    fn ratio(&self, k: usize) -> Option<f64> {
        (self.energy > 0.).then(|| (self.residual[k] / self.energy).sqrt())
    }
}

pub(super) fn compare(f: &Fields, n: usize) -> (usize, Vec<Score>) {
    let mut choices = Vec::with_capacity(24);
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                if a != b && b != c && a != c {
                    choices.push(([a, b, c], [Norms::default(), Norms::default()]));
                }
            }
        }
    }
    let steps = [n * n, n, 1];
    let mut centers = 0;
    for a in 2..n - 2 {
        for b in 2..n - 2 {
            for c in 2..n - 2 {
                let p = (a * n + b) * n + c;
                let mask = &f[0];
                if mask[p] <= 0.
                    || steps.iter().any(|&s| {
                        mask[p - s] <= 0.
                            || mask[p + s] <= 0.
                            || mask[p - 2 * s] <= 0.
                            || mask[p + 2 * s] <= 0.
                    })
                {
                    continue;
                }
                centers += 1;
                for h in [1, 2] {
                    let delta = steps.map(|s| {
                        [2, 3, 4, 5]
                            .map(|i| f64::from(f[i][p + h * s]) - f64::from(f[i][p - h * s]))
                    });
                    for (axes, norms) in &mut choices {
                        let [i, j, k] = *axes;
                        norms[h - 1].add(delta[0][i], delta[1][j], delta[2][k]);
                    }
                }
            }
        }
    }
    let mut out = Vec::with_capacity(96);
    for (channels, norms) in choices {
        for (k, signs) in SIGNS.into_iter().enumerate() {
            out.push(Score {
                channels,
                signs,
                ratio: [norms[0].ratio(k), norms[1].ratio(k)],
            });
        }
    }
    (centers, out)
}
