//! 三维流场发现集。D02 的固定前缀、原始通道与索引诊断见 [flowbench]。
//!
//! D16 发现集的三维顶盖驱动方腔。文件大小与 SHA-256 来自
//! `research/manifests/PHASE2_DATA.csv` 的 discovery 行（Li，Zenodo 23178513）。
//! 采用发布方的稳态分组和单位，未独立确认收敛性、面通量守恒或压力参考值。

use hdf5_reader::{H5Type, Hdf5File};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read};

pub mod aneumo;
pub mod cavity_fields;
pub mod cavity_grid;
pub mod cavity_span;
pub mod flowbench;
pub mod pipe;
pub mod porous;
pub mod pressure_anchor;
pub mod section;
pub mod xpinn;

const PATH: &str = "datasets/openfoam/23178513/LDC_3D_lid_driven_cavity.h5";
const FILE_BYTES: usize = 7_935_823;
const FILE_SHA256: &str = "a7e51c32ed68b112a86f52baa3f7d2dc8952b97195729725350f6383992edc28";
const CELLS: usize = 48 * 48 * 48;
const POINTS: usize = 49 * 49 * 49;

/// 仅接受固定文件中的四个稳态工况。Re=3200 为时间平均场。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SteadyRe(u32);

impl SteadyRe {
    pub const ALL: [Self; 4] = [Self(100), Self(400), Self(1000), Self(2000)];

    pub fn new(re: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|case| case.0 == re)
    }

    pub fn value(self) -> u32 {
        self.0
    }
}

/// 六个数据集保留源文件的行与分量顺序。速度和压力仅供参考解核查。
pub struct CavityCase {
    pub re: SteadyRe,
    /// 单元中心速度 U（m/s）。
    pub velocity: Vec<[f64; 3]>,
    /// 单元中心运动学压力 p（m²/s²），未平移基准。
    pub pressure: Vec<f64>,
    /// 单元中心坐标（m）。
    pub cell_centers: Vec<[f64; 3]>,
    /// 单元体积（m³），直接用作积分权重。
    pub cell_volumes: Vec<f64>,
    /// 顶点坐标（m）。
    pub points: Vec<[f64; 3]>,
    /// 每个六面体的八个顶点索引，从 0 开始。
    pub hex_cells: Vec<[i32; 8]>,
}

impl CavityCase {
    fn validate(&self) -> io::Result<()> {
        for (field, values) in [
            ("U", self.velocity.as_flattened()),
            ("p", self.pressure.as_slice()),
            ("mesh/cell_centers", self.cell_centers.as_flattened()),
            ("mesh/points", self.points.as_flattened()),
        ] {
            if values.iter().any(|v| !v.is_finite()) {
                return Err(invalid(format!("{field} 含非有限值")));
            }
        }
        if self
            .cell_volumes
            .iter()
            .any(|v| !v.is_finite() || *v <= 0.0)
        {
            return Err(invalid("mesh/cell_volumes 须为有限正数"));
        }
        if self
            .hex_cells
            .as_flattened()
            .iter()
            .any(|&i| i < 0 || i as usize >= self.points.len())
        {
            return Err(invalid("mesh/hex_cells 顶点索引越界"));
        }
        Ok(())
    }
}

/// 已核验的方腔文件。只按选定工况读取数据集。
pub struct D16(Hdf5File);

impl D16 {
    /// 从仓库根目录打开清单中的唯一发现集文件。
    pub fn open() -> io::Result<Self> {
        let file =
            File::open(PATH).map_err(|e| io::Error::new(e.kind(), format!("{PATH}: {e}")))?;
        let mut bytes = Vec::with_capacity(FILE_BYTES + 1);
        file.take((FILE_BYTES + 1) as u64).read_to_end(&mut bytes)?;
        Self::from_bytes(bytes)
    }

    fn from_bytes(bytes: Vec<u8>) -> io::Result<Self> {
        if bytes.len() != FILE_BYTES {
            return Err(invalid("D16 文件字节数与清单不符"));
        }
        if format!("{:x}", Sha256::digest(&bytes)) != FILE_SHA256 {
            return Err(invalid("D16 文件 SHA-256 与清单不符"));
        }
        Hdf5File::from_vec(bytes).map(Self).map_err(invalid)
    }

