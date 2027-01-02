use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use repubdroid_core::EpubSession;
use repubdroid_core::archive::{
    MAX_SINGLE_ENTRY_BYTES, open_validated_archive, read_entry_bounded, save_epub_atomic,
    sha256_file,
};
use repubdroid_core::error::EpubError;
use repubdroid_core::fixtures_gen::generate_all_fixtures;
use repubdroid_core::xhtml::{
    apply_block_edits, sanitize_and_serialize_block_xhtml, sanitize_css_for_view,
};
use tempfile::TempDir;
use zip::ZipArchive;

fn setup_fixtures() -> TempDir {
    let tmp = TempDir::new().unwrap();
    generate_all_fixtures(tmp.path()).unwrap();
    tmp
}

fn copy_to_session(fixture_path: &Path, session_dir: &Path) {
    fs::create_dir_all(session_dir).unwrap();
    fs::copy(fixture_path, session_dir.join("original.epub")).unwrap();
}

fn read_raw_entry_bytes(path: &Path, name: &str) -> Vec<u8> {
    let f = File::open(path).unwrap();
    let mut z = ZipArchive::new(f).unwrap();
    let mut e = z.by_name(name).unwrap();
    let mut buf = Vec::new();
    e.read_to_end(&mut buf).unwrap();
    buf
}

#[test]
fn abrir_y_guardar_sin_cambios_preserva_todo() {
    let fx = setup_fixtures();
    let sess_tmp = TempDir::new().unwrap();
    let src = fx.path().join("basico_epub3.epub");
    copy_to_session(&src, sess_tmp.path());

    let session = EpubSession::open_from_session_dir(
        sess_tmp.path(),
        "s1".into(),
        "basico_epub3.epub".into(),
        Some("content://test/1".into()),
        true,
    )
    .unwrap();
    assert!(!session.has_unsaved_edits());
    assert_eq!(session.package.spine.len(), 2);

    let out = sess_tmp.path().join("export.epub");
    let (modified_count, _ms) = session.export_validated_temp(&out).unwrap();
    assert_eq!(modified_count, 0);

    for name in [
        "mimetype",
        "META-INF/container.xml",
        "OEBPS/content.opf",
        "OEBPS/nav.xhtml",
        "OEBPS/styles.css",
        "OEBPS/img/muestra.png",
        "OEBPS/cap1.xhtml",
        "OEBPS/cap2.xhtml",
    ] {
        assert_eq!(
            read_raw_entry_bytes(&src, name),
            read_raw_entry_bytes(&out, name),
            "entrada intacta cambió: {name}"
        );
    }
}

#[test]
fn editar_dentro_de_cuadro_preserva_estilo_y_capitulo_no_editado() {
    let fx = setup_fixtures();
    let sess_tmp = TempDir::new().unwrap();
    let src = fx.path().join("basico_epub3.epub");
    copy_to_session(&src, sess_tmp.path());

    let mut session = EpubSession::open_from_session_dir(
        sess_tmp.path(),
        "s2".into(),
        "basico_epub3.epub".into(),
        None,
        true,
    )
    .unwrap();
    let view = session.render_chapter_view(0).unwrap();
    assert!(view.html.contains("data-rpd-box=\"1\""));
    assert!(view.boxes.iter().any(|b| b.label == "div.nota"));
    assert!(view.boxes.iter().any(|b| b.label == "aside.destacado"));

    // b2 es el <p> dentro de <div class="nota">.
    let nueva_frase = "Nota alargada con <strong>énfasis</strong>, tildes (áéíóú), eñe (ñ) &amp; espacio&nbsp;duro.";
    session
        .edit_block("OEBPS/cap1.xhtml", "b2", nueva_frase)
        .unwrap();

    let out = sess_tmp.path().join("export.epub");
    let (modified_count, _ms) = session.export_validated_temp(&out).unwrap();
    assert_eq!(modified_count, 1);

    let cap1_out = String::from_utf8(read_raw_entry_bytes(&out, "OEBPS/cap1.xhtml")).unwrap();
    assert!(cap1_out.contains("<div class=\"nota\">"));
    assert!(cap1_out.contains("Nota alargada"));
    assert!(cap1_out.contains("<strong>énfasis</strong>"));
    assert!(
        cap1_out.contains("&#160;"),
        "&nbsp; debe convertirse a &#160; para XHTML válido"
    );
    assert!(!cap1_out.contains("&nbsp;"));

    // Capítulo 2, estilos, imágenes, nav y OPF intactos byte a byte.
    for name in [
        "OEBPS/content.opf",
        "OEBPS/nav.xhtml",
        "OEBPS/styles.css",
        "OEBPS/img/muestra.png",
        "OEBPS/cap2.xhtml",
    ] {
        assert_eq!(
            read_raw_entry_bytes(&src, name),
            read_raw_entry_bytes(&out, name),
            "entrada no editada cambió: {name}"
        );
    }
}

