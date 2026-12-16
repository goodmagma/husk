//! Automatic updates from GitHub Releases (tauri-plugin-updater), as in PhotoCoop and Screencup.
//! The release workflow publishes a signed installer and `latest.json`; the app checks it shortly
//! after start and then every few hours, while `updates` is on in the settings, and tells the
//! window (`update-available`) when a newer version exists. Installing is the user's choice: it
//! downloads, runs the installer and restarts.
//!
//! The check asks GitHub for `latest.json` only: nothing about the scan is sent.

use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::UpdaterExt;

use crate::AppState;

/// Delay before the first check, so it never slows down the start.
const FIRST_CHECK: Duration = Duration::from_secs(15);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 3600);

#[derive(Clone, Serialize)]
pub struct UpdateInfo {
    version: String,
    notes: Option<String>,
}

/// Starts the periodic check, which runs while enabled in the settings.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        sleep(FIRST_CHECK).await;
        loop {
            if app.state::<AppState>().settings().updates {
                match check(&app).await {
                    Ok(Some(info)) => {
                        let _ = app.emit("update-available", &info);
                    }
                    Ok(None) => {}
                    Err(e) => eprintln!("update check: {e}"),
                }
            }
            sleep(CHECK_EVERY).await;
        }
    });
}

async fn sleep(d: Duration) {
    // The async runtime is Tokio; a blocking thread keeps this module free of a direct Tokio
    // dependency.
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}

async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    Ok(update.map(|u| UpdateInfo { version: u.version, notes: u.body }))
}

/// "Check for updates" in the About dialog: `None` when up to date.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    let found = check(&app).await?;
    if let Some(info) = &found {
        let _ = app.emit("update-available", info);
    }
    Ok(found)
}

/// Downloads and runs the new installer, then restarts the app. Refused while a scan runs: the
/// window does not offer it then either.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    if app.state::<AppState>().is_scanning() {
        return Err("a scan is running".into());
    }
    let update = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?
        .ok_or("no update available")?;
    update.download_and_install(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
    app.restart()
}