    pub fn read_case(&self, re: SteadyRe) -> io::Result<CavityCase> {
        let case = CavityCase {
            re,
            velocity: self.read(re, "U", CELLS)?,
            pressure: self.read::<_, 1>(re, "p", CELLS)?.into_flattened(),
            cell_centers: self.read(re, "mesh/cell_centers", CELLS)?,
            cell_volumes: self
                .read::<_, 1>(re, "mesh/cell_volumes", CELLS)?
                .into_flattened(),
            points: self.read(re, "mesh/points", POINTS)?,
            hex_cells: self.read(re, "mesh/hex_cells", CELLS)?,
        };
        case.validate()?;
        Ok(case)
    }

    fn read<T: H5Type + Default + Copy, const N: usize>(
        &self,
        re: SteadyRe,
        field: &str,
        rows: usize,
    ) -> io::Result<Vec<[T; N]>> {
        let path = format!("/Re{}/{field}", re.value());
        let dataset = self.0.dataset(&path).map_err(invalid)?;
        let shape = [rows as u64, N as u64];
        let expected = if N == 1 { &shape[..1] } else { &shape[..] };
        require_shape(&path, dataset.shape(), expected)?;
        let mut data = vec![[T::default(); N]; rows];
        dataset
            .read_into(data.as_flattened_mut())
            .map_err(invalid)?;
        Ok(data)
    }
}

fn require_shape(path: &str, actual: &[u64], expected: &[u64]) -> io::Result<()> {
    if actual != expected {
        return Err(invalid(format!(
            "{path} 维度应为 {expected:?}，实际为 {actual:?}"
        )));
    }
    Ok(())
}

fn invalid(message: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_four_steady_cases_are_selectable() {
        assert_eq!(SteadyRe::ALL.map(SteadyRe::value), [100, 400, 1000, 2000]);
        for re in SteadyRe::ALL {
            assert_eq!(SteadyRe::new(re.value()), Some(re));
        }
        for re in [0, 99, 3200, u32::MAX] {
            assert_eq!(SteadyRe::new(re), None);
        }
    }

    #[test]
    fn reject_incorrect_size_or_hash_before_hdf5_decode() {
        for size in [0, FILE_BYTES - 1, FILE_BYTES + 1] {
            let err = D16::from_bytes(vec![0; size]).err().unwrap();
            assert!(err.to_string().contains("字节数"));
        }
        let err = D16::from_bytes(vec![0; FILE_BYTES]).err().unwrap();
        assert!(err.to_string().contains("SHA-256"));
    }

    #[test]
    fn same_element_count_does_not_imply_correct_shape() {
        require_shape("U", &[2, 3], &[2, 3]).unwrap();
        for shape in [&[3, 2][..], &[6], &[2, 1, 3]] {
            assert!(require_shape("U", shape, &[2, 3]).is_err());
        }
    }

    fn sample() -> CavityCase {
        CavityCase {
            re: SteadyRe::new(100).unwrap(),
            velocity: vec![[0.0; 3]],
            pressure: vec![-1.0],
            cell_centers: vec![[0.5; 3]],
            cell_volumes: vec![1.0],
            points: vec![[0.0; 3]; 8],
            hex_cells: vec![[0, 1, 2, 3, 4, 5, 6, 7]],
        }
    }

    #[test]
    fn reject_non_finite_fields() {
        sample().validate().unwrap();
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut case = sample();
            case.velocity[0][2] = bad;
            assert!(case.validate().is_err());
            let mut case = sample();
            case.pressure[0] = bad;
            assert!(case.validate().is_err());
            let mut case = sample();
            case.cell_centers[0][1] = bad;
            assert!(case.validate().is_err());
            let mut case = sample();
            case.points[7][0] = bad;
            assert!(case.validate().is_err());
        }
    }

    #[test]
    fn reject_bad_weights_and_point_indices() {
        for bad in [f64::NAN, f64::INFINITY, 0.0, -1.0] {
            let mut case = sample();
            case.cell_volumes[0] = bad;
            assert!(case.validate().is_err());
        }
        for bad in [-1, 8, i32::MAX] {
            let mut case = sample();
            case.hex_cells[0][7] = bad;
            assert!(case.validate().is_err());
        }
    }
}
