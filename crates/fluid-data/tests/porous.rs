use fluid_data::porous::{audit_at, mean, spread};

#[test]
#[ignore = "需要 D03 收敛系列六份已提取点云"]
fn matched_walls_but_different_fluid_points() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let rows = audit_at(&root).unwrap();
    assert_eq!(rows.len(), 3);
    for (r, (count, nonzero, positive)) in
        rows.iter()
            .zip([(98, 20, false), (200, 28, false), (391, 39, true)])
    {
        assert_eq!(r.common, [0, count]);
        let [a, b] = &r.profiles;
        for p in [a, b] {
            assert_eq!((p.wall, p.zero, p.negative), (count, 0, 0));
            assert!(p.range[0] > 0.);
            for q in p.flux {
                assert!(spread(&q) > 0.);
                assert!((0.07..0.072).contains(&mean(q)));
            }
        }
        assert_eq!(a.nonzero_wall, nonzero);
        assert!(a.max_wall > 0.);
        assert_eq!(b.nonzero_wall, 0);
        assert_eq!(b.max_wall, 0.);
        assert!(r.stable);
        // 直接检查所有交叉配对，独立于同配置差与极差的比较。
        for x in a.flux.map(mean) {
            for y in b.flux.map(mean) {
                assert!(if positive { x > y } else { x < y });
            }
        }
    }
}
