//! PrivaClean desktop app: a thin command layer between the web UI and `privaclean-core`.
//!
//! * Output locations are decided here, never sent by the UI: next to the original, a folder
//!   the user picked in a native dialog opened by Rust, or the original itself (the UI confirms).
//! * File work runs on blocking threads; one clean batch at a time, cancellable between files.
//! * No network access.

#[cfg(unix)]
pub mod cli;
mod files;
mod platform;
mod settings;

use files::{CleanView, Expanded, ScanView};
use serde::Serialize;
use settings::{Output, Settings, Theme};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

struct AppState {
    config_dir: Option<PathBuf>,
    settings: Mutex<Settings>,
    busy: AtomicBool,
    cancel: Arc<AtomicBool>,
    launch_paths: Mutex<Vec<PathBuf>>,
    /// Folder picked for `Output::Folder` this session.
    out_folder: Mutex<Option<PathBuf>>,
    /// Desktop light/dark preference (Linux: XDG portal; `None` = unknown).
    system_dark: Mutex<Option<bool>>,
}

#[derive(Debug, Serialize)]
struct CmdError {
    code: String,
    detail: String,
}

fn err(code: &str, detail: impl Into<String>) -> CmdError {
    CmdError { code: code.into(), detail: detail.into() }
}

type CmdResult<T> = Result<T, CmdError>;

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| err("internal", e.to_string()))
}

#[derive(Serialize)]
struct AppInfo {
    version: &'static str,
    environment: platform::Environment,
    system_dark: Option<bool>,
}

#[tauri::command]
fn app_info(state: State<'_, AppState>) -> AppInfo {
    AppInfo {
        version: env!("CARGO_PKG_VERSION"),
        environment: platform::environment(|k| std::env::var(k).ok()),
        system_dark: *state.system_dark.lock().unwrap(),
    }
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: Settings) -> CmdResult<Settings> {
    let s = settings.sanitized();
    // Memory first: the window and the clean must agree even when the file can't be written.
    *state.settings.lock().unwrap() = s.clone();
    apply_theme(&app, s.theme);
    if let Some(dir) = &state.config_dir {
        s.save(dir).map_err(|e| err("io", e))?;
    }
    Ok(s)
}

/// Theme for the native window. "System" is resolved explicitly on Linux, where passing `None`
/// would make tao force a light GTK scheme on dark desktops.
fn apply_theme(app: &AppHandle, theme: Theme) {
    let Some(w) = app.get_webview_window("main") else { return };
    let system = *app.state::<AppState>().system_dark.lock().unwrap();
    let dark = match theme {
        Theme::Light => Some(false),
        Theme::Dark => Some(true),
        Theme::System if cfg!(target_os = "linux") => system,
        Theme::System => None,
    };
    let _ = w.set_theme(dark.map(|d| if d { tauri::Theme::Dark } else { tauri::Theme::Light }));
}

/// Files passed on the command line (file manager "Open with" / right-click menu).
#[tauri::command]
async fn take_launch_paths(state: State<'_, AppState>) -> CmdResult<Expanded> {
    let paths = std::mem::take(&mut *state.launch_paths.lock().unwrap());
    blocking(move || files::expand(&paths, files::LIMIT)).await
}

/// Files dropped onto the window.
#[tauri::command]
async fn add_paths(paths: Vec<PathBuf>) -> CmdResult<Expanded> {
    blocking(move || files::expand(&paths, files::LIMIT)).await
}

#[tauri::command]
async fn pick_inputs(app: AppHandle, folders: bool) -> CmdResult<Expanded> {
    blocking(move || {
        let d = app.dialog().file();
        let picked = if folders { d.blocking_pick_folders() } else { d.blocking_pick_files() };
        let paths: Vec<PathBuf> = picked.unwrap_or_default().into_iter().filter_map(|p| p.into_path().ok()).collect();
        files::expand(&paths, files::LIMIT)
    })
    .await
}

#[tauri::command]
async fn scan_file(path: PathBuf) -> CmdResult<ScanView> {
    blocking(move || files::scan_one(&path)).await
}

/// Ask for the output folder (`Output::Folder`). The choice stays in Rust.
#[tauri::command]
async fn pick_output_folder(app: AppHandle) -> CmdResult<Option<PathBuf>> {
    blocking(move || {
        let picked = app.dialog().file().blocking_pick_folder().and_then(|p| p.into_path().ok());
        if let Some(p) = &picked {
            *app.state::<AppState>().out_folder.lock().unwrap() = Some(p.clone());
        }
        picked
    })
    .await
}

