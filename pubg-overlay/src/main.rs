// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Mutex;
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, Wry,
};

const REPO: &str = "Pol4rFuchs/PUBG-DSO-Desktop-Stats-Overlay";
const PUBG_API: &str = "https://api.pubg.com";
const KEYRING_SERVICE: &str = "pubg-overlay";
const KEYRING_USER: &str = "config";

const NORMAL_SIZE: (f64, f64) = (420.0, 560.0);
const OVERLAY_SIZE: (f64, f64) = (240.0, 110.0);

struct AppState {
    overlay: Mutex<bool>,
    overlay_item: Mutex<Option<CheckMenuItem<Wry>>>,
    http: reqwest::Client,
}

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("main")
}

fn show_main(app: &AppHandle) {
    if let Some(w) = main_window(app) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

// ── Overlay mode ────────────────────────────────────────────────

fn set_overlay_mode(app: &AppHandle, enable: bool) {
    let state = app.state::<AppState>();
    *state.overlay.lock().unwrap() = enable;
    if let Some(item) = state.overlay_item.lock().unwrap().as_ref() {
        let _ = item.set_checked(enable);
    }

    let Some(win) = main_window(app) else { return };

    if enable {
        let _ = win.set_resizable(false);
        let _ = win.set_min_size(None::<LogicalSize<f64>>);
        let _ = win.set_size(LogicalSize::new(OVERLAY_SIZE.0, OVERLAY_SIZE.1));
        if let Ok(Some(mon)) = win.primary_monitor() {
            let scale = mon.scale_factor();
            let area = mon.work_area();
            let pos = area.position.to_logical::<f64>(scale);
            let size = area.size.to_logical::<f64>(scale);
            let _ = win.set_position(LogicalPosition::new(
                pos.x + size.width - OVERLAY_SIZE.0 - 20.0,
                pos.y + size.height - OVERLAY_SIZE.1 - 20.0,
            ));
        }
        let _ = win.set_always_on_top(true);
        let _ = win.set_skip_taskbar(true);
        let _ = win.emit("set-mode", "overlay");
        let _ = win.show();
    } else {
        let _ = win.set_always_on_top(false);
        let _ = win.set_size(LogicalSize::new(NORMAL_SIZE.0, NORMAL_SIZE.1));
        let _ = win.set_min_size(Some(LogicalSize::new(360.0, 480.0)));
        let _ = win.set_resizable(true);
        let _ = win.set_skip_taskbar(false);
        let _ = win.center();
        let _ = win.emit("set-mode", "normal");
    }
}

// ── Commands (called from the UI via invoke) ────────────────────

#[tauri::command]
fn toggle_overlay(app: AppHandle) {
    let current = *app.state::<AppState>().overlay.lock().unwrap();
    set_overlay_mode(&app, !current);
}

#[tauri::command]
fn minimize_window(window: WebviewWindow) {
    let _ = window.minimize();
}

#[tauri::command]
fn close_window(window: WebviewWindow) {
    // Keep running in the tray.
    let _ = window.hide();
}

/// Opens a URL in the OS default browser. Only https:// is allowed,
/// nothing is ever loaded inside the app window.
#[tauri::command]
fn open_external(url: String) {
    open_external_if_safe(&url);
}

fn open_external_if_safe(raw: &str) {
    if let Ok(parsed) = url::Url::parse(raw) {
        if parsed.scheme() == "https" {
            let _ = open::that_detached(parsed.as_str());
        }
    }
}

// Config is stored as JSON in the OS credential store
// (Windows Credential Manager / macOS Keychain / Secret Service),
// never in plain files or webview localStorage.

fn keyring_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|e| e.to_string())
}

#[tauri::command]
fn load_config() -> Value {
    keyring_entry()
        .and_then(|e| e.get_password().map_err(|e| e.to_string()))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| Value::Object(Default::default()))
}

#[tauri::command]
fn save_config(cfg: Value) -> bool {
    let result =
        keyring_entry().and_then(|e| e.set_password(&cfg.to_string()).map_err(|e| e.to_string()));
    if let Err(err) = &result {
        eprintln!("Failed to persist config: {err}");
    }
    result.is_ok()
}

/// Proxies a GET request to the PUBG API. The path must be a relative API
/// path (e.g. `/shards/steam/players?...`) so the backend can never be used
/// to reach any other host.
#[tauri::command]
async fn api_get(
    state: tauri::State<'_, AppState>,
    api_key: String,
    path: String,
) -> Result<Value, String> {
    if !path.starts_with('/') || path.starts_with("//") || path.contains('@') {
        return Err("invalid API path".into());
    }
    let url = format!("{PUBG_API}{path}");
    let res = state
        .http
        .get(&url)
        .bearer_auth(api_key.trim())
        .header("Accept", "application/vnd.api+json")
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;

    let status = res.status();
    if !status.is_success() {
        let body = res.text().await.unwrap_or_default();
        let snippet: String = body.chars().take(80).collect();
        return Err(if snippet.is_empty() {
            format!("HTTP {}", status.as_u16())
        } else {
            format!("HTTP {}: {snippet}", status.as_u16())
        });
    }
    res.json::<Value>().await.map_err(|e| e.to_string())
}

