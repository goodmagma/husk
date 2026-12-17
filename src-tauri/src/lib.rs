//! The Husk window: Tauri commands over `husk-core`. A scan runs on a worker thread and reports
//! its progress with the `scan-progress` event; the report stays here for the export. The About
//! dialog and the updates are in `about` and `updater`, the settings in `settings`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use husk_core::report::{self, Files};
use husk_core::scanner::{self, Options, Report};
use husk_core::{dictionary, pathutil};
use serde::Serialize;
use tauri::window::Color;
use tauri::{AppHandle, Emitter, Manager, Runtime, State, Theme, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

mod about;
mod settings;
mod updater;

use settings::Settings;

/// Attaches the command line to the console it was started from. Release builds on Windows are
/// GUI apps and have none of their own; elsewhere there is nothing to do.
pub fn attach_console() {
    #[cfg(windows)]
    // SAFETY: a plain Win32 call; it fails harmlessly when there is no parent console.
    unsafe {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// What the commands share.
#[derive(Default)]
pub struct AppState {
    settings: Mutex<Settings>,
    /// Set while a scan runs; setting it to true stops the scan.
    cancel: Mutex<Option<Arc<AtomicBool>>>,
    /// The last report, for the export and to check the paths the window asks to open.
    report: Mutex<Option<Arc<Report>>>,
    /// The files of the last export.
    files: Mutex<Option<Files>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl AppState {
    pub fn settings(&self) -> Settings {
        lock(&self.settings).clone()
    }

    pub fn is_scanning(&self) -> bool {
        lock(&self.cancel).is_some()
    }
}

type Result<T> = std::result::Result<T, String>;

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings()
}

/// Saves the settings and applies the theme to the title bar.
#[tauri::command]
fn set_settings<R: Runtime>(
    window: WebviewWindow<R>,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings> {
    let settings = settings.checked();
    settings.save().map_err(|e| e.to_string())?;
    apply_theme(&window, &settings.theme);
    *lock(&state.settings) = settings.clone();
    Ok(settings)
}

/// The title bar in the chosen theme, and the background behind the page in its colour, so that
/// a dark window does not flash white while the page loads. Keep the colours in step with `--bg`
/// in src/styles.css.
fn apply_theme<R: Runtime>(window: &WebviewWindow<R>, theme: &str) {
    let forced = match theme {
        "light" => Some(Theme::Light),
        "dark" => Some(Theme::Dark),
        _ => None,
    };
    let _ = window.set_theme(forced);
    let dark = forced.or_else(|| window.theme().ok()) == Some(Theme::Dark);
    let bg = if dark { Color(0x14, 0x16, 0x19, 0xff) } else { Color(0xf4, 0xf5, 0xf7, 0xff) };
    let _ = window.set_background_color(Some(bg));
}

/// The phase of a running scan, for the window.
#[derive(Clone, Serialize)]
struct ScanProgress {
    phase: String,
    done: usize,
    total: usize,
}

/// Runs a scan with the options in the settings and returns its report; `Err("cancelled")` when
/// the window stopped it.
#[tauri::command]
async fn start_scan(app: AppHandle, state: State<'_, AppState>) -> Result<Arc<Report>> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut running = lock(&state.cancel);
        if running.is_some() {
            return Err("a scan is already running".into());
        }
        *running = Some(cancel.clone());
    }
    let s = state.settings();
    let opt = Options { days: s.days, min_size: s.min_mb * 1024 * 1024, all: s.all, ..Options::default() };
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        // The folders come by the hundred: the window gets a few updates a second.
        let last = Mutex::new((String::new(), Instant::now()));
        let progress = |phase: &str, done: usize, total: usize| {
            let mut last = lock(&last);
            let phase_changed = last.0 != phase;
            if phase_changed || done == total || last.1.elapsed() >= Duration::from_millis(80) {
                *last = (phase.to_string(), Instant::now());
                let _ = handle.emit("scan-progress", ScanProgress { phase: phase.into(), done, total });
            }
        };
        scanner::run(opt, &progress, &cancel)
    })
    .await;
    *lock(&state.cancel) = None;
    let report = Arc::new(result.map_err(|e| e.to_string())?.map_err(|_| "cancelled".to_string())?);
    *lock(&state.report) = Some(report.clone());
    *lock(&state.files) = None;
    Ok(report)
}

#[tauri::command]
fn cancel_scan(state: State<'_, AppState>) {
    if let Some(cancel) = lock(&state.cancel).as_ref() {
        cancel.store(true, Ordering::Relaxed);
    }
}

/// Writes the HTML and CSV files of the last scan in the report folder of the settings, and
/// opens the HTML page when the settings say so.
#[tauri::command]
async fn export_report(app: AppHandle, state: State<'_, AppState>) -> Result<Files> {
    let report = lock(&state.report).clone().ok_or("no scan yet")?;
    let s = state.settings();
    let parent = s.report_dir.clone().unwrap_or_else(report::default_dir);
    let files = report::write(&report, &parent, husk_core::VERSION).map_err(|e| format!("{parent}: {e}"))?;
    *lock(&state.files) = Some(files.clone());
    if s.open_report {
        let _ = app.opener().open_path(&files.html, None::<&str>);
    }
    Ok(files)
}

/// Whether the window may open or show a path: one found by the last scan, one of the exported
/// files, or the configuration folder.
fn known_path(state: &AppState, path: &str) -> bool {
    let key = pathutil::key(path);
    let same = |p: &str| pathutil::key(p) == key;
    let in_report = lock(&state.report).as_ref().is_some_and(|r| {
        r.results.iter().any(|f| same(&f.path) || same(&pathutil::dir(&f.path)))
            || r.env_issues.iter().any(|i| !i.expanded.is_empty() && same(&i.expanded))
    });
    let in_files = lock(&state.files).as_ref().is_some_and(|f| {
        [&f.dir, &f.html, &f.csv, &f.programs, &f.env, &f.suggestions]
            .iter()
            .any(|p| !p.is_empty() && same(p))
    });
    in_report || in_files || dictionary::config_dir().is_some_and(|d| same(&d))
}

/// Opens a file or a folder with the app the system uses for it.
#[tauri::command]
fn open_path(app: AppHandle, state: State<'_, AppState>, path: String) -> Result<()> {
    if !known_path(&state, &path) {
        return Err(format!("not a path of the report: {path}"));
    }
    app.opener().open_path(&path, None::<&str>).map_err(|e| e.to_string())
}

/// Shows a file or folder selected in its parent folder. A file pattern (`jcef_*.log`) opens the
/// folder of the files.
#[tauri::command]
fn reveal_path(app: AppHandle, state: State<'_, AppState>, path: String) -> Result<()> {
    if !known_path(&state, &path) {
        return Err(format!("not a path of the report: {path}"));
    }
    if path.contains(['*', '?', '[']) {
        let dir = pathutil::dir(&path);
        return app.opener().open_path(&dir, None::<&str>).map_err(|e| e.to_string());
    }
    if !std::path::Path::new(&path).exists() {
        return Err(format!("{path} no longer exists"));
    }
    app.opener().reveal_item_in_dir(&path).map_err(|e| e.to_string())
}

/// Opens the configuration folder of Husk, where `apps.user.toml` and `ignore.txt` go; it is
/// created when missing.
#[tauri::command]
fn open_config_dir(app: AppHandle) -> Result<String> {
    let dir = dictionary::config_dir().ok_or("no configuration folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{dir}: {e}"))?;
    app.opener().open_path(&dir, None::<&str>).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// The configuration folder of Husk, and the default report folder.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Folders {
    config: Option<String>,
    default_reports: String,
}

