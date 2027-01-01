//! 固定版本的 ZIP 局部区段和 VTK 内联二进制。只解析经白名单摘要核对的格式。
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use flate2::read::DeflateDecoder;
use roxmltree::Node;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io::Read, path::Path};

const RANGES: [(usize, &str); 3] = [
    (
        107054829,
        "7e738426ad8449e715933a17bc1a62ae2c8d6bd471015e14dfbbb21036c39573",
    ),
    (
        99835974,
        "2e9143a4415668efbc060387f8e9a4ace3336b28363cbc883639325537d033bf",
    ),
    (
        101221600,
        "7d7cb4606bd22e9991ad30d73a4c8c5afa81a55aff6bbe3e2d441a9535096d4e",
    ),
];
struct Entry {
    start: usize,
    end: usize,
    length: usize,
    crc: u32,
}
pub(super) struct Archive {
    raw: Vec<u8>,
    members: BTreeMap<String, Entry>,
}
impl Archive {
    pub fn open(root: &Path, id: usize) -> io::Result<Self> {
        let (length, sha) = RANGES[id - 1];
        Self::range(
            root,
            &format!("g{id}.vtk.bin"),
            length,
            sha,
            RATES.len() * PARTS.len(),
        )
    }
    pub(super) fn range(
        root: &Path,
        file: &str,
        length: usize,
        sha: &str,
        count: usize,
    ) -> io::Result<Self> {
        let mut raw = Vec::with_capacity(length + 1);
        std::fs::File::open(root.join("ranges").join(file))?
            .take((length + 1) as u64)
            .read_to_end(&mut raw)?;
        if raw.len() != length || format!("{:x}", Sha256::digest(&raw)) != sha {
            return Err(invalid("D01 区段长度或摘要不符"));
        }
        let mut members = BTreeMap::new();
        let mut pos = 0;
        while pos < length {
            let h = raw
                .get(pos..pos + 30)
                .ok_or_else(|| invalid("ZIP 头截断"))?;
            let u16at = |i: usize| u16::from_le_bytes([h[i], h[i + 1]]) as usize;
            let u32at = |i: usize| u32::from_le_bytes(h[i..i + 4].try_into().unwrap());
            if &h[..4] != b"PK\x03\x04" || u16at(6) != 0 || u16at(8) != 8 {
                return Err(invalid("非登记 ZIP 成员"));
            }
            let end_name = pos + 30 + u16at(26);
            let start = end_name + u16at(28);
            let end = start + u32at(18) as usize;
            let length = u32at(22) as usize;
            if end > raw.len() || length > 32 * 1024 * 1024 {
                return Err(invalid("ZIP 成员长度异常"));
            }
            let name = std::str::from_utf8(&raw[pos + 30..end_name])
                .map_err(invalid)?
                .to_owned();
            if members
                .insert(
                    name,
                    Entry {
                        start,
                        end,
                        length,
                        crc: u32at(14),
                    },
                )
                .is_some()
            {
                return Err(invalid("重复 ZIP 成员"));
            }
            pos = end;
        }
        if members.len() != count {
            return Err(invalid("成员数不符"));
        }
        Ok(Self { raw, members })
    }
    pub fn read(&self, name: &str) -> io::Result<Vec<u8>> {
        let e = self
            .members
            .get(name)
            .ok_or_else(|| invalid(format!("缺少 {name}")))?;
        let mut data = Vec::with_capacity(e.length + 1);
        let mut decoder = DeflateDecoder::new(&self.raw[e.start..e.end]);
        decoder
            .by_ref()
            .take((e.length + 1) as u64)
            .read_to_end(&mut data)?;
        if decoder.total_in() as usize != e.end - e.start
            || data.len() != e.length
            || crc32fast::hash(&data) != e.crc
        {
            return Err(invalid(format!("解压校验失败 {name}")));
        }
        Ok(data)
    }
}

