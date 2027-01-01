use fluid_data::xpinn::audit_at;
use std::path::Path;

#[test]
#[ignore = "需要 D16 及 D26 的固定版本"]
fn calibration_cavity_is_an_interior_grid_not_a_wall_check() {
    let report = audit_at(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))).unwrap();
    assert_eq!(report.common_centers, 0);
    assert_eq!(report.wall_counts, [0; 6]);
    let g = report.grid;
    assert_eq!(g.axes[0], g.axes[1]);
    assert_eq!(g.axes[1], g.axes[2]);
    for axis in &g.axes {
        assert!(axis[0] > 0. && axis[63] < 1.);
        assert!(axis.windows(2).all(|p| p[0] < p[1]));
        assert!(
            axis.iter()
                .enumerate()
                .all(|(i, &x)| x != (i as f32 + 0.5) / 64. && x != i as f32 / 63.)
        );
    }
    assert_eq!(g.rows.len(), 262144);
    for (k, j) in g.rows.into_iter().enumerate() {
        assert_eq!(j, k / 4096 + (k / 64 % 64) * 64 + (k % 64) * 4096);
    }
    let expected = include_str!("../../../research/manifests/D26_FIELDS.csv");
    assert_eq!(expected.lines().count(), 6);
    for (line, hash) in expected.lines().skip(1).zip(&g.hashes) {
        assert_eq!(line.rsplit(',').next(), Some(hash.as_str()));
    }
}
