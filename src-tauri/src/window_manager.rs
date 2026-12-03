use crate::browser;
use crate::db::OrbitDb;
use crate::error::{OrbitError, OrbitLogger, OrbitResult};
use crate::files;
use crate::models::{
    AppSettings, AppStateSnapshot, BrowserState, CreateWindowRequest, FileDropMode, FileRecord,
    FloatingWindowState, FullscreenMode, IngestDropResult, MonitorInfo, SavedLayout, SavedRect,
    ShortcutConfig, SnapPreset, SystemStats, UpdateWindowContentPatch, WindowContentKind,
    Workspace,
};
use crate::shortcuts;
use crate::win_native;
use chrono::Utc;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use sysinfo::System;
use tauri::{
    AppHandle, DragDropEvent, Emitter, LogicalPosition, LogicalSize, Manager, WebviewUrl,
    WindowEvent,
};
use uuid::Uuid;

pub struct OrbitState {
    pub db: Arc<OrbitDb>,
    pub logger: Arc<OrbitLogger>,
    pub inner: Mutex<RuntimeManager>,
}

pub struct RuntimeManager {
    pub windows: HashMap<String, FloatingWindowState>,
    pub focused_window_id: Option<String>,
    pub sys: System,
    pub shortcuts: Vec<ShortcutConfig>,
    pub active_workspace_id: String,
    pub shutting_down: bool,
}

impl OrbitState {
    pub fn new(db: Arc<OrbitDb>, logger: Arc<OrbitLogger>) -> OrbitResult<Self> {
        let active_ws = db.get_active_workspace()?;
        let saved_windows = db.list_windows(Some(&active_ws.id))?;
        let mut windows = HashMap::new();
        for w in saved_windows {
            windows.insert(w.id.clone(), w);
        }
        let shortcuts = db.list_shortcuts()?;

        Ok(Self {
            db,
            logger,
            inner: Mutex::new(RuntimeManager {
                windows,
                focused_window_id: None,
                sys: System::new(),
                shortcuts,
                active_workspace_id: active_ws.id,
                shutting_down: false,
            }),
        })
    }

    pub fn emit_state_changed(&self, app: &AppHandle) {
        let _ = app.emit("orbit://state-changed", ());
    }

    pub fn emit_window_updated(&self, app: &AppHandle, win: &FloatingWindowState) {
        let _ = app.emit("orbit://window-updated", win);
        let _ = app.emit("orbit://state-changed", ());
    }

    pub fn allow_file_scope(&self, app: &AppHandle, path_str: &str) {
        let p = PathBuf::from(path_str);
        let scope = app.asset_protocol_scope();
        if p.is_dir() {
            let _ = scope.allow_directory(&p, true);
        } else {
            let _ = scope.allow_file(&p);
            if let Some(parent) = p.parent() {
                let _ = scope.allow_directory(parent, false);
            }
        }
    }

    pub fn restore_active_workspace_windows(&self, app: &AppHandle) {
        let Ok(settings) = self.db.get_settings() else {
            return;
        };
        let monitors = win_native::enumerate_monitors();
        let to_spawn: Vec<FloatingWindowState> = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            let mut list = Vec::new();
            for win in guard.windows.values_mut() {
                if let Some(ref fp) = win.file_path {
                    self.allow_file_scope(app, fp);
                }
                let (mon, clamped) = win_native::resolve_monitor_and_clamp_rect(
                    win.monitor_name.as_deref(),
                    SavedRect {
                        x: win.x,
                        y: win.y,
                        width: win.width,
                        height: win.height,
                    },
                    &monitors,
                );
                win.monitor_name = Some(mon.name);
                win.x = clamped.x;
                win.y = clamped.y;
                win.width = clamped.width;
                win.height = clamped.height;
                let _ = self.db.upsert_window(win);
                list.push(win.clone());
            }
            list
        };

