use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;

use percent_encoding::percent_decode_str;
use sha2::{Digest, Sha256};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::{EpubError, Result};

pub const EPUB_MIMETYPE: &str = "application/epub+zip";
pub const MAX_ENTRIES: usize = 10_000;
pub const MAX_SINGLE_ENTRY_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_TOTAL_UNCOMPRESSED_BYTES: u64 = 512 * 1024 * 1024;

/// Parsea XML/XHTML de EPUB permitiendo `<!DOCTYPE ...>` (requerido en EPUB 2/3 y NCX),
/// sin acceso a red y con límite de nodos contra bombas XML.
pub fn parse_xml_safe(xml: &str) -> std::result::Result<roxmltree::Document<'_>, roxmltree::Error> {
    let opts = roxmltree::ParsingOptions {
        allow_dtd: true,
        nodes_limit: 250_000,
        ..Default::default()
    };
    roxmltree::Document::parse_with_options(xml, opts)
}

const IDPF_FONT_OBFUSCATION: &str = "http://www.idpf.org/2008/embedding";
const ADOBE_FONT_OBFUSCATION: &str = "http://ns.adobe.com/pdf/enc#RC";

/// Valida que una ruta interna de ZIP sea segura (sin traversal, symlinks ni barras invertidas).
pub fn validate_zip_entry_name(name: &str) -> Result<()> {
    if name.is_empty() {
        return Err(EpubError::PathTraversal("nombre vacío".into()));
    }
    if name.contains('\0') {
        return Err(EpubError::PathTraversal("contiene byte nulo".into()));
    }
    if name.starts_with('/') || name.starts_with('\\') || name.contains('\\') {
        return Err(EpubError::PathTraversal(name.to_owned()));
    }
    if name.len() >= 2 && name.as_bytes()[1] == b':' && name.as_bytes()[0].is_ascii_alphabetic() {
        return Err(EpubError::PathTraversal(name.to_owned()));
    }
    for seg in name.split('/') {
        if seg == ".." || seg == "." {
            return Err(EpubError::PathTraversal(name.to_owned()));
        }
    }
    Ok(())
}

/// Resuelve una ruta relativa `href` respecto de la carpeta de `base_file` dentro del EPUB.
/// Rechaza rutas que escapen de la raíz o esquemas externos.
pub fn resolve_epub_path(base_file: &str, href: &str) -> Result<String> {
    let href_no_frag = href.split('#').next().unwrap_or("");
    let href_no_query = href_no_frag.split('?').next().unwrap_or("");
    if href_no_query.is_empty() {
        return Ok(base_file.to_owned());
    }
    let decoded = percent_decode_str(href_no_query)
        .decode_utf8()
        .map_err(|_| EpubError::PathTraversal(href.to_owned()))?;
    if decoded.contains(':')
        || decoded.starts_with('/')
        || decoded.starts_with('\\')
        || decoded.contains('\\')
    {
        return Err(EpubError::PathTraversal(href.to_owned()));
    }
    let mut parts: Vec<&str> = match base_file.rfind('/') {
        Some(idx) => base_file[..idx]
            .split('/')
            .filter(|s| !s.is_empty())
            .collect(),
        None => Vec::new(),
    };
    for seg in decoded.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err(EpubError::PathTraversal(href.to_owned()));
                }
            }
            other => {
                if other.contains('\0') {
                    return Err(EpubError::PathTraversal(href.to_owned()));
                }
                parts.push(other);
            }
        }
    }
    if parts.is_empty() {
        return Err(EpubError::PathTraversal(href.to_owned()));
    }
    Ok(parts.join("/"))
}

