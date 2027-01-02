use serde::de::DeserializeOwned;
use tauri::{
    AppHandle, Runtime,
    plugin::{PluginApi, PluginHandle},
};

use crate::{
    OpenDocumentResult, SafResult, SaveAsCopyRequest, SaveDocumentResult, SaveOverwriteRequest,
};

pub fn init<R: Runtime, C: DeserializeOwned>(
    _app: &AppHandle<R>,
    api: PluginApi<R, C>,
) -> SafResult<RepubDroidSaf<R>> {
    #[cfg(target_os = "android")]
    let handle = api.register_android_plugin("app.repubdroid.saf", "RepubDroidSafPlugin")?;
    #[cfg(target_os = "ios")]
    let handle = api.register_ios_plugin(init_plugin_repubdroid_saf)?;
    Ok(RepubDroidSaf(handle))
}

pub struct RepubDroidSaf<R: Runtime>(PluginHandle<R>);

impl<R: Runtime> RepubDroidSaf<R> {
    pub fn open_document(&self) -> SafResult<OpenDocumentResult> {
        self.0
            .run_mobile_plugin("openDocument", ())
            .map_err(Into::into)
    }

    pub fn save_overwrite(&self, req: SaveOverwriteRequest) -> SafResult<SaveDocumentResult> {
        self.0
            .run_mobile_plugin("saveOverwrite", req)
            .map_err(Into::into)
    }

    pub fn save_as_copy(&self, req: SaveAsCopyRequest) -> SafResult<SaveDocumentResult> {
        self.0
            .run_mobile_plugin("saveAsCopy", req)
            .map_err(Into::into)
    }
}
