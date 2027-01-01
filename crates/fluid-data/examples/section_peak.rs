fn main() -> std::io::Result<()> {
    let rows = fluid_data::aneumo::peak_audit()?;
    println!(
        "id,rate,candidates,touching_vertex,missed160,missed320,missed_both,maxima,peaks_equal,certified160,certified320"
    );
    for r in rows {
        let [a, b, c] = r.missed;
        let [x, y] = r.certified;
        println!(
            "{},{},{},{},{a},{b},{c},{},{},{x},{y}",
            r.id, r.rate, r.candidates, r.touching_vertex, r.maxima, r.peaks_equal
        );
    }
    Ok(())
}
