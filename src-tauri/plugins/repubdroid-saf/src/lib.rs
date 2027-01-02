use serde::{Deserialize, Serialize};
use tauri::{
    Manager, Runtime,
    plugin::{Builder, TauriPlugin},
};

#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;

#[derive(Debug, thiserror::Error)]
pub enum SafError {
    #[error("{0}")]
    Message(String),
    #[cfg(mobile)]
    #[error(transparent)]
    PluginInvoke(#[from] tauri::plugin::mobile::PluginInvokeError),
}

pub type SafResult<T> = std::result::Result<T, SafError>;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenDocumentResult {
    pub canceled: bool,
    pub session_id: Option<String>,
    pub display_name: Option<String>,
    pub uri: Option<String>,
    pub can_write: Option<bool>,
    pub session_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveOverwriteRequest {
    pub uri: String,
    pub source_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveAsCopyRequest {
    pub source_path: String,
    pub suggested_name: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDocumentResult {
    pub canceled: bool,
    pub uri: Option<String>,
    pub display_name: Option<String>,
}

#[cfg(desktop)]
use desktop::RepubDroidSaf;
#[cfg(mobile)]
use mobile::RepubDroidSaf;

pub trait RepubDroidSafExt<R: Runtime> {
    fn repubdroid_saf(&self) -> &RepubDroidSaf<R>;
}

impl<R: Runtime, T: Manager<R>> RepubDroidSafExt<R> for T {
    fn repubdroid_saf(&self) -> &RepubDroidSaf<R> {
        self.state::<RepubDroidSaf<R>>().inner()
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("repubdroid-saf")
        .setup(|app, api| {
            #[cfg(mobile)]
            let saf = mobile::init(app, api)?;
            #[cfg(desktop)]
            let saf = desktop::init(app, api)?;
            app.manage(saf);
            Ok(())
        })
        .build()
}
