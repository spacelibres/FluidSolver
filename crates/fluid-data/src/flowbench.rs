//! FlowBench 3D 发现样本，保留 C 顺序和原始通道编号。
//! 仅适用于指定的两个已知前缀，不推断物理通道或单位。
use crate::invalid;
use flate2::read::DeflateDecoder;
use sha2::{Digest, Sha256};
use std::io::{self, Cursor, Read};

pub mod columns;
mod ordering;
pub mod rays;
pub mod scale;
mod sections;
pub mod support;
pub use ordering::Score;
pub use sections::sections;
#[cfg(test)]
mod tests;

const ROOT: &str = "datasets/flowbench/937c672";
const N: usize = 128;
#[derive(Clone, Copy)]
enum Coverage {
    Original,
    FirstGroup,
}

impl Coverage {
    fn count(self) -> usize {
        match self {
            Self::Original => 8,
            Self::FirstGroup => 10,
        }
    }
}
type Decoder = DeflateDecoder<Cursor<Vec<u8>>>;
type Fields = [Vec<f32>; 6];

fn check_prefix(bytes: &[u8], length: usize, expected: &str) -> io::Result<()> {
    if bytes.len() != length || format!("{:x}", Sha256::digest(bytes)) != expected {
        return Err(invalid("D02 前缀长度或 SHA-256 不符"));
    }
    Ok(())
}

// 精确匹配此发布版的 NPY 1.0 头，包括 16 字节对齐填充和末尾换行。
fn npy_header(channels: usize) -> [u8; 128] {
    let mut h = [b' '; 128];
    h[..10].copy_from_slice(b"\x93NUMPY\x01\x00\x76\x00");
    let shape = format!(
        "{{'descr': '<f4', 'fortran_order': False, 'shape': (1000, {channels}, 128, 128, 128), }}"
    );
    h[10..10 + shape.len()].copy_from_slice(shape.as_bytes());
    h[127] = b'\n';
    h
}
fn check_header(h: &[u8; 128], channels: usize) -> io::Result<()> {
    if *h != npy_header(channels) {
        return Err(invalid("D02 数组格式、形状或顺序与登记不符"));
    }
    Ok(())
}

fn open_prefix(
    root: &std::path::Path,
    name: &str,
    channels: usize,
    length: usize,
    sha: &str,
    coverage: Coverage,
) -> io::Result<Decoder> {
    let file = std::fs::File::open(root.join(format!("ranges/{name}.combined.bin")))?;
    let (extra, digest) = match (coverage, name) {
        (Coverage::Original, _) => (0, ""),
        (Coverage::FirstGroup, "x") => (
            16 << 20,
            "e732b9672c91a0dda65d9e3e1dcac377e98863a038a4c4ad7e741c7ffe84d649",
        ),
        (Coverage::FirstGroup, "y") => (
            48 << 20,
            "2e82dc52f8992dd2efd4d91c3dc2bc71a05977eec76a2ba6dae6fceef1ff3c2f",
        ),
        _ => return Err(invalid("未知前缀")),
    };
    let mut raw = Vec::with_capacity(length + extra + 1);
    file.take((length + 1) as u64).read_to_end(&mut raw)?;
    check_prefix(&raw, length, sha)?;
    if extra != 0 {
        let suffix = std::fs::File::open(root.join(format!("ranges/{name}.part9-10.bin")))?;
        suffix.take((extra + 1) as u64).read_to_end(&mut raw)?;
        check_prefix(&raw[length..], extra, digest)?;
    }
    // 首成员 data.npy，文件名 8 字节，ZIP64 附加数据 20 字节。
    if &raw[..4] != b"PK\x03\x04"
        || raw[6..10] != [0, 0, 8, 0]
        || raw[26..30] != [8, 0, 20, 0]
        || &raw[30..38] != b"data.npy"
    {
        return Err(invalid("D02 首个归档成员不符"));
    }
    let mut input = Cursor::new(raw);
    input.set_position(58);
    let mut stream = DeflateDecoder::new(input);
    let mut h = [0; 128];
    stream.read_exact(&mut h)?;
    check_header(&h, channels)?;
    Ok(stream)
}

