use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use percent_encoding::percent_decode_str;
use repubdroid_core::archive::validate_zip_entry_name;
use repubdroid_core::{ChapterView, EpubSession, PendingRecovery, SessionSummary};
use serde::Serialize;
use tauri::http::{Response, StatusCode, header};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_repubdroid_saf::{RepubDroidSafExt, SaveAsCopyRequest, SaveOverwriteRequest};

const REPUB_ORIGIN: &str = "http://repub.localhost";

#[derive(Default)]
struct AppState {
    session: Arc<Mutex<Option<EpubSession>>>,
    save_in_flight: Arc<AtomicBool>,
}

struct SaveInFlightGuard {
    flag: Arc<AtomicBool>,
}

impl SaveInFlightGuard {
    fn try_acquire(flag: &Arc<AtomicBool>) -> Option<Self> {
        flag.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| Self {
                flag: Arc::clone(flag),
            })
    }
}

impl Drop for SaveInFlightGuard {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

#[derive(Debug, Serialize)]
struct SaveUiResult {
    mode: String,
    modified_chapters: usize,
    export_ms: f64,
    uri: Option<String>,
    display_name: Option<String>,
    can_write: bool,
}

struct TempPathGuard {
    path: PathBuf,
}

impl Drop for TempPathGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn sessions_root(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("No se pudo acceder a app_data_dir: {e}"))?
        .join("sessions");
    fs::create_dir_all(&dir).map_err(|e| format!("No se pudo crear carpeta de sesiones: {e}"))?;
    Ok(dir)
}

fn validate_session_id(session_id: &str) -> Result<(), String> {
    if session_id.is_empty()
        || session_id.len() > 128
        || session_id.contains('/')
        || session_id.contains('\\')
        || session_id.contains("..")
        || !session_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("Identificador de sesión inválido.".into());
    }
    Ok(())
}

fn candidate_session_roots(app: &AppHandle) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Ok(d) = app.path().app_data_dir() {
        roots.push(d.join("sessions"));
        if let Some(parent) = d.parent() {
            let p = parent.join("files").join("sessions");
            if !roots.contains(&p) {
                roots.push(p);
            }
        }
    }
    if let Ok(d) = app.path().app_local_data_dir() {
        let p = d.join("sessions");
        if !roots.contains(&p) {
            roots.push(p);
        }
    }
    roots
}

fn find_session_dir(app: &AppHandle, session_id: &str) -> Result<PathBuf, String> {
    validate_session_id(session_id)?;
    for root in candidate_session_roots(app) {
        let cand = root.join(session_id);
        if cand.join("original.epub").exists() {
            return Ok(cand);
        }
    }
    let fallback = sessions_root(app)?.join(session_id);
    if fallback.join("original.epub").exists() {
        return Ok(fallback);
    }
    Err("No se encontró la sesión local.".into())
}

fn unique_temp_export_path(session_dir: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    session_dir.join(format!("export.{nanos}.tmp.epub"))
}

#[tauri::command]
fn check_pending_recovery(app: AppHandle) -> Result<Option<PendingRecovery>, String> {
    let mut best: Option<PendingRecovery> = None;
    for root in candidate_session_roots(&app) {
        if let Ok(Some(cand)) = EpubSession::find_pending_recovery(&root)
            && best
                .as_ref()
                .is_none_or(|b| cand.updated_at_ms > b.updated_at_ms)
        {
            best = Some(cand);
        }
    }
    Ok(best)
}

#[tauri::command]
async fn open_epub_dialog(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<SessionSummary>, String> {
    // Ejecutar SAF fuera del hilo único de despacho IPC de Android.
    let app_for_saf = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app_for_saf
            .repubdroid_saf()
            .open_document()
            .map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("Error interno al abrir selector: {e}"))??;

    if picked.canceled {
        return Ok(None);
    }
    let session_id = picked
        .session_id
        .ok_or_else(|| "El selector no devolvió identificador de sesión.".to_owned())?;
    validate_session_id(&session_id)?;
    let display_name = picked.display_name.unwrap_or_else(|| "libro.epub".into());
    let session_dir = picked
        .session_dir
        .map(PathBuf::from)
        .ok_or_else(|| "El selector no devolvió carpeta de sesión.".to_owned())?;

    let session = EpubSession::open_from_session_dir(
        &session_dir,
        session_id,
        display_name,
        picked.uri,
        picked.can_write.unwrap_or(false),
    )
    .map_err(|e| {
        let _ = fs::remove_dir_all(&session_dir);
        e.to_string()
    })?;

    let summary = session.summary();
    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Estado interno bloqueado.".to_owned())?;
    *guard = Some(session);
    Ok(Some(summary))
}

