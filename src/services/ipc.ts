import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  CreateWindowRequest,
  DirectoryListing,
  FileDropMode,
  FileEntry,
  FileRecord,
  FloatingWindowState,
  FullscreenMode,
  MonitorInfo,
  SavedLayout,
  ShortcutConfig,
  SnapPreset,
  SystemStats,
  Workspace,
} from "../types/orbit";

export const orbitApi = {
  // Bootstrap & Hub
  getAppStateSnapshot: () =>
    invoke<{
      settings: AppSettings;
      workspaces: Workspace[];
      windows: FloatingWindowState[];
      monitors: MonitorInfo[];
      shortcuts: ShortcutConfig[];
      layouts: SavedLayout[];
      file_records: FileRecord[];
    }>("get_app_state_snapshot"),

  hideMainHub: () => invoke<void>("hide_main_hub"),
  showMainHub: () => invoke<void>("show_main_hub"),

  // Floating windows
  createFloatingWindow: (req: CreateWindowRequest) =>
    invoke<FloatingWindowState>("create_floating_window", { req }),
  getFloatingWindow: (id: string) =>
    invoke<FloatingWindowState>("get_floating_window", { id }),
  listFloatingWindows: (workspaceId?: string) =>
    invoke<FloatingWindowState[]>("list_floating_windows", {
      workspaceId: workspaceId ?? null,
    }),
  focusFloatingWindow: (id: string) =>
    invoke<void>("focus_floating_window", { id }),
  closeFloatingWindow: (id: string) =>
    invoke<void>("close_floating_window", { id }),
  duplicateFloatingWindow: (id: string) =>
    invoke<FloatingWindowState>("duplicate_floating_window", { id }),
  setWindowPin: (id: string, pinned: boolean) =>
    invoke<FloatingWindowState>("set_window_pin", { id, pinned }),
  setWindowLock: (id: string, locked: boolean) =>
    invoke<FloatingWindowState>("set_window_lock", { id, locked }),
  setWindowOpacity: (id: string, opacity: number) =>
    invoke<FloatingWindowState>("set_window_opacity", { id, opacity }),
  setWindowMinimized: (id: string, minimized: boolean) =>
    invoke<FloatingWindowState>("set_window_minimized", { id, minimized }),
  setWindowFullscreen: (id: string, mode: FullscreenMode) =>
    invoke<FloatingWindowState>("set_window_fullscreen", { id, mode }),
  exitAllFullscreen: () => invoke<void>("exit_all_fullscreen"),
  moveResizeWindow: (
    id: string,
    x: number,
    y: number,
    width: number,
    height: number
  ) =>
    invoke<FloatingWindowState>("move_resize_window", {
      id,
      x,
      y,
      width,
      height,
    }),
  snapWindow: (id: string, preset: SnapPreset, monitorName?: string) =>
    invoke<FloatingWindowState>("snap_window", {
      id,
      preset,
      monitorName: monitorName ?? null,
    }),
  arrangeAllGrid: (workspaceId: string, monitorName?: string) =>
    invoke<FloatingWindowState[]>("arrange_all_grid", {
      workspaceId,
      monitorName: monitorName ?? null,
    }),
  moveWindowToMonitor: (id: string, monitorName: string) =>
    invoke<FloatingWindowState>("move_window_to_monitor", { id, monitorName }),
  updateWindowContent: (
    id: string,
    patch: {
      title?: string;
      kind?: FloatingWindowState["kind"];
      url?: string | null;
      file_path?: string | null;
      managed_record_id?: string | null;
      text_content?: string | null;
    }
  ) => invoke<FloatingWindowState>("update_window_content", { id, patch }),

  // Embedded WebView2 browser
  browserNavigate: (id: string, url: string) =>
    invoke<FloatingWindowState>("browser_navigate", { id, url }),
  browserBack: (id: string) => invoke<void>("browser_back", { id }),
  browserForward: (id: string) => invoke<void>("browser_forward", { id }),
  browserRefresh: (id: string) => invoke<void>("browser_refresh", { id }),
  browserToggleYoutubeMode: (id: string) =>
    invoke<FloatingWindowState>("browser_toggle_youtube_mode", { id }),
  setBrowserOverlayVisible: (id: string, visible: boolean) =>
    invoke<void>("set_browser_overlay_visible", { id, visible }),
  openExternalUrl: (url: string) => invoke<void>("open_external_url", { url }),

  // Files & Drag-and-Drop
  ingestDroppedPaths: (
    paths: string[],
    mode: Exclude<FileDropMode, "ask">,
    targetWindowId?: string | null
  ) =>
    invoke<{
      records: FileRecord[];
      created_windows: FloatingWindowState[];
      updated_window: FloatingWindowState | null;
    }>("ingest_dropped_paths", {
      paths,
      mode,
      targetWindowId: targetWindowId ?? null,
    }),
  parseDotUrlFile: (path: string) =>
    invoke<string | null>("parse_dot_url_file", { path }),
  listDirectory: (path: string) =>
    invoke<DirectoryListing>("list_directory", { path }),
  getFileDetails: (path: string) =>
    invoke<FileEntry>("get_file_details", { path }),
  readTextPreview: (path: string) =>
    invoke<{ content: string; truncated: boolean; size: number }>(
      "read_text_preview",
      { path }
    ),
  renameFsEntry: (path: string, newName: string) =>
    invoke<FileEntry>("rename_fs_entry", { path, newName }),
  openPathWithOs: (path: string) => invoke<void>("open_path_with_os", { path }),
  revealInExplorer: (path: string) =>
    invoke<void>("reveal_in_explorer", { path }),
  allowPreviewPath: (path: string) =>
    invoke<string>("allow_preview_path", { path }),

  // Workspaces & Layouts
  createWorkspace: (name: string, description?: string, groupLabel?: string) =>
    invoke<Workspace>("create_workspace", {
      name,
      description: description ?? "",
      groupLabel: groupLabel ?? null,
    }),
  switchWorkspace: (id: string) => invoke<Workspace>("switch_workspace", { id }),
  renameWorkspace: (id: string, name: string, groupLabel?: string | null) =>
    invoke<Workspace>("rename_workspace", {
      id,
      name,
      groupLabel: groupLabel ?? null,
    }),
  deleteWorkspace: (id: string) => invoke<void>("delete_workspace", { id }),
  saveWorkspaceLayout: (workspaceId: string, name: string) =>
    invoke<SavedLayout>("save_workspace_layout", { workspaceId, name }),
  restoreWorkspaceLayout: (layoutId: string) =>
    invoke<FloatingWindowState[]>("restore_workspace_layout", { layoutId }),
  deleteSavedLayout: (layoutId: string) =>
    invoke<void>("delete_saved_layout", { layoutId }),

  // Monitors, Shortcuts, Settings & Telemetry
  listMonitors: () => invoke<MonitorInfo[]>("list_monitors"),
  getSettings: () => invoke<AppSettings>("get_settings"),
  updateSettings: (settings: AppSettings) =>
    invoke<AppSettings>("update_settings", { settings }),
  listShortcuts: () => invoke<ShortcutConfig[]>("list_shortcuts"),
  updateShortcut: (
    id: string,
    accelerator: string,
    enabled: boolean
  ) => invoke<ShortcutConfig[]>("update_shortcut", { id, accelerator, enabled }),
  getSystemStats: () => invoke<SystemStats>("get_system_stats"),
  getLogsTail: (lines?: number) =>
    invoke<string[]>("get_logs_tail", { lines: lines ?? 80 }),
  openLogsFolder: () => invoke<void>("open_logs_folder"),
};