/// Calcula SHA-256 en hexadecimal minúsculas de un archivo en disco.
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 16 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(hex_lower(&digest))
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Abre un archivo EPUB y valida seguridad ZIP, `mimetype`, `container.xml` y ausencia de DRM.
/// No usa `.extract()`.
pub fn open_validated_archive(path: &Path) -> Result<ZipArchive<File>> {
    let file = File::open(path)?;
    let mut archive = ZipArchive::new(file).map_err(|e| EpubError::InvalidZip(e.to_string()))?;

    let count = archive.len();
    if count == 0 {
        return Err(EpubError::NotAnEpub("archivo vacío".into()));
    }
    if count > MAX_ENTRIES {
        return Err(EpubError::ZipBomb(format!(
            "demasiadas entradas ({count} > {MAX_ENTRIES})"
        )));
    }

    let mut seen = HashSet::with_capacity(count);
    let mut total_size: u64 = 0;

    for i in 0..count {
        let entry = archive
            .by_index(i)
            .map_err(|e| EpubError::InvalidZip(e.to_string()))?;
        let name = entry
            .name()
            .map_err(|e| EpubError::InvalidZip(e.to_string()))?
            .into_owned();
        validate_zip_entry_name(&name)?;
        if let Some(mode) = entry.unix_mode() {
            // Rechazar symlinks (S_IFLNK = 0o120000)
            if (mode & 0o170000) == 0o120000 {
                return Err(EpubError::PathTraversal(format!(
                    "symlink no permitido: {name}"
                )));
            }
        }
        if !seen.insert(name.clone()) {
            return Err(EpubError::DuplicateEntry(name));
        }
        let sz = entry.size();
        if sz > MAX_SINGLE_ENTRY_BYTES {
            return Err(EpubError::ZipBomb(format!(
                "entrada demasiado grande: {name} ({sz} bytes)"
            )));
        }
        total_size = total_size
            .checked_add(sz)
            .ok_or_else(|| EpubError::ZipBomb("desbordamiento de tamaño".into()))?;
        if total_size > MAX_TOTAL_UNCOMPRESSED_BYTES {
            return Err(EpubError::ZipBomb(format!(
                "tamaño total excede {MAX_TOTAL_UNCOMPRESSED_BYTES} bytes"
            )));
        }
    }

    // Verificar mimetype
    let mimetype_bytes = read_entry_bounded(&mut archive, "mimetype", 128)?;
    let mimetype_str = std::str::from_utf8(&mimetype_bytes)
        .map_err(|_| EpubError::NotAnEpub("mimetype no UTF-8".into()))?
        .trim();
    if mimetype_str != EPUB_MIMETYPE {
        return Err(EpubError::NotAnEpub(format!(
            "mimetype inesperado: {mimetype_str}"
        )));
    }

    // Verificar container.xml
    let _ = find_opf_path(&mut archive)?;

    // Verificar ausencia de DRM real (permitiendo ofuscación de fuentes IDPF/Adobe)
    check_drm(&mut archive)?;

    Ok(archive)
}

/// Lee una entrada con cota estricta para evitar OOM incluso si la cabecera ZIP miente.
pub fn read_entry_bounded(
    archive: &mut ZipArchive<File>,
    name: &str,
    limit: u64,
) -> Result<Vec<u8>> {
    validate_zip_entry_name(name)?;
    let entry = archive
        .by_name(name)
        .map_err(|_| EpubError::ResourceNotFound(name.to_owned()))?;
    let cap = entry.size().min(limit).min(4 * 1024 * 1024) as usize;
    let mut buf = Vec::with_capacity(cap);
    entry.take(limit.saturating_add(1)).read_to_end(&mut buf)?;
    if buf.len() as u64 > limit {
        return Err(EpubError::ZipBomb(format!(
            "la entrada {name} excede el límite real de {limit} bytes"
        )));
    }
    Ok(buf)
}

pub fn find_opf_path(archive: &mut ZipArchive<File>) -> Result<String> {
    let bytes = read_entry_bounded(archive, "META-INF/container.xml", 1024 * 1024)
        .map_err(|_| EpubError::MissingContainer)?;
    let xml = std::str::from_utf8(&bytes)
        .map_err(|e| EpubError::XmlError(format!("container.xml no es UTF-8: {e}")))?;
    let doc = parse_xml_safe(xml)
        .map_err(|e| EpubError::XmlError(format!("container.xml inválido: {e}")))?;
    for node in doc.descendants() {
        if node.is_element()
            && node.tag_name().name() == "rootfile"
            && let Some(full_path) = node.attribute("full-path")
        {
            validate_zip_entry_name(full_path)?;
            return Ok(full_path.to_owned());
        }
    }
    Err(EpubError::MissingContainer)
}

fn check_drm(archive: &mut ZipArchive<File>) -> Result<()> {
    let enc_bytes = match archive.by_name("META-INF/encryption.xml") {
        Ok(entry) => {
            let mut buf = Vec::new();
            entry.take(1024 * 1024 + 1).read_to_end(&mut buf)?;
            if buf.len() > 1024 * 1024 {
                return Err(EpubError::ZipBomb("encryption.xml demasiado grande".into()));
            }
            buf
        }
        Err(zip::result::ZipError::FileNotFound) => return Ok(()),
        Err(e) => {
            return Err(EpubError::DrmProtected(format!(
                "no se pudo inspeccionar META-INF/encryption.xml: {e}"
            )));
        }
    };

    let xml = std::str::from_utf8(&enc_bytes)
        .map_err(|e| EpubError::XmlError(format!("encryption.xml no es UTF-8: {e}")))?;
    let doc = parse_xml_safe(xml)
        .map_err(|e| EpubError::XmlError(format!("encryption.xml inválido: {e}")))?;

    for node in doc.descendants() {
        if !node.is_element() || node.tag_name().name() != "EncryptedData" {
            continue;
        }
        let algorithm = node
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "EncryptionMethod")
            .and_then(|n| n.attribute("Algorithm"))
            .unwrap_or("");
        let uri = node
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "CipherReference")
            .and_then(|n| n.attribute("URI"))
            .unwrap_or("");

        let is_obfuscation_alg =
            algorithm == IDPF_FONT_OBFUSCATION || algorithm == ADOBE_FONT_OBFUSCATION;
        let uri_lower = uri.to_ascii_lowercase();
        let is_font = uri_lower.ends_with(".otf")
            || uri_lower.ends_with(".ttf")
            || uri_lower.ends_with(".woff")
            || uri_lower.ends_with(".woff2");

        if !(is_obfuscation_alg && is_font) {
            return Err(EpubError::DrmProtected(if uri.is_empty() {
                "contenido cifrado".into()
            } else {
                uri.to_owned()
            }));
        }
    }
    Ok(())
}

