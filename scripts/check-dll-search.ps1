# Puts copies of system libraries next to the help program and starts it. None
# of them may be loaded: in a download folder they could come from anybody.
param([Parameter(Mandatory)][string]$Exe, [int]$Seconds = 14)
$ErrorActionPreference = "Stop"
$system = "$env:SystemRoot\System32"
# Windows itself always takes these from the system folder, or cannot run a second copy.
$key = Get-Item 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\KnownDLLs'
$skip = @($key.GetValueNames() | ForEach-Object { "$($key.GetValue($_))".ToLower() })
$core = '^(ntdll|kernel32|kernelbase|ucrtbase|win32u|gdi32full|msvcp_win|bcryptprimitives|apphelp)\.'

function Get-LoadedFiles([string]$folder) {
    $seen = @{}
    $process = Start-Process (Join-Path $folder (Split-Path $Exe -Leaf)) -PassThru
    $end = (Get-Date).AddSeconds($Seconds)
    while ((Get-Date) -lt $end -and -not $process.HasExited) {
        try { $process.Refresh(); foreach ($m in $process.Modules) { $seen[$m.FileName] = $true } } catch { }
        Start-Sleep -Milliseconds 60
    }
    if ($process.HasExited) { throw "The program ended by itself, code $($process.ExitCode)" }
    Stop-Process -Id $process.Id -Force
    $process.WaitForExit()
    return @($seen.Keys)
}

$work = Join-Path ([IO.Path]::GetTempPath()) "dll-search-$PID"
$clean = (New-Item -ItemType Directory "$work\clean").FullName
$dirty = (New-Item -ItemType Directory "$work\dirty").FullName
$refused = (New-Item -ItemType Directory "$work\refused").FullName
Copy-Item $Exe $clean
Copy-Item $Exe $dirty
Copy-Item $Exe $refused
$loaded = Get-LoadedFiles $clean
$packed = @($loaded | Where-Object { $_ -like '*\.net\*.dll' })
$names = $loaded | Where-Object { $_ -like "$system\*.dll" } |
    ForEach-Object { (Split-Path $_ -Leaf).ToLower() } |
    Where-Object { $skip -notcontains $_ -and $_ -notmatch $core } | Sort-Object -Unique
if (@($names).Count -lt 10) { throw "Only $(@($names).Count) libraries seen, the check would prove nothing" }
# Asked for by many programs, but only in some situations.
$names = @($names) + 'version.dll', 'profapi.dll', 'cryptsp.dll', 'winmm.dll', 'd3d11.dll', 'dxgi.dll', 'mfplat.dll' | Sort-Object -Unique
foreach ($n in $names) { if (Test-Path "$system\$n") { Copy-Item "$system\$n" $dirty } }
# The program's own libraries under their real names must not be replaceable either.
if (-not $packed) { throw "No packed libraries seen" }
foreach ($file in $packed) { Copy-Item $file $dirty }
# .NET itself would take this one. The program has to notice it and stop.
Remove-Item "$dirty\bcrypt.dll"
Copy-Item "$system\bcrypt.dll" $refused
if (-not ($packed -like '*\selfremote_core.dll')) { throw "The core was never loaded, the check would prove nothing" }
$stopped = Get-LoadedFiles $refused
if ($stopped -like "$refused\*.dll") { throw "Loaded the foreign BCrypt.dll" }
if ($stopped -like '*\selfremote_core.dll') { throw "Started next to a foreign BCrypt.dll" }
Write-Host "RESULT stops next to a foreign BCrypt.dll without loading it"
$own = Get-LoadedFiles $dirty | Where-Object { $_ -like "$dirty\*.dll" } | ForEach-Object { Split-Path $_ -Leaf }
Write-Host "RESULT tried $(@($names).Count) + $($packed.Count) packed, loaded from the own folder: $(@($own).Count) $own"
if ($own) { exit 1 }