#[tauri::command]
fn folders() -> Folders {
    Folders { config: dictionary::config_dir(), default_reports: report::default_dir() }
}

/// Asks for a folder; `None` when the user closes the dialog.
#[tauri::command]
async fn pick_folder(app: AppHandle, title: String, start: Option<String>) -> Result<Option<String>> {
    let mut dialog = app.dialog().file().set_title(title);
    if let Some(start) = start.filter(|p| std::path::Path::new(p).is_dir()) {
        dialog = dialog.set_directory(start);
    }
    Ok(dialog.blocking_pick_folder().and_then(|p| p.into_path().ok()).map(|p| p.display().to_string()))
}

pub fn run() {
    tauri::Builder::default()
        // Must be registered first: a second launch only brings the window forward.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let state = AppState { settings: Mutex::new(Settings::load()), ..Default::default() };
            if let Some(window) = app.get_webview_window("main") {
                apply_theme(&window, &state.settings().theme);
            }
            app.manage(state);
            updater::start(app.handle());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            set_settings,
            start_scan,
            cancel_scan,
            export_report,
            open_path,
            reveal_path,
            open_config_dir,
            folders,
            pick_folder,
            about::about_info,
            about::open_repository,
            about::open_licenses,
            updater::check_update,
            updater::install_update,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Husk");
}
