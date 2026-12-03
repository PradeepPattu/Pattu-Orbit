pub mod browser;
pub mod db;
pub mod error;
pub mod files;
pub mod models;
pub mod shortcuts;
pub mod win_native;
pub mod window_manager;

use crate::db::OrbitDb;
use crate::error::{app_data_root, OrbitError, OrbitLogger, OrbitResult};
use crate::models::{
    AppSettings, AppStateSnapshot, CreateWindowRequest, DirectoryListing, FileDropMode, FileEntry,
    FloatingWindowState, FullscreenMode, IngestDropResult, MonitorInfo, SavedLayout,
    ShortcutConfig, SnapPreset, SystemStats, TextPreviewResult, UpdateWindowContentPatch,
    Workspace,
};
use crate::window_manager::OrbitState;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, DragDropEvent, Emitter, Manager, State, WindowEvent,
};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_global_shortcut::{Shortcut, ShortcutState};
use tauri_plugin_opener::OpenerExt;

fn show_and_focus_hub(app: &AppHandle) {
    if let Some(hub) = app.get_webview_window("main") {
        let _ = hub.show();
        let _ = hub.unminimize();
        let _ = hub.set_focus();
    }
}

fn hide_hub(app: &AppHandle) {
    if let Some(hub) = app.get_webview_window("main") {
        let _ = hub.hide();
    }
}

fn toggle_hub(app: &AppHandle) {
    if let Some(hub) = app.get_webview_window("main") {
        if hub.is_visible().unwrap_or(false) && !hub.is_minimized().unwrap_or(false) {
            let _ = hub.hide();
        } else {
            show_and_focus_hub(app);
        }
    }
}

#[tauri::command]
fn get_app_state_snapshot(state: State<'_, OrbitState>) -> OrbitResult<AppStateSnapshot> {
    state.get_snapshot()
}

#[tauri::command]
fn hide_main_hub(app: AppHandle) {
    hide_hub(&app);
}

#[tauri::command]
fn show_main_hub(app: AppHandle) {
    show_and_focus_hub(&app);
}

#[tauri::command]
async fn create_floating_window(
    app: AppHandle,
    state: State<'_, OrbitState>,
    req: CreateWindowRequest,
) -> OrbitResult<FloatingWindowState> {
    state.create_floating_window(&app, req)
}

#[tauri::command]
fn get_floating_window(
    state: State<'_, OrbitState>,
    id: String,
) -> OrbitResult<FloatingWindowState> {
    state.get_window(&id)
}

#[tauri::command]
fn list_floating_windows(
    state: State<'_, OrbitState>,
    workspace_id: Option<String>,
) -> OrbitResult<Vec<FloatingWindowState>> {
    state.db.list_windows(workspace_id.as_deref())
}

#[tauri::command]
async fn focus_floating_window(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
) -> OrbitResult<()> {
    state.focus_window(&app, &id)
}

#[tauri::command]
async fn close_floating_window(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
) -> OrbitResult<()> {
    state.cleanup_closed_window(&app, &id)
}

#[tauri::command]
async fn duplicate_floating_window(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
) -> OrbitResult<FloatingWindowState> {
    state.duplicate_window(&app, &id)
}

#[tauri::command]
fn set_window_pin(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
    pinned: bool,
) -> OrbitResult<FloatingWindowState> {
    state.set_pin(&app, &id, pinned)
}

#[tauri::command]
fn set_window_lock(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
    locked: bool,
) -> OrbitResult<FloatingWindowState> {
    state.set_lock(&app, &id, locked)
}

#[tauri::command]
fn set_window_opacity(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
    opacity: f64,
) -> OrbitResult<FloatingWindowState> {
    state.set_opacity(&app, &id, opacity)
}

#[tauri::command]
async fn set_window_minimized(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
    minimized: bool,
) -> OrbitResult<FloatingWindowState> {
    state.set_minimized(&app, &id, minimized)
}

#[tauri::command]
fn set_window_fullscreen(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
    mode: FullscreenMode,
) -> OrbitResult<FloatingWindowState> {
    state.set_fullscreen(&app, &id, mode)
}

#[tauri::command]
fn exit_all_fullscreen(app: AppHandle, state: State<'_, OrbitState>) -> OrbitResult<()> {
    state.exit_all_fullscreen(&app)
}

