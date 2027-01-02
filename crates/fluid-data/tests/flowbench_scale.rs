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
        // 两个预先指定的近区。补集直接累加，避免用两个接近的总和相减。
        let mut split = [[(0usize, 0., 0.); 2]; 2];
        for grid in &p.buckets {
            for (d, row) in grid.iter().enumerate() {
                for (x, bucket) in row.iter().enumerate() {
                    for (parts, k) in split.iter_mut().zip([d, x]) {
                        let part = &mut parts[usize::from(k > 2)];
                        part.0 += bucket.a.count;
                        part.1 += bucket.a.sum;
                        part.2 += bucket.b_sum;
                    }
                    if bucket.a.peak == p.total.peak {
                        assert_eq!((d, x), (0, 0));
                    }
                    if x <= 2 && d > 2 {
                        assert_eq!(bucket.a.count, 0);
                    }
                }
            }
        }
        let positive = |a: f64, b: f64| {
            assert!((a - b).abs() > 1e-9 * (a + b));
            a > b
        };
        assert_eq!(positive(p.total.sum, p.b_total), matches!(s.re, 20. | 28.));
        for (j, [near, far]) in split.into_iter().enumerate() {
            assert_eq!(near.0, [84992, 37144][j]);
            assert_eq!(near.0 + far.0, r.centers);
            assert!(near.1 > 0.5 * p.total.sum);
            assert_eq!(
                positive(near.1, near.2),
                j == 1 || !matches!(s.re, 734. | 877.)
            );
            assert!(!positive(far.1, far.2));
        }
        let rest = p.groups[3];
        assert!(rest.sum > 0.66 * p.total.sum && rest.sum < 0.92 * p.total.sum);
        assert_eq!(p.total.at, rest.at);
        assert!(p.outer.sum < 0.031 * p.total.sum);
        let included = p.groups[0].sum + p.groups[1].sum;
        assert!(p.scatter > 0.87 * included && p.scatter < 0.98 * included);
        assert!((p.scatter + p.mean_energy - included).abs() < 1e-9 * included);
    }
}

#[test]
#[ignore = "需要 D02 首组两个前缀和两个补段"]
fn momentum_interaction_needs_two_controls() {
    use fluid_data::flowbench::scale::balance::{Energy, audit_at};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let data = audit_at(&root).unwrap();
    assert_eq!(data.len(), 10);
    // 五种差额，只有端点严格分离才返回方向。零和非有限不能蒙混过关。
    let positive = |e: Energy, a: usize, b: usize| {
        let (x, y) = (e.bounds[a], e.bounds[b]);
        assert!(x.hi < y.lo || y.hi < x.lo);
        assert_eq!(x.lo > y.hi, e.scores[a] > e.scores[b]);
        x.lo > y.hi
    };
    for r in data {
        let [inner, shell, far] = r.zones;
        let wide = r.near();
        let all = r.total();
        assert_eq!(r.zones.map(|z| z.count), [37144, 47848, 967168]);
        assert_eq!(r.edge.map(|z| z.count), [0, 0, 26624]);
        let share = r.edge[2].scores[3] / all.scores[3];
        assert!((0.00052..0.00208).contains(&share));
        for e in [inner, shell, far, wide, all, r.edge[2]] {
            for (a, b) in [(3, 0), (1, 0), (3, 2), (2, 0), (3, 1)] {
                positive(e, a, b);
            }
        }
        let high = matches!(r.re, 734. | 877.);
        assert!(positive(inner, 3, 0));
        assert!(!positive(shell, 3, 0) && !positive(far, 3, 0));
        assert_eq!(positive(wide, 3, 0), !high);
        assert_eq!(positive(all, 3, 0), matches!(r.re, 20. | 28.));
        assert!(!positive(all, 3, 2));
        assert_eq!(positive(all, 1, 0), matches!(r.re, 20. | 28. | 42.));
        if high {
            let flips = shell.gap_terms().map(|term| {
                let gap = wide.gap() - term;
                assert!(gap.abs() > 1e-9 * (wide.scores[3] + wide.scores[0] + term.abs()));
                gap > 0.
            });
            assert_eq!(flips, [false, false, true, r.re == 734., r.re == 734.]);
            assert!(positive(shell, 2, 0) && !positive(shell, 3, 1));
        }
    }
}