fn child<'a, 'b>(parent: Node<'a, 'b>, name: &str) -> io::Result<Node<'a, 'b>> {
    let mut nodes = parent.children().filter(|n| n.has_tag_name(name));
    let item = nodes
        .next()
        .ok_or_else(|| invalid(format!("缺少 {name}")))?;
    if nodes.next().is_some() {
        return Err(invalid(format!("重复 {name}")));
    }
    Ok(item)
}
fn size(piece: Node<'_, '_>, name: &str) -> io::Result<usize> {
    piece
        .attribute(name)
        .ok_or_else(|| invalid(name))?
        .parse::<usize>()
        .map_err(invalid)
}
fn array(parent: Node<'_, '_>, name: &str, ty: &str, width: &str) -> io::Result<Vec<u8>> {
    let mut nodes = parent
        .children()
        .filter(|n| n.has_tag_name("DataArray") && n.attribute("Name") == Some(name));
    let n = nodes
        .next()
        .ok_or_else(|| invalid(format!("缺少 {name}")))?;
    if nodes.next().is_some()
        || n.attribute("format") != Some("binary")
        || n.attribute("type") != Some(ty)
        || n.attribute("NumberOfComponents").unwrap_or("1") != width
    {
        return Err(invalid(format!("数组定义不符 {name}")));
    }
    let mut raw = STANDARD
        .decode(n.text().unwrap_or_default().trim())
        .map_err(invalid)?;
    if raw.len() < 8 || u64::from_le_bytes(raw[..8].try_into().unwrap()) != (raw.len() - 8) as u64 {
        return Err(invalid(format!("数组长度不符 {name}")));
    }
    raw.drain(..8);
    Ok(raw)
}
fn ints(parent: Node<'_, '_>, name: &str) -> io::Result<Vec<i32>> {
    let raw = array(parent, name, "Int32", "1")?;
    let (chunks, rest) = raw.as_chunks::<4>();
    if !rest.is_empty() {
        return Err(invalid("Int32 截断"));
    }
    Ok(chunks.iter().map(|b| i32::from_le_bytes(*b)).collect())
}
fn floats<const D: usize>(
    parent: Node<'_, '_>,
    name: &str,
    count: usize,
) -> io::Result<Vec<[f64; D]>> {
    let data = array(parent, name, "Float32", &D.to_string())?;
    if data.len() != count * D * 4 {
        return Err(invalid(format!("浮点数组尺寸错误 {name}")));
    }
    let values: Vec<[f64; D]> = data
        .chunks_exact(D * 4)
        .map(|v| {
            std::array::from_fn(|i| {
                f64::from(f32::from_le_bytes(v[4 * i..4 * i + 4].try_into().unwrap()))
            })
        })
        .collect();
    if values.as_flattened().iter().any(|v| !v.is_finite()) {
        return Err(invalid("非有限值"));
    }
    Ok(values)
}

fn ids(raw: &[i32], n: usize) -> io::Result<Vec<usize>> {
    if raw.len() < 3 || raw.iter().any(|&v| v as usize >= n) {
        return Err(invalid("顶点个数或索引错误"));
    }
    Ok(raw.iter().map(|&v| v as usize).collect())
}
fn connectivity(node: Node<'_, '_>, n: usize, count: usize) -> io::Result<Vec<Vec<usize>>> {
    let data = ints(node, "connectivity")?;
    let offsets = ints(node, "offsets")?;
    if offsets.len() != count || offsets.last().copied() != Some(data.len() as i32) {
        return Err(invalid("连接偏移数或终点不符"));
    }
    let mut start = 0;
    offsets
        .into_iter()
        .map(|end| {
            let end = end as usize;
            let slice = data
                .get(start..end)
                .ok_or_else(|| invalid("连接偏移越界"))?;
            start = end;
            ids(slice, n)
        })
        .collect()
}

pub(super) fn poly(raw: &[i32], n: usize) -> io::Result<Vec<Vec<usize>>> {
    let Some((&num, mut rest)) = raw.split_first() else {
        return Err(invalid("空多面体"));
    };
    if num < 4 || num as usize > rest.len() / 4 {
        return Err(invalid("面数异常"));
    }
    let mut faces = Vec::with_capacity(num as usize);
    for _ in 0..num {
        let (&len, data) = rest.split_first().ok_or_else(|| invalid("面表截断"))?;
        let (face, tail) = data
            .split_at_checked(len as usize)
            .ok_or_else(|| invalid("面长度越界"))?;
        faces.push(ids(face, n)?);
        rest = tail;
    }
    if !rest.is_empty() {
        return Err(invalid("面表存在未消费数据"));
    }
    Ok(faces)
}
pub(super) fn standard(kind: u8, ids: &[usize]) -> io::Result<Vec<Vec<usize>>> {
    let rings: &[&[usize]] = match (kind, ids.len()) {
        (12, 8) => &[
            &[0, 3, 2, 1],
            &[4, 5, 6, 7],
            &[0, 1, 5, 4],
            &[1, 2, 6, 5],
            &[2, 3, 7, 6],
            &[3, 0, 4, 7],
        ],
        // D01 全部楔形单元统一按 VTK v9.2.6 的面序核对，见 research/D01_AUDIT.md。
        (13, 6) => &[
            &[0, 1, 2],
            &[3, 5, 4],
            &[0, 3, 4, 1],
            &[1, 4, 5, 2],
            &[2, 5, 3, 0],
        ],
        _ => return Err(invalid(format!("不支持的单元类型 {kind} 或点数"))),
    };
    Ok(rings
        .iter()
        .map(|r| r.iter().map(|&k| ids[k]).collect())
        .collect())
}

