# Building Pattu-Orbit on Windows x64

**Created by Pattu**

## Automated Build via GitHub Actions (Recommended when preserving local Smart App Control)

The workflow at `.github/workflows/release-windows.yml` builds, tests, verifies installation/uninstallation, and packages Pattu-Orbit on Microsoft's `windows-latest` x64 runner:

1. Push this repository to GitHub (branch `main` or tag `v1.0.0`).
2. In GitHub Actions, trigger **Build & Release Pattu-Orbit (Windows x64)** (or push a commit/tag).
3. Download the workflow artifacts:
   - `Pattu-Orbit-Setup.exe` (standalone offline-capable NSIS installer with WebView2 installer embedded)
   - `Pattu-Orbit-Complete.zip` (installer + complete editable source package)

### Configuring Trusted Code Signing (Windows Smart App Control Compatible)

To distribute `Pattu-Orbit-Setup.exe` to Windows 11 machines with **Smart App Control** enabled, both `pattu-orbit.exe` and `Pattu-Orbit-Setup.exe` must be signed using a certificate chaining to the **Microsoft Trusted Root Program**.

#### Option A: SignPath Foundation (Free for Open-Source GitHub Repositories)
1. Apply at [signpath.org](https://signpath.org/) for `https://github.com/PradeepPattu/Pattu-Orbit` (public repository with root `LICENSE` under MIT).
2. In SignPath, create an Organization, Project (`pattu-orbit`), Signing Policy (`release-signing`), and Artifact Configuration that signs Windows executables/NSIS installers.
3. In GitHub **Settings → Secrets and variables → Actions**:
   - Add Secret: `SIGNPATH_API_TOKEN`
   - Add Secret (or Variable): `SIGNPATH_ORGANIZATION_ID`
   - Optional Variables: `SIGNPATH_PROJECT_SLUG` (defaults to `pattu-orbit`), `SIGNPATH_SIGNING_POLICY_SLUG` (defaults to `release-signing`)
4. Re-run **Build & Release Pattu-Orbit (Windows x64)**. The workflow automatically detects `SIGNPATH_API_TOKEN` and signs both `pattu-orbit.exe` and `Pattu-Orbit-Setup.exe` via `signpath/github-action-submit-signing-request@v3`.

#### Option B: Azure Trusted Signing (Microsoft Artifact Signing)
Configure these GitHub repository secrets before tagging a release:
- `AZURE_TENANT_ID`
- `AZURE_CLIENT_ID`
- `AZURE_CLIENT_SECRET`
- `AZURE_SIGNING_ACCOUNT`
- `AZURE_SIGNING_PROFILE`
- `AZURE_SIGNING_ENDPOINT` (optional; defaults to `https://eus.codesigning.azure.net/`)

When Azure Trusted Signing secrets are present, `.github/workflows/release-windows.yml` automatically installs `dotnet sign` and passes `bundle.windows.signCommand` to Tauri so `pattu-orbit.exe` and `Pattu-Orbit-Setup.exe` are signed during build. When no signing secrets are set, it produces an unsigned CI build.

---

## Local Windows x64 Build Instructions

### Prerequisites
1. **Node.js** (v20+ LTS) and `npm`
2. **Rust** (`stable-x86_64-pc-windows-msvc`) via `rustup`
3. **Visual Studio 2022 Build Tools** with **Desktop development with C++** (`cl.exe`, `link.exe`, Windows 10/11 SDK)
4. **Windows ability to execute local build scripts** (`build.rs`) and NSIS (`makensis.exe`, auto-downloaded by Tauri CLI on first bundle if missing)

### Commands
```powershell
npm ci
npx tsc --noEmit
npm test
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
pwsh -File scripts/build-installer.ps1
pwsh -File scripts/package-release.ps1
```
