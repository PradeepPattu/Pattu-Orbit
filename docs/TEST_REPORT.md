# Pattu-Orbit Test & Verification Report

**Generated:** 2026-12-03  
**Environment:** Local Windows 11 x64 (Smart App Control enabled: `VerifiedAndReputablePolicyState = 1`; MSVC Build Tools absent locally)

## 1. Local Verified Checks

| Check | Command | Result | Scope / Notes |
|---|---|---|---|
| TypeScript typecheck | `npx tsc --noEmit` | **PASSED** (exit 0) | Full `src/` React + TypeScript codebase after latest edits |
| Frontend unit & contract tests | `npm test` (`vitest run`) | **PASSED** (3 files, 8 tests) | `url.test.ts` (4), `format.test.ts` (3), `ipc_contract.test.ts` (1) |
| Production frontend bundle | `npm run build` (`vite build`) | **PASSED** | Output built to `dist/` |
| Cargo dependency resolution | `cargo generate-lockfile` + `cargo fetch --locked` | **PASSED** | Locked 503 crates in `src-tauri/Cargo.lock` (`tauri 2.13.0`, `rusqlite 0.32.1`, `sysinfo 0.33.1`, `windows 0.58.0`) |
| Icon & installer bitmap generation | `python scripts/generate-icons.py` | **PASSED** | Generated `32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.png`, `icon.ico`, `header.bmp`, `sidebar.bmp` |
| Rust compile (`cargo check`) | `cargo check --manifest-path src-tauri/Cargo.toml` | **BLOCKED LOCALLY** | Requires MSVC `link.exe` for `build.rs` and execution of unsigned `build-script-build.exe`, which is blocked by local Windows Smart App Control (`os error 4551`) |

## 2. Checks Configured for GitHub Actions (`windows-latest`) — Not Executed Yet

Because **Windows Smart App Control** (`VerifiedAndReputablePolicyState = 1`) is preserved on this computer and no GitHub repository remote is connected yet, the following steps are implemented and configured in `.github/workflows/release-windows.yml` to execute on `windows-latest`:

- `cargo test --manifest-path src-tauri/Cargo.toml --locked --verbose`:
  - `db::tests`: migrations & persistence across reopen, corrupted SQLite recovery/backup, saved layout & file record roundtrip, window state isolation & cascade cleanup
  - `win_native::tests`: snap preset non-overlap, multi-window grid calculation, disconnected monitor fallback & clamping
  - `files::tests`: Shortcut Mode vs Copy Mode nested structure preservation, `.url` parsing, path traversal rejection on rename, folder-first sorting
  - `browser::tests`: HTTP/HTTPS validation, unsafe scheme rejection, YouTube ID extraction & Watch/Embed resolution
  - `shortcuts::tests`: accelerator normalization/validation & duplicate conflict detection
- `npx tauri build --bundles nsis` → produces standalone `Pattu-Orbit-Setup.exe`
- Automated Windows runner verification: silent install (`/S`), Start Menu shortcut check, uninstall registry entry check, launch smoke test, silent upgrade data preservation (`%LOCALAPPDATA%\Pattu-Orbit-Data`), and silent uninstallation (`/S`)
- `scripts/package-release.ps1` → produces `Pattu-Orbit-Complete.zip`

## 3. Known Environment Limitations

- **Local vs. CI execution:** Do not mark Rust compilation, `cargo test`, `Pattu-Orbit-Setup.exe` generation, or install/uninstall verification as passed until `.github/workflows/release-windows.yml` runs on a `windows-latest` runner.
- **Smart App Control Compatibility:** Unsigned CI builds require a trusted Microsoft Root certificate (e.g., Azure Trusted Signing configured via repository secrets) before `Pattu-Orbit-Setup.exe` can launch on Windows 11 systems where Smart App Control is enforced.

