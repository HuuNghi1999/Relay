# Builds Relay, installs it over the previous version, and removes the loose
# build outputs so exactly one runnable copy exists (Start Menu > Relay).
# Account data in %APPDATA%\com.relay.desktop and Credential Manager is not touched.

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$release = Join-Path $root 'src-tauri\target\release'
$installed = Join-Path $env:LOCALAPPDATA 'Relay\relay-desktop.exe'

# The running app locks its files.
Get-Process relay-desktop -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 1

Push-Location $root
try {
    npm run tauri build
    if ($LASTEXITCODE -ne 0) { throw "Build failed with exit code $LASTEXITCODE" }
}
finally {
    Pop-Location
}

$setup = Get-ChildItem (Join-Path $release 'bundle\nsis') -Filter '*-setup.exe' |
    Sort-Object LastWriteTime -Descending |
    Select-Object -First 1
if (-not $setup) { throw 'Installer not found after build' }

$install = Start-Process $setup.FullName -ArgumentList '/S' -PassThru -Wait
if ($install.ExitCode -ne 0) { throw "Installer failed with exit code $($install.ExitCode)" }
if (-not (Test-Path $installed)) { throw "Installed app not found at $installed" }

# Remove every other runnable copy (compile caches stay, so rebuilds are fast).
$loose = @(
    (Join-Path $release 'relay-desktop.exe'),
    (Join-Path $release 'bundle'),
    (Join-Path $root 'src-tauri\target\debug\relay-desktop.exe')
)
foreach ($path in $loose) {
    if (Test-Path $path) { Remove-Item $path -Recurse -Force }
}

Start-Process $installed
"Installed and started: $installed"
