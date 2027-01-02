use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::archive::EPUB_MIMETYPE;
use crate::error::{EpubError, Result};

// PNG válido de 1×1 píxel azul (#2563eb), creado de forma sintética.
const TINY_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x00, 0x00, 0x00, 0x90, 0x77, 0x53,
    0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0x28, 0x65, 0xEB, 0x00,
    0x00, 0x02, 0x29, 0x01, 0x59, 0xAB, 0x28, 0x9F, 0x6B, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E,
    0x44, 0xAE, 0x42, 0x60, 0x82,
];

fn write_zip(path: &Path, entries: &[(&str, &[u8], CompressionMethod)]) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file = File::create(path)?;
    let mut w = ZipWriter::new(file);
    for (name, data, method) in entries {
        let opts = SimpleFileOptions::default().compression_method(*method);
        w.start_file(*name, opts)
            .map_err(|e| EpubError::InvalidZip(e.to_string()))?;
        w.write_all(data)?;
    }
    w.finish()
        .map_err(|e| EpubError::InvalidZip(e.to_string()))?;
    Ok(())
}

const CONTAINER_XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>
"#;

const BASE_CSS: &str = r#"body {
  font-family: sans-serif;
  line-height: 1.5;
  color: #1f2937;
  margin: 0;
  padding: 1em;
}
h1 {
  color: #1d4ed8;
  border-bottom: 2px solid #93c5fd;
  padding-bottom: 0.25em;
}
.nota {
  background-color: #eff6ff;
  border-left: 4px solid #2563eb;
  padding: 0.8em 1em;
  margin: 1em 0;
  border-radius: 6px;
}
.destacado {
  background-color: #fef3c7;
  border: 2px solid #d97706;
  padding: 0.8em 1em;
  margin: 1em 0;
}
table {
  width: 100%;
  border-collapse: collapse;
  margin: 1em 0;
}
th, td {
  border: 1px solid #cbd5e1;
  padding: 0.45em 0.6em;
  text-align: left;
}
th {
  background-color: #e2e8f0;
}
"#;

const FIXED_BOX_CSS: &str = r#"body { font-family: sans-serif; color: #111827; padding: 1em; }
.caja-fija {
  height: 44px;
  max-height: 44px;
  overflow: hidden;
  white-space: nowrap;
  background-color: #fce7f3;
  border: 2px solid #db2777;
  padding: 8px 12px;
  margin: 12px 0;
}
"#;

pub fn generate_all_fixtures(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir)?;
    let stored = CompressionMethod::Stored;
    let deflated = CompressionMethod::Deflated;

    // 1. basico_epub3.epub (válido EPUB 3 con cuadros, colores, listas, tabla e imagen)
    let opf3 = r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid" xml:lang="es">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="uid">urn:uuid:11111111-2222-3333-4444-555555555555</dc:identifier>
    <dc:title>Cuaderno sintético EPUB 3</dc:title>
    <dc:language>es</dc:language>
    <meta property="dcterms:modified">2027-01-01T12:00:00Z</meta>
  </metadata>
  <manifest>
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
    <item id="css" href="styles.css" media-type="text/css"/>
    <item id="img1" href="img/muestra.png" media-type="image/png"/>
    <item id="ch1" href="cap1.xhtml" media-type="application/xhtml+xml"/>
    <item id="ch2" href="cap2.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine>
    <itemref idref="ch1"/>
    <itemref idref="ch2"/>
  </spine>
</package>
"#;
    let nav3 = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" xml:lang="es" lang="es">
<head><title>Índice</title></head>
<body>
  <nav epub:type="toc" id="toc">
    <h1>Índice</h1>
    <ol>
      <li><a href="cap1.xhtml">Capítulo 1: Cuadros y listas</a></li>
      <li><a href="cap2.xhtml">Capítulo 2: Tablas e imagen</a></li>
    </ol>
  </nav>
</body>
</html>
"#;
    let cap1 = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="es" lang="es">
<head>
  <meta charset="utf-8"/>
  <title>Capítulo 1</title>
  <link rel="stylesheet" type="text/css" href="styles.css"/>
</head>
<body>
  <h1>Capítulo 1: Cuadros y listas</h1>
  <p>Este párrafo tiene <strong>negrita</strong> y <em>cursiva</em> para probar la edición directa.</p>
  <div class="nota">
    <p>Nota dentro de cuadro azul: alarga esta frase para comprobar que el cuadro crece sin cortarse.</p>
  </div>
  <aside class="destacado">Texto directo en cuadro amarillo destacado.</aside>
  <ul>
    <li>Primer elemento de lista sin orden</li>
    <li>Segundo elemento con más texto</li>
  </ul>
  <ol>
    <li>Paso uno</li>
    <li>Paso dos</li>
  </ol>
