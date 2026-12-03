param(
    [string]$OutputDir = "dist-release"
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Push-Location $Root

try {
    Write-Host "=== Pattu-Orbit Windows x64 Build ==="
    npm ci
    npx tsc --noEmit
    npm test
    npm run build
    cargo test --manifest-path src-tauri/Cargo.toml
    npx tauri build --bundles nsis

    New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
    $nsisExe = Get-ChildItem "src-tauri/target/release/bundle/nsis/*.exe" | Select-Object -First 1
    if (-not $nsisExe) {
        throw "NSIS installer EXE was not produced in src-tauri/target/release/bundle/nsis."
    }
    $destExe = Join-Path $OutputDir "Pattu-Orbit-Setup.exe"
    Copy-Item $nsisExe.FullName $destExe -Force
    Write-Host "Created standalone installer: $destExe"
}
finally {
    Pop-Location
}