fn decode(bytes: &[u8]) -> io::Result<Vec<f32>> {
    let (chunks, extra) = bytes.as_chunks::<4>();
    if !extra.is_empty() {
        return Err(invalid("残缺的 Float32"));
    }
    let out: Vec<_> = chunks.iter().map(|b| f32::from_le_bytes(*b)).collect();
    if out.iter().any(|v| !v.is_finite()) {
        return Err(invalid("D02 非有限数"));
    }
    Ok(out)
}

struct Prefixes {
    x: Decoder,
    y: Decoder,
    read: usize,
    coverage: Coverage,
}
impl Prefixes {
    fn input(root: &std::path::Path, coverage: Coverage) -> io::Result<Decoder> {
        open_prefix(
            root,
            "x",
            2,
            67_108_864,
            "aa6b5d1c0894607606f5249538c004ec78ad25d630ded148cbb346edb9efded9",
            coverage,
        )
    }

    fn open(root: &std::path::Path, coverage: Coverage) -> io::Result<Self> {
        Ok(Self {
            x: Self::input(root, coverage)?,
            y: open_prefix(
                root,
                "y",
                4,
                234_881_024,
                "0f08b02e4e875342f9bc436e31ae2c07070a9d544694b0300e7f5dc9dacd6c7a",
                coverage,
            )?,
            coverage,
            read: 0,
        })
    }
    fn next_case(&mut self) -> io::Result<Fields> {
        if self.read >= self.coverage.count() {
            return Err(invalid("超出已登记的 D02 样本范围"));
        }
        let mut fields = Fields::default();
        let mut buffer = vec![0; 4 * N.pow(3)];
        for (c, field) in fields.iter_mut().enumerate() {
            let stream = if c < 2 { &mut self.x } else { &mut self.y };
            stream.read_exact(&mut buffer)?;
            *field = decode(&buffer)?;
        }
        self.read += 1;
        Ok(fields)
    }
}