fn grid(points: Vec<Point>, node: Node<'_, '_>, count: usize) -> io::Result<Grid> {
    let groups = connectivity(node, points.len(), count)?;
    let kinds = array(node, "types", "UInt8", "1")?;
    let offsets = ints(node, "faceoffsets")?;
    let stream = ints(node, "faces")?;
    if kinds.len() != count || offsets.len() != count {
        return Err(invalid("面偏移或单元类型数不符"));
    }
    let mut cells = Vec::with_capacity(count);
    let mut counts = [0; 3];
    let mut start = 0;
    for ((nodes, kind), stop) in groups.into_iter().zip(kinds).zip(offsets) {
        let faces = match kind {
            42 => {
                let end = stop as usize;
                let data = stream
                    .get(start..end)
                    .ok_or_else(|| invalid("面偏移越界"))?;
                start = end;
                counts[2] += 1;
                poly(data, points.len())?
            }
            12 | 13 if stop == -1 => {
                counts[usize::from(kind == 13)] += 1;
                standard(kind, &nodes)?
            }
            _ => return Err(invalid("单元类型与偏移不匹配")),
        };
        cells.push(Cell { nodes, faces });
    }
    if start != stream.len() {
        return Err(invalid("面流未消费完"));
    }
    Ok(Grid {
        points,
        cells,
        counts,
    })
}

pub(super) struct Case {
    pub grid: Option<Grid>,
    pub fields: Vec<[f64; 4]>,
    pub patches: [Patch; 3],
    pub fingerprint: [u8; 32],
}

impl Archive {
    pub fn case(&self, id: usize, rate: &str, first: bool) -> io::Result<Case> {
        let mut hash = Sha256::new();
        let mut volume = None;
        let mut fields = Vec::new();
        let mut patches = Vec::new();
        for part in PARTS {
            let raw = self.read(&format!("{id}/VTK/m={rate}/{part}"))?;
            let xml = std::str::from_utf8(&raw).map_err(invalid)?;
            let doc = roxmltree::Document::parse(xml).map_err(invalid)?;
            let root = doc.root_element();
            let internal = part == "internal.vtu";
            let (format, section, attr) = if internal {
                ("UnstructuredGrid", "Cells", "NumberOfCells")
            } else {
                ("PolyData", "Polys", "NumberOfPolys")
            };
            if !root.has_tag_name("VTKFile")
                || root.attribute("type") != Some(format)
                || root.attribute("header_type") != Some("UInt64")
                || root.attribute("byte_order") != Some("LittleEndian")
                || root.has_attribute("compressor")
            {
                return Err(invalid("不支持的 VTK 头"));
            }
            let piece = child(child(root, format)?, "Piece")?;
            let n = size(piece, "NumberOfPoints")?;
            let count = size(piece, attr)?;
            let coords = child(piece, "Points")?;
            let conn = child(piece, section)?;
            // 对文件角色、尺寸和原始几何 XML 分段做摘要，复用前必须全部一致。
            hash.update(part.as_bytes());
            hash.update((n as u64).to_le_bytes());
            hash.update((count as u64).to_le_bytes());
            for element in [coords, conn] {
                let range = element.range();
                hash.update((range.len() as u64).to_le_bytes());
                hash.update(&raw[range]);
            }
            let cell = child(piece, "CellData")?;
            let u = floats::<3>(cell, "U", count)?;
            let p = floats::<1>(cell, "p", count)?.into_flattened();
            if internal {
                fields = u
                    .into_iter()
                    .zip(p)
                    .map(|([u, v, w], p)| [u, v, w, p])
                    .collect();
                if first {
                    volume = Some(grid(floats(coords, "Points", n)?, conn, count)?);
                }
            } else {
                let (points, polygons) = if first {
                    (floats(coords, "Points", n)?, connectivity(conn, n, count)?)
                } else {
                    (Vec::new(), Vec::new())
                };
                patches.push(Patch {
                    points,
                    polygons,
                    u,
                    p,
                });
            }
        }
        Ok(Case {
            grid: volume,
            fields,
            patches: patches.try_into().map_err(|_| invalid("边界组数不符"))?,
            fingerprint: hash.finalize().into(),
        })
    }
}

