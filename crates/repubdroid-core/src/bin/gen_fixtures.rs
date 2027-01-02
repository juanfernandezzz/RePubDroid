use std::path::PathBuf;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out_dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("fixtures"));
    repubdroid_core::fixtures_gen::generate_all_fixtures(&out_dir)?;
    println!("Fixtures sintéticos generados en {}", out_dir.display());
    Ok(())
}
