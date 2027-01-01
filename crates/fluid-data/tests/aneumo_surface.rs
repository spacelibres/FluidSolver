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
