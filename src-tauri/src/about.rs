//! The About dialog: version, project page, licences.

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

/// From `repository` in the workspace Cargo.toml.
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

#[derive(Serialize)]
pub struct AboutInfo {
    version: String,
    repository: &'static str,
}

#[tauri::command]
pub fn about_info(app: AppHandle) -> AboutInfo {
    AboutInfo { version: app.package_info().version.to_string(), repository: REPOSITORY }
}

/// Opens a page of the project in the default browser: the home page, or the form to report a
/// program for the dictionary. The URLs are fixed here, not taken from the window.
#[tauri::command]
pub fn open_repository(app: AppHandle, page: Option<String>) -> Result<(), String> {
    let url = match page.as_deref() {
        Some("new-program") => format!("{REPOSITORY}/issues/new?template=new-program.yml"),
        Some("contributing") => format!("{REPOSITORY}/blob/main/CONTRIBUTING.md"),
        _ => REPOSITORY.to_string(),
    };
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

/// Opens the `licenses` folder installed next to the app (bundle.resources).
#[tauri::command]
pub fn open_licenses(app: AppHandle) -> Result<(), String> {
    let dir = app.path().resource_dir().map_err(|e| e.to_string())?.join("licenses");
    if !dir.is_dir() {
        return Err(dir.display().to_string());
    }
    app.opener().open_path(dir.to_string_lossy(), None::<&str>).map_err(|e| e.to_string())
}