#[test]
fn frase_muy_larga_en_cuadro_con_caracteres_especiales() {
    let fx = setup_fixtures();
    let sess_tmp = TempDir::new().unwrap();
    copy_to_session(&fx.path().join("caja_altura_fija.epub"), sess_tmp.path());

    let mut session = EpubSession::open_from_session_dir(
        sess_tmp.path(),
        "s3".into(),
        "caja_altura_fija.epub".into(),
        None,
        true,
    )
    .unwrap();
    let view = session.render_chapter_view(0).unwrap();
    assert!(view.html.contains("height: auto !important"));
    assert!(view.html.contains("overflow: visible !important"));

    let larga = format!(
        "{} — fin &lt;ok&gt; &amp; \"comillas\" 'simples' 🚀 ñáéíóú",
        "Texto muy largo dentro de una caja fija que debe crecer sin recortarse. ".repeat(120)
    );
    session
        .edit_block("OEBPS/cap1.xhtml", "b1", &larga)
        .unwrap();

    let out = sess_tmp.path().join("export_larga.epub");
    let (modified_count, _ms) = session.export_validated_temp(&out).unwrap();
    assert_eq!(modified_count, 1);

    let cap1 = String::from_utf8(read_raw_entry_bytes(&out, "OEBPS/cap1.xhtml")).unwrap();
    assert!(cap1.len() > 8000);
    assert!(cap1.contains("🚀"));
    assert!(cap1.contains("&lt;ok&gt;"));
    assert!(repubdroid_core::archive::parse_xml_safe(&cap1).is_ok());
}

#[test]
fn recuperacion_tras_cierre_inesperado_y_linea_truncada() {
    let fx = setup_fixtures();
    let root = TempDir::new().unwrap();
    let sess_dir = root.path().join("sess-crash");
    copy_to_session(&fx.path().join("basico_epub3.epub"), &sess_dir);

    {
        let mut s = EpubSession::open_from_session_dir(
            &sess_dir,
            "sess-crash".into(),
            "basico_epub3.epub".into(),
            Some("content://doc/9".into()),
            true,
        )
        .unwrap();
        s.edit_block(
            "OEBPS/cap1.xhtml",
            "b2",
            "Borrador antes del cierre inesperado.",
        )
        .unwrap();
        // Simula muerte abrupta sin guardar ni cerrar limpiamente.
    }

    // Simula además una línea truncada al final del diario (fallo a mitad de escritura).
    let mut jf = fs::OpenOptions::new()
        .append(true)
        .open(sess_dir.join("journal.jsonl"))
        .unwrap();
    jf.write_all(b"{\"seq\":99,\"chapter_path\":\"OEBPS/cap1.xh")
        .unwrap();
    drop(jf);

    let pending = EpubSession::find_pending_recovery(root.path()).unwrap();
    let pending = pending.expect("debe detectar sesión recuperable");
    assert_eq!(pending.session_id, "sess-crash");
    assert_eq!(pending.edit_count, 1);

    let recovered = EpubSession::recover_from_session_dir(&sess_dir).unwrap();
    assert!(recovered.has_unsaved_edits());
    let view = recovered.render_chapter_view(0).unwrap();
    assert!(view.html.contains("Borrador antes del cierre inesperado."));
}

#[test]
fn guardado_fallido_no_dana_archivo_original() {
    let fx = setup_fixtures();
    let tmp = TempDir::new().unwrap();
    let src = fx.path().join("basico_epub3.epub");
    let orig_sha = sha256_file(&src).unwrap();

    let mut modified = BTreeMap::new();
    let cap1 = String::from_utf8(read_raw_entry_bytes(&src, "OEBPS/cap1.xhtml")).unwrap();
    let patched = apply_block_edits(
        &cap1,
        &BTreeMap::from([("b2".into(), "Cambio seguro".into())]),
    )
    .unwrap()
    .unwrap();
    modified.insert("OEBPS/cap1.xhtml".into(), patched.into_bytes());

    let out = tmp.path().join("destino.epub");
    let err = save_epub_atomic(&src, &modified, &out, true).unwrap_err();
    assert!(matches!(err, EpubError::Io(_)));
    assert!(!out.exists(), "no debe dejar archivo parcial");
    assert_eq!(sha256_file(&src).unwrap(), orig_sha, "original alterado");
}

