use fluid_data::aneumo::rounding::audit_at;

#[test]
#[ignore = "需要 D01 三段 VTK、编号 2 的原网格和四份 NPY 区段"]
fn only_two_high_rates_exclude_zero_under_the_last_rounding_model() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let result = audit_at(&root).unwrap();
    assert_eq!(result.rows.len(), 24);
    assert_eq!(result.npy_rows, 168901);
    assert_eq!(result.unequal_npy_scalars, 0);
    assert_eq!(result.unequal_mesh_coordinates, 444);
    assert_eq!(result.patch_coordinates, [1, 0, 195]);
    assert_eq!(result.mesh_imbalance.len(), 8);
    assert!((result.mesh_imbalance[7] - 0.002078425842624828).abs() < 1e-12);
    let excluded = result
        .rows
        .iter()
        .filter(|r| r.excludes_zero)
        .map(|r| (r.id, r.rate))
        .collect::<Vec<_>>();
    assert_eq!(excluded, vec![(2, "0.00375"), (2, "0.004")]);
    for row in result.rows {
        assert!(row.max_patch_difference < 1e-10);
        assert!(row.bound > 0.);
        assert_eq!(row.excludes_zero, row.imbalance > row.bound);
    }
}
