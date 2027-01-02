use serde::de::DeserializeOwned;
use tauri::{AppHandle, Runtime, plugin::PluginApi};

use crate::{
    OpenDocumentResult, SafError, SafResult, SaveAsCopyRequest, SaveDocumentResult,
    SaveOverwriteRequest,
};

pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> SafResult<RepubDroidSaf<R>> {
    Ok(RepubDroidSaf(std::marker::PhantomData))
}

pub struct RepubDroidSaf<R: Runtime>(std::marker::PhantomData<R>);

impl<R: Runtime> RepubDroidSaf<R> {
    pub fn open_document(&self) -> SafResult<OpenDocumentResult> {
        Err(SafError::Message(
            "El selector SAF solo está disponible en Android.".into(),
        ))
    }

    pub fn save_overwrite(&self, _req: SaveOverwriteRequest) -> SafResult<SaveDocumentResult> {
        Err(SafError::Message(
            "El guardado SAF solo está disponible en Android.".into(),
        ))
    }

    pub fn save_as_copy(&self, _req: SaveAsCopyRequest) -> SafResult<SaveDocumentResult> {
        Err(SafError::Message(
            "El guardado como copia SAF solo está disponible en Android.".into(),
        ))
    }
}