#[tauri::command]
fn move_resize_window(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) -> OrbitResult<FloatingWindowState> {
    state.move_resize_window(&app, &id, x, y, width, height)
}

#[tauri::command]
fn snap_window(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
    preset: SnapPreset,
    monitor_name: Option<String>,
) -> OrbitResult<FloatingWindowState> {
    state.snap_window(&app, &id, preset, monitor_name.as_deref())
}

#[tauri::command]
fn arrange_all_grid(
    app: AppHandle,
    state: State<'_, OrbitState>,
    workspace_id: String,
    monitor_name: Option<String>,
) -> OrbitResult<Vec<FloatingWindowState>> {
    state.arrange_all_grid(&app, &workspace_id, monitor_name.as_deref())
}

#[tauri::command]
fn move_window_to_monitor(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
    monitor_name: String,
) -> OrbitResult<FloatingWindowState> {
    state.move_window_to_monitor(&app, &id, &monitor_name)
}

#[tauri::command]
async fn update_window_content(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
    patch: UpdateWindowContentPatch,
) -> OrbitResult<FloatingWindowState> {
    state.update_window_content(&app, &id, patch)
}

#[tauri::command]
async fn browser_navigate(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
    url: String,
) -> OrbitResult<FloatingWindowState> {
    state.browser_navigate(&app, &id, &url)
}

#[tauri::command]
fn browser_back(app: AppHandle, id: String) -> OrbitResult<()> {
    browser::browser_history_action(&app, &id, "back")
}

#[tauri::command]
fn browser_forward(app: AppHandle, id: String) -> OrbitResult<()> {
    browser::browser_history_action(&app, &id, "forward")
}

#[tauri::command]
fn browser_refresh(app: AppHandle, id: String) -> OrbitResult<()> {
    browser::browser_history_action(&app, &id, "refresh")
}

#[tauri::command]
fn browser_toggle_youtube_mode(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
) -> OrbitResult<FloatingWindowState> {
    state.browser_toggle_youtube_mode(&app, &id)
}

#[tauri::command]
fn set_browser_overlay_visible(app: AppHandle, id: String, visible: bool) {
    // When React chrome displays a modal/menu overlay, hide the child WebView2 temporarily so controls are never clipped.
    browser::set_browser_child_visible(&app, &id, !visible);
}

#[tauri::command]
fn open_external_url(app: AppHandle, url: String) -> OrbitResult<()> {
    let parsed = browser::validate_http_url(&url)?;
    app.opener()
        .open_url(parsed.as_str(), None::<&str>)
        .map_err(|e| OrbitError::Browser(format!("Could not open system browser: {e}")))
}

#[tauri::command]
async fn ingest_dropped_paths(
    app: AppHandle,
    state: State<'_, OrbitState>,
    paths: Vec<String>,
    mode: FileDropMode,
    target_window_id: Option<String>,
) -> OrbitResult<IngestDropResult> {
    state.ingest_dropped_paths(&app, paths, &mode, target_window_id)
}

#[tauri::command]
fn parse_dot_url_file(path: String) -> Option<String> {
    files::parse_dot_url_file(&PathBuf::from(path))
}

#[tauri::command]
fn list_directory(
    app: AppHandle,
    state: State<'_, OrbitState>,
    path: String,
) -> OrbitResult<DirectoryListing> {
    state.allow_file_scope(&app, &path);
    files::list_directory(&path)
}

#[tauri::command]
fn get_file_details(
    app: AppHandle,
    state: State<'_, OrbitState>,
    path: String,
) -> OrbitResult<FileEntry> {
    state.allow_file_scope(&app, &path);
    files::entry_from_path(&PathBuf::from(path))
}

#[tauri::command]
fn read_text_preview(path: String) -> OrbitResult<TextPreviewResult> {
    files::read_text_preview(&path)
}

#[tauri::command]
fn rename_fs_entry(
    app: AppHandle,
    state: State<'_, OrbitState>,
    path: String,
    new_name: String,
) -> OrbitResult<FileEntry> {
    let updated = files::rename_fs_entry(&path, &new_name)?;
    state.allow_file_scope(&app, &updated.path);
    Ok(updated)
}

