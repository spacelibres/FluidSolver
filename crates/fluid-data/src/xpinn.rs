//! D26 同族校准。仅解码固定 Zenodo 版本内的方腔 NPZ，不执行压缩包中的程序。
use crate::{D16, FILE_BYTES, PATH, SteadyRe, invalid};
use flate2::read::DeflateDecoder;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read},
    path::Path,
};

const SOURCE: &str = "datasets/xpinn/25578162/xpinn-v1.0.0.zip";
const FILE: &str =
    "halabi95-xpinn-3d-reconstruction-0a81832/data/cavity_re1000/cavity_re1000_reference.npz";
const OUTER: &str = "803ec07d1b0d622c63f8ebfc8172638bae1f7bf93c18328d2bc6389e3dfeac01";
const INNER: &str = "192516186906d98aece4eb38a5d38215e00141a306ba5386aadc7080990cbe44";
pub mod comparison;
const N: usize = 64;
const COUNT: usize = N * N * N;
const NAMES: [&str; 5] = ["coordinates.npy", "u.npy", "v.npy", "w.npy", "p.npy"];
fn read(root: &Path, path: &str, size: usize) -> io::Result<Vec<u8>> {
    let mut raw = Vec::with_capacity(size + 1);
    File::open(root.join(path))?
        .take((size + 1) as u64)
        .read_to_end(&mut raw)?;
    if raw.len() != size {
        return Err(invalid("归档大小不符"));
    }
    Ok(raw)
}

// 只在外层摘要已匹配时使用固定局部头偏移。不按下载内容提供的路径解包。
fn member<'a>(
    raw: &mut &'a [u8],
    name: &str,
    method: u16,
    length: usize,
) -> io::Result<(&'a [u8], u32)> {
    let h = raw.get(..30).ok_or_else(|| invalid("短 ZIP 头"))?;
    let short = |i| u16::from_le_bytes([h[i], h[i + 1]]);
    let word = |i: usize| u32::from_le_bytes(h[i..i + 4].try_into().unwrap());
    let end_name = 30 + usize::from(short(26));
    let start = end_name + usize::from(short(28));
    let end = start + word(18) as usize;
    if &h[..4] != b"PK\x03\x04"
        || short(6) != 0
        || short(8) != method
        || word(22) as usize != length
        || raw.get(30..end_name) != Some(name.as_bytes())
        || end > raw.len()
    {
        return Err(invalid("方腔 ZIP 成员不符"));
    }
    let payload = &raw[start..end];
    *raw = &raw[end..];
    Ok((payload, word(14)))
}
fn cavity(zip: &[u8]) -> io::Result<Vec<u8>> {
    if format!("{:x}", Sha256::digest(zip)) != OUTER {
        return Err(invalid("D26 外层摘要不符"));
    }
    let mut range = &zip[75533..];
    let (payload, crc) = member(&mut range, FILE, 8, 7341144)?;
    let mut dec = DeflateDecoder::new(payload);
    let mut bytes = Vec::with_capacity(7341145);
    dec.by_ref().take(7341145).read_to_end(&mut bytes)?;
    if bytes.len() != 7341144
        || dec.total_in() != payload.len() as u64
        || crc32fast::hash(&bytes) != crc
        || format!("{:x}", Sha256::digest(&bytes)) != INNER
    {
        return Err(invalid("D26 内层长度、CRC 或摘要不符"));
    }
    Ok(bytes)
}

fn array(data: &[u8], xyz: bool) -> io::Result<Vec<f32>> {
    let shape = if xyz { "(262144, 3)" } else { "(262144,)" };
    let declaration = format!("{{'descr': '<f4', 'fortran_order': False, 'shape': {shape}, }}");
    let mut header = [b' '; 128];
    header[..10].copy_from_slice(b"\x93NUMPY\x01\x00\x76\x00");
    header[10..10 + declaration.len()].copy_from_slice(declaration.as_bytes());
    header[127] = b'\n';
    if data.len() != 128 + COUNT * if xyz { 12 } else { 4 } || !data.starts_with(&header) {
        return Err(invalid("D26 仅接受已登记的小端 Float32 NPY"));
    }
    data[128..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&b| {
            let x = f32::from_le_bytes(b);
            if x.is_finite() {
                Ok(x)
            } else {
                Err(invalid("D26 非有限值"))
            }
        })
        .collect()
}

pub struct Grid {
    pub axes: [Vec<f32>; 3],
    /// 规范序号 (x * 64 + y) * 64 + z 对应的原始行。
    pub rows: Vec<usize>,
    pub hashes: Vec<String>,
    /// 原始行序 u v w p。
    pub fields: [Vec<f32>; 4],
}

fn index(xyz: &[f32], n: usize) -> io::Result<([Vec<f32>; 3], Vec<usize>)> {
    if xyz.len() != 3 * n.pow(3) || xyz.iter().any(|&x| !(0.0..=1.0).contains(&x)) {
        return Err(invalid("D26 坐标数或范围异常"));
    }
    let mut axes = [Vec::new(), Vec::new(), Vec::new()];
    for (axis, v) in axes.iter_mut().enumerate() {
        v.extend(xyz.iter().skip(axis).step_by(3).copied());
        v.sort_unstable_by(f32::total_cmp);
        v.dedup();
        if v.len() != n {
            return Err(invalid(format!("D26 轴{axis} 不同坐标数 {}", v.len())));
        }
    }
    let mut rows = vec![usize::MAX; n.pow(3)];
    for (i, p) in xyz.as_chunks::<3>().0.iter().enumerate() {
        let mut k = 0;
        for (v, x) in axes.iter().zip(p) {
            k = k * n
                + v.binary_search_by(|a| a.partial_cmp(x).unwrap())
                    .map_err(|_| invalid("缺少坐标"))?;
        }
        if rows[k] != usize::MAX {
            return Err(invalid("重复网格位置"));
        }
        rows[k] = i;
    }
    Ok((axes, rows))
}

