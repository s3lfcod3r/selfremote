param(
    [switch]$SelfContained = $true,
    [switch]$SkipPortable = $false,
    [switch]$SkipInstaller = $false,
    [switch]$SkipCli = $false,
    [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $PSScriptRoot

# With SELFREMOTE_ANY_SERVER=1 the portable program belongs to the server it is downloaded from.
$anyServer = $env:SELFREMOTE_ANY_SERVER -eq "1"
if (-not $anyServer) { Remove-Item Env:SELFREMOTE_ANY_SERVER -ErrorAction SilentlyContinue }
elseif (-not $SkipInstaller) { throw "Only the portable program can be built for any server: use -SkipInstaller" }

$nativeOutDir = Join-Path $RootDir "build\native-win-x64"
New-Item -ItemType Directory -Force -Path $nativeOutDir | Out-Null

Write-Host "==> 1/5 Building selfremote-core (Rust)..."
# The C runtime goes into the library: a fresh Windows has no vcruntime140.dll.
$env:RUSTFLAGS = "-C target-feature=+crt-static"
cargo rustc --manifest-path (Join-Path $RootDir "Cargo.toml") -p selfremote-core --release --lib --crate-type cdylib
if ($LASTEXITCODE -ne 0) { throw "cargo rustc selfremote-core failed with exit code $LASTEXITCODE" }

if (-not $SkipCli) {
    cargo build --manifest-path (Join-Path $RootDir "Cargo.toml") -p selfremote-cli --release
    if ($LASTEXITCODE -ne 0) { throw "cargo build selfremote-cli failed with exit code $LASTEXITCODE" }
}

$coreDllSrc = Join-Path $RootDir "target\release\selfremote_core.dll"
if (-not (Test-Path $coreDllSrc)) {
    throw "Expected Rust cdylib not found at $coreDllSrc"
}
Copy-Item -Force $coreDllSrc (Join-Path $nativeOutDir "selfremote_core.dll")

$csprojPath = Join-Path $RootDir "apps\windows\Admin\Admin.csproj"
[xml]$csprojXml = Get-Content $csprojPath -Encoding UTF8
$appVersion = ($csprojXml.Project.PropertyGroup.Version | Select-Object -First 1)
if (-not $appVersion) { throw "No version in $csprojPath" }

$verNums = ($appVersion -split '[\.-]' | Select-Object -First 3)
$vMaj = if ($verNums.Count -ge 1) { [int]$verNums[0] } else { 0 }
$vMin = if ($verNums.Count -ge 2) { [int]$verNums[1] } else { 0 }
$vPat = if ($verNums.Count -ge 3) { [int]$verNums[2] } else { 0 }

Write-Host "==> 2/5 Building selfremote_win_media.dll (Media Foundation & DXGI/DWM helper)..."
$cppSrc = Join-Path $RootDir "apps\windows\native\selfremote_win_media.cpp"
$mediaDllOut = Join-Path $nativeOutDir "selfremote_win_media.dll"
$mediaRcPath = Join-Path $nativeOutDir "selfremote_win_media.rc"
@"
1 VERSIONINFO
FILEVERSION $vMaj,$vMin,$vPat,0
PRODUCTVERSION $vMaj,$vMin,$vPat,0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x2L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "SelfCoder\0"
            VALUE "FileDescription", "SelfRemote Media & Capture Helper\0"
            VALUE "FileVersion", "$vMaj.$vMin.$vPat.0\0"
            VALUE "InternalName", "selfremote_win_media.dll\0"
            VALUE "OriginalFilename", "selfremote_win_media.dll\0"
            VALUE "ProductName", "SelfRemote\0"
            VALUE "ProductVersion", "$vMaj.$vMin.$vPat.0\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"@ | Set-Content -Encoding ascii $mediaRcPath

$msvcCl = Get-Command "cl.exe" -ErrorAction SilentlyContinue
$rcExe = Get-Command "rc.exe" -ErrorAction SilentlyContinue
if (-not $msvcCl) { throw "cl.exe not found: run this in a developer prompt of the Visual Studio Build Tools." }

Push-Location $nativeOutDir
try {
    $resArgs = @()
    if ($rcExe) {
        $mediaResPath = Join-Path $nativeOutDir "selfremote_win_media.res"
        & $rcExe.Source /nologo /fo $mediaResPath $mediaRcPath
        if ($LASTEXITCODE -eq 0 -and (Test-Path $mediaResPath)) {
            $resArgs += $mediaResPath
        }
    }
    & $msvcCl.Source /nologo /O2 /EHsc /std:c++17 /DUNICODE /D_UNICODE /LD $cppSrc @resArgs `
        /Fe:$mediaDllOut `
        mfplat.lib mf.lib mfuuid.lib d3d11.lib dxgi.lib dwmapi.lib gdi32.lib user32.lib ole32.lib oleaut32.lib strmiids.lib winmm.lib uuid.lib
    if ($LASTEXITCODE -ne 0) { throw "MSVC cl.exe failed with exit code $LASTEXITCODE" }
}
finally {
    Pop-Location
}

function Test-PublishDirLocked([string]$Dir) {
    if (-not (Test-Path $Dir)) { return $false }
    $probeFiles = @("SelfRemote-Admin.exe", "SelfRemote-Admin.dll", "selfremote_core.dll", "selfremote_win_media.dll", "coreclr.dll")
    foreach ($name in $probeFiles) {
        $fp = Join-Path $Dir $name
        if (Test-Path $fp) {
            try {
                $fs = [System.IO.File]::Open($fp, [System.IO.FileMode]::Open, [System.IO.FileAccess]::ReadWrite, [System.IO.FileShare]::None)
                $fs.Close()
            }
            catch {
                return $true
            }
        }
    }
    return $false
}

$publishDir = if ($OutDir) { $OutDir } else { Join-Path $RootDir "build\SelfRemote-Admin" }
if (Test-PublishDirLocked $publishDir) {
    $candidates = @(
        (Join-Path $RootDir "build\SelfRemote-Admin-v$appVersion"),
        (Join-Path $RootDir "build\SelfRemote-Admin-v$appVersion-stage")
    )
    $chosen = $candidates | Where-Object { -not (Test-PublishDirLocked $_) } | Select-Object -First 1
    if (-not $chosen) {
        throw "All candidate publish directories are locked by running SelfRemote processes. Please close SelfRemote first."
    }
    Write-Host "==> Note: $publishDir is currently in use by a running SelfRemote; leaving it intact and publishing to $chosen ..."
    $publishDir = $chosen
}

if (Test-Path $publishDir) {
    Remove-Item -Recurse -Force $publishDir
}

$scValue = if ($SelfContained) { "true" } else { "false" }
Write-Host "==> 3/5 Publishing the admin program v$appVersion (.NET 10 WPF win-x64, self-contained=$scValue)..."
dotnet publish $csprojPath `
    -c Release `
    -r win-x64 `
    --self-contained $scValue `
    -p:PublishSingleFile=false `
    -p:DebugType=embedded `
    -o $publishDir
if ($LASTEXITCODE -ne 0) { throw "dotnet publish failed with exit code $LASTEXITCODE" }

Copy-Item -Force (Join-Path $nativeOutDir "selfremote_core.dll") (Join-Path $publishDir "selfremote_core.dll")
Copy-Item -Force (Join-Path $nativeOutDir "selfremote_win_media.dll") (Join-Path $publishDir "selfremote_win_media.dll")
# The licence text has to go along with every copy.
Copy-Item -Force (Join-Path $RootDir "LICENSE") (Join-Path $publishDir "LICENSE.txt")

$portablePath = Join-Path $RootDir "build\SelfRemote-Admin.exe"
if (-not $SkipPortable) {
    Write-Host "==> 4/5 Publishing the portable program in one file $portablePath ..."
    $singleDir = Join-Path $RootDir "build\admin-single"
    dotnet publish $csprojPath `
        -c Release `
        -r win-x64 `
        --self-contained true `
        -p:PublishSingleFile=true `
        -p:DebugType=none `
        "-p:NativeDir=$nativeOutDir" `
        "-p:AnyServer=$($anyServer.ToString().ToLower())" `
        -o $singleDir
    if ($LASTEXITCODE -ne 0) { throw "dotnet publish (one file) failed with exit code $LASTEXITCODE" }
    $extra = Get-ChildItem $singleDir -File | Where-Object { $_.Name -ne "SelfRemote-Admin.exe" }
    if ($extra) { throw "The portable program is not one file: $($extra.Name -join ', ')" }
    & (Join-Path $PSScriptRoot "harden-exe.ps1") (Join-Path $singleDir "SelfRemote-Admin.exe")
    if ($anyServer) { & (Join-Path $PSScriptRoot "add-server-room.ps1") (Join-Path $singleDir "SelfRemote-Admin.exe") }
    Copy-Item -Force (Join-Path $singleDir "SelfRemote-Admin.exe") $portablePath
}

$setupPath = Join-Path $RootDir "build\SelfRemote-Admin-Setup.exe"
$installerBuilt = $false
if (-not $SkipInstaller) {
    $isccCmd = Get-Command "ISCC.exe" -ErrorAction SilentlyContinue
    $isccPath = if ($isccCmd) {
        $isccCmd.Source
    }
    else {
        @(
            "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe",
            "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
            "C:\Program Files\Inno Setup 6\ISCC.exe"
        ) | Where-Object { Test-Path $_ } | Select-Object -First 1
    }

    if ($isccPath) {
        Write-Host "==> 5/5 Building Windows Setup installer $setupPath (Inno Setup)..."
        $issFile = Join-Path $RootDir "apps\windows\installer\SelfRemote.iss"
        $outBuildDir = Join-Path $RootDir "build"
        & $isccPath "/Q" "/DMyAppVersion=$appVersion" "/DPublishDir=$publishDir" "/DOutputDir=$outBuildDir" $issFile
        if ($LASTEXITCODE -ne 0) { throw "ISCC.exe failed with exit code $LASTEXITCODE" }
        $installerBuilt = $true

    }
    else {
        Write-Warning "ISCC.exe (Inno Setup 6) not found; skipping Setup.exe installer. Install via: winget install JRSoftware.InnoSetup"
    }
}

Write-Host "==> Done! Standalone Windows app created at:"
Write-Host "    Executable  : $publishDir\SelfRemote-Admin.exe"
if (-not $SkipPortable) {
    Write-Host "    Portable    : $portablePath"
}
if ($installerBuilt) {
    Write-Host "    Installer   : $setupPath"
}
