//! 本地诊断切片。坐标为 D01 存储量或 D02 数组索引。
use crate::invalid;
use std::{collections::BTreeSet, io};

#[derive(Clone, Copy, Debug)]
pub struct Reading {
    /// D01 的单元行号或 D02 单个通道内的 C 顺序偏移。
    pub index: usize,
    pub values: [f64; 4],
}
impl Reading {
    pub fn speed(self) -> f64 {
        let [u, v, w, _] = self.values;
        u.hypot(v).hypot(w)
    }
}
#[derive(Debug)]
pub struct Plane {
    pub xy: [Vec<f64>; 2],
    pub z: f64,
    pub row: usize,
    /// 先 x 后 y，展平下标 y*n + x。None 表示域外或被掩去。
    pub pixels: Vec<Option<Reading>>,
    pub sdf: Option<Vec<f32>>,
}

impl Plane {
    pub fn profile(&self) -> &[Option<Reading>] {
        let n = self.xy[0].len();
        &self.pixels[self.row * n..(self.row + 1) * n]
    }
}

#[derive(Debug)]
pub struct Stats {
    pub count: usize,
    pub distinct: usize,
    pub fraction: f64,
    pub mean_speed: f64,
    pub max_speed: f64,
}
pub(crate) fn stats(samples: impl Iterator<Item = Option<Reading>>) -> io::Result<Stats> {
    let mut seen = BTreeSet::new();
    let (mut n, mut count, mut sum, mut peak) = (0usize, 0usize, 0., 0_f64);
    for s in samples {
        n += 1;
        if let Some(r) = s {
            seen.insert(r.index);
            count += 1;
            let speed = r.speed();
            sum += speed;
            peak = peak.max(speed);
        }
    }
    if count == 0 || !sum.is_finite() {
        return Err(invalid("切片为空或速率非有限"));
    }
    Ok(Stats {
        count,
        distinct: seen.len(),
        fraction: count as f64 / n as f64,
        mean_speed: sum / count as f64,
        max_speed: peak,
    })
}

pub struct Section {
    pub group: usize,
    pub condition: String,
    pub plane: Plane,
    pub check: Check,
}
pub enum Check {
    Finer(Stats),
    Mirror {
        upper: Plane,
        unequal_mask: usize,
        paired: usize,
        rms: [f64; 5],
    },
}

impl Section {
    pub fn stats(&self) -> io::Result<Stats> {
        stats(self.plane.pixels.iter().copied())
    }
}
