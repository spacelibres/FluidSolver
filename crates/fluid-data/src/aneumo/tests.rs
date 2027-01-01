use super::*;

pub(super) fn cube() -> (Grid, [Patch; 3]) {
    let mut points = vec![[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.]];
    for i in 0..4 {
        let [x, y, _] = points[i];
        points.push([x, y, 1.]);
    }
    let patches = [
        vec![vec![3, 0, 4, 7]],
        vec![vec![1, 2, 6, 5]],
        vec![
            vec![0, 1, 5, 4],
            vec![2, 3, 7, 6],
            vec![0, 3, 2, 1],
            vec![4, 5, 6, 7],
        ],
    ]
    .map(|polygons| {
        let n = polygons.len();
        Patch {
            points: points.clone(),
            polygons,
            u: vec![[0.; 3]; n],
            p: vec![0.; n],
        }
    });
    let nodes: Vec<usize> = (0..8).collect();
    let faces = source::standard(12, &nodes).unwrap();
    (
        Grid {
            points,
            cells: vec![Cell { nodes, faces }],
            counts: [1, 0, 0],
        },
        patches,
    )
}

#[test]
fn translated_cube_closes_with_signed_flux() {
    let (mut g, mut patches) = cube();
    for point in g
        .points
        .iter_mut()
        .chain(patches.iter_mut().flat_map(|p| p.points.iter_mut()))
    {
        point[0] += 1e6;
        point[1] -= 0.5;
        point[2] *= 3.;
    }
    for p in &mut patches[..2] {
        p.u[0] = [2., 1., -2.];
    }
    let geometry = mesh::build(&g, &patches).unwrap();
    assert_eq!(geometry.stats.total, 3.);
    assert_eq!(geometry.stats.boundary_faces, 6);
    assert_eq!(geometry.stats.internal_faces, 0);
    let flow = flux(&geometry, &patches, "synthetic").unwrap();
    assert_eq!(flow.q, [-6., 6., 0.]);
    assert_eq!(flow.reverse, [0, 0]);
    patches[2].u[0][1] = 0.1;
    assert!(flux(&geometry, &patches, "synthetic").is_err());
    patches[2].u[0] = [0.; 3];
    patches[1].p[0] = 0.1;
    assert!(flux(&geometry, &patches, "synthetic").is_err());
}

#[test]
fn reject_wrong_winding_open_shell_and_missing_or_duplicate_patch() {
    for code in 0..8 {
        let (mut g, mut p) = cube();
        match code {
            0 => g.cells[0].faces[0].reverse(),
            1 => g.cells[0].faces.iter_mut().for_each(|f| f.reverse()),
            2 => {
                g.cells[0].faces.pop();
            }
            3 => p[0].polygons[0].reverse(),
            4 => {
                p[2].polygons.pop();
            }
            5 => p[1].polygons[0] = p[0].polygons[0].clone(),
            6 => g.cells[0].nodes[0] = 7,
            _ => p[0].points[0][0] += 1e-12,
        }
        assert!(mesh::build(&g, &p).is_err(), "故障 {code}");
    }
}

#[test]
fn paired_wedges_recover_cube() {
    let (mut g, mut p) = cube();
    g.cells = [[0, 2, 1, 4, 6, 5], [0, 3, 2, 4, 7, 6]]
        .map(|nodes| Cell {
            faces: source::standard(13, &nodes).unwrap(),
            nodes: nodes.to_vec(),
        })
        .into();
    g.counts = [0, 2, 0];
    p[2].polygons.truncate(2);
    p[2].polygons
        .extend([vec![0, 2, 1], vec![0, 3, 2], vec![4, 5, 6], vec![4, 6, 7]]);
    p[2].p.resize(6, 0.);
    p[2].u.resize(6, [0.; 3]);
    let stats = mesh::build(&g, &p).unwrap().stats;
    assert_eq!(stats.internal_faces, 1);
    assert!((stats.total - 1.).abs() < 1e-14);
    assert!((stats.min_volume - 0.5).abs() < 1e-14);
    for ring in &mut g.cells[0].faces {
        ring.reverse();
    }
    assert!(mesh::build(&g, &p).is_err());
}

#[test]
fn explicit_polyhedron_and_invalid_faces() {
    let (mut g, p) = cube();
    let faces = &g.cells[0].faces;
    let mut stream = vec![faces.len() as i32];
    for f in faces {
        stream.push(f.len() as i32);
        stream.extend(f.iter().map(|&k| k as i32));
    }
    let parsed = source::poly(&stream, 8).unwrap();
    assert_eq!(&parsed, faces);
    g.cells[0].faces = parsed;
    assert!(mesh::build(&g, &p).is_ok());
    assert!(source::poly(&stream[..stream.len() - 1], 8).is_err());
    stream[2] = -1;
    assert!(source::poly(&stream, 8).is_err());
    assert!(source::standard(13, &[0, 1]).is_err());
}

#[test]
#[ignore = "需要 D01 三个压缩区段及已独立解压的 96 个发现成员"]
fn validate_all_members() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(ROOT);
    for id in 1..=3 {
        let archive = source::Archive::open(&root, id).unwrap();
        for m in RATES {
            for part in PARTS {
                let name = format!("{id}/VTK/m={m}/{part}");
                let raw = archive.read(&name).unwrap();
                let old = std::fs::read(root.join("discovery").join(name)).unwrap();
                assert!(old == raw);
            }
        }
    }
}

