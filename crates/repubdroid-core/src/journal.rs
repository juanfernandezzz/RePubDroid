use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::Result;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionMeta {
    pub session_id: String,
    pub display_name: String,
    pub source_uri: Option<String>,
    pub can_write: bool,
    pub original_sha256: String,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalEntry {
    pub seq: u64,
    pub chapter_path: String,
    pub block_id: String,
    pub inner_html: String,
    pub ts_ms: u64,
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub struct Journal {
    dir: PathBuf,
    next_seq: u64,
}

impl Journal {
    pub fn open_or_create(session_dir: &Path) -> Result<(Self, Vec<JournalEntry>)> {
        fs::create_dir_all(session_dir)?;
        let entries = replay_journal(&session_dir.join("journal.jsonl"))?;
        let next_seq = entries.last().map(|e| e.seq + 1).unwrap_or(1);
        Ok((
            Self {
                dir: session_dir.to_owned(),
                next_seq,
            },
            entries,
        ))
    }

    pub fn write_meta(session_dir: &Path, meta: &SessionMeta) -> Result<()> {
        fs::create_dir_all(session_dir)?;
        let tmp = session_dir.join("meta.json.tmp");
        let dst = session_dir.join("meta.json");
        let json = serde_json::to_vec_pretty(meta)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let mut f = File::create(&tmp)?;
        f.write_all(&json)?;
        f.sync_all()?;
        fs::rename(&tmp, &dst)?;
        Ok(())
    }

    pub fn read_meta(session_dir: &Path) -> Result<Option<SessionMeta>> {
        let p = session_dir.join("meta.json");
        if !p.exists() {
            return Ok(None);
        }
        let bytes = fs::read(&p)?;
        let meta = serde_json::from_slice(&bytes)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        Ok(Some(meta))
    }

    /// Anexa un cambio al diario `journal.jsonl` y llama a `sync_all()` para sobrevivir
    /// a cierres inesperados, llamadas o muerte del renderizador WebView.
    pub fn append(&mut self, chapter_path: &str, block_id: &str, inner_html: &str) -> Result<u64> {
        let seq = self.next_seq;
        let entry = JournalEntry {
            seq,
            chapter_path: chapter_path.to_owned(),
            block_id: block_id.to_owned(),
            inner_html: inner_html.to_owned(),
            ts_ms: now_ms(),
        };
        let mut line = serde_json::to_string(&entry)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        line.push('\n');

        let path = self.dir.join("journal.jsonl");
        let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
        file.write_all(line.as_bytes())?;
        file.sync_all()?;
        self.next_seq = seq + 1;
        Ok(seq)
    }

    /// Limpia el diario tras confirmar que el archivo guardado reemplazó el punto base.
    pub fn clear(&mut self) -> Result<()> {
        let path = self.dir.join("journal.jsonl");
        if path.exists() {
            fs::remove_file(&path)?;
        }
        self.next_seq = 1;
        Ok(())
    }
}

/// Lee `journal.jsonl` tolerando una última línea truncada (si el proceso murió a mitad de escritura).
pub fn replay_journal(path: &Path) -> Result<Vec<JournalEntry>> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let mut entries = Vec::new();
    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };
        if line.trim().is_empty() {
            continue;
        }
        if let Ok(entry) = serde_json::from_str::<JournalEntry>(&line) {
            entries.push(entry);
        }
    }
    Ok(entries)
}

/// Reduce la lista de entradas del diario al último valor por `(capítulo, bloque)`.
pub fn fold_edits(entries: &[JournalEntry]) -> BTreeMap<String, BTreeMap<String, String>> {
    let mut map: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for e in entries {
        map.entry(e.chapter_path.clone())
            .or_default()
            .insert(e.block_id.clone(), e.inner_html.clone());
    }
    map
}
