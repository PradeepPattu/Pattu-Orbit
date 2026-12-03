# Pattu-Orbit

**Pattu orbit: Everything floating, everything yours.**  
*Created by Pattu*

Pattu-Orbit is a Windows 10/11 desktop floating workspace manager built with **Tauri 2**, **React**, **TypeScript**, **Rust**, **Microsoft WebView2**, **SQLite**, and **Win32 APIs**.

## Implemented Features

- **Unlimited Independent Floating Windows** (subject to hardware capacity):
  - Unique ID, independent position, size, Pin/Unpin (`HWND_TOPMOST`), Lock/Unlock, Transparency (`SetLayeredWindowAttributes` + translucent glass UI), Minimize/Restore, Duplicate, Close, and Content/Navigation state.
  - Translucent glass theme (Dark & Light) plus Opaque / Performance Mode fallback.
- **Add Window (`+`) System**:
  - New Drop Zone, Open Website, Open File, Open Folder, Duplicate Existing Window, New Workspace.
- **Drag-and-Drop System**:
  - Supports files, folders, PDFs, images, videos, text snippets, website URLs, browser links, `.url` shortcuts, and internal drag-between-windows.
  - **Shortcut Mode** (stores original path only) and **Copy Mode** (copies preserving folder structure into `%LOCALAPPDATA%\Pattu-Orbit-Data\ManagedStorage`).
- **Embedded WebView2 Browser & YouTube Viewer**:
  - Child WebView2 isolation (zero Tauri IPC exposed to external websites), Back/Forward/Refresh, URL bar with scheme validation, YouTube Watch & Embed toggle, external browser fallback, and WebView2 suspension/media pause on minimize/workspace switch.
- **Local File & Folder Explorer**:
  - Browse folders & subfolders, PDF/Image/Video/Audio/Text preview, file metadata, Copy Path, safe confirmed Rename, Open in OS / Reveal in Explorer.
- **Two Independent Fullscreen Modes**:
  - **Mode A (Content Fullscreen)**: expands content inside the floating window without changing window position/size.
  - **Mode B (Window Fullscreen)**: expands only the selected floating window to its monitor; `Escape` restores previous geometry.
- **Workspaces, Saved Layouts, Window Arrangement & Multi-Monitor**:
  - Create/rename/group/switch/delete workspaces, save & restore layouts, snap presets (Left/Right/Top/Bottom/Quadrants/Center), Grid Arrange All, monitor enumeration, and automatic off-screen/disconnected-monitor clamping.
- **Windows System Tray & Global Shortcuts**:
  - Runs in tray when Main Workspace is hidden; `Ctrl+Shift+Space`, `Ctrl+Shift+N`, `Ctrl+Shift+P`, and focus-scoped `Escape` with customization & conflict detection.
- **SQLite Persistence, Telemetry & Diagnostics**:
  - Forward SQLite migrations, WAL mode, automatic backup & recovery on DB corruption, CPU/RAM resource warnings, and sanitized local logs (`%LOCALAPPDATA%\Pattu-Orbit-Data\logs\pattu-orbit.log`).

## Project Layout

- `src/` — React + TypeScript frontend and Vitest tests
- `src-tauri/` — Rust backend, Tauri 2 config, SQLite migrations, Win32 & WebView2 integration, NSIS installer hooks, icons
- `.github/workflows/release-windows.yml` — Windows x64 CI/CD build, test, signing, install verification, and release workflow
- `scripts/` — Icon generator, Windows build script, and `Pattu-Orbit-Complete.zip` packager
- `docs/` — Build instructions, installation/uninstallation guide, dependency licenses, and test status report
