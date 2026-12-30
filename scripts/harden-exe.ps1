# Sets a flag in the program file: Windows then takes the libraries it needs at
# the very start from its own system folder only. Otherwise a file such as
# version.dll in the download folder would be loaded along with the program.
param([Parameter(Mandatory)][string]$Path)
$ErrorActionPreference = "Stop"
$SYSTEM32_ONLY = 0x800          # LOAD_LIBRARY_SEARCH_SYSTEM32
$LOAD_CONFIG_ENTRY = 10         # index in the data directory
$FLAGS_OFFSET = 0x4E            # DependentLoadFlags, 64 bit

$file = [IO.File]::Open((Resolve-Path $Path), 'Open', 'ReadWrite')
try {
    $reader = New-Object IO.BinaryReader($file)
    function Read-At([long]$at, [string]$type) { $file.Position = $at; $reader."Read$type"() }
    $pe = Read-At 0x3C 'UInt32'
    $optional = $pe + 24
    if ((Read-At $optional 'UInt16') -ne 0x20B) { throw "not a 64 bit program" }
    $rva = Read-At ($optional + 112 + 8 * $LOAD_CONFIG_ENTRY) 'UInt32'
    if ($rva -eq 0) { throw "no load configuration" }
    $sections = $optional + (Read-At ($pe + 20) 'UInt16')
    $at = 0
    for ($i = 0; $i -lt (Read-At ($pe + 6) 'UInt16'); $i++) {
        $s = $sections + 40 * $i
        $start = Read-At ($s + 12) 'UInt32'
        if ($rva -ge $start -and $rva -lt $start + (Read-At ($s + 16) 'UInt32')) {
            $at = (Read-At ($s + 20) 'UInt32') + $rva - $start
        }
    }
    if ($at -eq 0 -or (Read-At $at 'UInt32') -lt $FLAGS_OFFSET + 2) { throw "load configuration too short" }
    $before = Read-At ($at + $FLAGS_OFFSET) 'UInt16'
    $file.Position = $at + $FLAGS_OFFSET
    $file.Write([BitConverter]::GetBytes([uint16]$SYSTEM32_ONLY), 0, 2)
    Write-Host ("{0}: DependentLoadFlags 0x{1:X} -> 0x{2:X}" -f (Split-Path $Path -Leaf), $before, $SYSTEM32_ONLY)
}
finally { $file.Dispose() }
