use std::fs;
use std::path::PathBuf;

use repubdroid_core::EpubSession;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let fixtures_dir = PathBuf::from(args.get(1).map(String::as_str).unwrap_or("fixtures"));
    let out_dir = PathBuf::from(args.get(2).map(String::as_str).unwrap_or("tmp/roundtrip"));
    fs::create_dir_all(&out_dir)?;

    let cases = [
        (
            "basico_epub3.epub",
            "OEBPS/cap1.xhtml",
            "b2",
            "Frase alargada dentro del cuadro azul con <strong>negrita</strong>, tildes (áéíóú), eñe (ñ) y espacio&nbsp;duro.",
        ),
        (
            "basico_epub2.epub",
            "OEBPS/cap1.xhtml",
            "b1",
            "Cuadro actualizado en EPUB 2 con <em>énfasis</em> y texto mucho más extenso para comprobar reacomodo.",
        ),
        (
            "caja_altura_fija.epub",
            "OEBPS/cap1.xhtml",
            "b1",
            "Esta frase se alarga mucho dentro de una caja que originalmente tenía height:44px y overflow:hidden para verificar que el EPUB guardado sigue siendo válido y completo.",
        ),
    ];

    for (fixture, chapter, block_id, new_html) in cases {
        let sess_dir = out_dir.join(format!("sess_{fixture}"));
        fs::create_dir_all(&sess_dir)?;
        fs::copy(fixtures_dir.join(fixture), sess_dir.join("original.epub"))?;

        let mut session = EpubSession::open_from_session_dir(
            &sess_dir,
            format!("rt-{fixture}"),
            fixture.into(),
            None,
            true,
        )?;
        // 1. Exportar sin cambios
        let unchanged = out_dir.join(format!("unchanged_{fixture}"));
        session.export_validated_temp(&unchanged)?;

        // 2. Editar bloque y exportar
        session.edit_block(chapter, block_id, new_html)?;
        let edited = out_dir.join(format!("edited_{fixture}"));
        session.export_validated_temp(&edited)?;

        let _ = fs::remove_dir_all(&sess_dir);
    }

    println!("Salidas roundtrip generadas en {}", out_dir.display());
    Ok(())
}
