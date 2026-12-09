# Headless check of the right-click entry on Windows, through Explorer's own
# shell API (no clicks, no Luna window). Build first:
#   cargo build -p luna-shell --example menu_probe
# Then: powershell -File crates\luna-shell\tests\menu_probe.ps1
# Adds the entry for this user (pointing at the probe) and removes it at the end.
$ErrorActionPreference = 'Stop'
$probe = Join-Path $PSScriptRoot '..\..\..\target\debug\examples\menu_probe.exe' | Resolve-Path
$out = Join-Path $env:TEMP 'luna-menu-probe.txt'
$root = Join-Path $env:TEMP ("luna-menu-probe-" + [guid]::NewGuid())
New-Item -ItemType Directory "$root\A001", "$root\B001" | Out-Null
Remove-Item $out -ErrorAction SilentlyContinue

# The probe has no console, so PowerShell wouldn't wait for it on its own.
function Probe($arg) { (Start-Process $probe $arg -Wait -PassThru).ExitCode }

function Invoke-Entry {
    $items = (New-Object -ComObject Shell.Application).Namespace($root).Items()
    $items.InvokeVerbEx('Luna.CreateReport')
}
function Wait-Lines($n) {
    for ($i = 0; $i -lt 100; $i++) {
        if ((Test-Path $out) -and @(Get-Content $out).Count -ge $n) { return ,@(Get-Content $out) }
        Start-Sleep -Milliseconds 200
    }
    throw "no folders arrived"
}

$fail = $false
try {
    Probe install | Out-Null
    "installed: " + ((Probe installed) -eq 0)

    # 1. Luna not running: COM starts the probe with -Embedding.
    Invoke-Entry
    $lines = Wait-Lines 1
    "not running -> $($lines[0])"
    $first = $lines[0].Split("`t")
    if (@($first[1].Split('|')).Count -ne 2) { "FAIL: expected both folders in one call"; $fail = $true }

    # 2. Luna already running: the same process gets the next selection.
    Invoke-Entry
    $lines = Wait-Lines 2
    "running     -> $($lines[1])"
    if ($lines[1].Split("`t")[0] -ne $first[0]) { "FAIL: a second process got it"; $fail = $true }
}
finally {
    Probe remove | Out-Null
    "after remove: " + ((Probe installed) -eq 0)
    Get-Process menu_probe -ErrorAction SilentlyContinue | Stop-Process
    Remove-Item -Recurse $root
}
if ($fail) { exit 1 } else { "PASS" }
