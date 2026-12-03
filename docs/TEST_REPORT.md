# Pattu-Orbit Test & Verification Report

**Generated:** 2026-12-03  
**Environment:** Local Windows 11 x64 (Smart App Control enabled: `VerifiedAndReputablePolicyState = 1`; MSVC Build Tools absent locally)

## 1. Local Verified Checks

| Check | Command | Result | Scope / Notes |
|---|---|---|---|
| TypeScript typecheck | `npx tsc --noEmit` | **PASSED** (exit 0) | Full `src/` React + TypeScript codebase |
| Production frontend bundle | `npm run build` (`vite build`) | **PASSED** (4.24s) | Output built to `dist/` (`309.10 kB` JS, `5.41 kB` CSS) |
| Frontend unit & contract tests | `npm test` (`vitest run`) | **PASSED** | `url.test.ts` (4 tests), `format.test.ts` (3 tests), `ipc_contract.test.ts` (1 test) |
| Icon & installer bitmap generation | `python scripts/generate-icons.py` | **PASSED** | Generated `32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.png`, `icon.ico`, `header.bmp`, `sidebar.bmp` |

## 2. Checks Configured for GitHub Actions (`windows-latest`) — Not Executed Locally

Because **Windows Smart App Control** (`VerifiedAndReputablePolicyState = 1`) is preserved on this computer (blocking unsigned `build.rs` and compiled `.exe` execution with `os error 4551`) and MSVC C++ Build Tools (`cl.exe`/`link.exe`) are not installed locally, the following steps are implemented and configured in `.github/workflows/release-windows.yml` to run on `windows-latest`:

- `cargo test --manifest-path src-tauri/Cargo.toml`:
  - `db::tests`: migrations & persistence across reopen, corrupted SQLite recovery/backup, saved layout & file record roundtrip, window state isolation & cascade cleanup
  - `win_native::tests`: snap preset non-overlap, multi-window grid calculation, disconnected monitor fallback & clamping
  - `files::tests`: Shortcut Mode vs Copy Mode nested structure preservation, `.url` parsing, path traversal rejection on rename, folder-first sorting
  - `browser::tests`: HTTP/HTTPS validation, unsafe scheme rejection, YouTube ID extraction & Watch/Embed resolution
  - `shortcuts::tests`: accelerator normalization/validation & duplicate conflict detection
- `npx tauri build --bundles nsis` → produces standalone `Pattu-Orbit-Setup.exe`
- Automated Windows runner verification: silent install (`/S`), uninstall registry entry verification, launch smoke test, silent upgrade data preservation, and silent uninstallation (`/S`)
- `scripts/package-release.ps1` → produces `Pattu-Orbit-Complete.zip`

## 3. Known Environment Limitations to Verify Manually After CI Build

- **Interactive Desktop GUI / Multi-Monitor / WebView2 Rendering**: Headless `windows-latest` CI runners verify compilation, unit tests, silent NSIS installation, registry metadata, and process startup; interactive multi-monitor dragging, physical hotkey pressing, live YouTube playback, and tray UI interaction should be tested on a signed build (or a Windows 10/11 test machine) once `Pattu-Orbit-Setup.exe` is produced by GitHub Actions.
- **Smart App Control Compatibility**: Unsigned CI builds require a trusted Microsoft Root certificate (e.g., Azure Trusted Signing configured via repository secrets) before `Pattu-Orbit-Setup.exe` can launch on Windows 11 systems where Smart App Control is enforced.
