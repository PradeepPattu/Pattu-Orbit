# Dependency & License Information

**Pattu-Orbit** is authored by **Pattu** and released under the **MIT License**.

## Core Runtime & Framework Dependencies

### Frontend (npm)
- `react`, `react-dom` — MIT License
- `@tauri-apps/api`, `@tauri-apps/plugin-autostart`, `@tauri-apps/plugin-dialog`, `@tauri-apps/plugin-fs`, `@tauri-apps/plugin-global-shortcut`, `@tauri-apps/plugin-opener` — Apache-2.0 / MIT
- `lucide-react` — ISC License

### Backend (Rust / Cargo)
- `tauri`, `tauri-build`, `tauri-plugin-*` — Apache-2.0 / MIT
- `serde`, `serde_json` — Apache-2.0 / MIT
- `rusqlite` (with bundled SQLite) — MIT (SQLite is Public Domain)
- `windows` (`windows-rs`) — Apache-2.0 / MIT
- `sysinfo` — MIT
- `uuid`, `chrono`, `thiserror`, `url`, `walkdir`, `raw-window-handle` — Apache-2.0 / MIT

### Windows System Components
- **Microsoft Edge WebView2 Runtime** — Redistributed via Microsoft WebView2 Runtime installer in compliance with Microsoft WebView2 redistribution terms.
