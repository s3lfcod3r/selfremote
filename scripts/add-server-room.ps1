# Appends the place where container/src/server-block.js enters the server.
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = "Stop"
$block = [Text.Encoding]::ASCII.GetBytes("SELFREMOTE-SERVER-1`n".PadRight(512))
$file = [IO.File]::Open($Exe, 'Append', 'Write')
try { $file.Write($block, 0, $block.Length) } finally { $file.Dispose() }
