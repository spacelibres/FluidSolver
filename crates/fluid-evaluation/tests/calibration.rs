//! Replay actual development fields only. Public summary tests do not replace this exercise.
use fluid_evaluation::{Case, Error, Grid, assess, balance, compare, format_field, read_field};
use std::path::Path;
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const CHECKS: &str = include_str!("../../../research/manifests/SHARED_FLUX.csv");

fn cases(mut check: impl FnMut(Case, &str, usize)) {
    for source in ["P2-SIM-039", "P2-SIM-041"] {
        for n in [4, 8, 16] {
            check(Case::load(Path::new(ROOT), source, n).unwrap(), source, n);
        }
    }
}

#[test]
fn refuse_unregistered_inputs_before_opening_files() {
    for id in ["P2-SIM-040", "P2-SIM-001", "../x", "formal"] {
        assert!(matches!(
            Case::load(Path::new(""), id, 8),
            Err(Error::OutsideCatalog)
        ));
    }
}

#[test]
#[ignore = "requires the six local force inputs and both verified P2 archives"]
fn endpoint_and_reference() {
    cases(|case, id, n| {
        let field = case.endpoint(Path::new(ROOT)).unwrap();
        let row = CHECKS
            .lines()
            .find(|line| line.starts_with(&format!("{id},{n},256,rest,")))
            .unwrap();
        let columns: Vec<_> = row.split(',').collect();
        let value = |j: usize| columns[j].parse::<f64>().unwrap();
        let actual = assess(&case, &field).unwrap();
        let c = &actual.comparison;
        let state = &actual.observed;
        for (j, measured) in [
            (15, c.fields[4].summary.relative),
            (16, c.fields[3].summary.relative),
            (11, state.momentum.peak),
            (10, state.divergence.peak),
        ] {
            assert!((measured - value(j)).abs() < 1e-12, "{id}:{n}:{j}");
        }
        let norm = |m: &[f64; 3]| m.iter().map(|x| x.abs()).fold(0., f64::max);
        let end = compare(&case.grid, &field, &case.discrete, case.amp).unwrap();
        let u = (0..3)
            .map(|j| end.fields[j].max_error.magnitude)
            .fold(0., f64::max);
        assert!((u - value(13)).abs() < 1e-12);
        assert!((end.fields[3].max_error.magnitude - value(14)).abs() < 1e-12);
        assert!(norm(&state.velocity_mean) < 1e-10);
        assert!(state.energy_gap.abs() < 1e-8);
        assert_eq!(state.divergence_map.len(), n.pow(3));
        assert_eq!(state.momentum_map.len(), n.pow(3));
        assert_eq!(state.flow.iter().map(Vec::len).sum::<usize>(), 3 * n);
        assert_eq!(state.seam_links_checked, 6 * n * n);
        assert_eq!(c.rotation_cells.len(), n.pow(3).div_ceil(10));
        let discrete = balance(&case.grid, &case.force, &case.discrete).unwrap();
        assert!(discrete.momentum.peak < 1e-12 && discrete.energy_gap.abs() < 1e-12);
        assert!(actual.reference.momentum.peak > 1e-5);
        let same = compare(&case.grid, &field, &field, case.amp).unwrap();
        assert!(same.fields.iter().all(|m| m.summary.rmse == 0.));
        let mut shifted = field.clone();
        for row in &mut shifted {
            row[3] += 0.75;
        }
        let moved = compare(&case.grid, &shifted, &field, case.amp).unwrap();
        assert!(moved.fields[3].max_error.magnitude < 1e-12);
        let mut shifted_target = field.clone();
        for row in &mut shifted_target {
            row[3] -= 0.125;
        }
        let twice = compare(&case.grid, &shifted, &shifted_target, case.amp).unwrap();
        assert_eq!(twice.predicted_gauge, moved.predicted_gauge);
        assert!((twice.reference_gauge + 0.125).abs() < 1e-12);
        assert!(twice.fields[3].max_error.magnitude < 1e-12);
        assert!(
            assess(&case, &case.exact)
                .unwrap()
                .gates
                .iter()
                .all(|g| g.failed.is_empty())
        );
        println!(
            "{id} {n} u={:e} p={:e} momentum={:e} energy={:e} gates={:?}",
            c.fields[4].summary.relative,
            c.fields[3].summary.relative,
            state.momentum.peak,
            state.energy_gap,
            actual.gates.map(|g| g.failed)
        );
    });
}
#[test]
#[ignore = "requires the six local force inputs and both verified P2 archives"]
fn reject_every_registered_defect() {
    cases(|case, _, n| {
        let original = case.endpoint(Path::new(ROOT)).unwrap();
        let grid = &case.grid;
        let mut defect = original.clone();
        defect[1 + n + n * n][0] += 1e-4;
        assert!(
            assess(&case, &defect)
                .unwrap()
                .gates
                .iter()
                .all(|g| g.failed.contains(&"divergence"))
        );
        for axis in 0..3 {
            let mut grid = Grid::new(n).unwrap();
            let end = original.len() - 1;
            grid.next[end][axis] = end;
            assert!(matches!(
                balance(&grid, &case.force, &original),
                Err(Error::Boundary)
            ));
            let mut seam = original.clone();
            seam[end][axis] += 0.01;
            assert!(
                assess(&case, &seam)
                    .unwrap()
                    .gates
                    .iter()
                    .all(|g| g.failed.contains(&"divergence"))
            );
        }
        let mut weights = grid.clone();
        weights.weight[2] *= 1.25;
        weights.weight[9] *= 0.75;
        assert!(matches!(
            compare(&weights, &original, &case.exact, case.amp),
            Err(Error::Weight)
        ));
        let mut inverted = original.clone();
        for row in &mut inverted {
            row[3] *= -1.;
        }
        assert!(
            assess(&case, &inverted)
                .unwrap()
                .gates
                .iter()
                .all(|g| g.failed.contains(&"pressure"))
        );
        let mut invalid = original.clone();
        invalid[1][1] = f64::NAN;
        assert!(matches!(assess(&case, &invalid), Err(Error::NonFinite)));
        let text = format_field(grid, &original).unwrap();
        let rows: Vec<_> = text.lines().collect();
        let mut duplicate = rows.clone();
        duplicate[2] = rows[1];
        assert_eq!(read_field(grid, &duplicate.join("\n")), Err(Error::Index));
        assert_eq!(
            read_field(grid, &rows[..rows.len() - 1].join("\n")),
            Err(Error::Shape)
        );
    });
}