#[test]
#[ignore = "需要 D02 首组两个前缀和两个补段"]
fn stride_counterexamples_and_common_centers() {
    use fluid_data::flowbench::scale::balance::strides::audit_at;
    use std::collections::BTreeMap;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut grouped = BTreeMap::new();
    let rows = audit_at(&root).unwrap();
    assert_eq!(rows.len(), 1230);
    for row in rows {
        assert!(row.both.contains(row.value));
        assert!(!row.direct.contains(0.) && !row.factored.contains(0.));
        let key = (row.re as u32, row.region, row.metric);
        let series = grouped.entry(key).or_insert(([None; 3], row.count));
        assert_eq!(series.1, row.count);
        let i = [1, 2, 4].iter().position(|s| *s == row.stride).unwrap();
        assert!(series.0[i].replace(row.both.lo > 0.).is_none());
    }
    assert_eq!(grouped.len(), 410);
    let mut changed = [0; 2];
    for ((r, region, metric), (slots, _)) in grouped {
        let signs = slots.map(Option::unwrap);
        if signs[1] != signs[0] || signs[2] != signs[0] {
            changed[usize::from(metric.starts_with("omit_"))] += 1;
        }
        match (region, metric) {
            ("all", "k0") if r == 418 => assert_eq!(signs, [true, false, true]),
            ("all", "delta") => assert_eq!(signs, [matches!(r, 20 | 28), false, false]),
            ("inner", "k1") => assert_eq!(signs, [true, true, false]),
            ("near", "omit_2cg") => assert_eq!(signs, [true; 3]),
            ("near", "omit_neg4gt") if r == 734 => assert_eq!(signs, [true, false, false]),
            ("near", "omit_neg4gt") if r == 877 => assert_eq!(signs, [false; 3]),
            _ => {}
        }
    }
    assert_eq!(changed, [50, 22]);
}

#[test]
#[ignore = "需要 D02 首组两个前缀和两个补段"]
fn shared_face_wall_counterexample() {
    let rows = fluid_data::flowbench::rays::audit_at(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../.."
    )))
    .unwrap();
    assert_eq!(rows.len(), 180);
    for (far, expected) in [
        (false, [1088040, 359993, 603031, 125016, 254550]),
        (true, [899880, 285444, 491264, 123172, 197853]),
    ] {
        let mut totals = [0usize; 5];
        for r in rows.iter().filter(|r| r.far == far) {
            assert_eq!(r.count, r.positive + r.negative + r.float_unknown);
            if r.axis == 1 && r.component == 0 {
                assert_eq!(r.count, if far { 9544 } else { 11780 });
                assert_eq!(r.negative, r.count);
                assert_eq!(r.robust, r.count);
                if r.re == 877 {
                    assert_eq!(r.at, [1, 2]);
                    assert_eq!(
                        r.numerator().to_string(),
                        "514737479994221465739126215352188574235623422"
                    );
                }
            }
            for (total, v) in
                totals
                    .iter_mut()
                    .zip([r.count, r.positive, r.negative, r.float_unknown, r.robust])
            {
                *total += v;
            }
        }
        assert_eq!(totals, expected);
    }
}

#[test]
#[ignore = "需要 D02 首组两个前缀和两个补段"]
fn overwritten_wall_is_not_identified_by_driven_component() {
    let rows = fluid_data::flowbench::rays::overwrite_at(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../.."
    )))
    .unwrap();
    assert_eq!(rows.len(), 180);
    for (far, expected) in [
        (false, [1088040, 162912, 132258, 792870, 20763]),
        (true, [899880, 141975, 108629, 649276, 15261]),
    ] {
        let mut totals = [0usize; 5];
        for r in rows.iter().filter(|r| r.far == far) {
            let along_c = r.axis == 2;
            let count = match (far, along_c) {
                (true, true) => 10908,
                (true, false) => 9544,
                (false, true) => 12708,
                (false, false) => 11780,
            };
            assert_eq!(r.count, count);
            assert_eq!(r.positive + r.negative + r.float_unknown, count);
            if r.axis == 1 && r.component == 0 {
                assert_eq!(r.float_unknown, count);
            }
            if r.axis == 0 && r.component == 1 && r.re == 877 {
                assert_eq!(r.at, [125, 126]);
                assert_eq!(
                    r.numerator().to_string(),
                    "41690371181593713022032539431833279829901312"
                );
            }
            for (t, v) in
                totals
                    .iter_mut()
                    .zip([r.count, r.positive, r.negative, r.float_unknown, r.robust])
            {
                *t += v;
            }
        }
        assert_eq!(totals, expected);
    }
}