// 固定工况的 NPY 仅检查与 VTK PointData 的逐列同一性。
fn check_points(npy: &[u8], vtk: &[u8]) -> io::Result<(usize, usize)> {
    let xml =
        roxmltree::Document::parse(std::str::from_utf8(vtk).map_err(invalid)?).map_err(invalid)?;
    let piece = xml
        .descendants()
        .find(|n| n.has_tag_name("Piece"))
        .ok_or_else(|| invalid("缺少 Piece"))?;
    let n = size(piece, "NumberOfPoints")?;
    let fields = child(piece, "PointData")?;
    let xyz = floats::<3>(child(piece, "Points")?, "Points", n)?;
    let p = floats::<1>(fields, "p", n)?;
    let u = floats::<3>(fields, "U", n)?;
    let mut header = [b' '; 128];
    header[..10].copy_from_slice(b"\x93NUMPY\x01\x00\x76\x00");
    let shape = format!("{{'descr': '<f8', 'fortran_order': False, 'shape': ({n}, 7), }}");
    header[10..10 + shape.len()].copy_from_slice(shape.as_bytes());
    header[127] = b'\n';
    if npy.len() != 128 + n * 56 || npy[..128] != header {
        return Err(invalid("NPY 头或文件长度异常"));
    }
    let mut mismatches = 0;
    for (i, row) in npy[128..].as_chunks::<56>().0.iter().enumerate() {
        for (b, x) in row
            .as_chunks::<8>()
            .0
            .iter()
            .zip(xyz[i].iter().chain(&p[i]).chain(&u[i]))
        {
            if f64::from_le_bytes(*b).to_bits() != x.to_bits() {
                mismatches += 1;
            }
        }
    }
    Ok((n, mismatches))
}

pub(super) struct Extra {
    pub rows: usize,
    pub npy_diff: usize,
    pub xyz_diff: usize,
    pub patch_diff: [usize; 3],
    pub geometry: Geometry,
    pub fingerprint: [u8; 32],
}

