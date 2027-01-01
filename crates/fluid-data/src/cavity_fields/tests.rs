use super::*;
use crate::SteadyRe;

const SHIFT: f64 = 1.0 / (1 << 25) as f64;

// 4³ 网格，允许中间三张平面各自偏离名义值，单元按 z 最快的顺序写入。
fn fixture(shift: [f64; 3]) -> CavityCase {
    let mut case = CavityCase {
        re: SteadyRe::ALL[0],
        velocity: vec![[0.0; 3]; 64],
        pressure: vec![0.0; 64],
        cell_centers: vec![],
        cell_volumes: vec![],
        points: vec![],
        hex_cells: vec![],
    };
    let planes = shift.map(|d| [0.0, 0.25, 0.5 + d, 0.75, 1.0]);
    for &z in &planes[2] {
        for &y in &planes[1] {
            for &x in &planes[0] {
                case.points.push([x, y, z]);
            }
        }
    }
    for i in 0..4 {
        for j in 0..4 {
            for k in 0..4 {
                let base = i + 5 * j + 25 * k;
                case.hex_cells
                    .push([0, 1, 6, 5, 25, 26, 31, 30].map(|id| base as i32 + id));
                let low = case.points[base];
                let high = case.points[base + 31];
                case.cell_centers
                    .push(std::array::from_fn(|d| (low[d] + high[d]) * 0.5));
                case.cell_volumes
                    .push((0..3).map(|d| high[d] - low[d]).product());
            }
        }
    }
    case
}

fn run(case: &CavityCase) -> io::Result<Analysis> {
    analyse_grid(case, &Grid::build(case, 4)?)
}

fn metric(result: &Analysis, label: &str) -> f64 {
    result
        .metrics
        .iter()
        .find(|(name, _)| *name == label)
        .unwrap()
        .1
}

#[track_caller]
fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-13, "{actual} != {expected}");
}

#[test]
fn affine_slice_and_profiles_use_physical_centers() {
    let mut case = fixture([SHIFT, -SHIFT, SHIFT]);
    let field = |x: f64, y: f64, z: f64| [x + 2.0 * y + 3.0 * z, y - 2.0 * z, 3.0 * x - y + z];
    for (row, &[x, y, z]) in case.cell_centers.iter().enumerate() {
        case.velocity[row] = field(x, y, z);
        case.pressure[row] = x + y + z;
    }
    let result = run(&case).unwrap();
    assert_eq!(result.slice.len(), 16);
    let grid = Grid::build(&case, 4).unwrap();
    for (i, pixel) in result.slice.iter().enumerate() {
        let x = grid.centers[0][i % 4];
        let y = grid.centers[1][i / 4];
        assert_eq!([pixel.x, pixel.y], [x, y]);
        let [u, v, w] = field(x, y, 0.5);
        close(pixel.u, u);
        close(pixel.v, v);
        close(pixel.w, w);
        close(pixel.p, x + y + 0.5);
        close(pixel.p_zero, x + y - 1.0);
    }
    for (component, axis) in [1, 0, 2].into_iter().enumerate() {
        assert_eq!(result.profiles[component].len(), 4);
        for (i, sample) in result.profiles[component].iter().enumerate() {
            let mut xyz = [0.5; 3];
            xyz[axis] = grid.centers[axis][i];
            assert_eq!(sample.coordinate, xyz[axis]);
            let exact = field(xyz[0], xyz[1], xyz[2])[component];
            close(sample.linear, exact);
            close(sample.cubic, exact);
        }
    }
    close(metric(&result, "mirror_z_max_abs"), SHIFT);
}

#[test]
fn tensor_cubic_matches_polynomial_and_reports_linear_sensitivity() {
    let mut case = fixture([0.0; 3]);
    for (row, &[x, y, z]) in case.cell_centers.iter().enumerate() {
        case.velocity[row] = [y * x.powi(3) * z.powi(3), 2.0 * y * y, 3.0 * x * x];
    }
    let result = run(&case).unwrap();
    for (i, p) in result.profiles[0].iter().enumerate() {
        close(p.cubic, p.coordinate / 64.0);
        close(result.profiles[1][i].cubic, 0.5);
        close(result.profiles[2][i].cubic, 0.75);
    }
    let m = (0.375_f64.powi(3) + 0.625_f64.powi(3)) / 2.0;
    close(
        metric(&result, "profile_u_max_delta"),
        0.875 * (m * m - 1.0 / 64.0),
    );
    close(metric(&result, "profile_v_max_delta"), 2.0 / 64.0);
    close(metric(&result, "profile_w_max_delta"), 3.0 / 64.0);
}