        for win in to_spawn {
            if !win.minimized {
                if let Err(e) = self.spawn_native_window(app, &win, &settings) {
                    self.logger.error(
                        "window_restore",
                        &format!("Failed restoring floating window {}: {e}", win.id),
                    );
                }
            }
        }
    }

    pub fn sync_shortcuts(&self, app: &AppHandle) -> Vec<ShortcutConfig> {
        let settings = match self.db.get_settings() {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let mut shortcuts_list = self.db.list_shortcuts().unwrap_or_default();
        shortcuts::sync_global_shortcuts(
            app,
            settings.shortcuts_enabled,
            &mut shortcuts_list,
            &self.logger,
        );
        if let Ok(mut guard) = self.inner.lock() {
            guard.shortcuts = shortcuts_list.clone();
        }
        shortcuts_list
    }

    pub fn get_snapshot(&self) -> OrbitResult<AppStateSnapshot> {
        let settings = self.db.get_settings()?;
        let workspaces = self.db.list_workspaces()?;
        let monitors = win_native::enumerate_monitors();
        let layouts = self.db.list_layouts(None)?;
        let file_records = self.db.list_file_records()?;
        let guard = self
            .inner
            .lock()
            .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
        let mut windows: Vec<FloatingWindowState> = guard.windows.values().cloned().collect();
        windows.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        let shortcuts = guard.shortcuts.clone();

        Ok(AppStateSnapshot {
            settings,
            workspaces,
            windows,
            monitors,
            shortcuts,
            layouts,
            file_records,
        })
    }

    pub fn create_floating_window(
        &self,
        app: &AppHandle,
        req: CreateWindowRequest,
    ) -> OrbitResult<FloatingWindowState> {
        let settings = self.db.get_settings()?;
        let monitors = win_native::enumerate_monitors();
        let active_ws_id = {
            let guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            req.workspace_id
                .clone()
                .unwrap_or_else(|| guard.active_workspace_id.clone())
        };

        let target_mon = req
            .monitor_name
            .as_deref()
            .or(settings.preferred_monitor.as_deref())
            .and_then(|name| monitors.iter().find(|m| m.name == name))
            .or_else(|| monitors.iter().find(|m| m.is_primary))
            .or_else(|| monitors.first())
            .cloned()
            .ok_or_else(|| OrbitError::Window("No display monitors detected".into()))?;

        let existing_count = {
            let guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            guard.windows.len() as i32
        };

        let width = req.width.unwrap_or(settings.default_window_width).max(320);
        let height = req.height.unwrap_or(settings.default_window_height).max(220);
        let offset = (existing_count % 8) * 28;
        let default_x = target_mon.work_x + 48 + offset;
        let default_y = target_mon.work_y + 48 + offset;

        let (_, clamped) = win_native::resolve_monitor_and_clamp_rect(
            Some(&target_mon.name),
            SavedRect {
                x: req.x.unwrap_or(default_x),
                y: req.y.unwrap_or(default_y),
                width,
                height,
            },
            &monitors,
        );

        let mut resolved_url = req.url.clone();
        let mut browser_state: Option<BrowserState> = None;
        let mut default_title = match req.kind {
            WindowContentKind::DropZone => "Drop Zone".to_string(),
            WindowContentKind::Browser => "Floating Browser".to_string(),
            WindowContentKind::FileViewer => "File Viewer".to_string(),
            WindowContentKind::FolderViewer => "Folder Explorer".to_string(),
            WindowContentKind::TextNote => "Floating Note".to_string(),
        };

        if req.kind == WindowContentKind::Browser {
            let raw = req.url.as_deref().unwrap_or("https://example.com");
            let (parsed, is_yt, embed_mode) =
                browser::resolve_target_url(raw, settings.youtube_prefer_embed)?;
            resolved_url = Some(parsed.to_string());
            if is_yt {
                default_title = "YouTube".to_string();
            } else if let Some(host) = parsed.host_str() {
                default_title = host.to_string();
            }
            browser_state = Some(BrowserState {
                url: parsed.to_string(),
                title: default_title.clone(),
                loading: true,
                can_go_back: false,
                can_go_forward: false,
                is_youtube: is_yt,
                youtube_embed_mode: embed_mode,
                error_message: None,
                suspended: false,
            });
        }

        if let Some(ref fp) = req.file_path {
            self.allow_file_scope(app, fp);
            if req.title.is_none() {
                if let Some(name) = PathBuf::from(fp).file_name() {
                    default_title = name.to_string_lossy().to_string();
                }
            }
        }

        let now = Utc::now().to_rfc3339();
        let win_state = FloatingWindowState {
            id: Uuid::new_v4().to_string(),
            workspace_id: active_ws_id.clone(),
            title: req.title.filter(|t| !t.trim().is_empty()).unwrap_or(default_title),
            kind: req.kind,
            x: clamped.x,
            y: clamped.y,
            width: clamped.width,
            height: clamped.height,
            pinned: req.pinned.unwrap_or(settings.default_pin_new_windows),
            opacity: req
                .opacity
                .unwrap_or(settings.default_opacity)
                .clamp(0.35, 1.0),
            fullscreen_mode: FullscreenMode::None,
            pre_fullscreen_rect: None,
            minimized: false,
            locked: false,
            monitor_name: Some(target_mon.name),
            url: resolved_url,
            file_path: req.file_path,
            managed_record_id: req.managed_record_id,
            text_content: req.text_content,
            browser: browser_state,
            created_at: now.clone(),
            updated_at: now,
        };

        self.db.upsert_window(&win_state)?;

        let is_current_ws = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            let matches = guard.active_workspace_id == active_ws_id;
            if matches {
                guard.windows.insert(win_state.id.clone(), win_state.clone());
            }
            matches
        };

        if is_current_ws {
            self.spawn_native_window(app, &win_state, &settings)?;
        }
        self.emit_state_changed(app);
        self.logger.info(
            "window",
            &format!("Created floating window {} ({})", win_state.id, win_state.kind.as_str()),
        );
        Ok(win_state)
    }

    pub fn spawn_native_window(
        &self,
        app: &AppHandle,
        win_state: &FloatingWindowState,
        settings: &AppSettings,
    ) -> OrbitResult<()> {
        let os_label = browser::os_window_label(&win_state.id);
        if let Some(existing) = app.get_window(&os_label) {
            win_native::focus_native_window(&existing);
            return Ok(());
        }

        let os_win = tauri::window::WindowBuilder::new(app, &os_label)
            .title(&win_state.title)
            .position(win_state.x as f64, win_state.y as f64)
            .inner_size(win_state.width as f64, win_state.height as f64)
            .min_inner_size(320.0, 220.0)
            .decorations(false)
            .transparent(!settings.performance_mode)
            .shadow(true)
            .always_on_top(win_state.pinned)
            .resizable(!win_state.locked)
            .visible(!win_state.minimized)
            .build()
            .map_err(|e| OrbitError::Window(format!("Failed creating OS window: {e}")))?;

        let chrome_lbl = browser::chrome_label(&win_state.id);
        let chrome_url = format!("index.html?mode=window&id={}", win_state.id);
        let chrome_builder =
            tauri::webview::WebviewBuilder::new(chrome_lbl, WebviewUrl::App(chrome_url.into()));

        os_win
            .add_child(
                chrome_builder,
                LogicalPosition::new(0.0, 0.0),
                LogicalSize::new(win_state.width as f64, win_state.height as f64),
            )
            .map_err(|e| OrbitError::Window(format!("Failed attaching window chrome: {e}")))?;

        if win_state.kind == WindowContentKind::Browser {
            browser::attach_browser_child_webview(app, &os_win, win_state)?;
        }

        win_native::apply_window_pin(&os_win, win_state.pinned);
        win_native::apply_window_opacity(&os_win, win_state.opacity, settings.performance_mode);

        // Attach lifecycle event listener to this OS window
        let win_id = win_state.id.clone();
        let app_handle = app.clone();
        os_win.on_window_event(move |event| {
            let state = app_handle.state::<OrbitState>();
            match event {
                WindowEvent::Resized(size) => {
                    if size.width < 100 || size.height < 100 {
                        return;
                    }
                    let os_w = app_handle.get_window(&browser::os_window_label(&win_id));
                    if os_w
                        .as_ref()
                        .and_then(|w| w.is_minimized().ok())
                        .unwrap_or(false)
                    {
                        return;
                    }
                    let scale = os_w
                        .and_then(|w| w.scale_factor().ok())
                        .unwrap_or(1.0);
                    let lw = (size.width as f64 / scale).max(200.0);
                    let lh = (size.height as f64 / scale).max(160.0);
                    let fs_mode = {
                        let Ok(mut guard) = state.inner.lock() else {
                            return;
                        };
                        if let Some(w) = guard.windows.get_mut(&win_id) {
                            if w.fullscreen_mode == FullscreenMode::None && !w.minimized {
                                w.width = lw.round() as u32;
                                w.height = lh.round() as u32;
                                w.updated_at = Utc::now().to_rfc3339();
                                let _ = state.db.upsert_window(w);
                            }
                            w.fullscreen_mode.clone()
                        } else {
                            FullscreenMode::None
                        }
                    };
                    browser::sync_child_webview_bounds(&app_handle, &win_id, lw, lh, &fs_mode);
                }
                WindowEvent::Moved(pos) => {
                    let os_w = app_handle.get_window(&browser::os_window_label(&win_id));
                    if os_w
                        .as_ref()
                        .and_then(|w| w.is_minimized().ok())
                        .unwrap_or(false)
                    {
                        return;
                    }
                    let scale = os_w
                        .as_ref()
                        .and_then(|w| w.scale_factor().ok())
                        .unwrap_or(1.0);
                    let lx = (pos.x as f64 / scale).round() as i32;
                    let ly = (pos.y as f64 / scale).round() as i32;
                    // Windows places minimized windows at (-32000, -32000); never persist those coordinates.
                    if lx <= -16000 || ly <= -16000 {
                        return;
                    }
                    let monitors = win_native::enumerate_monitors();
                    let mon_name = os_w
                        .as_ref()
                        .map(|w| win_native::monitor_for_window(w, &monitors).name);
                    if let Ok(mut guard) = state.inner.lock() {
                        if let Some(w) = guard.windows.get_mut(&win_id) {
                            if w.fullscreen_mode == FullscreenMode::None && !w.minimized {
                                w.x = lx;
                                w.y = ly;
                                if mon_name.is_some() {
                                    w.monitor_name = mon_name;
                                }
                                w.updated_at = Utc::now().to_rfc3339();
                                let _ = state.db.upsert_window(w);
                            }
                        }
                    }
                }
                WindowEvent::Focused(focused) => {
                    let (is_fs, esc_accel, sc_enabled) = {
                        let Ok(mut guard) = state.inner.lock() else {
                            return;
                        };
                        if *focused {
                            guard.focused_window_id = Some(win_id.clone());
                        }
                        let is_fs = guard
                            .windows
                            .get(&win_id)
                            .map(|w| w.fullscreen_mode != FullscreenMode::None)
                            .unwrap_or(false);
                        let esc_accel = guard
                            .shortcuts
                            .iter()
                            .find(|s| s.action == "exit_fullscreen")
                            .map(|s| (s.accelerator.clone(), s.enabled))
                            .unwrap_or_else(|| ("Escape".into(), true));
                        (is_fs, esc_accel.0, esc_accel.1)
                    };
                    let global_enabled = state
                        .db
                        .get_settings()
                        .map(|s| s.shortcuts_enabled)
                        .unwrap_or(true);
                    shortcuts::set_escape_fullscreen_shortcut(
                        &app_handle,
                        *focused && is_fs,
                        &esc_accel,
                        global_enabled && sc_enabled,
                    );
                }
                WindowEvent::CloseRequested { .. } => {
                    let shutting_down = state
                        .inner
                        .lock()
                        .map(|g| g.shutting_down)
                        .unwrap_or(false);
                    if !shutting_down {
                        state.cleanup_closed_window_records(&app_handle, &win_id);
                    }
                }
                WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => {
                    let path_strings: Vec<String> = paths
                        .iter()
                        .map(|p| p.to_string_lossy().to_string())
                        .collect();
                    if !path_strings.is_empty() {
                        let _ = app_handle.emit(
                            "orbit://native-drop",
                            serde_json::json!({
                                "window_id": win_id,
                                "paths": path_strings,
                            }),
                        );
                    }
                }
                _ => {}
            }
        });

        Ok(())
    }

    pub fn cleanup_closed_window_records(&self, app: &AppHandle, id: &str) {
        if let Some(browser) = app.get_webview(&browser::browser_label(id)) {
            let _ = browser.close();
        }
        if let Some(chrome) = app.get_webview(&browser::chrome_label(id)) {
            let _ = chrome.close();
        }
        let _ = self.db.delete_window(id);
        if let Ok(mut guard) = self.inner.lock() {
            guard.windows.remove(id);
            if guard.focused_window_id.as_deref() == Some(id) {
                guard.focused_window_id = None;
            }
        }
        self.emit_state_changed(app);
        self.logger
            .info("window", &format!("Closed and released floating window {id}"));
    }

    pub fn cleanup_closed_window(&self, app: &AppHandle, id: &str) -> OrbitResult<()> {
        if let Some(browser) = app.get_webview(&browser::browser_label(id)) {
            let _ = browser.close();
        }
        if let Some(chrome) = app.get_webview(&browser::chrome_label(id)) {
            let _ = chrome.close();
        }
        if let Some(os_win) = app.get_window(&browser::os_window_label(id)) {
            let _ = os_win.destroy();
        }
        self.db.delete_window(id)?;
        if let Ok(mut guard) = self.inner.lock() {
            guard.windows.remove(id);
            if guard.focused_window_id.as_deref() == Some(id) {
                guard.focused_window_id = None;
            }
        }
        self.emit_state_changed(app);
        self.logger
            .info("window", &format!("Closed and released floating window {id}"));
        Ok(())
    }

    pub fn get_window(&self, id: &str) -> OrbitResult<FloatingWindowState> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
        guard
            .windows
            .get(id)
            .cloned()
            .ok_or_else(|| OrbitError::NotFound(format!("Window {id} not found")))
    }

    pub fn focus_window(&self, app: &AppHandle, id: &str) -> OrbitResult<()> {
        let mut win = self.get_window(id)?;
        if win.minimized {
            win = self.set_minimized(app, id, false)?;
        }
        if let Some(os_win) = app.get_window(&browser::os_window_label(&win.id)) {
            win_native::focus_native_window(&os_win);
        } else {
            let settings = self.db.get_settings()?;
            self.spawn_native_window(app, &win, &settings)?;
        }
        if let Ok(mut guard) = self.inner.lock() {
            guard.focused_window_id = Some(id.to_string());
        }
        Ok(())
    }

    pub fn duplicate_window(
        &self,
        app: &AppHandle,
        id: &str,
    ) -> OrbitResult<FloatingWindowState> {
        let source = self.get_window(id)?;
        let req = CreateWindowRequest {
            workspace_id: Some(source.workspace_id),
            kind: source.kind,
            title: Some(format!("{} (Copy)", source.title)),
            url: source.url,
            file_path: source.file_path,
            managed_record_id: source.managed_record_id,
            text_content: source.text_content,
            monitor_name: source.monitor_name,
            x: Some(source.x + 32),
            y: Some(source.y + 32),
            width: Some(source.width),
            height: Some(source.height),
            pinned: Some(source.pinned),
            opacity: Some(source.opacity),
        };
        self.create_floating_window(app, req)
    }

    pub fn set_pin(
        &self,
        app: &AppHandle,
        id: &str,
        pinned: bool,
    ) -> OrbitResult<FloatingWindowState> {
        let updated = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            let w = guard
                .windows
                .get_mut(id)
                .ok_or_else(|| OrbitError::NotFound(format!("Window {id} not found")))?;
            w.pinned = pinned;
            w.updated_at = Utc::now().to_rfc3339();
            w.clone()
        };
        self.db.upsert_window(&updated)?;
        if let Some(os_win) = app.get_window(&browser::os_window_label(id)) {
            win_native::apply_window_pin(&os_win, pinned);
        }
        self.emit_window_updated(app, &updated);
        Ok(updated)
    }

    pub fn set_lock(
        &self,
        app: &AppHandle,
        id: &str,
        locked: bool,
    ) -> OrbitResult<FloatingWindowState> {
        let updated = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            let w = guard
                .windows
                .get_mut(id)
                .ok_or_else(|| OrbitError::NotFound(format!("Window {id} not found")))?;
            w.locked = locked;
            w.updated_at = Utc::now().to_rfc3339();
            w.clone()
        };
        self.db.upsert_window(&updated)?;
        if let Some(os_win) = app.get_window(&browser::os_window_label(id)) {
            let _ = os_win.set_resizable(!locked);
        }
        self.emit_window_updated(app, &updated);
        Ok(updated)
    }

    pub fn set_opacity(
        &self,
        app: &AppHandle,
        id: &str,
        opacity: f64,
    ) -> OrbitResult<FloatingWindowState> {
        let settings = self.db.get_settings()?;
        let clamped = opacity.clamp(0.35, 1.0);
        let updated = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            let w = guard
                .windows
                .get_mut(id)
                .ok_or_else(|| OrbitError::NotFound(format!("Window {id} not found")))?;
            w.opacity = clamped;
            w.updated_at = Utc::now().to_rfc3339();
            w.clone()
        };
        self.db.upsert_window(&updated)?;
        if let Some(os_win) = app.get_window(&browser::os_window_label(id)) {
            win_native::apply_window_opacity(&os_win, clamped, settings.performance_mode);
        }
        self.emit_window_updated(app, &updated);
        Ok(updated)
    }

    pub fn set_minimized(
        &self,
        app: &AppHandle,
        id: &str,
        minimized: bool,
    ) -> OrbitResult<FloatingWindowState> {
        let settings = self.db.get_settings()?;
        let updated = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            let w = guard
                .windows
                .get_mut(id)
                .ok_or_else(|| OrbitError::NotFound(format!("Window {id} not found")))?;
            w.minimized = minimized;
            if let Some(ref mut b) = w.browser {
                b.suspended = minimized && settings.suspend_inactive_webviews;
            }
            w.updated_at = Utc::now().to_rfc3339();
            w.clone()
        };
        self.db.upsert_window(&updated)?;

        if minimized {
            if settings.suspend_inactive_webviews {
                browser::suspend_browser_child(app, id);
            }
            if let Some(os_win) = app.get_window(&browser::os_window_label(id)) {
                win_native::minimize_native_window(&os_win);
            }
        } else {
            if let Some(os_win) = app.get_window(&browser::os_window_label(id)) {
                win_native::focus_native_window(&os_win);
            } else {
                self.spawn_native_window(app, &updated, &settings)?;
            }
            browser::resume_browser_child(app, id);
        }

        self.emit_window_updated(app, &updated);
        Ok(updated)
    }

    pub fn set_fullscreen(
        &self,
        app: &AppHandle,
        id: &str,
        mode: FullscreenMode,
    ) -> OrbitResult<FloatingWindowState> {
        let monitors = win_native::enumerate_monitors();
        let (updated, target_rect) = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            let w = guard
                .windows
                .get_mut(id)
                .ok_or_else(|| OrbitError::NotFound(format!("Window {id} not found")))?;

            if mode == w.fullscreen_mode {
                return Ok(w.clone());
            }

            if w.fullscreen_mode == FullscreenMode::None && mode != FullscreenMode::None {
                w.pre_fullscreen_rect = Some(SavedRect {
                    x: w.x,
                    y: w.y,
                    width: w.width,
                    height: w.height,
                });
            }

            w.fullscreen_mode = mode.clone();
            let rect = match mode {
                FullscreenMode::None => {
                    let prev = w.pre_fullscreen_rect.take().unwrap_or(SavedRect {
                        x: w.x,
                        y: w.y,
                        width: w.width,
                        height: w.height,
                    });
                    let (mon, clamped) = win_native::resolve_monitor_and_clamp_rect(
                        w.monitor_name.as_deref(),
                        prev,
                        &monitors,
                    );
                    w.monitor_name = Some(mon.name);
                    w.x = clamped.x;
                    w.y = clamped.y;
                    w.width = clamped.width;
                    w.height = clamped.height;
                    Some(clamped)
                }
                FullscreenMode::Content => {
                    // Mode A: keep window's exact position and size; expand content inside it.
                    None
                }
                FullscreenMode::Window => {
                    // Mode B: expand this floating window across the entire selected monitor.
                    let mon = app
                        .get_window(&browser::os_window_label(id))
                        .map(|os_w| win_native::monitor_for_window(&os_w, &monitors))
                        .unwrap_or_else(|| {
                            win_native::resolve_monitor_and_clamp_rect(
                                w.monitor_name.as_deref(),
                                SavedRect {
                                    x: w.x,
                                    y: w.y,
                                    width: w.width,
                                    height: w.height,
                                },
                                &monitors,
                            )
                            .0
                        });
                    w.monitor_name = Some(mon.name.clone());
                    Some(SavedRect {
                        x: mon.x,
                        y: mon.y,
                        width: mon.width,
                        height: mon.height,
                    })
                }
            };
            w.updated_at = Utc::now().to_rfc3339();
            (w.clone(), rect)
        };

        self.db.upsert_window(&updated)?;

        if let Some(os_win) = app.get_window(&browser::os_window_label(id)) {
            if let Some(r) = target_rect {
                let _ = os_win.set_position(LogicalPosition::new(r.x as f64, r.y as f64));
                let _ = os_win.set_size(LogicalSize::new(r.width as f64, r.height as f64));
                browser::sync_child_webview_bounds(
                    app,
                    id,
                    r.width as f64,
                    r.height as f64,
                    &updated.fullscreen_mode,
                );
            } else {
                browser::sync_child_webview_bounds(
                    app,
                    id,
                    updated.width as f64,
                    updated.height as f64,
                    &updated.fullscreen_mode,
                );
            }
            win_native::focus_native_window(&os_win);
        }

        // Sync Escape shortcut while fullscreen window is active
        let esc = {
            let guard = self.inner.lock().ok();
            guard
                .and_then(|g| {
                    g.shortcuts
                        .iter()
                        .find(|s| s.action == "exit_fullscreen")
                        .map(|s| (s.accelerator.clone(), s.enabled))
                })
                .unwrap_or_else(|| ("Escape".into(), true))
        };
        let global_enabled = self
            .db
            .get_settings()
            .map(|s| s.shortcuts_enabled)
            .unwrap_or(true);
        shortcuts::set_escape_fullscreen_shortcut(
            app,
            updated.fullscreen_mode != FullscreenMode::None,
            &esc.0,
            global_enabled && esc.1,
        );

        self.emit_window_updated(app, &updated);
        Ok(updated)
    }

    pub fn exit_all_fullscreen(&self, app: &AppHandle) -> OrbitResult<()> {
        let ids: Vec<String> = {
            let guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            guard
                .windows
                .values()
                .filter(|w| w.fullscreen_mode != FullscreenMode::None)
                .map(|w| w.id.clone())
                .collect()
        };
        for id in ids {
            let _ = self.set_fullscreen(app, &id, FullscreenMode::None);
        }
        Ok(())
    }

    pub fn move_resize_window(
        &self,
        app: &AppHandle,
        id: &str,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> OrbitResult<FloatingWindowState> {
        let monitors = win_native::enumerate_monitors();
        let updated = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            let w = guard
                .windows
                .get_mut(id)
                .ok_or_else(|| OrbitError::NotFound(format!("Window {id} not found")))?;
            if w.locked {
                return Err(OrbitError::Validation(
                    "Window is locked. Unlock it before moving or resizing.".into(),
                ));
            }
            let (mon, clamped) = win_native::resolve_monitor_and_clamp_rect(
                None,
                SavedRect {
                    x,
                    y,
                    width,
                    height,
                },
                &monitors,
            );
            w.monitor_name = Some(mon.name);
            w.x = clamped.x;
            w.y = clamped.y;
            w.width = clamped.width;
            w.height = clamped.height;
            w.updated_at = Utc::now().to_rfc3339();
            w.clone()
        };
        self.db.upsert_window(&updated)?;
        if let Some(os_win) = app.get_window(&browser::os_window_label(id)) {
            let _ = os_win.set_position(LogicalPosition::new(updated.x as f64, updated.y as f64));
            let _ = os_win.set_size(LogicalSize::new(
                updated.width as f64,
                updated.height as f64,
            ));
            browser::sync_child_webview_bounds(
                app,
                id,
                updated.width as f64,
                updated.height as f64,
                &updated.fullscreen_mode,
            );
        }
        self.emit_window_updated(app, &updated);
        Ok(updated)
    }

    pub fn snap_window(
        &self,
        app: &AppHandle,
        id: &str,
        preset: SnapPreset,
        monitor_name: Option<&str>,
    ) -> OrbitResult<FloatingWindowState> {
        let monitors = win_native::enumerate_monitors();
        let win = self.get_window(id)?;
        if win.locked {
            return Err(OrbitError::Validation(
                "Window is locked. Unlock it before snapping.".into(),
            ));
        }

        let mon = monitor_name
            .and_then(|n| monitors.iter().find(|m| m.name == n))
            .or_else(|| {
                win.monitor_name
                    .as_deref()
                    .and_then(|n| monitors.iter().find(|m| m.name == n))
            })
            .or_else(|| monitors.iter().find(|m| m.is_primary))
            .or_else(|| monitors.first())
            .cloned()
            .ok_or_else(|| OrbitError::Window("No display available".into()))?;

        let rect = win_native::compute_snap_rect(&preset, &mon);
        let updated = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            let w = guard
                .windows
                .get_mut(id)
                .ok_or_else(|| OrbitError::NotFound(format!("Window {id} not found")))?;
            w.fullscreen_mode = FullscreenMode::None;
            w.pre_fullscreen_rect = None;
            w.monitor_name = Some(mon.name);
            w.x = rect.x;
            w.y = rect.y;
            w.width = rect.width;
            w.height = rect.height;
            w.updated_at = Utc::now().to_rfc3339();
            w.clone()
        };
        self.db.upsert_window(&updated)?;
        if let Some(os_win) = app.get_window(&browser::os_window_label(id)) {
            let _ = os_win.set_position(LogicalPosition::new(rect.x as f64, rect.y as f64));
            let _ = os_win.set_size(LogicalSize::new(rect.width as f64, rect.height as f64));
            browser::sync_child_webview_bounds(
                app,
                id,
                rect.width as f64,
                rect.height as f64,
                &FullscreenMode::None,
            );
        }
        self.emit_window_updated(app, &updated);
        Ok(updated)
    }

    pub fn arrange_all_grid(
        &self,
        app: &AppHandle,
        workspace_id: &str,
        monitor_name: Option<&str>,
    ) -> OrbitResult<Vec<FloatingWindowState>> {
        let monitors = win_native::enumerate_monitors();
        let mon = monitor_name
            .and_then(|n| monitors.iter().find(|m| m.name == n))
            .or_else(|| monitors.iter().find(|m| m.is_primary))
            .or_else(|| monitors.first())
            .cloned()
            .ok_or_else(|| OrbitError::Window("No display available".into()))?;

        let ids: Vec<String> = {
            let guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            let mut list: Vec<&FloatingWindowState> = guard
                .windows
                .values()
                .filter(|w| w.workspace_id == workspace_id && !w.minimized && !w.locked)
                .collect();
            list.sort_by(|a, b| a.created_at.cmp(&b.created_at));
            list.into_iter().map(|w| w.id.clone()).collect()
        };

        let rects = win_native::compute_grid_rects(ids.len(), &mon);
        let mut updated_list = Vec::new();
        for (id, rect) in ids.into_iter().zip(rects.into_iter()) {
            let updated = {
                let mut guard = self
                    .inner
                    .lock()
                    .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
                if let Some(w) = guard.windows.get_mut(&id) {
                    w.fullscreen_mode = FullscreenMode::None;
                    w.pre_fullscreen_rect = None;
                    w.monitor_name = Some(mon.name.clone());
                    w.x = rect.x;
                    w.y = rect.y;
                    w.width = rect.width;
                    w.height = rect.height;
                    w.updated_at = Utc::now().to_rfc3339();
                    Some(w.clone())
                } else {
                    None
                }
            };
            if let Some(u) = updated {
                self.db.upsert_window(&u)?;
                if let Some(os_win) = app.get_window(&browser::os_window_label(&u.id)) {
                    let _ = os_win.set_position(LogicalPosition::new(rect.x as f64, rect.y as f64));
                    let _ = os_win.set_size(LogicalSize::new(
                        rect.width as f64,
                        rect.height as f64,
                    ));
                    browser::sync_child_webview_bounds(
                        app,
                        &u.id,
                        rect.width as f64,
                        rect.height as f64,
                        &FullscreenMode::None,
                    );
                }
                updated_list.push(u);
            }
        }
        self.emit_state_changed(app);
        Ok(updated_list)
    }

    pub fn move_window_to_monitor(
        &self,
        app: &AppHandle,
        id: &str,
        monitor_name: &str,
    ) -> OrbitResult<FloatingWindowState> {
        let monitors = win_native::enumerate_monitors();
        let target = monitors
            .iter()
            .find(|m| m.name == monitor_name)
            .cloned()
            .ok_or_else(|| OrbitError::NotFound(format!("Monitor {monitor_name} not found")))?;

        let cur = self.get_window(id)?;
        if cur.locked {
            return Err(OrbitError::Validation("Window is locked".into()));
        }

        let (_, clamped) = win_native::resolve_monitor_and_clamp_rect(
            Some(&target.name),
            SavedRect {
                x: target.work_x + 48,
                y: target.work_y + 48,
                width: cur.width,
                height: cur.height,
            },
            &monitors,
        );
        let mut updated = self.move_resize_window(
            app,
            id,
            clamped.x,
            clamped.y,
            clamped.width,
            clamped.height,
        )?;
        updated.monitor_name = Some(target.name);
        self.db.upsert_window(&updated)?;
        if let Ok(mut guard) = self.inner.lock() {
            guard.windows.insert(updated.id.clone(), updated.clone());
        }
        self.emit_window_updated(app, &updated);
        Ok(updated)
    }

    pub fn update_window_content(
        &self,
        app: &AppHandle,
        id: &str,
        patch: UpdateWindowContentPatch,
    ) -> OrbitResult<FloatingWindowState> {
        let settings = self.db.get_settings()?;
        let prev = self.get_window(id)?;
        let was_browser = prev.kind == WindowContentKind::Browser;

        if let Some(Some(ref fp)) = patch.file_path {
            self.allow_file_scope(app, fp);
        }

        let updated = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            let w = guard
                .windows
                .get_mut(id)
                .ok_or_else(|| OrbitError::NotFound(format!("Window {id} not found")))?;
            if let Some(title) = patch.title {
                w.title = title;
            }
            if let Some(kind) = patch.kind {
                w.kind = kind;
            }
            if let Some(url) = patch.url {
                w.url = url;
            }
            if let Some(fp) = patch.file_path {
                w.file_path = fp;
            }
            if let Some(rec_id) = patch.managed_record_id {
                w.managed_record_id = rec_id;
            }
            if let Some(txt) = patch.text_content {
                w.text_content = txt;
            }
            if w.kind == WindowContentKind::Browser {
                let raw = w.url.as_deref().unwrap_or("https://example.com");
                let embed = w
                    .browser
                    .as_ref()
                    .map(|b| b.youtube_embed_mode)
                    .unwrap_or(settings.youtube_prefer_embed);
                if let Ok((parsed, is_yt, em)) = browser::resolve_target_url(raw, embed) {
                    w.url = Some(parsed.to_string());
                    w.browser = Some(BrowserState {
                        url: parsed.to_string(),
                        title: w.title.clone(),
                        loading: true,
                        can_go_back: false,
                        can_go_forward: false,
                        is_youtube: is_yt,
                        youtube_embed_mode: em,
                        error_message: None,
                        suspended: false,
                    });
                }
            } else {
                w.browser = None;
            }
            w.updated_at = Utc::now().to_rfc3339();
            w.clone()
        };

        self.db.upsert_window(&updated)?;

        if was_browser && updated.kind != WindowContentKind::Browser {
            if let Some(browser) = app.get_webview(&browser::browser_label(id)) {
                let _ = browser.close();
            }
        } else if updated.kind == WindowContentKind::Browser {
            if let Some(os_win) = app.get_window(&browser::os_window_label(id)) {
                if app.get_webview(&browser::browser_label(id)).is_none() {
                    browser::attach_browser_child_webview(app, &os_win, &updated)?;
                } else if let Some(ref u) = updated.url {
                    let parsed = browser::validate_http_url(u)?;
                    browser::navigate_browser_child(app, id, &parsed)?;
                }
            }
        }

        self.emit_window_updated(app, &updated);
        Ok(updated)
    }

    pub fn browser_navigate(
        &self,
        app: &AppHandle,
        id: &str,
        raw_url: &str,
    ) -> OrbitResult<FloatingWindowState> {
        let win = self.get_window(id)?;
        let embed = win
            .browser
            .as_ref()
            .map(|b| b.youtube_embed_mode)
            .unwrap_or(false);
        let (parsed, is_yt, em) = browser::resolve_target_url(raw_url, embed)?;

        let updated = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            let w = guard
                .windows
                .get_mut(id)
                .ok_or_else(|| OrbitError::NotFound(format!("Window {id} not found")))?;
            w.kind = WindowContentKind::Browser;
            w.url = Some(parsed.to_string());
            if is_yt {
                w.title = "YouTube".to_string();
            } else if let Some(host) = parsed.host_str() {
                w.title = host.to_string();
            }
            w.browser = Some(BrowserState {
                url: parsed.to_string(),
                title: w.title.clone(),
                loading: true,
                can_go_back: true,
                can_go_forward: false,
                is_youtube: is_yt,
                youtube_embed_mode: em,
                error_message: None,
                suspended: false,
            });
            w.updated_at = Utc::now().to_rfc3339();
            w.clone()
        };

        self.db.upsert_window(&updated)?;
        if app.get_webview(&browser::browser_label(id)).is_none() {
            if let Some(os_win) = app.get_window(&browser::os_window_label(id)) {
                browser::attach_browser_child_webview(app, &os_win, &updated)?;
            }
        } else {
            browser::navigate_browser_child(app, id, &parsed)?;
        }

        self.emit_window_updated(app, &updated);
        Ok(updated)
    }

    pub fn browser_toggle_youtube_mode(
        &self,
        app: &AppHandle,
        id: &str,
    ) -> OrbitResult<FloatingWindowState> {
        let win = self.get_window(id)?;
        let raw = win.url.as_deref().unwrap_or("");
        let next_embed = !win
            .browser
            .as_ref()
            .map(|b| b.youtube_embed_mode)
            .unwrap_or(false);
        let (parsed, is_yt, em) = browser::resolve_target_url(raw, next_embed)?;
        let updated = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            let w = guard
                .windows
                .get_mut(id)
                .ok_or_else(|| OrbitError::NotFound(format!("Window {id} not found")))?;
            w.url = Some(parsed.to_string());
            if let Some(ref mut b) = w.browser {
                b.url = parsed.to_string();
                b.is_youtube = is_yt;
                b.youtube_embed_mode = em;
                b.loading = true;
            }
            w.updated_at = Utc::now().to_rfc3339();
            w.clone()
        };
        self.db.upsert_window(&updated)?;
        browser::navigate_browser_child(app, id, &parsed)?;
        self.emit_window_updated(app, &updated);
        Ok(updated)
    }

    pub fn switch_workspace(&self, app: &AppHandle, target_ws_id: &str) -> OrbitResult<Workspace> {
        let ws = self.db.set_active_workspace(target_ws_id)?;
        let settings = self.db.get_settings()?;

        // Destroy current workspace OS windows cleanly (keeping their records in SQLite!)
        let current_ids: Vec<String> = {
            let guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            guard.windows.keys().cloned().collect()
        };

        for id in current_ids {
            if settings.suspend_inactive_webviews {
                browser::suspend_browser_child(app, &id);
            }
            if let Some(browser) = app.get_webview(&browser::browser_label(&id)) {
                let _ = browser.close();
            }
            if let Some(chrome) = app.get_webview(&browser::chrome_label(&id)) {
                let _ = chrome.close();
            }
            if let Some(os_win) = app.get_window(&browser::os_window_label(&id)) {
                let _ = os_win.destroy();
            }
        }

        let next_windows = self.db.list_windows(Some(&ws.id))?;
        {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            guard.active_workspace_id = ws.id.clone();
            guard.windows.clear();
            guard.focused_window_id = None;
            for w in next_windows {
                guard.windows.insert(w.id.clone(), w);
            }
        }

        self.restore_active_workspace_windows(app);
        self.emit_state_changed(app);
        self.logger
            .info("workspace", &format!("Switched to workspace '{}'", ws.name));
        Ok(ws)
    }

    pub fn save_workspace_layout(
        &self,
        workspace_id: &str,
        name: &str,
    ) -> OrbitResult<SavedLayout> {
        let windows = self.db.list_windows(Some(workspace_id))?;
        self.db.save_layout(workspace_id, name, &windows)
    }

    pub fn restore_workspace_layout(
        &self,
        app: &AppHandle,
        layout_id: &str,
    ) -> OrbitResult<Vec<FloatingWindowState>> {
        let layout = self.db.get_layout(layout_id)?;
        let snapshot_windows: Vec<FloatingWindowState> =
            serde_json::from_str(&layout.snapshot_json)
                .map_err(|e| OrbitError::Database(format!("Corrupt layout snapshot: {e}")))?;

        let monitors = win_native::enumerate_monitors();
        let active_ws = self.db.get_active_workspace()?;
        if active_ws.id != layout.workspace_id {
            self.switch_workspace(app, &layout.workspace_id)?;
        }

        for mut w in snapshot_windows {
            let (mon, clamped) = win_native::resolve_monitor_and_clamp_rect(
                w.monitor_name.as_deref(),
                SavedRect {
                    x: w.x,
                    y: w.y,
                    width: w.width,
                    height: w.height,
                },
                &monitors,
            );
            w.monitor_name = Some(mon.name);
            w.x = clamped.x;
            w.y = clamped.y;
            w.width = clamped.width;
            w.height = clamped.height;
            self.db.upsert_window(&w)?;
        }

        let restored = self.db.list_windows(Some(&layout.workspace_id))?;
        {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            guard.windows.clear();
            for w in &restored {
                guard.windows.insert(w.id.clone(), w.clone());
            }
        }
        self.restore_active_workspace_windows(app);
        self.emit_state_changed(app);
        Ok(restored)
    }

    pub fn ingest_dropped_paths(
        &self,
        app: &AppHandle,
        paths: Vec<String>,
        mode: &FileDropMode,
        target_window_id: Option<String>,
    ) -> OrbitResult<IngestDropResult> {
        let settings = self.db.get_settings()?;
        let storage_dir = PathBuf::from(&settings.managed_storage_dir);
        let mode_str = match mode {
            FileDropMode::Copy => "copy",
            _ => "shortcut",
        };

        let mut records: Vec<FileRecord> = Vec::new();
        let mut created_windows: Vec<FloatingWindowState> = Vec::new();
        let mut updated_window: Option<FloatingWindowState> = None;

        for (idx, raw_path) in paths.into_iter().enumerate() {
            let p = PathBuf::from(raw_path.trim());
            if !p.exists() {
                continue;
            }

            // Special handling for Windows .url Internet Shortcut drops
            if let Some(extracted_url) = files::parse_dot_url_file(&p) {
                let title_from_file = p
                    .file_stem()
                    .map(|s| s.to_string_lossy().to_string())
                    .filter(|s| !s.is_empty());
                if idx == 0 {
                    if let Some(ref target_id) = target_window_id {
                        let w = self.update_window_content(
                            app,
                            target_id,
                            UpdateWindowContentPatch {
                                title: title_from_file,
                                kind: Some(WindowContentKind::Browser),
                                url: Some(Some(extracted_url)),
                                file_path: Some(None),
                                managed_record_id: Some(None),
                                text_content: Some(None),
                            },
                        )?;
                        updated_window = Some(w);
                        continue;
                    }
                }
                let created = self.create_floating_window(
                    app,
                    CreateWindowRequest {
                        workspace_id: None,
                        kind: WindowContentKind::Browser,
                        title: title_from_file,
                        url: Some(extracted_url),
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
                )?;
                created_windows.push(created);
                continue;
            }

            let record = files::create_file_record(&p, mode_str, &storage_dir)?;
            self.db.insert_file_record(&record)?;
            self.allow_file_scope(app, &record.stored_path);

            let kind = if record.is_dir {
                WindowContentKind::FolderViewer
            } else {
                WindowContentKind::FileViewer
            };

            if idx == 0 {
                if let Some(ref target_id) = target_window_id {
                    let w = self.update_window_content(
                        app,
                        target_id,
                        UpdateWindowContentPatch {
                            title: Some(record.display_name.clone()),
                            kind: Some(kind.clone()),
                            url: Some(None),
                            file_path: Some(Some(record.stored_path.clone())),
                            managed_record_id: Some(Some(record.id.clone())),
                            text_content: Some(None),
                        },
                    )?;
                    updated_window = Some(w);
                    records.push(record);
                    continue;
                }
            }

            let created = self.create_floating_window(
                app,
                CreateWindowRequest {
                    workspace_id: None,
                    kind,
                    title: Some(record.display_name.clone()),
                    url: None,
                    file_path: Some(record.stored_path.clone()),
                    managed_record_id: Some(record.id.clone()),
                    text_content: None,
                    monitor_name: None,
                    x: None,
                    y: None,
                    width: None,
                    height: None,
                    pinned: None,
                    opacity: None,
                },
            )?;
            created_windows.push(created);
            records.push(record);
        }

        self.emit_state_changed(app);
        Ok(IngestDropResult {
            records,
            created_windows,
            updated_window,
        })
    }

    pub fn collect_stats(&self) -> OrbitResult<SystemStats> {
        let settings = self.db.get_settings()?;
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
        let active_window_count = guard.windows.len();
        let active_webview_count = guard
            .windows
            .values()
            .filter(|w| w.kind == WindowContentKind::Browser && !w.minimized)
            .count();
        let suspended_webview_count = guard
            .windows
            .values()
            .filter(|w| w.browser.as_ref().map(|b| b.suspended).unwrap_or(false))
            .count();

        Ok(win_native::collect_system_stats(
            &mut guard.sys,
            &settings,
            active_window_count,
            active_webview_count,
            suspended_webview_count,
        ))
    }

    pub fn toggle_pin_focused(&self, app: &AppHandle) -> OrbitResult<()> {
        let target = {
            let guard = self
                .inner
                .lock()
                .map_err(|_| OrbitError::Window("State mutex poisoned".into()))?;
            guard
                .focused_window_id
                .as_ref()
                .and_then(|id| guard.windows.get(id))
                .map(|w| (w.id.clone(), !w.pinned))
        };
        if let Some((id, next_pin)) = target {
            self.set_pin(app, &id, next_pin)?;
        }
        Ok(())
    }
}