</body>
</html>
"#;
    let cap2 = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="es" lang="es">
<head>
  <meta charset="utf-8"/>
  <title>Capítulo 2</title>
  <link rel="stylesheet" type="text/css" href="styles.css"/>
</head>
<body>
  <h1>Capítulo 2: Tablas e imagen</h1>
  <p>Este capítulo no debería cambiar si solo editas el capítulo 1.</p>
  <table>
    <thead><tr><th>Columna A</th><th>Columna B</th></tr></thead>
    <tbody><tr><td>Dato 1</td><td>Dato 2</td></tr></tbody>
  </table>
  <figure>
    <img src="img/muestra.png" alt="Muestra azul sintética"/>
    <figcaption>Imagen PNG sintética de 1×1 píxel.</figcaption>
  </figure>
</body>
</html>
"#;
    write_zip(
        &dir.join("basico_epub3.epub"),
        &[
            ("mimetype", EPUB_MIMETYPE.as_bytes(), stored),
            ("META-INF/container.xml", CONTAINER_XML.as_bytes(), deflated),
            ("OEBPS/content.opf", opf3.as_bytes(), deflated),
            ("OEBPS/nav.xhtml", nav3.as_bytes(), deflated),
            ("OEBPS/styles.css", BASE_CSS.as_bytes(), deflated),
            ("OEBPS/img/muestra.png", TINY_PNG, stored),
            ("OEBPS/cap1.xhtml", cap1.as_bytes(), deflated),
            ("OEBPS/cap2.xhtml", cap2.as_bytes(), deflated),
        ],
    )?;

    // 2. basico_epub2.epub (válido EPUB 2 con toc.ncx)
    let opf2 = r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="2.0" unique-identifier="uid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:opf="http://www.idpf.org/2007/opf">
    <dc:identifier id="uid">urn:uuid:aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee</dc:identifier>
    <dc:title>Libro sintético EPUB 2</dc:title>
    <dc:language>es</dc:language>
  </metadata>
  <manifest>
    <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
    <item id="css" href="styles.css" media-type="text/css"/>
    <item id="ch1" href="cap1.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine toc="ncx">
    <itemref idref="ch1"/>
  </spine>
</package>
"#;
    let ncx2 = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE ncx PUBLIC "-//NISO//DTD ncx 2005-1//EN" "http://www.daisy.org/z3986/2005/ncx-2005-1.dtd">
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1">
  <head>
    <meta name="dtb:uid" content="urn:uuid:aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee"/>
    <meta name="dtb:depth" content="1"/>
    <meta name="dtb:totalPageCount" content="0"/>
    <meta name="dtb:maxPageNumber" content="0"/>
  </head>
  <docTitle><text>Libro sintético EPUB 2</text></docTitle>
  <navMap>
    <navPoint id="np1" playOrder="1">
      <navLabel><text>Inicio EPUB 2</text></navLabel>
      <content src="cap1.xhtml"/>
    </navPoint>
  </navMap>
</ncx>
"#;
    let cap1_v2 = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.1//EN" "http://www.w3.org/TR/xhtml11/DTD/xhtml11.dtd">
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="es">
<head>
  <title>Inicio EPUB 2</title>
  <link rel="stylesheet" type="text/css" href="styles.css"/>
</head>
<body>
  <h1>Inicio EPUB 2</h1>
  <div class="nota"><p>Cuadro editable en formato EPUB 2.</p></div>
</body>
</html>
"#;
    write_zip(
        &dir.join("basico_epub2.epub"),
        &[
            ("mimetype", EPUB_MIMETYPE.as_bytes(), stored),
            ("META-INF/container.xml", CONTAINER_XML.as_bytes(), deflated),
            ("OEBPS/content.opf", opf2.as_bytes(), deflated),
            ("OEBPS/toc.ncx", ncx2.as_bytes(), deflated),
            ("OEBPS/styles.css", BASE_CSS.as_bytes(), deflated),
            ("OEBPS/cap1.xhtml", cap1_v2.as_bytes(), deflated),
        ],
    )?;

    // 3. caja_altura_fija.epub (prueba expansión no destructiva en vista)
    let cap_fixed = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="es" lang="es">
<head>
  <meta charset="utf-8"/>
  <title>Caja de altura fija</title>
  <link rel="stylesheet" type="text/css" href="fixed.css"/>
</head>
<body>
  <h1>Prueba de caja fija</h1>
  <div class="caja-fija">
    <p>Frase corta en una caja originalmente con height:44px y overflow:hidden.</p>
  </div>