#[test]
fn rechaza_epub_danado_no_epub_zip_slip_y_drm_pero_acepta_fuente_ofuscada() {
    let fx = setup_fixtures();

    assert!(matches!(
        open_validated_archive(&fx.path().join("danado.epub")),
        Err(EpubError::InvalidZip(_))
    ));
    assert!(matches!(
        open_validated_archive(&fx.path().join("no_epub.epub")),
        Err(EpubError::NotAnEpub(_))
    ));
    assert!(matches!(
        open_validated_archive(&fx.path().join("zip_slip.epub")),
        Err(EpubError::PathTraversal(_))
    ));
    assert!(matches!(
        open_validated_archive(&fx.path().join("con_drm.epub")),
        Err(EpubError::DrmProtected(_))
    ));

    // La fuente ofuscada IDPF NO es DRM y debe abrir correctamente.
    assert!(open_validated_archive(&fx.path().join("con_fuente_ofuscada.epub")).is_ok());
}

#[test]
fn bloquea_scripts_y_red_en_vista_pero_preserva_archivo_original_al_guardar() {
    let fx = setup_fixtures();
    let sess_tmp = TempDir::new().unwrap();
    let src = fx.path().join("con_script_y_red.epub");
    copy_to_session(&src, sess_tmp.path());

    let mut session = EpubSession::open_from_session_dir(
        sess_tmp.path(),
        "s-sec".into(),
        "con_script_y_red.epub".into(),
        None,
        true,
    )
    .unwrap();
    let view = session.render_chapter_view(0).unwrap();
    assert!(!view.html.contains("<script"));
    assert!(!view.html.contains("onclick"));
    assert!(!view.html.contains("example.invalid"));
    assert!(!view.html.contains("javascript:"));

    let (css_bytes, _) = session.read_view_resource("OEBPS/styles.css").unwrap();
    let css_view = String::from_utf8(css_bytes).unwrap();
    assert!(!css_view.contains("example.invalid"));
    assert!(!css_view.contains("@import"));

    // Guardar edición solo de texto: CSS original sigue intacto byte a byte.
    session
        .edit_block("OEBPS/cap1.xhtml", "b1", "Texto limpio.")
        .unwrap();
    let out = sess_tmp.path().join("out.epub");
    session.export_validated_temp(&out).unwrap();
    assert_eq!(
        read_raw_entry_bytes(&src, "OEBPS/styles.css"),
        read_raw_entry_bytes(&out, "OEBPS/styles.css")
    );
    let saved_cap1 = String::from_utf8(read_raw_entry_bytes(&out, "OEBPS/cap1.xhtml")).unwrap();
    assert!(saved_cap1.contains("<script type=\"text/javascript\">"));
}

#[test]
fn sanitiza_html_inyectado_y_cierra_etiquetas_huerfanas() {
    let clean = sanitize_and_serialize_block_xhtml(
        "Hola <b>mundo<script>alert(1)</script><div>siguiente&nbsp;línea</div><img src='javascript:x' onerror='y'/>",
    );
    assert!(!clean.contains("script"));
    assert!(!clean.contains("javascript"));
    assert!(!clean.contains("onerror"));
    assert!(clean.contains("<b>mundo"));
    assert!(clean.contains("</b>"));
    assert!(clean.contains("&#160;"));
    let wrapped = format!("<p>{clean}</p>");
    assert!(
        repubdroid_core::archive::parse_xml_safe(&wrapped).is_ok(),
        "XML inválido: {wrapped}"
    );

    let css = sanitize_css_for_view(
        "@import 'http://evil.invalid/a.css'; p { background: url(https://evil.invalid/b.png); width: expression(1+1); color: red; }",
    );
    assert!(!css.contains("evil.invalid"));
    assert!(!css.contains("expression("));
    assert!(css.contains("color: red;"));
}

#[test]
fn soporta_epub2_y_documento_largo() {
    let fx = setup_fixtures();

    let s2_tmp = TempDir::new().unwrap();
    copy_to_session(&fx.path().join("basico_epub2.epub"), s2_tmp.path());
    let s2 = EpubSession::open_from_session_dir(
        s2_tmp.path(),
        "ep2".into(),
        "v2.epub".into(),
        None,
        true,
    )
    .unwrap();
    assert_eq!(s2.package.epub_version, "2.0");
    assert_eq!(s2.package.spine[0].title, "Inicio EPUB 2");

    let sl_tmp = TempDir::new().unwrap();
    copy_to_session(&fx.path().join("documento_largo.epub"), sl_tmp.path());
    let sl = EpubSession::open_from_session_dir(
        sl_tmp.path(),
        "long".into(),
        "largo.epub".into(),
        None,
        true,
    )
    .unwrap();
    assert_eq!(sl.package.spine.len(), 20);
    let mut z = open_validated_archive(&sl.original_path).unwrap();
    let ch20 = read_entry_bounded(&mut z, "OEBPS/cap20.xhtml", MAX_SINGLE_ENTRY_BYTES).unwrap();
    assert!(!ch20.is_empty());
}