/// Guarda un nuevo EPUB en `temp_out_path` copiando byte a byte (`raw_copy_file`)
/// todas las entradas no modificadas, colocando `mimetype` primero y sin compresión,
/// y reabriendo el archivo resultante para verificar su integridad antes de devolver `Ok`.
pub fn save_epub_atomic(
    original_path: &Path,
    modified_entries: &BTreeMap<String, Vec<u8>>,
    temp_out_path: &Path,
    injected_write_fail: bool,
) -> Result<()> {
    if let Some(parent) = temp_out_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let mut src = open_validated_archive(original_path)?;
    let part_path = temp_out_path.with_extension("epub.part");

    struct PartGuard<'a> {
        path: &'a Path,
        keep: bool,
    }
    impl Drop for PartGuard<'_> {
        fn drop(&mut self) {
            if !self.keep {
                let _ = fs::remove_file(self.path);
            }
        }
    }
    let mut part_guard = PartGuard {
        path: &part_path,
        keep: false,
    };

    {
        let out_file = File::create(&part_path)?;
        let mut writer = ZipWriter::new(out_file);

        // 1. Escribir siempre `mimetype` primero, sin compresión.
        let mime_opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        writer
            .start_file("mimetype", mime_opts)
            .map_err(|e| EpubError::InvalidZip(e.to_string()))?;
        writer.write_all(EPUB_MIMETYPE.as_bytes())?;

        // 2. Copiar el resto preservando orden original y bytes comprimidos intactos.
        let total = src.len();
        for i in 0..total {
            let entry = src
                .by_index(i)
                .map_err(|e| EpubError::InvalidZip(e.to_string()))?;
            let name = entry
                .name()
                .map_err(|e| EpubError::InvalidZip(e.to_string()))?
                .into_owned();
            if name == "mimetype" {
                continue;
            }
            if let Some(new_bytes) = modified_entries.get(&name) {
                let comp = entry.compression();
                drop(entry);
                let opts = SimpleFileOptions::default().compression_method(comp);
                writer
                    .start_file(&name, opts)
                    .map_err(|e| EpubError::InvalidZip(e.to_string()))?;
                writer.write_all(new_bytes)?;
            } else {
                writer
                    .raw_copy_file(entry)
                    .map_err(|e| EpubError::InvalidZip(e.to_string()))?;
            }
        }

        if injected_write_fail {
            return Err(EpubError::Io(std::io::Error::new(
                std::io::ErrorKind::WriteZero,
                "fallo de escritura inyectado en prueba",
            )));
        }

        let finished = writer
            .finish()
            .map_err(|e| EpubError::InvalidZip(e.to_string()))?;
        finished.sync_all()?;
    }

    // Reabrir y verificar integridad antes de promover a `temp_out_path`.
    verify_generated_epub(&part_path, modified_entries)?;

    fs::rename(&part_path, temp_out_path)?;
    part_guard.keep = true;
    Ok(())
}

fn verify_generated_epub(path: &Path, modified_entries: &BTreeMap<String, Vec<u8>>) -> Result<()> {
    let mut archive = open_validated_archive(path).map_err(|e| {
        EpubError::IntegrityCheckFailed(format!("el EPUB generado no pasa validación: {e}"))
    })?;

    // mimetype debe ser entrada 0 y Stored.
    {
        let first = archive
            .by_index(0)
            .map_err(|e| EpubError::IntegrityCheckFailed(e.to_string()))?;
        let first_name = first
            .name()
            .map_err(|e| EpubError::IntegrityCheckFailed(e.to_string()))?;
        if first_name.as_ref() != "mimetype" || first.compression() != CompressionMethod::Stored {
            return Err(EpubError::IntegrityCheckFailed(
                "mimetype debe ser la primera entrada y sin compresión".into(),
            ));
        }
    }

    // Cada XHTML/XML modificado debe parsear bien en roxmltree.
    for (name, bytes) in modified_entries {
        if name.ends_with(".xhtml")
            || name.ends_with(".html")
            || name.ends_with(".xml")
            || name.ends_with(".opf")
        {
            let s = std::str::from_utf8(bytes)
                .map_err(|e| EpubError::IntegrityCheckFailed(format!("{name} no es UTF-8: {e}")))?;
            parse_xml_safe(s).map_err(|e| {
                EpubError::IntegrityCheckFailed(format!("{name} XML inválido: {e}"))
            })?;
        }
        let read_back = read_entry_bounded(&mut archive, name, MAX_SINGLE_ENTRY_BYTES)?;
        if &read_back != bytes {
            return Err(EpubError::IntegrityCheckFailed(format!(
                "{name} no coincide al releer"
            )));
        }
    }

    Ok(())
}