#[tauri::command]
fn recover_session(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
) -> Result<SessionSummary, String> {
    let session_dir = find_session_dir(&app, &session_id)?;
    let session = EpubSession::recover_from_session_dir(&session_dir).map_err(|e| e.to_string())?;
    let summary = session.summary();
    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Estado interno bloqueado.".to_owned())?;
    *guard = Some(session);
    Ok(summary)
}

#[tauri::command]
fn discard_session(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
) -> Result<(), String> {
    let session_dir = find_session_dir(&app, &session_id)?;
    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Estado interno bloqueado.".to_owned())?;
    if guard
        .as_ref()
        .is_some_and(|s| s.meta.session_id == session_id)
    {
        *guard = None;
    }
    drop(guard);
    fs::remove_dir_all(&session_dir).map_err(|e| format!("No se pudo limpiar la sesión: {e}"))?;
    Ok(())
}

#[tauri::command]
fn get_chapter_view(state: State<'_, AppState>, index: usize) -> Result<ChapterView, String> {
    let guard = state
        .session
        .lock()
        .map_err(|_| "Estado interno bloqueado.".to_owned())?;
    let session = guard
        .as_ref()
        .ok_or_else(|| "No hay ningún EPUB abierto.".to_owned())?;
    session
        .render_chapter_view_with_origin(index, Some(REPUB_ORIGIN))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn save_block_edit(
    state: State<'_, AppState>,
    chapter_path: String,
    block_id: String,
    inner_html: String,
) -> Result<u64, String> {
    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Estado interno bloqueado.".to_owned())?;
    let session = guard
        .as_mut()
        .ok_or_else(|| "No hay ningún EPUB abierto.".to_owned())?;
    session
        .edit_block(&chapter_path, &block_id, &inner_html)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn save_epub(
    app: AppHandle,
    state: State<'_, AppState>,
    mode: String,
) -> Result<Option<SaveUiResult>, String> {
    if mode != "overwrite" && mode != "copy" {
        return Err("Modo de guardado no válido.".into());
    }

    let _save_guard = SaveInFlightGuard::try_acquire(&state.save_in_flight)
        .ok_or_else(|| "Ya hay un guardado en curso.".to_owned())?;

    // 1. Exportar y validar completamente en temporal único local ANTES de tocar el destino.
    let (session_id, temp_path, source_uri, display_name, can_write, modified_chapters, export_ms) = {
        let guard = state
            .session
            .lock()
            .map_err(|_| "Estado interno bloqueado.".to_owned())?;
        let session = guard
            .as_ref()
            .ok_or_else(|| "No hay ningún EPUB abierto.".to_owned())?;
        let temp_path = unique_temp_export_path(&session.session_dir);
        let (mod_count, ms) = session.export_validated_temp(&temp_path).map_err(|e| {
            let _ = fs::remove_file(&temp_path);
            e.to_string()
        })?;
        (
            session.meta.session_id.clone(),
            temp_path,
            session.meta.source_uri.clone(),
            session.meta.display_name.clone(),
            session.meta.can_write,
            mod_count,
            ms,
        )
    };
    let _temp_guard = TempPathGuard {
        path: temp_path.clone(),
    };
    let source_path_str = temp_path.to_string_lossy().into_owned();

    // 2. Escribir al destino mediante SAF fuera del hilo IPC principal.
    let app_for_saf = app.clone();
    let mode_for_saf = mode.clone();
    let source_uri_for_saf = source_uri.clone();
    let display_name_for_saf = display_name.clone();
    let saf_res = tauri::async_runtime::spawn_blocking(move || {
        if mode_for_saf == "overwrite" {
            if !can_write {
                return Err(
                    "El archivo original es de solo lectura. Elige «Guardar como copia nueva»."
                        .to_owned(),
                );
            }
            let uri = source_uri_for_saf
                .ok_or_else(|| "No hay URI original disponible para sobrescribir.".to_owned())?;
            app_for_saf
                .repubdroid_saf()
                .save_overwrite(SaveOverwriteRequest {
                    uri,
                    source_path: source_path_str,
                })
                .map_err(|e| e.to_string())
        } else {
            let suggested = suggested_copy_name(&display_name_for_saf);
            app_for_saf
                .repubdroid_saf()
                .save_as_copy(SaveAsCopyRequest {
                    source_path: source_path_str,
                    suggested_name: suggested,
                })
                .map_err(|e| e.to_string())
        }
    })
    .await
    .map_err(|e| format!("Error interno al guardar: {e}"))??;

    if saf_res.canceled {
        return Ok(None);
    }

    // 3. Promover baseline atómicamente y limpiar diario solo si sigue abierta la misma sesión.
    let mut final_uri = saf_res.uri.clone().or(source_uri);
    let mut final_name = saf_res.display_name.clone().or(Some(display_name));
    let mut final_can_write = can_write;

    let mut guard = state
        .session
        .lock()
        .map_err(|_| "Estado interno bloqueado.".to_owned())?;
    if let Some(session) = guard.as_mut()
        && session.meta.session_id == session_id
    {
        if mode == "copy"
            && let Some(ref new_uri) = saf_res.uri
        {
            session.meta.source_uri = Some(new_uri.clone());
            session.meta.can_write = true;
            if let Some(ref dn) = saf_res.display_name {
                session.meta.display_name = dn.clone();
            }
            final_uri = session.meta.source_uri.clone();
            final_name = Some(session.meta.display_name.clone());
            final_can_write = true;
        }
        session
            .commit_saved_baseline(&temp_path)
            .map_err(|e| e.to_string())?;
    }

    Ok(Some(SaveUiResult {
        mode,
        modified_chapters,
        export_ms,
        uri: final_uri,
        display_name: final_name,
        can_write: final_can_write,
    }))
}

fn suggested_copy_name(display_name: &str) -> String {
    if let Some(stem) = display_name.strip_suffix(".epub") {
        format!("{stem}-editado.epub")
    } else if let Some(stem) = display_name.strip_suffix(".EPUB") {
        format!("{stem}-editado.epub")
    } else {
        format!("{display_name}-editado.epub")
    }
}

fn handle_repub_protocol(
    state: Arc<Mutex<Option<EpubSession>>>,
    req_path: &str,
) -> Response<Vec<u8>> {
    let trimmed = req_path.trim_start_matches('/');
    let Some((sid, raw_resource)) = trimmed.split_once('/') else {
        return error_response(StatusCode::NOT_FOUND, "recurso no encontrado");
    };
    let Ok(decoded) = percent_decode_str(raw_resource).decode_utf8() else {
        return error_response(StatusCode::BAD_REQUEST, "ruta inválida");
    };
    if validate_zip_entry_name(&decoded).is_err() {
        return error_response(StatusCode::FORBIDDEN, "ruta no permitida");
    }

    let result = {
        let Ok(guard) = state.lock() else {
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "estado bloqueado");
        };
        let Some(session) = guard.as_ref() else {
            return error_response(StatusCode::NOT_FOUND, "sin sesión activa");
        };
        if session.meta.session_id != sid {
            return error_response(StatusCode::FORBIDDEN, "sesión no coincide");
        }
        session.read_view_resource(&decoded)
    };

    match result {
        Ok((bytes, mime)) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, mime)
            .header(header::CACHE_CONTROL, "no-store")
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; script-src 'none'",
            )
            .header(
                header::ACCESS_CONTROL_ALLOW_ORIGIN,
                "http://tauri.localhost",
            )
            .body(bytes)
            .unwrap_or_else(|_| {
                error_response(StatusCode::INTERNAL_SERVER_ERROR, "respuesta inválida")
            }),
        Err(_) => error_response(StatusCode::NOT_FOUND, "recurso no disponible"),
    }
}

