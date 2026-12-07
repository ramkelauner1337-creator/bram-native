$ErrorActionPreference = 'Stop'

$root = Split-Path -Parent $PSScriptRoot
Push-Location $root
try {
    cargo build --release --bin bram-native
    $stageDir = Join-Path $root 'dist\BramNative'
    if (Test-Path $stageDir) { Remove-Item -Recurse -Force $stageDir }
    New-Item -ItemType Directory -Force -Path $stageDir | Out-Null

    Copy-Item (Join-Path $root 'target\release\bram-native.exe') (Join-Path $stageDir 'bram-native.exe')
    Set-Content -Path (Join-Path $stageDir 'README.txt') -Value @"
Bram Native (Windows 11 x64)
- Pure Rust native desktop client (Iced 0.14 + wgpu + Windows DPAPI)
- Zero Electron, zero Tauri, zero WebView2, zero Node.js
- User data directory: %LOCALAPPDATA%\BramNative
"@ -Encoding UTF8

    $zipPath = Join-Path $root 'dist\BramNative-win64.zip'
    if (Test-Path $zipPath) { Remove-Item -Force $zipPath }
    Compress-Archive -Path (Join-Path $stageDir '*') -DestinationPath $zipPath
    Write-Output "Packaged: $zipPath"
} finally {
    Pop-Location
}