#[test]
#[ignore = "需要 D02 首组两个前缀和两个补段"]
fn pressure_support_is_not_a_distance_threshold_or_corner_union() {
    let rows = fluid_data::flowbench::support::audit_at(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../.."
    )))
    .unwrap();
    assert_eq!(rows.len(), 10);
    for r in rows {
        assert_eq!(
            [r.negative, r.nonzero, r.moving, r.changed],
            [202752, 70640, 0, 0]
        );
        assert_eq!(r.deepest, (0.47637796, 1040318));
        assert_eq!(r.shallowest_zero, (0.0024508194, 596000));
        assert!(r.threshold_rejected);
        assert_eq!(r.uncovered, [1440, 0]);
        assert_eq!(r.excluded, [61792, 55592, 49776, 39752, 24416]);
        assert_eq!(r.global, [55704, 49856, 44400, 35480, 21312]);
    }
}

#[test]
#[ignore = "需要 D02 首组两个前缀和两个补段"]
fn pressure_values_are_not_a_fixed_affine_template() {
    let groups = fluid_data::flowbench::support::fill::audit_at(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../.."
    )))
    .unwrap();
    for g in groups {
        assert_eq!((g.fixed, g.matched), (0, 0));
        assert_eq!(
            (g.n, g.distinct, g.peak_count),
            if g.deep {
                (24416, 3104, 22)
            } else {
                (70640, 8720, 31)
            }
        );
        assert_eq!(g.samples.len(), 10);
        assert!(g.samples.iter().all(|s| s.reject_constant));
        if g.deep {
            assert!(
                g.samples
                    .iter()
                    .all(|s| s.positive == 0 || s.positive == g.n)
            );
            assert_eq!(g.samples.iter().filter(|s| s.positive > 0).count(), 6);
        }
        assert_eq!(g.pairs.len(), 45);
        let mut counts = [0usize; 3];
        for p in g.pairs {
            assert!(p.first_shift.is_some() && p.first_template.is_some());
            counts[0] += p.shift;
            counts[1] += p.template;
            counts[2] += p.flips;
        }
        assert_eq!(
            counts,
            if g.deep {
                [1098662, 1098535, 585984]
            } else {
                [3178743, 3178681, 1694038]
            }
        );
    }
}

#[test]
#[ignore = "需要 D02 首组两个前缀和两个补段"]
fn pressure_lines_and_sdf_axis_are_separate_checks() {
    let (r, rows) = fluid_data::flowbench::support::layout::audit_at(std::path::Path::new(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../.."),
    ))
    .unwrap();
    assert_eq!((r.sites, r.classes, r.singleton), (70640, 8720, 2504));
    assert_eq!(
        (r.boxes, r.face_connected, r.wide_connected),
        (6216, 6216, 6216)
    );
    assert_eq!(r.line, [248, 248, 5720]);
    assert_eq!(r.span, [3, 3, 30]);
    assert_eq!(r.adjacent, [720, 720, 60480]);
    assert_eq!(r.first_disconnected, None);
    assert_eq!(rows.len(), 6);
    for (i, x) in rows.iter().enumerate() {
        assert_eq!((x.axis, x.denominator), (i / 2, 127 + i % 2));
        assert_eq!((x.cap_samples, x.center_bad, x.boundary), (64, 0, 0));
        let h = x.denominator as f64;
        assert_eq!(x.height_lo <= h && h <= x.height_hi, i == 4);
        if i != 4 {
            assert!(x.height_lo > x.height_hi);
        }
        let expected = match i {
            4 => [0, 0, 0, 0],
            5 => [270616, 845824, 1116440, 3840],
            _ => [
                1019368,
                786432,
                1805328,
                if i % 2 == 0 { 64224 } else { 63200 },
            ],
        };
        assert_eq!(
            [x.flat_bad, x.corner_bad, x.relaxed_bad, x.cylinder_bad],
            expected
        );
    }
}

