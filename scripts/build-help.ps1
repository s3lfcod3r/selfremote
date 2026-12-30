# Builds build\help\SelfRemote-Hilfe.exe: one file without installation.
# With SELFREMOTE_ANY_SERVER=1 it belongs to the server it is downloaded from.
$ErrorActionPreference = "Stop"
$anyServer = $env:SELFREMOTE_ANY_SERVER -eq "1"
if (-not $anyServer) { Remove-Item Env:SELFREMOTE_ANY_SERVER -ErrorAction SilentlyContinue }
$root = Split-Path -Parent $PSScriptRoot
$native = Join-Path $root "build\help-native"
$out = Join-Path $root "build\help"
New-Item -ItemType Directory -Force -Path $native | Out-Null

if (-not ((Test-Path "$native\selfremote_core.dll") -and (Test-Path "$native\selfremote_win_media.dll"))) {
    # A fresh Windows has no vcruntime140.dll, so it is built in.
    $env:RUSTFLAGS = "-C target-feature=+crt-static"
    # Without the feature the program could also be used to control others.
    cargo rustc --manifest-path (Join-Path $root "Cargo.toml") -p selfremote-core --release --lib --crate-type cdylib --features help
    if ($LASTEXITCODE) { throw "cargo failed: $LASTEXITCODE" }
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
    Copy-Item -Force (Join-Path $target "release\selfremote_core.dll") $native

    Push-Location $native
    try {
        cl.exe /nologo /O2 /EHsc /std:c++17 /DUNICODE /D_UNICODE /LD (Join-Path $root "apps\windows\native\selfremote_win_media.cpp") `
            /Fe:selfremote_win_media.dll mfplat.lib mf.lib mfuuid.lib d3d11.lib dxgi.lib dwmapi.lib gdi32.lib user32.lib ole32.lib oleaut32.lib strmiids.lib winmm.lib uuid.lib
        if ($LASTEXITCODE) { throw "cl.exe failed: $LASTEXITCODE" }
    }
    finally { Pop-Location }
}
else { Write-Host "Using the native libraries in $native" }

foreach ($dll in Get-ChildItem $native -Filter *.dll) {
    $text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes($dll.FullName))
    if ($text -match "(?i)(vcruntime|msvcp)\d+(_\d+)?\.dll") { throw "$($dll.Name) needs $($Matches[0]), which a fresh Windows does not have" }
}

dotnet publish (Join-Path $root "apps\windows\Hilfe\Hilfe.csproj") -c Release -p:NativeDir=$native -p:AnyServer=$($anyServer.ToString().ToLower()) -o $out
if ($LASTEXITCODE) { throw "dotnet publish failed: $LASTEXITCODE" }

& (Join-Path $PSScriptRoot "harden-exe.ps1") (Join-Path $out "SelfRemote-Hilfe.exe")

if ($anyServer) {
    & (Join-Path $PSScriptRoot "add-server-room.ps1") (Join-Path $out "SelfRemote-Hilfe.exe")
}

# One file means one file: anything next to it would be missing on the other computer.
$files = @(Get-ChildItem $out -File)
if ($files.Count -ne 1) { throw "Expected one file, got: $($files.Name -join ', ')" }
Write-Host ("SelfRemote-Hilfe.exe: {0:N1} MB" -f ($files[0].Length / 1MB))
