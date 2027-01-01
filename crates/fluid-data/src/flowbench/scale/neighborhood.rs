//! 到 X0 非正采样点的截断棋盘距离。外部区域不作隐式填充。
use super::indices;

const CAP: u8 = 13;
pub const BANDS: [&str; 6] = ["4", "6", "8", "10", "12", "far"];

pub(super) fn band(x: f64) -> usize {
    [4., 6., 8., 10., 12.].partition_point(|&edge| edge < x)
}

pub(super) fn distances(sdf: &[f32], n: usize) -> Vec<u8> {
    let mut src: Vec<_> = sdf.iter().map(|&x| if x <= 0. { 0 } else { CAP }).collect();
    let mut dst = vec![CAP; src.len()];
    // 每次沿一条轴加入一维偏移。max 与有限 min 可交换，超过截断半径不影响结果。
    for (axis, step) in [n * n, n, 1].into_iter().enumerate() {
        for (i, out) in dst.iter_mut().enumerate() {
            let x = indices(i, n)[axis];
            let mut best = src[i];
            for r in 1..CAP {
                if r >= best {
                    break;
                }
                let offset = usize::from(r);
                if x >= offset {
                    best = best.min(src[i - offset * step].max(r));
                }
                if x + offset < n {
                    best = best.min(src[i + offset * step].max(r));
                }
            }
            *out = best;
        }
        std::mem::swap(&mut src, &mut dst);
    }
    src
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn brute_force_nearest_including_faces_and_corners() {
        let n = 17;
        let mut sdf = vec![1.; n * n * n];
        assert!(distances(&sdf, n).iter().all(|&x| x == CAP));
        for i in [0, 15 * n * n + 2 * n, n * n * n - 1, 8 * n * n + 8 * n + 9] {
            sdf[i] = if i == 0 { 0. } else { -1. };
            let sites: Vec<_> = sdf
                .iter()
                .enumerate()
                .filter(|(_, v)| **v <= 0.)
                .map(|(j, _)| indices(j, n))
                .collect();
            for (j, d) in distances(&sdf, n).into_iter().enumerate() {
                let p = indices(j, n);
                let expected = sites
                    .iter()
                    .map(|q| (0..3).map(|a| p[a].abs_diff(q[a])).max().unwrap())
                    .min()
                    .unwrap();
                assert_eq!(d, CAP.min(expected as u8));
            }
        }
        assert_eq!(band(8.), 2);
        assert_eq!(band(8f64.next_up()), 3);
        assert_eq!(band(13.), 5);
    }

    #[test]
    fn diagonal_escapes_ray_check() {
        let n = 17;
        let mut sdf = vec![1.; n * n * n];
        let i = sdf.len() / 2;
        sdf[0] = 0.;
        assert_eq!(super::super::interior(&sdf, n), [i]);
        assert_eq!(distances(&sdf, n)[i], 8);
    }
}
