use fluid_data::flowbench::scale::{Candidate, STEPS, audit_at};

fn winner(rows: &[Candidate]) -> &Candidate {
    let min = rows
        .iter()
        .min_by(|a, b| a.score.total_cmp(&b.score))
        .unwrap();
    assert_eq!(rows.iter().filter(|c| c.score == min.score).count(), 1);
    min
}

#[test]
#[ignore = "需要 D02 首组两个前缀和两个补段"]
fn flowbench_gauge_and_differencing_counterexamples() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let r = audit_at(&root).unwrap();
    assert_eq!(
        r.geometry.axes.map(|a| a.violations),
        [[43400, 0], [43400, 0], [222336, 0]]
    );
    assert_eq!(
        (r.geometry.centers, r.centers, r.blocks, r.samples.len()),
        (1779768, 1052160, 7216, 10)
    );
    for s in r.samples {
        let g = &s.gauge;
        assert_eq!((g.points, g.zeros, g.anchor), (1894400, 1, Some([0; 3])));
        assert!(g.sum[1] < 0. || g.sum[0] > 0.);
        for (i, rows) in s.scores.iter().enumerate() {
            let best = winner(rows);
            let exceptional = i == 0 && (s.re == 20. || s.re == 28.);
            assert_eq!(best.h, STEPS[1]);
            assert_eq!(
                (best.a, best.b),
                if exceptional { (1., 0.) } else { (2., 1.) }
            );
            for group in rows.as_chunks::<3>().0 {
                if group[0].a == 2. {
                    assert_eq!(winner(group).b, 1.);
                }
            }
        }
        for (i, rows) in s.local.iter().enumerate() {
            let best = winner(rows);
            assert_eq!(
                (best.a, best.b, best.h),
                (2., 1., STEPS[usize::from(i == 1)])
            );
            for group in rows.as_chunks::<3>().0 {
                assert_eq!(winner(group).b, 1.);
            }
        }
        let p = s.partition;
        assert_eq!(p.total.count, r.centers);
        assert_eq!(p.groups[0].count, r.blocks);
        assert_eq!(p.groups.map(|g| g.count), [7216, 894784, 73928, 76232]);
        let rest = p.groups[3];
        assert!(rest.sum > 0.66 * p.total.sum && rest.sum < 0.92 * p.total.sum);
        assert_eq!(p.total.at, rest.at);
        assert!(p.outer.sum < 0.031 * p.total.sum);
        let included = p.groups[0].sum + p.groups[1].sum;
        assert!(p.scatter > 0.87 * included && p.scatter < 0.98 * included);
        assert!((p.scatter + p.mean_energy - included).abs() < 1e-9 * included);
    }
}
