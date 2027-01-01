//! 仅供 P2 合成隔离核验。评分只接受 64 个单字节整数参考量和完整检查顺序。
#![forbid(unsafe_code)]
use std::{
    fs,
    io::{self, Read, Write},
};

fn judge(order: &[u8], reference: &[u8]) -> io::Result<[u8; 66]> {
    let mut sorted = order.to_vec();
    sorted.sort_unstable();
    if !sorted.into_iter().eq(1..=63) || reference.len() != 64 {
        return Err(io::Error::other("incomplete"));
    }
    Ok(std::array::from_fn(|case| {
        let p =
            |i: usize| i as i32 + 7 + i32::from(i == case || (case == 64 && (i == 1 || i == 62)));
        let q = |i: usize| i32::from(reference[i]);
        order
            .iter()
            .filter(|&&i| {
                let j = usize::from(i);
                p(j) - p(0) != q(j) - q(0)
            })
            .count() as u8
    }))
}

fn main() -> io::Result<()> {
    let mut order = Vec::new();
    io::stdin().take(64).read_to_end(&mut order)?;
    let mut reference = Vec::new();
    fs::File::open("reference.synthetic")?
        .take(65)
        .read_to_end(&mut reference)?;
    io::stdout().write_all(&judge(&order, &reference)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn judge_rechecks_coverage_and_rejects_truncation() {
        let q: Vec<_> = (0..64).collect();
        let mut order = q[1..].to_vec();
        let expected = judge(&order, &q).unwrap();
        assert_eq!(
            [expected[0], expected[17], expected[64], expected[65]],
            [63, 1, 2, 0]
        );
        order.reverse();
        assert_eq!(judge(&order, &q).unwrap(), expected);
        assert!(judge(&order, &q[1..]).is_err());
        assert!(judge(&q, &q).is_err());
        order[0] = 1;
        assert!(judge(&order, &q).is_err());
        assert!(judge(&order[1..], &q).is_err());
    }
}
