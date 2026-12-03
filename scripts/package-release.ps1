param(
    [string]$InstallerPath = "dist-release/Pattu-Orbit-Setup.exe",
    [string]$OutputZip = "dist-release/Pattu-Orbit-Complete.zip"
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$ResolvedInstaller = Resolve-Path $InstallerPath -ErrorAction Stop

$Staging = Join-Path ([System.IO.Path]::GetTempPath()) ("pattu-orbit-pkg-" + [Guid]::NewGuid().ToString("N"))
$SourceDir = Join-Path $Staging "source"
New-Item -ItemType Directory -Force -Path $SourceDir | Out-Null

try {
    # Copy installer at root of archive
    Copy-Item $ResolvedInstaller.Path (Join-Path $Staging "Pattu-Orbit-Setup.exe") -Force

    # Copy clean editable source tree excluding build/install caches
    $excludeDirs = @("node_modules", "target", "dist", "dist-release", ".git")
    Get-ChildItem -Path $Root -Force | Where-Object { $excludeDirs -notcontains $_.Name } | ForEach-Object {
        if ($_.PSIsContainer) {
            if ($_.Name -eq "src-tauri") {
                $dstTauri = Join-Path $SourceDir "src-tauri"
                New-Item -ItemType Directory -Force -Path $dstTauri | Out-Null
                Get-ChildItem $_.FullName -Force | Where-Object { $_.Name -ne "target" -and $_.Name -ne "tauri.signing.json" } | ForEach-Object {
                    Copy-Item $_.FullName (Join-Path $dstTauri $_.Name) -Recurse -Force
                }
            } else {
                Copy-Item $_.FullName (Join-Path $SourceDir $_.Name) -Recurse -Force
            }
        } else {
            Copy-Item $_.FullName (Join-Path $SourceDir $_.Name) -Force
        }
    }

    $outParent = Split-Path -Parent $OutputZip
    if ($outParent) {
        New-Item -ItemType Directory -Force -Path $outParent | Out-Null
    }
    if (Test-Path $OutputZip) {
        Remove-Item $OutputZip -Force
    }

    Compress-Archive -Path "$Staging\*" -DestinationPath $OutputZip -CompressionLevel Optimal
    Write-Host "Packaged complete deliverable ZIP: $OutputZip"
}
finally {
    Remove-Item -Recurse -Force $Staging -ErrorAction SilentlyContinue
}