#[test]
fn preserva_img_y_enlaces_con_fragmento_al_editar_sin_filtrar_repub_localhost() {
    let xhtml = r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>T</title></head><body>
<p>Mira <img src="img/muestra.png" alt="foto"/> y <a href="cap2.xhtml#sec1">sección</a> o <a href="https://example.org/doc">externo</a>.</p>
</body></html>"#;

    let (view, _parsed) = repubdroid_core::xhtml::build_editor_view_html(
        xhtml,
        &BTreeMap::new(),
        Some(("http://repub.localhost", "sid-99", "OEBPS/cap1.xhtml")),
    )
    .unwrap();
    assert!(view.contains("src=\"http://repub.localhost/sid-99/OEBPS/img/muestra.png\""));
    assert!(view.contains("data-rpd-orig-src=\"img/muestra.png\""));
    assert!(view.contains("data-rpd-orig-href=\"cap2.xhtml#sec1\""));
    assert!(view.contains("data-rpd-orig-href=\"https://example.org/doc\""));

    // Simular lo que devuelve innerHTML tras editar una palabra.
    let edited_inner = r#"Mira editada <img src="http://repub.localhost/sid-99/OEBPS/img/muestra.png" data-rpd-orig-src="img/muestra.png" alt="foto"/> y <a href="http://repub.localhost/sid-99/OEBPS/cap2.xhtml#sec1" data-rpd-orig-href="cap2.xhtml#sec1">sección</a> o <a data-rpd-orig-href="https://example.org/doc">externo</a>."#;
    let saved = apply_block_edits(xhtml, &BTreeMap::from([("b0".into(), edited_inner.into())]))
        .unwrap()
        .unwrap();
    assert!(!saved.contains("repub.localhost"));
    assert!(saved.contains("src=\"img/muestra.png\""));
    assert!(saved.contains("href=\"cap2.xhtml#sec1\""));
    assert!(saved.contains("href=\"https://example.org/doc\""));
}

#[test]
fn bloquea_escape_style_css_svg_data_y_controles_en_enlaces() {
    let css = sanitize_css_for_view(
        "</style><img src=x onerror=alert(1)> p { background: u\\72l('https://evil.invalid/a.png'); border-image: image-set(\"https://evil.invalid/b.png\"); color: url(https://evil.invalid/unclosed",
    );
    assert!(!css.contains("</style>"));
    assert!(!css.contains("evil.invalid"));
    assert!(!css.contains("image-set("));

    let clean = sanitize_and_serialize_block_xhtml(
        "<a href=\"java&#x09;script:alert(1)\">malo</a> <img src=\"data:image/svg+xml;base64,PHN2Zz4=\" alt=\"svg\"/> &copy; 2027 &#0;ok",
    );
    assert!(!clean.contains("javascript"));
    assert!(!clean.contains("svg+xml"));
    assert!(clean.contains("© 2027"));
    assert!(clean.contains("ok"));
    assert!(repubdroid_core::archive::parse_xml_safe(&format!("<p>{clean}</p>")).is_ok());
}

#[test]
fn bloque_con_comentario_que_contiene_cierre_y_rechazo_capitulo_fuera_de_spine() {
    let xhtml = r#"<?xml version="1.0" encoding="UTF-8"?>
<html xmlns="http://www.w3.org/1999/xhtml"><head><title>T</title></head><body>
<p>Antes <!-- </p> --> después.</p>
</body></html>"#;
    let patched = apply_block_edits(
        xhtml,
        &BTreeMap::from([("b0".into(), "Reemplazado".into())]),
    )
    .unwrap()
    .unwrap();
    assert!(patched.contains("<p>Reemplazado</p>"));
    assert!(repubdroid_core::archive::parse_xml_safe(&patched).is_ok());

    let fx = setup_fixtures();
    let sess_tmp = TempDir::new().unwrap();
    copy_to_session(&fx.path().join("basico_epub3.epub"), sess_tmp.path());
    let mut s = EpubSession::open_from_session_dir(
        sess_tmp.path(),
        "spine-check".into(),
        "basico_epub3.epub".into(),
        None,
        true,
    )
    .unwrap();
    assert!(s.edit_block("OEBPS/no_existe.xhtml", "b0", "x").is_err());
}
