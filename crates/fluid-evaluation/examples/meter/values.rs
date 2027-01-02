pub(super) fn check_values(bytes: &[u8], expected: &[[f64; 4]], kind: &str, n: usize, sig: u64) {
    let expected_count = match kind {
        "cold-one" | "ready-one" => 1,
        "ready-batch" => 10_000,
        _ => n * n * n,
    };
    assert_eq!(bytes.len(), expected_count * 32);
    let mut observed = 0u64;
    for (j, record) in bytes.as_chunks::<32>().0.iter().enumerate() {
        let index = match kind {
            "cold-one" | "ready-one" => n * n * n / 2 + n * n / 2 + n / 2,
            "ready-batch" => (11 + 37 * j) % expected.len(),
            _ => j,
        };
        for (v, word) in expected[index].iter().zip(record.as_chunks::<8>().0) {
            assert_eq!(*word, v.to_le_bytes(), "output mismatch at {j}");
            observed = observed.rotate_left(9).wrapping_add(v.to_bits());
        }
    }
    assert_eq!(observed, sig);
}