#[tauri::command]
fn open_path_with_os(path: String) -> OrbitResult<()> {
    files::open_path_with_os(&path)
}

#[tauri::command]
fn reveal_in_explorer(path: String) -> OrbitResult<()> {
    files::reveal_in_explorer(&path)
}

#[tauri::command]
fn allow_preview_path(
    app: AppHandle,
    state: State<'_, OrbitState>,
    path: String,
) -> OrbitResult<String> {
    let p = PathBuf::from(path.trim());
    if !p.exists() {
        return Err(OrbitError::NotFound(format!(
            "File not found: {}",
            p.display()
        )));
    }
    state.allow_file_scope(&app, &path);
    Ok(p.to_string_lossy().to_string())
}

#[tauri::command]
fn create_workspace(
    app: AppHandle,
    state: State<'_, OrbitState>,
    name: String,
    description: String,
    group_label: Option<String>,
) -> OrbitResult<Workspace> {
    let ws = state
        .db
        .create_workspace(&name, &description, group_label.as_deref())?;
    state.emit_state_changed(&app);
    Ok(ws)
}

#[tauri::command]
async fn switch_workspace(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
) -> OrbitResult<Workspace> {
    state.switch_workspace(&app, &id)
}

#[tauri::command]
fn rename_workspace(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
    name: String,
    group_label: Option<String>,
) -> OrbitResult<Workspace> {
    let ws = state
        .db
        .rename_workspace(&id, &name, group_label.as_deref())?;
    state.emit_state_changed(&app);
    Ok(ws)
}

#[tauri::command]
async fn delete_workspace(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
) -> OrbitResult<()> {
    let current_active = state
        .inner
        .lock()
        .map(|g| g.active_workspace_id.clone())
        .unwrap_or_default();
    state.db.delete_workspace(&id)?;
    if current_active == id {
        let next = state.db.get_active_workspace()?;
        state.switch_workspace(&app, &next.id)?;
    } else {
        state.emit_state_changed(&app);
    }
    Ok(())
}

#[tauri::command]
fn save_workspace_layout(
    app: AppHandle,
    state: State<'_, OrbitState>,
    workspace_id: String,
    name: String,
) -> OrbitResult<SavedLayout> {
    let layout = state.save_workspace_layout(&workspace_id, &name)?;
    state.emit_state_changed(&app);
    Ok(layout)
}

#[tauri::command]
async fn restore_workspace_layout(
    app: AppHandle,
    state: State<'_, OrbitState>,
    layout_id: String,
) -> OrbitResult<Vec<FloatingWindowState>> {
    state.restore_workspace_layout(&app, &layout_id)
}

#[tauri::command]
fn delete_saved_layout(
    app: AppHandle,
    state: State<'_, OrbitState>,
    layout_id: String,
) -> OrbitResult<()> {
    state.db.delete_layout(&layout_id)?;
    state.emit_state_changed(&app);
    Ok(())
}

#[tauri::command]
fn list_monitors() -> Vec<MonitorInfo> {
    win_native::enumerate_monitors()
}

#[tauri::command]
fn get_settings(state: State<'_, OrbitState>) -> OrbitResult<AppSettings> {
    state.db.get_settings()
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    state: State<'_, OrbitState>,
    settings: AppSettings,
) -> OrbitResult<AppSettings> {
    let mut normalized = settings;
    normalized.default_opacity = normalized.default_opacity.clamp(0.35, 1.0);
    normalized.default_window_width = normalized.default_window_width.clamp(320, 3840);
    normalized.default_window_height = normalized.default_window_height.clamp(220, 2160);
    if normalized.managed_storage_dir.trim().is_empty() {
        normalized.managed_storage_dir = app_data_root()
            .join("ManagedStorage")
            .to_string_lossy()
            .to_string();
    }

    let _ = std::fs::create_dir_all(&normalized.managed_storage_dir);
    let saved = state.db.save_settings(&normalized)?;

    // Apply autostart preference cleanly
    let autostart = app.autolaunch();
    if saved.launch_at_startup {
        let _ = autostart.enable();
    } else {
        let _ = autostart.disable();
    }

    // Reapply performance mode / opacity across active floating windows
    let ids: Vec<(String, f64)> = state
        .inner
        .lock()
        .map(|g| {
            g.windows
                .values()
                .map(|w| (w.id.clone(), w.opacity))
                .collect()
        })
        .unwrap_or_default();
    for (id, op) in ids {
        if let Some(os_win) = app.get_window(&browser::os_window_label(&id)) {
            win_native::apply_window_opacity(&os_win, op, saved.performance_mode);
        }
    }

    state.sync_shortcuts(&app);
    state.emit_state_changed(&app);
    Ok(saved)
}

