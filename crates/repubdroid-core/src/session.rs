use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::archive::{
    MAX_SINGLE_ENTRY_BYTES, open_validated_archive, read_entry_bounded, save_epub_atomic,
    sha256_file, validate_zip_entry_name,
};
use crate::error::{EpubError, Result};
use crate::journal::{Journal, SessionMeta, fold_edits, now_ms};
use crate::package::{BookPackage, parse_package};
use crate::xhtml::{BoxStyle, apply_block_edits, build_editor_view_html, sanitize_css_for_view};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChapterView {
    pub chapter_index: usize,
    pub chapter_path: String,
    pub chapter_title: String,
    pub html: String,
    pub boxes: Vec<BoxStyle>,
    pub load_ms: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionSummary {
    pub session_id: String,
    pub display_name: String,
    pub source_uri: Option<String>,
    pub can_write: bool,
    pub title: String,
    pub epub_version: String,
    pub chapter_count: usize,
    pub has_unsaved_edits: bool,
    pub open_ms: f64,
    pub chapters: Vec<crate::package::ChapterInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingRecovery {
    pub session_id: String,
    pub display_name: String,
    pub source_uri: Option<String>,
    pub can_write: bool,
    pub edit_count: usize,
    pub updated_at_ms: u64,
}

pub struct EpubSession {
    pub meta: SessionMeta,
    pub session_dir: PathBuf,
    pub original_path: PathBuf,
    pub package: BookPackage,
    journal: Journal,
    /// `chapter_path -> (block_id -> raw_inner_html)`
    edits: BTreeMap<String, BTreeMap<String, String>>,
    pub last_open_ms: f64,
}

impl EpubSession {
    /// Abre una sesión a partir de una copia privada en `session_dir/original.epub`.
    pub fn open_from_session_dir(
        session_dir: &Path,
        session_id: String,
        display_name: String,
        source_uri: Option<String>,
        can_write: bool,
    ) -> Result<Self> {
        let t0 = Instant::now();
        let original_path = session_dir.join("original.epub");
        let mut archive = open_validated_archive(&original_path)?;
        let package = parse_package(&mut archive)?;
        drop(archive);

        let sha = sha256_file(&original_path)?;
        let meta = SessionMeta {
            session_id,
            display_name,
            source_uri,
            can_write,
            original_sha256: sha,
            updated_at_ms: now_ms(),
        };
        Journal::write_meta(session_dir, &meta)?;

        let (journal, entries) = Journal::open_or_create(session_dir)?;
        let edits = fold_edits(&entries);

        Ok(Self {
            meta,
            session_dir: session_dir.to_owned(),
            original_path,
            package,
            journal,
            edits,
            last_open_ms: t0.elapsed().as_secs_f64() * 1000.0,
        })
    }

    /// Recupera una sesión existente desde `session_dir` (tras cierre inesperado o llamada).
    pub fn recover_from_session_dir(session_dir: &Path) -> Result<Self> {
        let t0 = Instant::now();
        let meta = Journal::read_meta(session_dir)?
            .ok_or_else(|| EpubError::NotAnEpub("falta meta.json en la sesión".into()))?;
        let original_path = session_dir.join("original.epub");
        let mut archive = open_validated_archive(&original_path)?;
        let package = parse_package(&mut archive)?;
        drop(archive);

        let (journal, entries) = Journal::open_or_create(session_dir)?;
        let edits = fold_edits(&entries);

        Ok(Self {
            meta,
            session_dir: session_dir.to_owned(),
            original_path,
            package,
            journal,
            edits,
            last_open_ms: t0.elapsed().as_secs_f64() * 1000.0,
        })
    }

    /// Busca la sesión más reciente con cambios sin guardar dentro de `sessions_root`.
    pub fn find_pending_recovery(sessions_root: &Path) -> Result<Option<PendingRecovery>> {
        if !sessions_root.exists() {
            return Ok(None);
        }
        let mut best: Option<PendingRecovery> = None;
        for entry in fs::read_dir(sessions_root)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let dir = entry.path();
            if !dir.join("original.epub").exists() {
                continue;
            }
            let Ok(Some(meta)) = Journal::read_meta(&dir) else {
                continue;
            };
            let Ok(entries) = crate::journal::replay_journal(&dir.join("journal.jsonl")) else {
                continue;
            };
            if entries.is_empty() {
                continue;
            }
            let candidate = PendingRecovery {
                session_id: meta.session_id,
                display_name: meta.display_name,
                source_uri: meta.source_uri,
                can_write: meta.can_write,
                edit_count: entries.len(),
                updated_at_ms: entries
                    .last()
                    .map(|e| e.ts_ms)
                    .unwrap_or(meta.updated_at_ms),
            };
            if best
                .as_ref()
                .is_none_or(|b| candidate.updated_at_ms > b.updated_at_ms)
            {
                best = Some(candidate);
            }
        }
        Ok(best)
    }

    pub fn summary(&self) -> SessionSummary {
        SessionSummary {
            session_id: self.meta.session_id.clone(),
            display_name: self.meta.display_name.clone(),
            source_uri: self.meta.source_uri.clone(),
            can_write: self.meta.can_write,
            title: self.package.title.clone(),
            epub_version: self.package.epub_version.clone(),
            chapter_count: self.package.spine.len(),
            has_unsaved_edits: !self.edits.is_empty(),
            open_ms: self.last_open_ms,
            chapters: self.package.spine.clone(),
        }
    }

    pub fn has_unsaved_edits(&self) -> bool {
        !self.edits.is_empty()
    }

    pub fn edit_block(
        &mut self,
        chapter_path: &str,
        block_id: &str,
        inner_html: &str,
    ) -> Result<u64> {
        if !self.package.spine.iter().any(|c| c.path == chapter_path) {
            return Err(EpubError::ResourceNotFound(format!(
                "capítulo fuera del spine: {chapter_path}"
            )));
        }
        let seq = self.journal.append(chapter_path, block_id, inner_html)?;
        self.edits
            .entry(chapter_path.to_owned())
            .or_default()
            .insert(block_id.to_owned(), inner_html.to_owned());
        self.meta.updated_at_ms = now_ms();
        Ok(seq)
    }

    pub fn render_chapter_view(&self, chapter_index: usize) -> Result<ChapterView> {
        self.render_chapter_view_with_origin(chapter_index, None)
    }

    pub fn render_chapter_view_with_origin(
        &self,
        chapter_index: usize,
        asset_origin: Option<&str>,
    ) -> Result<ChapterView> {
        let t0 = Instant::now();
        let ch = self
            .package
            .spine
            .get(chapter_index)
            .ok_or_else(|| EpubError::ResourceNotFound(format!("capítulo {chapter_index}")))?;

        let mut archive = open_validated_archive(&self.original_path)?;
        let bytes = read_entry_bounded(&mut archive, &ch.path, MAX_SINGLE_ENTRY_BYTES)?;
        let xml = std::str::from_utf8(&bytes)
            .map_err(|e| EpubError::XmlError(format!("{} no es UTF-8: {e}", ch.path)))?;

        let chapter_edits = self.edits.get(&ch.path).cloned().unwrap_or_default();
        let (html, parsed) = build_editor_view_html(
            xml,
            &chapter_edits,
            asset_origin.map(|origin| (origin, self.meta.session_id.as_str(), ch.path.as_str())),
        )?;

        Ok(ChapterView {
            chapter_index,
            chapter_path: ch.path.clone(),
            chapter_title: ch.title.clone(),
            html,
            boxes: parsed.boxes,
            load_ms: t0.elapsed().as_secs_f64() * 1000.0,
        })
    }

    /// Lee un recurso declarado en el manifiesto del EPUB (para protocolo custom de la vista).
    /// Sanitiza CSS de vista para impedir `@import`/`url(http...)` sin alterar el archivo real.
    pub fn read_view_resource(&self, resource_path: &str) -> Result<(Vec<u8>, String)> {
        validate_zip_entry_name(resource_path)?;
        let item = self
            .package
            .manifest
            .get(resource_path)
            .ok_or_else(|| EpubError::ResourceNotFound(resource_path.to_owned()))?;

        let mut archive = open_validated_archive(&self.original_path)?;
        let bytes = read_entry_bounded(&mut archive, resource_path, MAX_SINGLE_ENTRY_BYTES)?;

        if item.media_type == "text/css" || resource_path.to_ascii_lowercase().ends_with(".css") {
            let css = String::from_utf8_lossy(&bytes);
            let sanitized = sanitize_css_for_view(&css);
            return Ok((sanitized.into_bytes(), "text/css; charset=utf-8".into()));
        }

        let mime = if item.media_type.is_empty() {
            "application/octet-stream".into()
        } else {
            item.media_type.clone()
        };
        Ok((bytes, mime))
    }

    /// Construye y valida el archivo `.epub` temporal local con todas las ediciones acumuladas.
    /// No toca `original.epub` ni el archivo destino del usuario.
    pub fn export_validated_temp(&self, temp_out_path: &Path) -> Result<(usize, f64)> {
        let t0 = Instant::now();
        let mut modified: BTreeMap<String, Vec<u8>> = BTreeMap::new();

        if !self.edits.is_empty() {
            let mut archive = open_validated_archive(&self.original_path)?;
            for (chapter_path, ch_edits) in &self.edits {
                if ch_edits.is_empty() {
                    continue;
                }
                let orig_bytes =
                    read_entry_bounded(&mut archive, chapter_path, MAX_SINGLE_ENTRY_BYTES)?;
                let orig_str = std::str::from_utf8(&orig_bytes)
                    .map_err(|e| EpubError::XmlError(format!("{chapter_path} no UTF-8: {e}")))?;
                if let Some(patched) = apply_block_edits(orig_str, ch_edits)? {
                    modified.insert(chapter_path.clone(), patched.into_bytes());
                }
            }
        }

        let modified_count = modified.len();
        save_epub_atomic(&self.original_path, &modified, temp_out_path, false)?;
        Ok((modified_count, t0.elapsed().as_secs_f64() * 1000.0))
    }

    /// Marca el guardado externo como completado: promueve de forma atómica (`sync_all` + `rename`)
    /// el `.epub` recién exportado a `original.epub` y limpia el diario de cambios pendientes.
    pub fn commit_saved_baseline(&mut self, saved_temp_path: &Path) -> Result<()> {
        let backup_tmp = self.session_dir.join("previous.epub.tmp");
        let backup_path = self.session_dir.join("previous.epub");
        let orig_tmp = self.session_dir.join("original.epub.tmp");

        if self.original_path.exists() {
            copy_with_sync(&self.original_path, &backup_tmp)?;
            fs::rename(&backup_tmp, &backup_path)?;
        }

        copy_with_sync(saved_temp_path, &orig_tmp)?;
        let new_sha = sha256_file(&orig_tmp)?;
        fs::rename(&orig_tmp, &self.original_path)?;

        self.meta.original_sha256 = new_sha;
        self.meta.updated_at_ms = now_ms();
        Journal::write_meta(&self.session_dir, &self.meta)?;
        self.edits.clear();
        self.journal.clear()?;
        Ok(())
    }

    pub fn discard_pending_edits(&mut self) -> Result<()> {
        self.edits.clear();
        self.journal.clear()?;
        Ok(())
    }
}

fn copy_with_sync(src: &Path, dst: &Path) -> Result<()> {
    let mut reader = fs::File::open(src)?;
    let mut writer = fs::File::create(dst)?;
    std::io::copy(&mut reader, &mut writer)?;
    writer.sync_all()?;
    Ok(())
}