#[test]
#[ignore = "需要 D02 首份 X 前缀"]
fn a_shared_section_does_not_establish_a_circular_cylinder() {
    let rows = fluid_data::flowbench::columns::audit_at(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../.."
    )))
    .unwrap();
    assert_eq!(rows.len(), 4);
    for (i, r) in rows.iter().enumerate() {
        assert_eq!(
            (r.d, r.midpoint),
            (if i < 2 { 127 } else { 128 }, i % 2 != 0)
        );
        assert!(r.radius_lo > r.radius_hi);
        assert_eq!((r.impossible_cap, r.above), (0, 0));
        assert_eq!(r.below, [16224, 16264, 16384, 16384][i]);
        if r.d == 127 {
            assert_eq!((r.rejected, r.first, r.max_at), (0, None, 1720));
            if !r.midpoint {
                assert_eq!(
                    (r.radius_lo, r.radius_hi),
                    (17873660710869039, 17852131420034653)
                );
                assert_eq!((r.lo_at, r.hi_at), (5289, 4286));
            }
        } else {
            assert_eq!((r.rejected, r.first), (16384, Some(0)));
        }
    }
}

#[test]
#[ignore = "需要 D02 首份 X 前缀"]
fn matching_masks_do_not_certify_exact_polygons() {
    let rows = fluid_data::flowbench::columns::polygon::audit_at(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../.."
    )))
    .unwrap();
    assert_eq!(rows.len(), 6);
    for (i, r) in rows.iter().enumerate() {
        assert_eq!((r.n, r.vertex), (32 << (i / 2), i % 2 == 0));
        assert_eq!(r.signs, [1024, 512, 0, 0, 0, 0][i]);
        assert_eq!(
            r.outside,
            [1493576, 1497184, 144080, 1826536, 1488592, 1826088][i]
        );
        assert_eq!(
            r.midpoint,
            [1560816, 1579328, 498656, 1826536, 1564008, 1826264][i]
        );
        assert_eq!(r.midpoint + r.contained, 128usize.pow(3));
        assert_eq!(
            r.relaxed,
            [1481264, 1489136, 0, 1826536, 1477016, 1825032][i]
        );
        if i == 2 {
            assert_eq!(r.first, Some(285471));
        }
    }
}

#[test]
#[ignore = "需要 D02 首份 X 前缀"]
fn vertex_rounding_reconstructs_first_distance_field_only_in_centered_model() {
    let rows = fluid_data::flowbench::columns::polygon::quantized::audit_at(std::path::Path::new(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../.."),
    ))
    .unwrap();
    assert_eq!(rows.len(), 4);
    for (i, r) in rows.iter().enumerate() {
        assert_eq!((r.model.vertex, r.shift), (i < 2, i % 2 != 0));
        assert_eq!(r.model.signs, 0);
        assert_eq!(r.model.outside, [0, 579892, 1826536, 1826536][i]);
        assert_eq!(r.strict, [2097152, 1049804, 270616, 270616][i]);
        assert_eq!(r.model.midpoint + r.strict, 128usize.pow(3));
        assert_eq!(r.bit_diff, r.model.midpoint);
        assert_eq!(r.first_bit, [None, Some(7), Some(0), Some(0)][i]);
    }
}

#[test]
#[ignore = "需要 D02 首组四份前缀"]
fn velocity_mask_identifies_an_interval_not_a_unique_grid() {
    let rows = fluid_data::flowbench::columns::polygon::quantized::mask::audit_at(
        std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")),
    )
    .unwrap();
    assert_eq!(rows.len(), 10);
    for (r, re) in rows
        .iter()
        .zip([198, 20, 279, 28, 418, 42, 734, 73, 877, 88])
    {
        assert_eq!(r.re, re);
        assert_eq!(
            (r.wall_still, r.still, r.sdf_disagreements),
            (80392, 202752, 0)
        );
        assert_eq!(r.touches, [0, 0]);
        assert!(r.compatible());
        assert_eq!(r.low.fraction(), (874881476460544, 6897343235721));
        assert_eq!(r.high.fraction(), (3505492110344192, 27589379936523));
        assert_eq!((r.low.index, r.high.index), (532000, 612128));
        assert_eq!(r.band, 2816);
        let [min, max, rms] = r.speed;
        assert!(0. < min && min < rms && rms < max && max < 0.016);
        for (e, want) in r
            .errors
            .iter()
            .zip([(0, 0), (2816, 0), (0, 5632), (17688, 0)])
        {
            assert_eq!((e.moving_inside, e.still_outside), want);
        }
    }
}
