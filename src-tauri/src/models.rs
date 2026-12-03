use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WindowContentKind {
    DropZone,
    Browser,
    FileViewer,
    FolderViewer,
    TextNote,
}

impl WindowContentKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::DropZone => "drop_zone",
            Self::Browser => "browser",
            Self::FileViewer => "file_viewer",
            Self::FolderViewer => "folder_viewer",
            Self::TextNote => "text_note",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "browser" => Self::Browser,
            "file_viewer" => Self::FileViewer,
            "folder_viewer" => Self::FolderViewer,
            "text_note" => Self::TextNote,
            _ => Self::DropZone,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FullscreenMode {
    None,
    Content,
    Window,
}

impl FullscreenMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Content => "content",
            Self::Window => "window",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "content" => Self::Content,
            "window" => Self::Window,
            _ => Self::None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FileDropMode {
    Shortcut,
    Copy,
    Ask,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SnapPreset {
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    Center,
    Grid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowserState {
    pub url: String,
    pub title: String,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub is_youtube: bool,
    pub youtube_embed_mode: bool,
    pub error_message: Option<String>,
    pub suspended: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FloatingWindowState {
    pub id: String,
    pub workspace_id: String,
    pub title: String,
    pub kind: WindowContentKind,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub pinned: bool,
    pub opacity: f64,
    pub fullscreen_mode: FullscreenMode,
    pub pre_fullscreen_rect: Option<SavedRect>,
    pub minimized: bool,
    pub locked: bool,
    pub monitor_name: Option<String>,
    pub url: Option<String>,
    pub file_path: Option<String>,
    pub managed_record_id: Option<String>,
    pub text_content: Option<String>,
    pub browser: Option<BrowserState>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: String,
    pub name: String,
    pub description: String,
    pub is_active: bool,
    pub window_group_label: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedLayout {
    pub id: String,
    pub workspace_id: String,
    pub name: String,
    pub snapshot_json: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub name: String,
    pub friendly_name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub work_x: i32,
    pub work_y: i32,
    pub work_width: u32,
    pub work_height: u32,
    pub scale_factor: f64,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub extension: String,
    pub modified_ms: u64,
    pub preview_kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DirectoryListing {
    pub current_path: String,
    pub parent_path: Option<String>,
    pub entries: Vec<FileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileRecord {
    pub id: String,
    pub mode: String,
    pub original_path: String,
    pub stored_path: String,
    pub display_name: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutConfig {
    pub id: String,
    pub action: String,
    pub label: String,
    pub accelerator: String,
    pub enabled: bool,
    pub conflict: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: String,
    pub default_opacity: f64,
    pub performance_mode: bool,
    pub launch_at_startup: bool,
    pub minimize_to_tray: boolean_compat,
    pub close_hub_to_tray: bool,
    pub default_pin_new_windows: bool,
    pub default_window_width: u32,
    pub default_window_height: u32,
    pub default_drop_mode: FileDropMode,
    pub managed_storage_dir: String,
    pub youtube_prefer_embed: bool,
    pub suspend_inactive_webviews: bool,
    pub preferred_monitor: Option<String>,
    pub restore_last_workspace: bool,
    pub cpu_warning_threshold: f32,
    pub ram_warning_mb: u64,
    pub shortcuts_enabled: bool,
}

#[allow(non_camel_case_types)]
pub type boolean_compat = bool;

impl AppSettings {
    pub fn default_with_root(root: &Path) -> Self {
        let storage = root.join("ManagedStorage");
        Self {
            theme: "glass_dark".to_string(),
            default_opacity: 0.94,
            performance_mode: false,
            launch_at_startup: false,
            minimize_to_tray: true,
            close_hub_to_tray: true,
            default_pin_new_windows: true,
            default_window_width: 620,
            default_window_height: 440,
            default_drop_mode: FileDropMode::Ask,
            managed_storage_dir: storage.to_string_lossy().to_string(),
            youtube_prefer_embed: false,
            suspend_inactive_webviews: true,
            preferred_monitor: None,
            restore_last_workspace: true,
            cpu_warning_threshold: 80.0,
            ram_warning_mb: 1536,
            shortcuts_enabled: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemStats {
    pub process_cpu_percent: f32,
    pub process_memory_mb: u64,
    pub system_memory_used_mb: u64,
    pub system_memory_total_mb: u64,
    pub active_window_count: usize,
    pub active_webview_count: usize,
    pub suspended_webview_count: usize,
    pub high_resource_warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateWindowRequest {
    pub workspace_id: Option<String>,
    pub kind: WindowContentKind,
    pub title: Option<String>,
    pub url: Option<String>,
    pub file_path: Option<String>,
    pub managed_record_id: Option<String>,
    pub text_content: Option<String>,
    pub monitor_name: Option<String>,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub pinned: Option<bool>,
    pub opacity: Option<f64>,
}

fn deserialize_some<'de, T, D>(deserializer: D) -> Result<Option<T>, D::Error>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateWindowContentPatch {
    pub title: Option<String>,
    pub kind: Option<WindowContentKind>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub url: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub file_path: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub managed_record_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_some")]
    pub text_content: Option<Option<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppStateSnapshot {
    pub settings: AppSettings,
    pub workspaces: Vec<Workspace>,
    pub windows: Vec<FloatingWindowState>,
    pub monitors: Vec<MonitorInfo>,
    pub shortcuts: Vec<ShortcutConfig>,
    pub layouts: Vec<SavedLayout>,
    pub file_records: Vec<FileRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestDropResult {
    pub records: Vec<FileRecord>,
    pub created_windows: Vec<FloatingWindowState>,
    pub updated_window: Option<FloatingWindowState>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextPreviewResult {
    pub content: String,
    pub truncated: bool,
    pub size: u64,
}