#[test]
fn slice_cubic_sensitivity_and_full_pressure_follow_source_rows() {
    let mut case = fixture([0.0; 3]);
    for (row, &[x, _, z]) in case.cell_centers.iter().enumerate() {
        case.velocity[row] = [z * z, 2.0 * z.powi(3), x];
        case.pressure[row] = x - 4.0 * z * z;
    }
    let result = run(&case).unwrap();
    close(metric(&result, "slice_u_max_delta"), 1.0 / 64.0);
    close(metric(&result, "slice_v_max_delta"), 3.0 / 64.0);
    close(metric(&result, "slice_w_max_delta"), 0.0);
    close(metric(&result, "slice_p_max_delta"), 4.0 / 64.0);
    assert_eq!(result.pressures.len(), 64);
    for (row, &[p, zero]) in result.pressures.iter().enumerate() {
        assert_eq!(p, case.pressure[row]);
        close(zero, p - metric(&result, "pressure_mean"));
    }
}

#[test]
fn pressure_translation_and_first_layers_respect_weights() {
    let mut case = fixture([SHIFT, 0.0, 0.0]);
    for (row, &[x, _, _]) in case.cell_centers.iter().enumerate() {
        if x < 0.5 {
            case.pressure[row] = 2.0;
            case.velocity[row] = [1.0, 0.0, 0.0];
        }
    }
    let before = case.pressure.clone();
    let result = run(&case).unwrap();
    assert_eq!(case.pressure, before);
    let left = 0.5 + SHIFT;
    close(metric(&result, "pressure_mean"), 2.0 * left);
    close(metric(&result, "pressure_zero_mean"), 0.0);
    close(metric(&result, "wall_x0_rms"), 1.0);
    close(metric(&result, "wall_x1_rms"), 0.0);
    close(metric(&result, "wall_y1_rms"), (1.0 - left).sqrt());
    for label in ["wall_y0_rms", "wall_z0_rms", "wall_z1_rms"] {
        close(metric(&result, label), left.sqrt());
    }
}

#[test]
fn reflection_reverses_only_w_and_detects_broken_pairs() {
    let mut case = fixture([0.0; 3]);
    for (row, &[x, y, z]) in case.cell_centers.iter().enumerate() {
        case.velocity[row] = [x, y, z - 0.5];
        case.pressure[row] = 5.0 + (z - 0.5).powi(2);
    }
    let symmetric = run(&case).unwrap();
    close(metric(&symmetric, "mirror_velocity_rms"), 0.0);
    close(metric(&symmetric, "mirror_pressure_rms"), 0.0);
    case.velocity[0] = [3.125, 0.125, 3.625];
    case.pressure[0] += 2.0;
    let broken = run(&case).unwrap();
    // 一对单元各贡献 3² + 4² 的向量残差平方。
    close(
        metric(&broken, "mirror_velocity_rms"),
        (50.0_f64 / 64.0).sqrt(),
    );
    close(
        metric(&broken, "mirror_pressure_rms"),
        (8.0_f64 / 64.0).sqrt(),
    );
}

#[test]
fn shared_flux_cancels_globally_despite_nonzero_cell_divergence() {
    let mut case = fixture([0.0; 3]);
    for (row, &[x, y, z]) in case.cell_centers.iter().enumerate() {
        case.velocity[row] = [x, -2.0 * y, 4.0 * z];
    }
    let result = run(&case).unwrap();
    // 零壁通量使每个方向的末层导数从 a 变成 -3a。
    // 三方向互不相关，均值为 0，方差和为 3(1²+2²+4²)。
    close(metric(&result, "flux_sum"), 0.0);
    close(metric(&result, "divergence_inner_rms"), 3.0);
    close(metric(&result, "divergence_rms"), 63.0_f64.sqrt());
    close(metric(&result, "divergence_max_abs"), 17.0);
}

#[test]
fn normal_interpolation_uses_face_distance_and_area() {
    let mut case = fixture([SHIFT, -SHIFT, SHIFT]);
    for (row, &[x, y, z]) in case.cell_centers.iter().enumerate() {
        case.velocity[row] = [x, y, z];
    }
    // 逐格检查有符号的流出量，避免全域求和或取绝对值掩盖方向颠倒。
    let grid = Grid::build(&case, 4).unwrap();
    let (_, flux) = face_diagnostics(&case, &grid);
    for (row, center) in case.cell_centers.iter().enumerate() {
        let mut div = 3.0;
        for &x in center {
            if x > 0.75 {
                div -= 4.0;
            }
        }
        close(flux[row], div * case.cell_volumes[row]);
    }
    let result = run(&case).unwrap();
    close(metric(&result, "divergence_inner_rms"), 3.0);
    close(metric(&result, "divergence_rms"), 3.0);
    close(metric(&result, "divergence_max_abs"), 9.0);
    close(metric(&result, "flux_sum"), 0.0);
}

#[test]
fn refuses_nonfinite_input_or_overflow() {
    let mut case = fixture([0.0; 3]);
    case.pressure[0] = f64::NAN;
    assert!(run(&case).is_err());
    case.pressure[0] = 0.0;
    case.velocity[0][1] = f64::MAX;
    assert!(run(&case).is_err());
}