#[test]
fn orphan_points_are_counted_but_cannot_replace_boundary_nodes() {
    let (mut g, mut p) = cube();
    g.points.extend([[9., 8., 7.], g.points[0]]);
    let got = mesh::build(&g, &p).unwrap();
    assert_eq!((got.stats.inactive, got.stats.coincident_inactive), (2, 1));
    assert!((got.stats.total - 1.).abs() < 1e-14);
    p[0].points[0] = g.points[8];
    assert!(mesh::build(&g, &p).is_err());
}

#[test]
fn disconnected_cell_complex_is_not_one_domain() {
    let (mut g, mut p) = cube();
    let (other, patches) = cube();
    g.points
        .extend(other.points.iter().map(|&[x, y, z]| [x + 2., y, z]));
    let nodes: Vec<_> = (8..16).collect();
    g.cells.push(Cell {
        faces: source::standard(12, &nodes).unwrap(),
        nodes,
    });
    g.counts[0] += 1;
    for (x, y) in p.iter_mut().zip(patches) {
        x.points
            .extend(y.points.into_iter().map(|[x, y, z]| [x + 2., y, z]));
        x.polygons.extend(
            y.polygons
                .into_iter()
                .map(|face| face.into_iter().map(|id| id + 8).collect()),
        );
        x.p.extend(y.p);
        x.u.extend(y.u);
    }
    assert!(mesh::build(&g, &p).is_err());
}

#[test]
fn nonplanar_top_face_has_positive_warp() {
    let (mut g, mut p) = cube();
    g.points[6][2] += 0.25;
    for patch in &mut p {
        patch.points[6][2] += 0.25;
    }
    let s = mesh::build(&g, &p).unwrap().stats;
    assert!(s.max_warp > 0.);
    assert!((s.total - 1.0625).abs() < 1e-14);
}

// 读取独立解压的 VTP，按第一个顶点分扇，在每个三角形上直接展开混合积。
// 不使用主实现的面积向量、三角扇中心、全局面匹配或体网格。
fn reference_flux(path: &std::path::Path) -> f64 {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let xml = std::fs::read_to_string(path).unwrap();
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let words = |section: &str, name: &str| {
        let elem = doc
            .descendants()
            .find(|n| {
                n.attribute("Name") == Some(name) && n.parent().unwrap().has_tag_name(section)
            })
            .unwrap();
        let bytes = STANDARD.decode(elem.text().unwrap().trim()).unwrap();
        assert_eq!(
            bytes.len() as u64 - 8,
            u64::from_le_bytes(bytes[..8].try_into().unwrap())
        );
        let (data, rest) = bytes[8..].as_chunks::<4>();
        assert!(rest.is_empty());
        data.iter()
            .map(|&b| u32::from_le_bytes(b))
            .collect::<Vec<_>>()
    };
    let triples = |section: &str, name: &str| {
        let raw = words(section, name);
        let (data, rest) = raw.as_chunks::<3>();
        assert!(rest.is_empty());
        data.iter()
            .map(|a| a.map(|v| f64::from(f32::from_bits(v))))
            .collect::<Vec<_>>()
    };
    let xyz = triples("Points", "Points");
    let velocity = triples("CellData", "U");
    let nodes = words("Polys", "connectivity");
    let offsets = words("Polys", "offsets");
    assert_eq!(offsets.len(), velocity.len());
    let mut start = 0;
    let mut q = 0.0;
    for (stop, [u, v, w]) in offsets.into_iter().zip(velocity) {
        let face = &nodes[start..stop as usize];
        assert!(face.len() >= 3);
        let [x, y, z] = xyz[face[0] as usize];
        for edge in face[1..].windows(2) {
            let [a, b, c] = xyz[edge[0] as usize];
            let [d, e, f] = xyz[edge[1] as usize];
            q += 0.5
                * (u * ((b - y) * (f - z) - (c - z) * (e - y))
                    + v * ((c - z) * (d - x) - (a - x) * (f - z))
                    + w * ((a - x) * (e - y) - (b - y) * (d - x)));
        }
        start = stop as usize;
    }
    assert_eq!(start, nodes.len());
    q
}

#[test]
#[ignore = "需要 D01 固定区段和独立保存的 VTP"]
fn compare_boundary_fluxes_and_topology() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(ROOT);
    let mut max_delta = 0_f64;
    for id in 1..=3 {
        let case = audit_one(&root, id).unwrap();
        assert_eq!(case.flows.len(), 8);
        let s = case.stats;
        assert_eq!(
            s.counts.iter().sum::<usize>(),
            [59250, 55785, 56314][id - 1]
        );
        assert_eq!(s.boundary_faces, [6182, 5919, 6106][id - 1]);
        assert_eq!(s.inactive, [10742, 10234, 10425][id - 1]);
        assert!(s.min_volume > 0. && (s.total - s.exterior).abs() < 1e-9 * s.total);
        for f in case.flows {
            let dir = root.join(format!("discovery/{id}/VTK/m={}", f.label));
            for (part, computed) in PARTS[1..].iter().zip(f.q) {
                let q = reference_flux(&dir.join(part));
                let delta = (computed - q).abs() / f.q[0].abs();
                assert!(delta < 1e-12, "{id} {} {part} {delta}", f.label);
                max_delta = max_delta.max(delta);
            }
        }
    }
    println!("max_relative_delta={max_delta:e}");
}
