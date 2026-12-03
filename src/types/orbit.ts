export type WindowContentKind =
  | "drop_zone"
  | "browser"
  | "file_viewer"
  | "folder_viewer"
  | "text_note";

export type FullscreenMode = "none" | "content" | "window";

export type FileDropMode = "shortcut" | "copy" | "ask";

export type SnapPreset =
  | "left"
  | "right"
  | "top"
  | "bottom"
  | "top_left"
  | "top_right"
  | "bottom_left"
  | "bottom_right"
  | "center"
  | "grid";

export interface SavedRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface BrowserState {
  url: string;
  title: string;
  loading: boolean;
  can_go_back: boolean;
  can_go_forward: boolean;
  is_youtube: boolean;
  youtube_embed_mode: boolean;
  error_message: string | null;
  suspended: boolean;
}

export interface FloatingWindowState {
  id: string;
  workspace_id: string;
  title: string;
  kind: WindowContentKind;
  x: number;
  y: number;
  width: number;
  height: number;
  pinned: boolean;
  opacity: number; // 0.35 to 1.0
  fullscreen_mode: FullscreenMode;
  pre_fullscreen_rect: SavedRect | null;
  minimized: boolean;
  locked: boolean;
  monitor_name: string | null;
  url: string | null;
  file_path: string | null;
  managed_record_id: string | null;
  text_content: string | null;
  browser: BrowserState | null;
  created_at: string;
  updated_at: string;
}

export interface Workspace {
  id: string;
  name: string;
  description: string;
  is_active: boolean;
  window_group_label: string | null;
  created_at: string;
  updated_at: string;
}

export interface SavedLayout {
  id: string;
  workspace_id: string;
  name: string;
  snapshot_json: string;
  created_at: string;
}

export interface MonitorInfo {
  name: string;
  friendly_name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  work_x: number;
  work_y: number;
  work_width: number;
  work_height: number;
  scale_factor: number;
  is_primary: boolean;
}

export interface FileEntry {
  name: string;
  path: string;
  is_dir: boolean;
  size: number;
  extension: string;
  modified_ms: number;
  preview_kind: "pdf" | "image" | "video" | "audio" | "text" | "folder" | "other";
}

export interface DirectoryListing {
  current_path: string;
  parent_path: string | null;
  entries: FileEntry[];
}

export interface FileRecord {
  id: string;
  mode: "shortcut" | "copy";
  original_path: string;
  stored_path: string;
  display_name: string;
  is_dir: boolean;
  size_bytes: number;
  created_at: string;
}

export interface ShortcutConfig {
  id: string;
  action: "toggle_hub" | "add_window" | "toggle_pin_focused" | "exit_fullscreen";
  label: string;
  accelerator: string;
  enabled: boolean;
  conflict: string | null;
}

export interface AppSettings {
  theme: "glass_dark" | "glass_light" | "opaque_dark";
  default_opacity: number;
  performance_mode: boolean;
  launch_at_startup: boolean;
  minimize_to_tray: boolean;
  close_hub_to_tray: boolean;
  default_pin_new_windows: boolean;
  default_window_width: number;
  default_window_height: number;
  default_drop_mode: FileDropMode;
  managed_storage_dir: string;
  youtube_prefer_embed: boolean;
  suspend_inactive_webviews: boolean;
  preferred_monitor: string | null;
  restore_last_workspace: boolean;
  cpu_warning_threshold: number;
  ram_warning_mb: number;
  shortcuts_enabled: boolean;
}

export interface SystemStats {
  process_cpu_percent: number;
  process_memory_mb: number;
  system_memory_used_mb: number;
  system_memory_total_mb: number;
  active_window_count: number;
  active_webview_count: number;
  suspended_webview_count: number;
  high_resource_warning: string | null;
}

export interface CreateWindowRequest {
  workspace_id?: string;
  kind: WindowContentKind;
  title?: string;
  url?: string;
  file_path?: string;
  managed_record_id?: string;
  text_content?: string;
  monitor_name?: string;
  x?: number;
  y?: number;
  width?: number;
  height?: number;
  pinned?: boolean;
  opacity?: number;
}

export interface PendingFileDrop {
  window_id: string | null;
  paths: string[];
}
