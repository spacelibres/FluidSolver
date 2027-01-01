use super::*;

#[test]
fn rejects_damaged_prefix_and_malformed_arrays() {
    let bytes = b"abc";
    let hash = format!("{:x}", Sha256::digest(bytes));
    check_prefix(bytes, 3, &hash).unwrap();
    assert!(check_prefix(b"abcd", 3, &hash).is_err());
    assert!(check_prefix(b"ab", 3, &hash).is_err());
    assert!(check_prefix(b"abd", 3, &hash).is_err());
    let mut a = npy_header(2);
    assert!(check_header(&a, 4).is_err());
    a[0] = 0;
    assert!(check_header(&a, 2).is_err());
    for v in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert!(decode(&v.to_le_bytes()).is_err());
    }
    assert!(decode(&[1, 2, 3]).is_err());
    assert_eq!(decode(&[0, 0, 128, 63]).unwrap(), vec![1.0]);
}

fn fixture(n: usize) -> [Vec<f32>; 6] {
    let mut f = std::array::from_fn(|_| vec![0.0; n * n * n]);
    for p in 0..n * n * n {
        let [a, b, c] = indices(p, n).map(|i| i as f32);
        f[0][p] = 1.0;
        f[1][p] = 73.0;
        f[2][p] = b;
        f[3][p] = 3.0 * c;
        f[4][p] = -4.0 * a;
        f[5][p] = 0.0;
    }
    f
}

#[test]
fn layers_and_face_strips_do_not_confuse_velocity_zeros_with_solid() {
    let mut f = fixture(6);
    f[0][0] = -1.0;
    f[0][1] = -0.0;
    let r = analyse(&f, 6).unwrap();
    assert_eq!(r.layers[0][0].count, 1);
    assert_eq!(r.layers[1][0].count, 1);
    assert_eq!(r.layers[2][3].zeros, 214);
    assert_eq!(r.layers[2][0].ones, 36);
    for face in r.faces {
        assert_eq!(face[1].count, 16);
    }
    assert_eq!(r.faces[2][0].bounds, Some((0., 0.)));
    assert_eq!(r.faces[3][0].bounds, Some((5., 5.)));
    assert_eq!(r.faces[5][1].bounds, Some((15., 15.)));
    assert_eq!(r.faces[1][2].bounds, Some((-20., -20.)));
    f[1][0] = 41.;
    assert!(analyse(&f, 6).is_err());
    f[1][0] = 73.;
    f[0].pop();
    assert!(analyse(&f, 6).is_err());
}

#[test]
fn reflections_pair_once_and_require_two_exterior_samples() {
    let mut f = fixture(6);
    for y in &mut f[2] {
        *y -= 2.5;
    }
    f[0][0] = -1.;
    let r = analyse(&f, 6).unwrap();
    let axis = &r.mirrors[1];
    assert_eq!(axis[0].pairs, 108);
    assert_eq!(axis[0].sign_changes, 1);
    assert_eq!(axis[1].pairs, 107);
    assert_eq!(axis[1].odd_rms(), Some(0.0));
    assert!(axis[1].even_rms().unwrap() > 1.0);
    assert_eq!(axis[2].even_rms(), Some(0.0));
    assert_eq!(axis[3].even_rms(), Some(0.0));
}

#[test]
fn two_stencils_use_same_centers_and_respect_axis_order_and_signs() {
    let mut f = fixture(8);
    let r = analyse(&f, 8).unwrap();
    assert_eq!(r.layers[1][0].bounds, None);
    assert_eq!(r.centers, 64);
    assert_eq!(r.scores.len(), 96);
    let get = |order, s, t| {
        r.scores
            .iter()
            .find(|x| x.channels == order && x.signs == [s, t])
            .unwrap()
            .ratio
    };
    assert_eq!(get([2, 0, 1], 1, 1), [Some(0.); 2]);
    assert_eq!(get([0, 1, 2], 1, 1), [None; 2]);
    for v in get([2, 0, 1], 1, -1) {
        assert!((v.unwrap() - 6.0 / 26.0_f64.sqrt()).abs() < 1e-14);
    }
    f[0][2 * 8 + 2] = 0.;
    assert_eq!(analyse(&f, 8).unwrap().centers, 63);
    f[0].fill(-1.);
    let r = analyse(&f, 8).unwrap();
    assert_eq!(r.centers, 0);
    assert!(r.scores.iter().all(|s| s.ratio == [None; 2]));
    assert_eq!(r.mirrors[0][1].even_rms(), None);
}

#[test]
#[ignore = "需要 D02 原始前缀和已独立解压的 48 个本地通道"]
fn cross_check_all_48_blocks() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(ROOT);
    let mut data = Prefixes::open(&root).unwrap();
    for sample in 0..8 {
        let f = data.next_case().unwrap();
        for (name, values) in ["x0", "x1", "y0", "y1", "y2", "y3"].into_iter().zip(&f) {
            let path = root.join(format!("discovery/sample{sample:03}-{name}.f32le"));
            let original = std::fs::read(path).unwrap();
            assert_eq!(original.len(), 4 * 128_usize.pow(3));
            assert_eq!(values.len() * 4, original.len());
            assert!(
                original
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .zip(values)
                    .all(|(a, b)| *a == b.to_le_bytes())
            );
        }
    }
    assert!(data.next_case().is_err());
}
