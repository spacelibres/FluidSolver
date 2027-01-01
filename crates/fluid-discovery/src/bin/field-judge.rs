//! 仅用于 D16 发现集的独立评分演练。每个槽位的含义由 48³ 固定序列指定。
#![forbid(unsafe_code)]
use std::{
    fs::File,
    io::{self, Read, Write},
};

const N: usize = 48;
const CELLS: usize = N * N * N;
const INPUT: usize = 12 + 32 * CELLS;
const LABEL: usize = 8 + 40 * CELLS;

fn check(ok: bool) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::other("rejected field"))
    }
}
fn read(mut r: impl Read, n: usize) -> io::Result<Vec<u8>> {
    let mut bytes = vec![0; n];
    r.read_exact(&mut bytes)?;
    check(r.read(&mut [0])? == 0)?;
    Ok(bytes)
}
fn value(data: &[u8], i: usize) -> f64 {
    f64::from_le_bytes(data[i * 8..i * 8 + 8].try_into().unwrap())
}

#[derive(Default)]
struct Total {
    sum: f64,
    correction: f64,
}
impl Total {
    fn add(&mut self, x: f64) {
        let y = x - self.correction;
        let t = self.sum + y;
        self.correction = (t - self.sum) - y;
        self.sum = t;
    }
}

fn score(field: &[u8], label: &[u8]) -> io::Result<[f64; 3]> {
    check(
        field.len() == INPUT
            && field.starts_with(b"FSMAC001")
            && field[8..12] == (N as u32).to_le_bytes(),
    )?;
    check(label.len() == LABEL && label.starts_with(b"FSD16R01"))?;
    let mac = |i, k| value(&field[12..], 4 * i + k);
    let reference = |i, k| value(&label[8..], 5 * i + k);
    let dp = |i| mac(i, 0) - reference(i, 1);
    let mut weight = Total::default();
    let mut mean = Total::default();
    let mut speed = Total::default();
    for i in 0..CELLS {
        let w = reference(i, 0);
        check(w.is_finite() && w > 0. && dp(i).is_finite())?;
        weight.add(w);
        mean.add(w * dp(i));
        for (k, stride) in [1, N, N * N].into_iter().enumerate() {
            let position = (i / stride) % N;
            let high = mac(i, k + 1);
            check(high.is_finite() && (position != N - 1 || high == 0.))?;
            let low = if position == 0 {
                0.
            } else {
                mac(i - stride, k + 1)
            };
            let gap = (high + low) * 0.5 - reference(i, k + 2);
            check(gap.is_finite())?;
            speed.add(w * gap * gap);
        }
    }
    let vol = weight.sum;
    check((vol - 1.).abs() <= 1e-12)?;
    let offset = mean.sum / vol;
    let mut pressure = Total::default();
    for i in 0..CELLS {
        pressure.add(reference(i, 0) * (dp(i) - offset).powi(2));
    }
    let result = [
        offset,
        (speed.sum / vol).sqrt(),
        (pressure.sum / vol).sqrt(),
    ];
    check(result.iter().all(|x| x.is_finite()))?;
    Ok(result)
}

fn main() -> io::Result<()> {
    check(std::env::args_os().len() == 1)?;
    let input = read(io::stdin().lock(), INPUT)?;
    let label = read(File::open("reference.bin")?, LABEL)?;
    let result = score(&input, &label)?;
    io::stdout().write_all(&result.map(f64::to_le_bytes).concat())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fields() -> (Vec<u8>, Vec<u8>) {
        let mut mac = b"FSMAC001".to_vec();
        mac.extend((N as u32).to_le_bytes());
        mac.resize(INPUT, 0);
        let mut label = b"FSD16R01".to_vec();
        for i in 0..CELLS {
            let weight = if i % 2 == 0 { 0.5 } else { 1.5 };
            for x in [
                weight / CELLS as f64,
                if i % 2 == 0 { 4. } else { 2. },
                3.,
                0.,
                4.,
            ] {
                label.extend(x.to_le_bytes());
            }
        }
        (mac, label)
    }
    #[test]
    fn weighted_gauge_and_shared_face() -> io::Result<()> {
        let (mut mac, label) = fields();
        let [m, u, p] = score(&mac, &label)?;
        assert!((m + 2.5).abs() < 1e-14 && (p * p - 0.75).abs() < 1e-14 && (u - 5.).abs() < 1e-14);
        mac[20..28].copy_from_slice(&2f64.to_le_bytes());
        let delta = score(&mac, &label)?[1].powi(2) - 25.;
        assert!((delta + 10. / CELLS as f64).abs() < 1e-13);
        Ok(())
    }
    #[test]
    fn invalid_vectors_and_lengths() {
        let (mut mac, mut label) = fields();
        assert!(read(&mac[..], INPUT - 1).is_err());
        assert!(score(&mac[1..], &label).is_err());
        assert!(score(&mac, &label[1..]).is_err());
        let wall = 20 + 32 * (N - 1);
        mac[wall..wall + 8].copy_from_slice(&1f64.to_le_bytes());
        assert!(score(&mac, &label).is_err());
        mac[wall..wall + 8].fill(0);
        mac[12..20].copy_from_slice(&f64::NAN.to_le_bytes());
        assert!(score(&mac, &label).is_err());
        mac[12..20].fill(0);
        label[8..16].copy_from_slice(&(-1f64).to_le_bytes());
        assert!(score(&mac, &label).is_err());
    }
}