fn error_response(status: StatusCode, msg: &str) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-store")
        .body(msg.as_bytes().to_vec())
        .unwrap_or_default()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app_state = AppState::default();
    let proto_session = Arc::clone(&app_state.session);

    tauri::Builder::default()
        .manage(app_state)
        .plugin(tauri_plugin_repubdroid_saf::init())
        .register_uri_scheme_protocol("repub", move |_ctx, req| {
            let path = req.uri().path();
            handle_repub_protocol(Arc::clone(&proto_session), path)
        })
        .invoke_handler(tauri::generate_handler![
            check_pending_recovery,
            open_epub_dialog,
            recover_session,
            discard_session,
            get_chapter_view,
            save_block_edit,
            save_epub,
        ])
        .run(tauri::generate_context!())
        .expect("error iniciando RePubDroid");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_session_id_blocks_traversal() {
        assert!(validate_session_id("550e8400-e29b-41d4-a716-446655440000").is_ok());
        assert!(validate_session_id("../etc").is_err());
        assert!(validate_session_id("a/b").is_err());
        assert!(validate_session_id("").is_err());
    }

    #[test]
    fn suggested_copy_name_preserves_epub_ext() {
        assert_eq!(suggested_copy_name("libro.epub"), "libro-editado.epub");
        assert_eq!(suggested_copy_name("LIBRO.EPUB"), "LIBRO-editado.epub");
        assert_eq!(suggested_copy_name("sinext"), "sinext-editado.epub");
    }
}