</body>
</html>
"#;
    let opf_fixed = opf3
        .replace("Cuaderno sintético EPUB 3", "Caja altura fija")
        .replace("styles.css", "fixed.css");
    write_zip(
        &dir.join("caja_altura_fija.epub"),
        &[
            ("mimetype", EPUB_MIMETYPE.as_bytes(), stored),
            ("META-INF/container.xml", CONTAINER_XML.as_bytes(), deflated),
            ("OEBPS/content.opf", opf_fixed.as_bytes(), deflated),
            ("OEBPS/nav.xhtml", nav3.as_bytes(), deflated),
            ("OEBPS/fixed.css", FIXED_BOX_CSS.as_bytes(), deflated),
            ("OEBPS/img/muestra.png", TINY_PNG, stored),
            ("OEBPS/cap1.xhtml", cap_fixed.as_bytes(), deflated),
            (
                "OEBPS/cap2.xhtml",
                cap2.replace("styles.css", "fixed.css").as_bytes(),
                deflated,
            ),
        ],
    )?;

    // 4. con_script_y_red.epub (contiene script, onclick y URLs externas para probar bloqueo en vista)
    let cap_script = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="es" lang="es">
<head>
  <meta charset="utf-8"/>
  <title>Script y red</title>
  <link rel="stylesheet" type="text/css" href="styles.css"/>
  <script type="text/javascript">window.__owned = true;</script>
</head>
<body>
  <h1>Prueba de aislamiento</h1>
  <p onclick="alert('no')">Párrafo seguro al editar.</p>
  <img src="https://example.invalid/tracker.png" alt="bloqueada"/>
  <a href="javascript:alert(1)">Enlace peligroso</a>
</body>
</html>
"#;
    let css_net = format!(
        "@import url('https://example.invalid/x.css');\n{BASE_CSS}\n.bg {{ background-image: url('https://example.invalid/bg.png'); }}\n"
    );
    write_zip(
        &dir.join("con_script_y_red.epub"),
        &[
            ("mimetype", EPUB_MIMETYPE.as_bytes(), stored),
            ("META-INF/container.xml", CONTAINER_XML.as_bytes(), deflated),
            ("OEBPS/content.opf", opf3.as_bytes(), deflated),
            ("OEBPS/nav.xhtml", nav3.as_bytes(), deflated),
            ("OEBPS/styles.css", css_net.as_bytes(), deflated),
            ("OEBPS/img/muestra.png", TINY_PNG, stored),
            ("OEBPS/cap1.xhtml", cap_script.as_bytes(), deflated),
            ("OEBPS/cap2.xhtml", cap2.as_bytes(), deflated),
        ],
    )?;

    // 5. con_fuente_ofuscada.epub (NO es DRM: debe abrirse bien)
    let enc_font = r#"<?xml version="1.0" encoding="UTF-8"?>
<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container"
            xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
  <enc:EncryptedData>
    <enc:EncryptionMethod Algorithm="http://www.idpf.org/2008/embedding"/>
    <enc:CipherData>
      <enc:CipherReference URI="OEBPS/fonts/demo.otf"/>
    </enc:CipherData>
  </enc:EncryptedData>
</encryption>
"#;
    write_zip(
        &dir.join("con_fuente_ofuscada.epub"),
        &[
            ("mimetype", EPUB_MIMETYPE.as_bytes(), stored),
            ("META-INF/container.xml", CONTAINER_XML.as_bytes(), deflated),
            ("META-INF/encryption.xml", enc_font.as_bytes(), deflated),
            ("OEBPS/content.opf", opf3.as_bytes(), deflated),
            ("OEBPS/nav.xhtml", nav3.as_bytes(), deflated),
            ("OEBPS/styles.css", BASE_CSS.as_bytes(), deflated),
            ("OEBPS/img/muestra.png", TINY_PNG, stored),
            ("OEBPS/fonts/demo.otf", b"OTTOFAKE", stored),
            ("OEBPS/cap1.xhtml", cap1.as_bytes(), deflated),
            ("OEBPS/cap2.xhtml", cap2.as_bytes(), deflated),
        ],
    )?;

    // 6. con_drm.epub (DEBE rechazarse como DrmProtected)
    let enc_drm = r#"<?xml version="1.0" encoding="UTF-8"?>
<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container"
            xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
  <enc:EncryptedData>
    <enc:EncryptionMethod Algorithm="http://www.w3.org/2001/04/xmlenc#aes128-cbc"/>
    <enc:CipherData>
      <enc:CipherReference URI="OEBPS/cap1.xhtml"/>
    </enc:CipherData>
  </enc:EncryptedData>
