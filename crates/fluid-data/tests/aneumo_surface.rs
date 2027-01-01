use fluid_data::aneumo::surface::audit_at;
use std::path::Path;

#[test]
#[ignore = "需要 D01 三份已验 STL 区段"]
fn discovery_surfaces_share_geometry() {
    let rows = audit_at(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))).unwrap();
    for (r, (pair, v, f)) in rows.iter().zip([
        ([1, 2], 1811, 3334),
        ([1, 3], 1744, 3193),
        ([2, 3], 1825, 3356),
    ]) {
        assert_eq!(r.pair, pair);
        assert_eq!(r.vertices, [2670; 2]);
        assert_eq!(r.triangles, [5148; 2]);
        assert_eq!((r.shared_vertices, r.shared_triangles), (v, f));
        assert!(r.same_order);
    }
}

#[test]
#[ignore = "需要 D01 三份 STL 及对应 VTK 发现区段"]
fn cross_registration_does_not_identify_individual_points() {
    let rows = fluid_data::aneumo::surface::registration::audit_at(Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../.."
    )))
    .unwrap();
    assert_eq!(rows.len(), 9);
    let mut comparisons = 0;
    for (a, b, s) in &rows {
        let own = &rows[4 * (*a - 1)].2;
        assert_eq!(s.n, [9399, 8867, 8962][a - 1]);
        assert_eq!(s.checked, [11, 10, 10][a - 1]);
        assert!(s.control_min.iter().all(|&l| l > s.quantiles[2].hi));
        if a != b {
            comparisons += 1;
            assert!(own.rms.hi < s.rms.lo && own.trimmed.hi < s.trimmed.lo);
            assert!(s.own_closer > 0 && s.other_closer > 0);
            assert!(2 * (s.own_closer + s.other_closer) < s.n);
        }
    }
    assert_eq!(comparisons, 6);
    assert_eq!((rows[5].2.own_closer, rows[5].2.other_closer), (2971, 978));
}