#[derive(Serialize, Clone)]
struct CleanProgress {
    index: usize,
    path: PathBuf,
    result: CleanView,
}

#[derive(Serialize)]
struct CleanSummary {
    cleaned: usize,
    /// Written, but the rescan still found something.
    partial: usize,
    failed: usize,
    cancelled: bool,
}

/// Clean `paths` one by one with the saved output setting; emits `clean-progress` per file.
#[tauri::command]
/// `output` is the choice the window showed (and confirmed, for overwrite); it wins over saved settings.
async fn clean_files(app: AppHandle, paths: Vec<PathBuf>, output: Output) -> CmdResult<CleanSummary> {
    let st = app.state::<AppState>();
    if st.busy.swap(true, Ordering::SeqCst) {
        return Err(err("busy", "another clean is running"));
    }
    st.cancel.store(false, Ordering::SeqCst);
    let folder = st.out_folder.lock().unwrap().clone();
    let app2 = app.clone();
    let summary = blocking(move || {
        let st = app2.state::<AppState>();
        let mut s = CleanSummary { cleaned: 0, partial: 0, failed: 0, cancelled: false };
        for (index, path) in paths.into_iter().enumerate() {
            if st.cancel.load(Ordering::SeqCst) {
                s.cancelled = true;
                break;
            }
            let result = files::clean_one(&path, output, folder.as_deref());
            match (&result.error, result.after.is_empty()) {
                (Some(_), _) => s.failed += 1,
                (None, true) => s.cleaned += 1,
                (None, false) => s.partial += 1,
            }
            let _ = app2.emit("clean-progress", CleanProgress { index, path, result });
        }
        s
    })
    .await;
    st.busy.store(false, Ordering::SeqCst);
    summary
}

#[tauri::command]
fn cancel(state: State<'_, AppState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

/// Show a cleaned file in the file manager.
#[tauri::command]
fn reveal(app: AppHandle, path: PathBuf) -> CmdResult<()> {
    app.opener().reveal_item_in_dir(&path).map_err(|e| err("io", e.to_string()))
}

pub fn run() {
    platform::apply_linux_webview_workarounds();

    let config_dir = platform::config_dir(platform::Os::current(), |k| std::env::var(k).ok());
    let settings = config_dir.as_deref().map(Settings::load).unwrap_or_default();
    let cwd = std::env::current_dir().ok();
    let launch = platform::launch_paths(std::env::args(), cwd.as_deref());
    #[cfg(target_os = "linux")]
    let system_dark = platform::appearance::prefers_dark();
    #[cfg(not(target_os = "linux"))]
    let system_dark = None;

    tauri::Builder::default()
        // Must be first: a second launch (another right-click) forwards its files to this window.
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            let paths = platform::launch_paths(args, Some(Path::new(&cwd)));
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
            // Queued, not sent: Explorer starts one process per file, often before the page listens.
            // The window takes the queue on this signal and once more after it starts listening.
            if !paths.is_empty() {
                app.state::<AppState>().launch_paths.lock().unwrap().extend(paths);
                let _ = app.emit("open-paths", ());
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState {
            config_dir,
            settings: Mutex::new(settings.clone()),
            busy: AtomicBool::new(false),
            cancel: Arc::new(AtomicBool::new(false)),
            launch_paths: Mutex::new(launch),
            out_folder: Mutex::new(None),
            system_dark: Mutex::new(system_dark),
        })
        .setup(move |app| {
            apply_theme(app.handle(), settings.theme);
            #[cfg(target_os = "linux")]
            {
                let handle = app.handle().clone();
                platform::appearance::watch(move |dark| {
                    let st = handle.state::<AppState>();
                    *st.system_dark.lock().unwrap() = dark;
                    let theme = st.settings.lock().unwrap().theme;
                    apply_theme(&handle, theme);
                    let _ = handle.emit("system-theme", dark);
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            get_settings,
            save_settings,
            take_launch_paths,
            add_paths,
            pick_inputs,
            scan_file,
            pick_output_folder,
            clean_files,
            cancel,
            reveal,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PrivaClean");
}
