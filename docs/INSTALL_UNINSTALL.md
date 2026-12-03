# Pattu-Orbit Installation & Uninstallation Guide

**Pattu orbit: Everything floating, everything yours.** — *Created by Pattu*

## System Requirements

- Windows 10 (x64) or Windows 11 (x64)
- Microsoft Edge WebView2 Runtime (embedded in `Pattu-Orbit-Setup.exe` for offline installation if missing)
- No Node.js, Rust, npm, or developer tools required

## Installation

1. Download **`Pattu-Orbit-Setup.exe`**.
2. Double-click **`Pattu-Orbit-Setup.exe`**.
3. Follow the setup wizard (creates a Start Menu entry and optional Desktop shortcut, registers Pattu-Orbit in Windows Installed Apps, and installs WebView2 Runtime if not already present).
4. Launch **Pattu-Orbit** from the Start Menu or Desktop shortcut.

> **Note on Windows Smart App Control:** Unsigned builds are intended for CI/testing. Public end-user distribution on Windows 11 systems with Smart App Control enforced requires `Pattu-Orbit-Setup.exe` to be signed with a Microsoft-trusted code signing certificate (see `docs/BUILD_WINDOWS.md`).

## User Data Location & Upgrades

- Application binaries install to `%LOCALAPPDATA%\Pattu-Orbit`.
- Workspaces, SQLite database (`pattu-orbit.db`), settings, logs, and Copy Mode managed storage live separately at **`%LOCALAPPDATA%\Pattu-Orbit-Data`**.
- Running a newer `Pattu-Orbit-Setup.exe` upgrades the application while preserving all user data in `%LOCALAPPDATA%\Pattu-Orbit-Data`.

## Uninstallation

1. Open **Windows Settings → Apps → Installed apps** (or **Control Panel → Programs and Features**).
2. Select **Pattu-Orbit** and click **Uninstall**.
3. During interactive uninstallation, Pattu-Orbit asks whether you want to **keep** `%LOCALAPPDATA%\Pattu-Orbit-Data` (recommended, selected via **Yes**) or permanently delete your local workspaces and managed copies (**No**).