// ── Update check (latest GitHub Release, no auto-install) ───────

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
}

async fn check_for_updates(app: AppHandle) {
    let client = app.state::<AppState>().http.clone();
    let res = client
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .header("User-Agent", "pubg-overlay-update-check")
        .header("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(5))
        .send()
        .await;
    let Ok(res) = res else { return };
    if !res.status().is_success() {
        return;
    }
    let Ok(rel) = res.json::<Release>().await else {
        return;
    };
    let current = app.package_info().version.to_string();
    if is_newer_version(rel.tag_name.trim_start_matches('v'), &current) {
        // Give the UI a moment to register its listener.
        tokio::time::sleep(Duration::from_secs(2)).await;
        let _ = app.emit(
            "update-available",
            serde_json::json!({ "version": rel.tag_name, "url": rel.html_url }),
        );
    }
}

fn is_newer_version(remote: &str, current: &str) -> bool {
    let parse = |s: &str| -> Vec<u64> { s.split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    let (r, c) = (parse(remote), parse(current));
    for i in 0..r.len().max(c.len()) {
        let (rv, cv) = (
            r.get(i).copied().unwrap_or(0),
            c.get(i).copied().unwrap_or(0),
        );
        if rv != cv {
            return rv > cv;
        }
    }
    false
}

// ── Window ──────────────────────────────────────────────────────

fn create_main_window(app: &AppHandle) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("PUBG Overlay")
        .inner_size(NORMAL_SIZE.0, NORMAL_SIZE.1)
        .min_inner_size(360.0, 480.0)
        .decorations(false)
        .resizable(true)
        .center()
        .background_color(tauri::window::Color(0x08, 0x09, 0x0B, 0xFF))
        // Never navigate away from the bundled UI; external https links go
        // to the OS browser instead.
        .on_navigation(|url| {
            let local = matches!(url.scheme(), "tauri")
                || matches!(url.host_str(), Some("tauri.localhost") | Some("localhost"));
            if !local {
                open_external_if_safe(url.as_str());
            }
            local
        })
        .build()?;
    Ok(())
}

// ── Tray ────────────────────────────────────────────────────────

fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let open_i = MenuItem::with_id(app, "open", "Öffnen", true, None::<&str>)?;
    let overlay_i = CheckMenuItem::with_id(
        app,
        "overlay",
        "Overlay-Modus (immer im Vordergrund)",
        true,
        false,
        None::<&str>,
    )?;
    let quit_i = MenuItem::with_id(app, "quit", "Beenden", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &open_i,
            &PredefinedMenuItem::separator(app)?,
            &overlay_i,
            &PredefinedMenuItem::separator(app)?,
            &quit_i,
        ],
    )?;
    *app.state::<AppState>().overlay_item.lock().unwrap() = Some(overlay_i);

    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))?;

    TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .tooltip("PUBG Overlay")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main(app),
            "overlay" => {
                let current = *app.state::<AppState>().overlay.lock().unwrap();
                set_overlay_mode(app, !current);
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| match event {
            TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            }
            | TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } => show_main(tray.app_handle()),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

fn main() {
    let http = reqwest::Client::builder()
        .user_agent(concat!("pubg-overlay/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(20))
        .build()
        .expect("failed to build HTTP client");

    tauri::Builder::default()
        // Prevent a second instance; focus the existing window instead.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .manage(AppState {
            overlay: Mutex::new(false),
            overlay_item: Mutex::new(None),
            http,
        })
        .setup(|app| {
            create_main_window(app.handle())?;
            create_tray(app.handle())?;
            tauri::async_runtime::spawn(check_for_updates(app.handle().clone()));
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window only hides it; the app stays in the tray.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            toggle_overlay,
            minimize_window,
            close_window,
            open_external,
            load_config,
            save_config,
            api_get,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PUBG Overlay");
}

#[cfg(test)]
mod tests {
    use super::is_newer_version;

    #[test]
    fn version_compare() {
        assert!(is_newer_version("2.0.1", "2.0.0"));
        assert!(is_newer_version("2.1", "2.0.9"));
        assert!(!is_newer_version("2.0.0", "2.0.0"));
        assert!(!is_newer_version("1.9.9", "2.0.0"));
    }
}