pub fn load_at(root: &Path) -> io::Result<Grid> {
    let bytes = cavity(&read(root, SOURCE, 8056890)?)?;
    let mut raw = bytes.as_slice();
    let mut hashes = Vec::new();
    let mut arrays = Vec::new();
    for (j, name) in NAMES.iter().enumerate() {
        let size = 128 + COUNT * if j == 0 { 12 } else { 4 };
        let (data, crc) = member(&mut raw, name, 0, size)?;
        if data.len() != size || crc32fast::hash(data) != crc {
            return Err(invalid("D26 未压缩 NPY 校验失败"));
        }
        hashes.push(format!("{:x}", Sha256::digest(&data[128..])));
        arrays.push(array(data, j == 0)?);
    }
    if !raw.starts_with(b"PK\x01\x02") {
        return Err(invalid("额外 NPZ 成员"));
    }
    let (axes, rows) = index(&arrays.remove(0), N)?;
    Ok(Grid {
        axes,
        rows,
        hashes,
        fields: arrays.try_into().map_err(|_| invalid("场数量不符"))?,
    })
}

pub struct Audit {
    pub grid: Grid,
    pub common_centers: usize,
    pub coincident_values: usize,
    pub wall_counts: [usize; 6],
    pub wall_errors: [usize; 6],
}
fn reference(root: &Path) -> io::Result<crate::CavityCase> {
    D16::from_bytes(read(root, PATH, FILE_BYTES)?)?.read_case(SteadyRe::new(1000).unwrap())
}
pub fn audit_at(root: &Path) -> io::Result<Audit> {
    let grid = load_at(root)?;
    let li = reference(root)?;
    let mut common_centers = 0;
    let mut coincident_values = 0;
    for (i, p) in li.cell_centers.iter().enumerate() {
        let mut k = Some(0);
        for (v, &x) in grid.axes.iter().zip(p) {
            k = k.and_then(|idx| {
                v.binary_search_by(|a| a.partial_cmp(&(x as f32)).unwrap())
                    .ok()
                    .map(|j| idx * N + j)
            });
        }
        if let Some(k) = k {
            common_centers += 1;
            let j = grid.rows[k];
            let [u, v, w] = li.velocity[i];
            if [u, v, w, li.pressure[i]]
                .into_iter()
                .zip(&grid.fields)
                .all(|(x, f)| (x as f32).to_bits() == f[j].to_bits())
            {
                coincident_values += 1;
            }
        }
    }
    let mut wall_counts = [0; 6];
    let mut wall_errors = [0; 6];
    for (k, &j) in grid.rows.iter().enumerate() {
        let xyz = [k / (N * N), k / N % N, k % N];
        for axis in 0..3 {
            let x = grid.axes[axis][xyz[axis]];
            if (x != 0. && x != 1.)
                || xyz
                    .iter()
                    .enumerate()
                    .any(|(a, &r)| a != axis && matches!(grid.axes[a][r], 0.0 | 1.0))
            {
                continue;
            }
            let side = 2 * axis + usize::from(x == 1.);
            wall_counts[side] += 1;
            let expected = if side == 3 { [1., 0., 0.] } else { [0.; 3] };
            wall_errors[side] += usize::from((0..3).any(|c| grid.fields[c][j] != expected[c]));
        }
    }
    Ok(Audit {
        grid,
        common_centers,
        coincident_values,
        wall_counts,
        wall_errors,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recovers_permuted_rows_and_rejects_duplicates() {
        let mut pts = Vec::new();
        for i in (0..8).rev() {
            pts.extend([(i / 4) as f32, (i / 2 % 2) as f32, (i % 2) as f32]);
        }
        let (_, rows) = index(&pts, 2).unwrap();
        assert_eq!(rows, (0..8).rev().collect::<Vec<_>>());
        pts[..3].fill(0.);
        assert!(index(&pts, 2).is_err());
        pts[0] = f32::NAN;
        assert!(index(&pts, 2).is_err());
    }
    #[test]
    fn refuses_wrong_header_and_nonfinite_numbers() {
        let mut raw = vec![0; 128 + 4 * COUNT];
        assert!(array(&raw, false).is_err());
        let h=b"\x93NUMPY\x01\x00\x76\x00{'descr': '<f4', 'fortran_order': False, 'shape': (262144,), }";
        raw[..h.len()].copy_from_slice(h);
        raw[h.len()..127].fill(b' ');
        raw[127] = 10;
        assert!(array(&raw, false).is_ok());
        raw[128..132].copy_from_slice(&f32::INFINITY.to_le_bytes());
        assert!(array(&raw, false).is_err());
        assert!(cavity(b"PK").is_err());
        assert!(member(&mut &raw[..15], "x", 0, 1).is_err());
    }
}