</encryption>
"#;
    write_zip(
        &dir.join("con_drm.epub"),
        &[
            ("mimetype", EPUB_MIMETYPE.as_bytes(), stored),
            ("META-INF/container.xml", CONTAINER_XML.as_bytes(), deflated),
            ("META-INF/encryption.xml", enc_drm.as_bytes(), deflated),
            ("OEBPS/content.opf", opf3.as_bytes(), deflated),
            ("OEBPS/nav.xhtml", nav3.as_bytes(), deflated),
            ("OEBPS/styles.css", BASE_CSS.as_bytes(), deflated),
            ("OEBPS/img/muestra.png", TINY_PNG, stored),
            ("OEBPS/cap1.xhtml", cap1.as_bytes(), deflated),
            ("OEBPS/cap2.xhtml", cap2.as_bytes(), deflated),
        ],
    )?;

    // 7. danado.epub (ZIP corrupto)
    fs::write(dir.join("danado.epub"), b"PK\x03\x04CORRUPTO_NO_VALE_12345")?;

    // 8. no_epub.epub (ZIP válido con mimetype incorrecto)
    write_zip(
        &dir.join("no_epub.epub"),
        &[("mimetype", b"application/pdf", stored)],
    )?;

    // 9. zip_slip.epub (entrada con `..`)
    write_zip(
        &dir.join("zip_slip.epub"),
        &[
            ("mimetype", EPUB_MIMETYPE.as_bytes(), stored),
            ("../escape.txt", b"no", deflated),
        ],
    )?;

    // 10. documento_largo.epub (20 capítulos para mediciones de apertura/edición)
    let mut manifest_items = String::new();
    let mut spine_items = String::new();
    let mut nav_items = String::new();
    let mut owned_chapters: Vec<(String, String)> = Vec::new();

    for c in 1..=20 {
        let fname = format!("cap{c:02}.xhtml");
        manifest_items.push_str(&format!(
            "    <item id=\"ch{c}\" href=\"{fname}\" media-type=\"application/xhtml+xml\"/>\n"
        ));
        spine_items.push_str(&format!("    <itemref idref=\"ch{c}\"/>\n"));
        nav_items.push_str(&format!(
            "      <li><a href=\"{fname}\">Capítulo {c}</a></li>\n"
        ));
        let mut body = format!("<h1>Capítulo {c}</h1>\n");
        for p in 1..=25 {
            if p % 5 == 0 {
                body.push_str(&format!(
                    "<div class=\"nota\"><p>Cuadro {c}.{p}: texto sintético adaptable para medir desplazamiento y escritura en documentos largos.</p></div>\n"
                ));
            } else {
                body.push_str(&format!(
                    "<p>Párrafo {c}.{p}: este es un bloque de texto de prueba en español con tildes, eñes y signos de puntuación para evaluar rendimiento real.</p>\n"
                ));
            }
        }
        let html = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE html>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xml:lang=\"es\" lang=\"es\">\n<head><meta charset=\"utf-8\"/><title>Capítulo {c}</title><link rel=\"stylesheet\" type=\"text/css\" href=\"styles.css\"/></head>\n<body>\n{body}</body>\n</html>\n"
        );
        owned_chapters.push((format!("OEBPS/{fname}"), html));
    }

    let opf_long = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="uid" xml:lang="es">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="uid">urn:uuid:99999999-8888-7777-6666-555555555555</dc:identifier>
    <dc:title>Documento largo sintético</dc:title>
    <dc:language>es</dc:language>
    <meta property="dcterms:modified">2027-01-01T12:00:00Z</meta>
  </metadata>
  <manifest>
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
    <item id="css" href="styles.css" media-type="text/css"/>
{manifest_items}  </manifest>
  <spine>
{spine_items}  </spine>
</package>
"#
    );
    let nav_long = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops" xml:lang="es" lang="es">
<head><title>Índice</title></head>
<body><nav epub:type="toc" id="toc"><h1>Índice</h1><ol>
{nav_items}</ol></nav></body></html>
"#
    );

    let mut entries: Vec<(&str, &[u8], CompressionMethod)> = vec![
        ("mimetype", EPUB_MIMETYPE.as_bytes(), stored),
        ("META-INF/container.xml", CONTAINER_XML.as_bytes(), deflated),
        ("OEBPS/content.opf", opf_long.as_bytes(), deflated),
        ("OEBPS/nav.xhtml", nav_long.as_bytes(), deflated),
        ("OEBPS/styles.css", BASE_CSS.as_bytes(), deflated),
    ];
    for (name, content) in &owned_chapters {
        entries.push((name.as_str(), content.as_bytes(), deflated));
    }
    write_zip(&dir.join("documento_largo.epub"), &entries)?;

    Ok(())
}
