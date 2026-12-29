param([switch]$TestOnly)
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$manifest = Join-Path $root 'core-rust\Cargo.toml'
$pluginDir = Join-Path $root 'unity-client\Assets\Plugins\x86_64'

# Use Cargo from PATH, then the standard rustup location, then the author's portable toolchain.
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    $userCargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
    if (Test-Path -LiteralPath $userCargo) {
        $env:PATH = "$(Split-Path -Parent $userCargo);$env:PATH"
    } elseif (Test-Path -LiteralPath 'D:\PlanetColony\.tools\cargo\bin\cargo.exe') {
        $env:CARGO_HOME = 'D:\PlanetColony\.tools\cargo'
        if (Test-Path -LiteralPath 'D:\PlanetColony\.tools\rustup') { $env:RUSTUP_HOME = 'D:\PlanetColony\.tools\rustup' }
        $env:PATH = "$env:CARGO_HOME\bin;$env:PATH"
    } else {
        throw 'cargo not found. Install Rust >= 1.80 (https://rustup.rs) and reopen the terminal, or add %USERPROFILE%\.cargo\bin to PATH.'
    }
}
$tmp = Join-Path $root 'core-rust\target\tmp'
New-Item -ItemType Directory -Force -Path $tmp | Out-Null
$env:TMP = $tmp
$env:TEMP = $tmp

Push-Location $root
try {
    Write-Host '== cargo test =='
    & cargo test --manifest-path $manifest --quiet
    if ($LASTEXITCODE -ne 0) { throw "cargo test failed with exit code $LASTEXITCODE" }
    if ($TestOnly) { return }
    Write-Host '== cargo build --release =='
    & cargo build --manifest-path $manifest --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed with exit code $LASTEXITCODE" }
    New-Item -ItemType Directory -Force -Path $pluginDir | Out-Null
    Copy-Item -LiteralPath (Join-Path $root 'core-rust\target\release\dark_colony_core.dll') -Destination (Join-Path $pluginDir 'dark_colony_core.dll') -Force
    $dll = Get-Item -LiteralPath (Join-Path $pluginDir 'dark_colony_core.dll')
    Write-Host ("OK: {0} ({1:N0} bytes)" -f $dll.FullName, $dll.Length)
} finally {
    Pop-Location
}