#[tauri::command]
fn list_shortcuts(state: State<'_, OrbitState>) -> OrbitResult<Vec<ShortcutConfig>> {
    let guard = state
        .inner
        .lock()
        .map_err(|_| OrbitError::Shortcut("State mutex poisoned".into()))?;
    Ok(guard.shortcuts.clone())
}

#[tauri::command]
fn update_shortcut(
    app: AppHandle,
    state: State<'_, OrbitState>,
    id: String,
    accelerator: String,
    enabled: bool,
) -> OrbitResult<Vec<ShortcutConfig>> {
    let norm = shortcuts::validate_accelerator(&accelerator)?;
    state.db.update_shortcut(&id, &norm, enabled)?;
    let list = state.sync_shortcuts(&app);
    state.emit_state_changed(&app);
    Ok(list)
}

#[tauri::command]
fn get_system_stats(state: State<'_, OrbitState>) -> OrbitResult<SystemStats> {
    state.collect_stats()
}

#[tauri::command]
fn get_logs_tail(state: State<'_, OrbitState>, lines: usize) -> Vec<String> {
    state.logger.tail(lines)
}

#[tauri::command]
fn open_logs_folder(state: State<'_, OrbitState>) -> OrbitResult<()> {
    if let Some(parent) = state.logger.log_path().parent() {
        files::open_path_with_os(&parent.to_string_lossy())?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let root = app_data_root();
    let logger = Arc::new(OrbitLogger::new(&root.join("logs")));
    let db = Arc::new(
        OrbitDb::open(&root, &logger).expect("Failed opening Pattu-Orbit SQLite database"),
    );
    let orbit_state = OrbitState::new(db, logger.clone()).expect("Failed initializing OrbitState");

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_and_focus_hub(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let state = app.state::<OrbitState>();
                    let matched_action = state.inner.lock().ok().and_then(|g| {
                        g.shortcuts
                            .iter()
                            .find(|s| {
                                s.enabled
                                    && shortcuts::normalize_accelerator(&s.accelerator)
                                        .parse::<Shortcut>()
                                        .map(|parsed| {
                                            parsed.id() == shortcut.id() || parsed == *shortcut
                                        })
                                        .unwrap_or(false)
                            })
                            .map(|s| s.action.clone())
                    });

                    match matched_action.as_deref() {
                        Some("toggle_hub") => toggle_hub(app),
                        Some("add_window") => {
                            show_and_focus_hub(app);
                            let _ = app.emit("orbit://open-add-window", ());
                        }
                        Some("toggle_pin_focused") => {
                            let _ = state.toggle_pin_focused(app);
                        }
                        Some("exit_fullscreen") => {
                            let _ = state.exit_all_fullscreen(app);
                        }
                        _ => {}
                    }
                })
                .build(),
        )
        .manage(orbit_state)
        .setup(|app| {
            let app_handle = app.handle().clone();
            let state = app.state::<OrbitState>();

            // Build Windows system tray menu
            let show_item = MenuItem::with_id(
                app,
                "tray_toggle_hub",
                "Show / Hide Workspace",
                true,
                None::<&str>,
            )?;
            let add_item = MenuItem::with_id(
                app,
                "tray_add_dropzone",
                "New Drop Zone",
                true,
                None::<&str>,
            )?;
            let exit_fs_item =
                MenuItem::with_id(app, "tray_exit_fs", "Exit Fullscreen", true, None::<&str>)?;
            let quit_item =
                MenuItem::with_id(app, "tray_quit", "Quit Pattu-Orbit", true, None::<&str>)?;
            let tray_menu =
                Menu::with_items(app, &[&show_item, &add_item, &exit_fs_item, &quit_item])?;

            if let Some(icon) = app.default_window_icon().cloned() {
                TrayIconBuilder::with_id("pattu-orbit-tray")
                    .icon(icon)
                    .menu(&tray_menu)
                    .tooltip("Pattu-Orbit — Everything floating, everything yours")
                    .on_menu_event(|app, event| {
                        let st = app.state::<OrbitState>();
                        match event.id.as_ref() {
                            "tray_toggle_hub" => toggle_hub(app),
                            "tray_add_dropzone" => {
                                let app_clone = app.clone();
                                tauri::async_runtime::spawn(async move {
                                    let st = app_clone.state::<OrbitState>();
                                    let _ = st.create_floating_window(
                                        &app_clone,
                                        CreateWindowRequest {
                                            workspace_id: None,
                                            kind: crate::models::WindowContentKind::DropZone,
                                            title: None,
                                            url: None,
                                            file_path: None,
                                            managed_record_id: None,
                                            text_content: None,
                                            monitor_name: None,
                                            x: None,
                                            y: None,
                                            width: None,
                                            height: None,
                                            pinned: None,
                                            opacity: None,
                                        },
                                    );
                                });
                            }
                            "tray_exit_fs" => {
                                let _ = st.exit_all_fullscreen(app);
                            }
                            "tray_quit" => {
                                if let Ok(mut g) = st.inner.lock() {
                                    g.shutting_down = true;
                                }
                                app.exit(0);
                            }
                            _ => {}
                        }
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            toggle_hub(tray.app_handle());
                        }
                    })
                    .build(app)?;
            }

            // Wire Main Hub window close-to-tray + native drop forwarding
            if let Some(main_win) = app.get_webview_window("main") {
                let app_for_main = app_handle.clone();
                main_win.on_window_event(move |event| {
                    let st = app_for_main.state::<OrbitState>();
                    match event {
                        WindowEvent::CloseRequested { api, .. } => {
                            let to_tray = st
                                .db
                                .get_settings()
                                .map(|s| s.close_hub_to_tray)
                                .unwrap_or(true);
                            let shutting_down =
                                st.inner.lock().map(|g| g.shutting_down).unwrap_or(false);
                            if to_tray && !shutting_down {
                                api.prevent_close();
                                hide_hub(&app_for_main);
                            }
                        }
                        WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                            let path_strings: Vec<String> = paths
                                .iter()
                                .map(|p| p.to_string_lossy().to_string())
                                .collect();
                            if !path_strings.is_empty() {
                                let _ = app_for_main.emit(
                                    "orbit://native-drop",
                                    serde_json::json!({
                                        "window_id": serde_json::Value::Null,
                                        "paths": path_strings,
                                    }),
                                );
                            }
                        }
                        _ => {}
                    }
                });
            }

            state.sync_shortcuts(&app_handle);
            state.restore_active_workspace_windows(&app_handle);
            state.logger.info("app", "Pattu-Orbit started successfully");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_app_state_snapshot,
            hide_main_hub,
            show_main_hub,
            create_floating_window,
            get_floating_window,
            list_floating_windows,
            focus_floating_window,
            close_floating_window,
            duplicate_floating_window,
            set_window_pin,
            set_window_lock,
            set_window_opacity,
            set_window_minimized,
            set_window_fullscreen,
            exit_all_fullscreen,
            move_resize_window,
            snap_window,
            arrange_all_grid,
            move_window_to_monitor,
            update_window_content,
            browser_navigate,
            browser_back,
            browser_forward,
            browser_refresh,
            browser_toggle_youtube_mode,
            set_browser_overlay_visible,
            open_external_url,
            ingest_dropped_paths,
            parse_dot_url_file,
            list_directory,
            get_file_details,
            read_text_preview,
            rename_fs_entry,
            open_path_with_os,
            reveal_in_explorer,
            allow_preview_path,
            create_workspace,
            switch_workspace,
            rename_workspace,
            delete_workspace,
            save_workspace_layout,
            restore_workspace_layout,
            delete_saved_layout,
            list_monitors,
            get_settings,
            update_settings,
            list_shortcuts,
            update_shortcut,
            get_system_stats,
            get_logs_tail,
            open_logs_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Pattu-Orbit");
}
