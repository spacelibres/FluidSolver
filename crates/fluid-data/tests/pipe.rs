use fluid_data::pipe::audit_at;

#[test]
#[ignore = "需要 D15 圆管参考文件与六个已提取 XML 网格"]
fn paired_meshes_expose_centroid_bias() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rows = audit_at(&root).unwrap();
    assert_eq!(rows.len(), 6);
    assert_eq!(rows.iter().map(|r| r.cells).sum::<usize>(), 296118);
    for (layer, uniform) in rows[..3].iter().zip(&rows[3..]) {
        assert!((layer.volume / uniform.volume - 1.).abs() < 1e-9);
        assert!((layer.centroid[0] - uniform.centroid[0]).abs() > 1e-8);
        assert!((layer.wall[1] - uniform.wall[1]).abs() < 1e-8);
        for i in 0..2 {
            assert!((layer.exact[i] - uniform.exact[i]).abs() < 1e-11);
            for r in [layer, uniform] {
                assert!(r.exact[i] < 1. && r.centroid[i] > 1.);
                assert!(r.wall[1] > r.wall[0]);
                assert!(r.quality > 0. && r.quality <= 1.);
            }
        }
    }
}
