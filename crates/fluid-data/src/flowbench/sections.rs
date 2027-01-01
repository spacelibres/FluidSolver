use super::*;
use crate::section::{Check, Plane, Reading, Section};

fn plane(f: &Fields, n: usize, z: usize) -> Plane {
    let mut pixels = Vec::with_capacity(n * n);
    let mut sdf = Vec::with_capacity(n * n);
    for y in 0..n {
        for x in 0..n {
            let index = (x * n + y) * n + z;
            sdf.push(f[0][index]);
            pixels.push((f[0][index] > 0.).then(|| Reading {
                index,
                values: [2, 3, 4, 5].map(|i| f64::from(f[i][index])),
            }));
        }
    }
    Plane {
        xy: std::array::from_fn(|_| (0..n).map(|i| i as f64).collect()),
        z: z as f64,
        row: n / 2 - 1,
        pixels,
        sdf: Some(sdf),
    }
}

fn mirror(lower: &Plane, upper: Plane) -> io::Result<Check> {
    let mut paired = 0;
    let mut unequal_mask = 0;
    let mut rms = [0.; 5];
    for (a, b) in lower.pixels.iter().zip(&upper.pixels) {
        if a.is_some() != b.is_some() {
            unequal_mask += 1;
        }
        if let (Some(a), Some(b)) = (a, b) {
            paired += 1;
            let [u, v, w, p] = a.values;
            let [x, y, z, q] = b.values;
            for (sum, e) in rms.iter_mut().zip([u - x, v - y, w + z, p - q, w - z]) {
                *sum += e * e;
            }
        }
    }
    if paired == 0 {
        return Err(invalid("两层没有共同有效点"));
    }
    Ok(Check::Mirror {
        upper,
        paired,
        unequal_mask,
        rms: rms.map(|v| (v / paired as f64).sqrt()),
    })
}

/// 只读锁定的同几何十例，未确定物理采样偏移，禁止把索引当作米。
pub fn sections() -> io::Result<Vec<Section>> {
    let mut reader = Prefixes::open(std::path::Path::new(ROOT), Coverage::FirstGroup)?;
    let mut out = Vec::new();
    let mut first = None;
    let mut regimes = Vec::new();
    for _ in 0..Coverage::FirstGroup.count() {
        let f = reader.next_case()?;
        let reference = first.get_or_insert_with(|| f[0].clone());
        if reference
            .iter()
            .zip(&f[0])
            .any(|(a, b)| a.to_bits() != b.to_bits())
            || f[1].iter().any(|&v| v != f[1][0])
        {
            return Err(invalid("D02 几何或雷诺数异常"));
        }
        regimes.push(f[1][0]);
        let lower = plane(&f, N, N / 2 - 1);
        let check = mirror(&lower, plane(&f, N, N / 2))?;
        out.push(Section {
            group: 0,
            condition: f[1][0].to_string(),
            plane: lower,
            check,
        });
    }
    check_regimes(&regimes)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn index_order_sign_and_mask() {
        let mut f: Fields = std::array::from_fn(|_| vec![1.; 64]);
        for i in 0..64 {
            f[2][i] = i as f32;
            f[4][i] = if i % 4 == 1 { 3. } else { -3. };
        }
        f[0][1] = 0.;
        f[0][5] = -1.;
        f[0][6] = -1.;
        let lower = plane(&f, 4, 1);
        assert!(lower.pixels[0].is_none() && lower.profile()[0].is_none());
        assert_eq!(lower.profile()[2].unwrap().values[0], 37.);
        let Check::Mirror {
            paired,
            unequal_mask,
            rms,
            ..
        } = mirror(&lower, plane(&f, 4, 2)).unwrap()
        else {
            unreachable!()
        };
        assert_eq!((paired, unequal_mask), (14, 1));
        assert_eq!(rms, [1., 0., 0., 0., 6.]);
        f[0].fill(-1.);
        assert!(mirror(&lower, plane(&f, 4, 2)).is_err());
    }
}
