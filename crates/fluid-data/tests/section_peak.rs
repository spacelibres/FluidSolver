//! 单独的测试进程，从仓库根目录核验固定发现组。
#[test]
#[ignore = "需要 D01 已登记的三个 VTK 区段"]
fn all_sections_attain_candidate_peak_without_full_coverage() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    std::env::set_current_dir(root).unwrap();
    let rows = fluid_data::aneumo::peak_audit().unwrap();
    assert_eq!(rows.len(), 24);
    let rates = [
        "0.001", "0.0015", "0.002", "0.0025", "0.003", "0.0035", "0.00375", "0.004",
    ];
    for (i, r) in rows.iter().enumerate() {
        assert_eq!((r.id, r.rate), (i / 8 + 1, rates[i % 8]));
        let (total, coarse, fine, both) = [
            (1204, 956, 1130, 57),
            (1040, 878, 998, 38),
            (1009, 834, 939, 61),
        ][i / 8];
        assert_eq!(r.candidates, total);
        assert_eq!(r.touching_vertex, 0);
        assert_eq!(r.missed, [total - coarse, total - fine, both]);
        assert_eq!(r.maxima, 1);
        assert!(r.peaks_equal);
        assert_eq!(r.certified, [true, true]);
    }
}
