//! Liu 21436910 方腔取向表。只复核发布的距离和差值，不读取场或执行附件代码。
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fs, io};

const FILE: &str = "tmp/p2/cavity-sources/orientation_pairs.csv";
const SHA: &str = "6f881d709154da56377308518eae7ce8edc8242f9be3c029e0ababe0dba68b78";
const SQUARE: [u16; 4] = [25, 33, 49, 65];
const RECT: [(u16, u16); 6] = [(25, 33), (25, 49), (33, 49), (33, 65), (41, 65), (49, 81)];
fn distances(a: f64, b: f64, d: f64) -> Option<[f64; 4]> {
    let contrast = (a - b).abs();
    if ![a, b, d, a + b]
        .into_iter()
        .all(|v| v.is_finite() && v >= 0.)
        || d < contrast
        || d > a + b
    {
        return None;
    }
    Some([a.max(b), a.min(b), contrast, d - contrast])
}
fn review(input: &str) -> Option<String> {
    let mut rows = input.lines();
    let names: Vec<_> = rows.next()?.split(',').collect();
    if names.len() != 31
        || names[16..23]
            != [
                "rotation_defect_ref_normalized",
                "true_error_rotation0",
                "true_error_rotation1",
                "max_true_error",
                "min_true_error",
                "orientation_error_contrast",
                "reverse_triangle_slack",
            ]
    {
        return None;
    }
    let mut keys = BTreeSet::new();
    for re in [100, 400] {
        for n in SQUARE {
            keys.insert((re, n, n));
        }
        for (n, m) in RECT {
            keys.insert((re, n, m));
            keys.insert((re, m, n));
        }
    }
    let mut result = String::from(
        "Re,nx,ny,reference_scaled_defect,min_reference_distance,max_reference_distance,contrast,slack\n",
    );
    for row in rows {
        let s: Vec<_> = row.split(',').collect();
        if s.len() != names.len() {
            return None;
        }
        let re = match s[0] {
            "100.0" => 100,
            "400.0" => 400,
            _ => return None,
        };
        let (x, y) = (s[1].parse().ok()?, s[2].parse().ok()?);
        if !keys.remove(&(re, x, y)) || s[3] != if x == y { "square" } else { "rectangular" } {
            return None;
        }
        let mut v = [0.; 31];
        for (i, t) in s.iter().enumerate() {
            if i != 3 {
                v[i] = t.parse::<f64>().ok().filter(|n| n.is_finite())?;
            }
        }
        if v[7] != 4. {
            return None;
        }
        let d = v[16];
        let derived = distances(v[17], v[18], d)?;
        if v[19..23] != derived {
            return None;
        }
        let [hi, lo, gap, slack] = derived;
        result.push_str(&format!("{re},{x},{y},{d},{lo},{hi},{gap},{slack}\n"));
    }
    keys.is_empty().then_some(result)
}
fn main() -> io::Result<()> {
    let raw = fs::read_to_string(FILE)?;
    if format!("{:x}", Sha256::digest(raw.as_bytes())) != SHA {
        return Err(io::ErrorKind::InvalidData.into());
    }
    print!("{}", review(&raw).ok_or(io::ErrorKind::InvalidData)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equal_bias_can_hide_and_bounds_allow_equality() {
        assert_eq!(distances(9., 9., 0.), Some([9., 9., 0., 0.]));
        assert_eq!(distances(2., 5., 3.), Some([5., 2., 3., 0.]));
        assert_eq!(distances(2., 5., 7.), Some([5., 2., 3., 4.]));
    }
    #[test]
    fn invalid_distances_fail() {
        for d in [-1., 2.99, 7.01, f64::NAN, f64::INFINITY] {
            assert!(distances(2., 5., d).is_none());
        }
        assert!(distances(-1., 1., 0.).is_none());
        assert!(distances(f64::MAX, f64::MAX, 0.).is_none());
    }
    #[test]
    #[ignore = "需要按 CAVITY_ORBIT.md 校验的作者原表"]
    fn published_rows_fail_on_corruption() {
        let s = fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(FILE),
        )
        .unwrap();
        assert_eq!(review(&s).unwrap().lines().count(), 33);
        let first = s.lines().nth(1).unwrap();
        assert!(review(&s.replace(first, "")).is_none());
        assert!(review(&format!("{}\n{first}", s.trim_end())).is_none());
        let mut vals: Vec<_> = first.split(',').collect();
        vals[16] = vals[15];
        assert!(review(&s.replace(first, &vals.join(","))).is_none());
        assert!(review(&s.replace("rotation_defect_ref_normalized", "rotation_defect")).is_none());
    }
}
