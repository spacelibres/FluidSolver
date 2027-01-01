//! 仅从无幽灵层的落盘场复算。下标从零开始，面坐标以法向左侧单元表示。
use super::{Sample, minima};
use std::{io, path::Path};

#[path = "mac/refinement.rs"]
pub(super) mod refinement;

type Index = [i32; 3];
struct Field {
    n: i32,
    cells: Vec<[f64; 4]>,
}

fn shift(mut pos: Index, k: usize, delta: i32) -> Index {
    pos[k] += delta;
    pos
}
fn bad() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "MAC 终态格式、边界或残差异常")
}

impl Field {
    fn parse(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() < 12 || &bytes[..8] != b"FSMAC001" {
            return Err(bad());
        }
        let n = i32::from_le_bytes(bytes[8..12].try_into().unwrap());
        if !matches!(n, 8 | 16 | 32 | 48 | 64) || bytes.len() != 12 + 32 * (n as usize).pow(3) {
            return Err(bad());
        }
        let mut cells = Vec::new();
        for row in bytes[12..].as_chunks::<32>().0 {
            let values = row.as_chunks::<8>().0;
            let cell: [f64; 4] = std::array::from_fn(|k| f64::from_le_bytes(values[k]));
            if cell.iter().any(|x| !x.is_finite()) {
                return Err(bad());
            }
            cells.push(cell);
        }
        Ok(Self { n, cells })
    }
    fn get(&self, [x, y, z]: Index) -> [f64; 4] {
        self.cells[(x + self.n * (y + self.n * z)) as usize]
    }
    fn face(&self, mut pos: Index, k: usize) -> f64 {
        if pos[k] < 0 || pos[k] == self.n - 1 {
            return 0.;
        }
        for a in 0..3 {
            if pos[a] < 0 || pos[a] >= self.n {
                let lid = a == 1 && k == 0 && pos[a] == self.n;
                pos[a] = pos[a].clamp(0, self.n - 1);
                return if lid { 2. } else { 0. } - self.get(pos)[k + 1];
            }
        }
        self.get(pos)[k + 1]
    }
    fn velocity(&self, x: Index, j: usize) -> f64 {
        (self.face(x, j) + self.face(shift(x, j, -1), j)) * 0.5
    }
    // 按物理空间六个有向面求和，黏性和输运逐面累加，不调用生成器。
    fn verify(&self) -> io::Result<[f64; 4]> {
        let n = f64::from(self.n);
        let (mut div, mut momentum, mut net, mut mean) = (0f64, 0f64, 0., 0.);
        for z in 0..self.n {
            for y in 0..self.n {
                for x in 0..self.n {
                    let pos = [x, y, z];
                    let v = self.get(pos);
                    mean += v[0] / n.powi(3);
                    let mut out = 0.;
                    for j in 0..3 {
                        if v[j + 1].abs() > 10. || (pos[j] == self.n - 1 && v[j + 1] != 0.) {
                            return Err(bad());
                        }
                        out += v[j + 1] - self.face(shift(pos, j, -1), j);
                        if pos[j] == self.n - 1 {
                            continue;
                        }
                        let mut residual = (v[0] - self.get(shift(pos, j, 1))[0]) * n;
                        for k in 0..3 {
                            for side in [-1, 1] {
                                let nbr = self.face(shift(pos, k, side), j);
                                let origin = shift(pos, k, side.min(0));
                                let normal = f64::from(side)
                                    * 0.5
                                    * (self.face(origin, k) + self.face(shift(origin, j, 1), k));
                                residual += 0.01 * n * n * (nbr - v[j + 1])
                                    - n * normal * (nbr + v[j + 1]) * 0.5;
                            }
                        }
                        if !residual.is_finite() {
                            return Err(bad());
                        }
                        momentum = momentum.max(residual.abs());
                    }
                    div = div.max(out.abs() * n);
                    net += out / (n * n);
                }
            }
        }
        if div > 1e-7
            || momentum > 1e-7
            || net.abs() > 1e-12
            || !mean.is_finite()
            || mean.abs() > 1e-12
        {
            return Err(bad());
        }
        Ok([div, momentum, net, mean])
    }
    fn pressure(&self, x: i32) -> f64 {
        let mid = self.n / 2;
        let mut sum = 0.;
        for i in [x - 1, x] {
            for j in [mid - 1, mid] {
                for k in [mid - 1, mid] {
                    sum += self.get([i, j, k])[0];
                }
            }
        }
        sum / 8.
    }
    fn profile(&self, j: usize) -> Vec<Sample> {
        let axis = 1 - j;
        let mid = self.n / 2;
        (0..self.n)
            .map(|i| {
                let interp = |weights: [f64; 4]| {
                    let mut s = 0.;
                    for (a, w) in weights.into_iter().enumerate() {
                        for (b, t) in weights.into_iter().enumerate() {
                            let mut pos = [0, 0, mid - 2 + b as i32];
                            pos[axis] = i;
                            pos[j] = mid - 2 + a as i32;
                            s += w * t * self.velocity(pos, j);
                        }
                    }
                    s
                };
                Sample {
                    coordinate: (f64::from(i) + 0.5) / f64::from(self.n),
                    linear: interp([0., 0.5, 0.5, 0.]),
                    cubic: interp([-1., 9., 9., -1.].map(|w| w / 16.)),
                }
            })
            .collect()
    }
}

fn load(path: &Path) -> io::Result<Field> {
    if path.metadata()?.len() > 12 + 32 * 64u64.pow(3) {
        return Err(bad());
    }
    Field::parse(&std::fs::read(path)?)
}

pub(super) fn read(path: &Path) -> io::Result<()> {
    let f = load(path)?;
    let [div, mom, net, mean] = f.verify()?;
    let n = f.n;
    let dp = f.pressure(3 * n / 4) - f.pressure(n / 4);
    let mut rows = Vec::new();
    for j in 0..2 {
        let line = f.profile(j);
        let [a, b] = minima(&line, |v| v.linear)?;
        let [c, d] = minima(&line, |v| v.cubic)?;
        for (method, (pos, value)) in ["linear", "linear_vertex", "cubic", "cubic_vertex"]
            .into_iter()
            .zip([a, b, c, d])
        {
            rows.push(format!(
                "{n},{j},{method},{pos},{value},{dp},{div},{mom},{net},{mean}"
            ));
        }
    }
    println!("n,component,method,position,value,dp,div,momentum,net,mean");
    for row in rows {
        println!("{row}")
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn affine_observations_and_corrupted_states() {
        let mut data = vec![0; 12 + 32 * 512];
        data[..8].copy_from_slice(b"FSMAC001");
        data[8..12].copy_from_slice(&8i32.to_le_bytes());
        assert!(Field::parse(&data[..data.len() - 1]).is_err());
        let mut f = Field::parse(&data).unwrap();
        assert!(f.verify().is_err()); // 零速度不能平衡顶盖黏性项
        for (i, v) in f.cells.iter_mut().enumerate() {
            let x = (i % 8) as f64;
            let y = ((i / 8) % 8) as f64;
            v[0] = x + 0.5;
            v[1] = x + 1. + 2. * y;
            v[2] = y + 1. + 2. * x;
        }
        assert_eq!(f.pressure(6) - f.pressure(2), 4.);
        for j in 0..2 {
            for (i, s) in f.profile(j).into_iter().enumerate() {
                assert_eq!(s.linear, 4. + 2. * i as f64);
                assert_eq!(s.cubic, s.linear);
            }
        }
        data[12..20].copy_from_slice(&f64::NAN.to_le_bytes());
        assert!(Field::parse(&data).is_err());
    }
}