/// 空层的极值为 None。零包括正零和负零，按浮点原值精确计数。
#[derive(Default, Clone, Copy, Debug)]
pub struct Stats {
    pub count: usize,
    pub zeros: usize,
    pub ones: usize,
    pub bounds: Option<(f32, f32)>,
}
impl Stats {
    fn add(&mut self, v: f32) {
        self.count += 1;
        self.zeros += usize::from(v == 0.);
        self.ones += usize::from(v == 1.);
        let (lo, hi) = self.bounds.unwrap_or((v, v));
        self.bounds = Some((lo.min(v), hi.max(v)));
    }
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Mirror {
    pub pairs: usize,
    pub sign_changes: usize,
    diff2: f64,
    sum2: f64,
}
impl Mirror {
    fn add(&mut self, a: f32, b: f32) {
        self.pairs += 1;
        self.sign_changes += usize::from(layer(a) != layer(b));
        let (a, b) = (f64::from(a), f64::from(b));
        self.diff2 += (a - b).powi(2);
        self.sum2 += (a + b).powi(2);
    }
    pub fn even_rms(&self) -> Option<f64> {
        (self.pairs != 0).then(|| (self.diff2 / self.pairs as f64).sqrt())
    }
    pub fn odd_rms(&self) -> Option<f64> {
        (self.pairs != 0).then(|| (self.sum2 / self.pairs as f64).sqrt())
    }
}

pub struct Report {
    pub x1: f32,
    /// 负、零、正三层，各层依次为 Y0 至 Y3。
    pub layers: [[Stats; 4]; 3],
    /// A−, A+, B−, B+, C−, C+，去掉棱和角。
    pub faces: [[Stats; 4]; 6],
    /// 轴 A、B、C，每轴依次为 X0、Y0 至 Y3。
    pub mirrors: [[Mirror; 5]; 3],
    pub centers: usize,
    pub scores: Vec<Score>,
}

fn layer(v: f32) -> usize {
    if v < 0. {
        0
    } else if v > 0. {
        2
    } else {
        1
    }
}
fn indices(p: usize, n: usize) -> [usize; 3] {
    [p / (n * n), p / n % n, p % n]
}

fn analyse(f: &Fields, n: usize) -> io::Result<Report> {
    if n < 5 || f.iter().any(|v| v.len() != n.pow(3)) {
        return Err(invalid("D02 通道长度不符"));
    }
    let x1 = f[1][0];
    if f[1].iter().any(|v| *v != x1) {
        return Err(invalid("X1 不是空间常数"));
    }
    let mut layers = [[Stats::default(); 4]; 3];
    let mut faces = [[Stats::default(); 4]; 6];
    let mut mirrors = [[Mirror::default(); 5]; 3];
    let stride = [n * n, n, 1];
    for (p, &sdf) in f[0].iter().enumerate() {
        let ijk = indices(p, n);
        let l = layer(sdf);
        for (stat, field) in layers[l].iter_mut().zip(&f[2..]) {
            stat.add(field[p]);
        }
        for (d, &i) in ijk.iter().enumerate() {
            if (i == 0 || i == n - 1)
                && [ijk[(d + 1) % 3], ijk[(d + 2) % 3]]
                    .iter()
                    .all(|&v| v > 0 && v < n - 1)
            {
                let face = 2 * d + usize::from(i != 0);
                for (stat, field) in faces[face].iter_mut().zip(&f[2..]) {
                    stat.add(field[p]);
                }
            }
            if i < n / 2 {
                let q = p + (n - 1 - 2 * i) * stride[d];
                mirrors[d][0].add(sdf, f[0][q]);
                if sdf > 0. && f[0][q] > 0. {
                    for (stat, field) in mirrors[d][1..].iter_mut().zip(&f[2..]) {
                        stat.add(field[p], field[q]);
                    }
                }
            }
        }
    }
    let (centers, scores) = ordering::compare(f, n);
    Ok(Report {
        x1,
        layers,
        faces,
        mirrors,
        centers,
        scores,
    })
}

/// 顺序处理前八例，要求其 X0 原始位型相同。失败不返回部分报告。
pub fn audit() -> io::Result<Vec<Report>> {
    collect(Coverage::Original)
}

/// 限定为发布版开头十例。检查同一几何、工况唯一及两档各五例。
pub fn audit_first_group() -> io::Result<Vec<Report>> {
    let reports = collect(Coverage::FirstGroup)?;
    check_regimes(&reports.iter().map(|r| r.x1).collect::<Vec<_>>())?;
    Ok(reports)
}

fn check_regimes(re: &[f32]) -> io::Result<()> {
    if re.len() != 10
        || re.iter().enumerate().any(|(i, x)| re[..i].contains(x))
        || re.iter().filter(|&&x| (10.0..100.0).contains(&x)).count() != 5
        || re.iter().filter(|&&x| x > 100. && x <= 1000.).count() != 5
    {
        return Err(invalid("十例的工况重复、越界或分档未定"));
    }
    Ok(())
}

fn collect(coverage: Coverage) -> io::Result<Vec<Report>> {
    let mut reader = Prefixes::open(std::path::Path::new(ROOT), coverage)?;
    let mut first = None;
    let mut cases = Vec::with_capacity(coverage.count());
    for _ in 0..coverage.count() {
        let f = reader.next_case()?;
        let reference = first.get_or_insert_with(|| f[0].clone());
        if reference
            .iter()
            .zip(&f[0])
            .any(|(x, y)| x.to_bits() != y.to_bits())
        {
            return Err(invalid("D02 几何输入与首例不同"));
        }
        cases.push(analyse(&f, N)?);
    }
    Ok(cases)
}