pub(super) fn supplement(root: &Path, vtk: &Archive) -> io::Result<Extra> {
    let npy = Archive::range(
        root,
        "g2.high.bin",
        4419024,
        "3e1ee9820aa033799f57386f9a40df6c2f389a5a67c5541b826f2feb905ffe9d",
        4,
    )?;
    let mut n = 0;
    let mut mismatches = 0;
    for part in PARTS {
        let field = part.split('.').next().unwrap();
        let (rows, diff) = check_points(
            &npy.read(&format!("2/npy/m=0.004/array_{field}_2.npy"))?,
            &vtk.read(&format!("2/VTK/m=0.004/{part}"))?,
        )?;
        n += rows;
        mismatches += diff;
    }
    let msh = Archive::range(
        root,
        "g2.mesh.bin",
        7123713,
        "2fbe7e5b1dfba81a122d3bbecf79aa59c8978141c17fe8a7ff38e60b736fc7d7",
        1,
    )?
    .read("2/Mesh/2.msh")?;
    let text = std::str::from_utf8(&msh).map_err(invalid)?;
    for marker in [
        "(10 (0 1 26a27 0))",
        "(12 (0 1 d9e9 0))",
        "(13 (0 1 3d430 0))",
        "(39 (12 mass-flow-inlet inlet)(",
        "(39 (13 pressure-outlet outlet)(",
        "(39 (14 wall wall)(",
    ] {
        if !text.lines().any(|s| s == marker) {
            return Err(invalid("网格区记录未匹配"));
        }
    }
    let mut case = vtk.case(2, "0.004", true)?;
    let mut grid = case.grid.take().ok_or_else(|| invalid("缺少网格"))?;
    let coords = &grid.points;
    let mut native = Vec::new();
    let mut lines = text.lines();
    let mut start = 0;
    let mut unequal = 0;
    // 按 Fluent 节记录的十六进制节点范围配对，保留原序，禁止最近邻修补。
    for (label, end) in [
        ("(10 (9 1 75 2 3) (", 0x75),
        ("(10 (59 76 128b 2 3) (", 0x128b),
        ("(10 (69 128c 5123 2 3) (", 0x5123),
        ("(10 (71 5124 26a27 1 3) (", 0x26a27),
    ] {
        if !lines.any(|s| s == label) {
            return Err(invalid("缺少节点区"));
        }
        for point in coords
            .get(start..end)
            .ok_or_else(|| invalid("顶点数不符"))?
        {
            let mut fields = lines
                .next()
                .ok_or_else(|| invalid("缺少节点行"))?
                .split_ascii_whitespace();
            let mut xyz = [0.; 3];
            for (j, x) in point.iter().enumerate() {
                let v = fields
                    .next()
                    .ok_or_else(|| invalid("缺坐标"))?
                    .parse::<f64>()
                    .map_err(invalid)?;
                if !v.is_finite() {
                    return Err(invalid("非有限节点"));
                }
                xyz[j] = v;
                unequal += usize::from((v as f32).to_bits() != (*x as f32).to_bits());
            }
            native.push(xyz);
            if fields.next().is_some() {
                return Err(invalid("节点列数异常"));
            }
        }
        start = end;
    }
    if start != coords.len() {
        return Err(invalid("节点总数异常"));
    }
    // 只以 VTK 活跃顶点的位型建立反查，核实三组顶点环与原网格一一对应。
    let mut ids = BTreeMap::new();
    for &i in grid.cells.iter().flat_map(|c| &c.nodes) {
        if ids
            .insert(coords[i].map(f64::to_bits), i)
            .is_some_and(|j| j != i)
        {
            return Err(invalid("活跃坐标有歧义"));
        }
    }
    let mut patch_diff = [0; 3];
    let headers = [
        ("(13 (c 14cc 171f 14 5) (", 596),
        ("(13 (d 1155 14cb 5 5) (", 887),
        ("(13 (e 1 1154 3 5) (", 4436),
    ];
    for (k, (patch, (header, count))) in case.patches.iter_mut().zip(headers).enumerate() {
        if patch.polygons.len() != count {
            return Err(invalid("面数不符"));
        }
        let mut lines = text.lines();
        if !lines.any(|s| s == header) {
            return Err(invalid("没有找到边界区"));
        }
        let mut faces = BTreeMap::new();
        for _ in 0..count {
            let row = lines
                .next()
                .ok_or_else(|| invalid("面记录截断"))?
                .split_ascii_whitespace()
                .map(|s| usize::from_str_radix(s, 16).map_err(invalid))
                .collect::<io::Result<Vec<_>>>()?;
            if row.len() < 6
                || row[0] != row.len() - 3
                || row[row.len() - 1] != 0
                || !(1..=grid.cells.len()).contains(&row[row.len() - 2])
            {
                return Err(invalid("面记录格式异常"));
            }
            let (key, sign) = mesh::canonical(&row[1..=row[0]])?;
            if faces.insert(key, sign).is_some() {
                return Err(invalid("重复原生面"));
            }
        }
        let mut local = Vec::new();
        for p in &mut patch.points {
            let i = *ids
                .get(&p.map(f64::to_bits))
                .ok_or_else(|| invalid("边界节点无匹配"))?;
            local.push(i + 1);
            for j in 0..3 {
                patch_diff[k] +=
                    usize::from((native[i][j] as f32).to_bits() != (p[j] as f32).to_bits());
            }
            *p = native[i];
        }
        let mut orientation = None;
        for ring in &patch.polygons {
            let global = ring.iter().map(|&i| local[i]).collect::<Vec<_>>();
            let (key, sign) = mesh::canonical(&global)?;
            let same = faces.remove(&key).ok_or_else(|| invalid("原生面环不符"))? == sign;
            if orientation.replace(same).is_some_and(|old| old != same) {
                return Err(invalid("边界方向关系不一致"));
            }
        }
        if !faces.is_empty() {
            return Err(invalid("原生面未匹配完"));
        }
    }
    grid.points = native;
    Ok(Extra {
        rows: n,
        npy_diff: mismatches,
        xyz_diff: unequal,
        patch_diff,
        geometry: mesh::build(&grid, &case.patches)?,
        fingerprint: case.fingerprint,
    })
}
