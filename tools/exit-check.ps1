# Window check: the window opens and closes -Count times while the background
# program (rgbd) keeps running; then rgbd idles for -IdleSeconds. Passes when rgbd's private bytes
# grew by less than -MaxGrowthMB, it idles under 30 MB, and its CPU use stays under 1% of the
# machine. Run it from the project folder with Shimmer RGB already running from the same build (the
# package in dist by default; open the window once, then close it; a window that finds another
# build's rgbd replaces it) showing static colours (no effect, scene or schedule fade, which would
# count as CPU use), and no lighting test under way: rgbd drives the real devices the whole time.
param(
    [int]$Count = 1000,
    [int]$IdleSeconds = 60,
    [double]$MaxGrowthMB = 1.0,
    [string]$Exe = (Join-Path (Split-Path $PSScriptRoot) "dist\Shimmer RGB\shimmer-ui.exe")
)

# closes the window as the user would; says whether it ignored the close or hung on the way out
function Close-Window($ui, $run) {
    $asked = $ui.CloseMainWindow()
    if ($ui.WaitForExit(10000)) { return }
    $ui.Refresh()
    $why = if (-not $asked) { "it had no main window to close" } elseif ($ui.MainWindowHandle -ne 0) { "it kept its window (responding: $($ui.Responding))" } else { "its window went but the program did not end" }
    $ui.Kill()
    throw "The window did not close at $run`: $why."
}
$ErrorActionPreference = "Stop"

function Get-Rgbd {
    $p = @(Get-Process rgbd -ErrorAction SilentlyContinue)
    if ($p.Count -ne 1) { throw "Expected one running rgbd, found $($p.Count). Start Shimmer RGB once first." }
    $p[0]
}
function Get-MB($p) { $p.Refresh(); [math]::Round($p.PrivateMemorySize64 / 1MB, 2) }

$rgbd = Get-Rgbd
# a first open and close, so one-time allocations of the first connection are not counted
$ui = Start-Process $Exe -PassThru
Start-Sleep -Seconds 3
$ui.Refresh()
Close-Window $ui "the first open"
$before = Get-MB $rgbd
Write-Host "rgbd before: $before MB"

for ($i = 1; $i -le $Count; $i++) {
    $ui = Start-Process $Exe -PassThru
    # wait for the titled window (an untitled helper window comes first), then close it as the user would
    $deadline = (Get-Date).AddSeconds(15)
    while ($ui.MainWindowTitle -eq "" -and -not $ui.HasExited -and (Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 100
        $ui.Refresh()
    }
    if ($ui.HasExited) { throw "The window ended on its own at run $i (exit code $($ui.ExitCode))." }
    Start-Sleep -Milliseconds 1500 # as a user would: the window has connected and drawn before the close
    Close-Window $ui "run $i"
    if ($rgbd.HasExited) { throw "rgbd ended at run $i." }
    if ($i % 50 -eq 0) { Write-Host ("run {0}: rgbd {1} MB" -f $i, (Get-MB $rgbd)) }
}

# rgbd frees what a connection used once the window is gone; give it a moment
Start-Sleep -Seconds 5
$after = Get-MB $rgbd
$growth = [math]::Round($after - $before, 2)

$cores = [Environment]::ProcessorCount
$rgbd.Refresh(); $cpu0 = $rgbd.TotalProcessorTime; $t0 = Get-Date
Start-Sleep -Seconds $IdleSeconds
$rgbd.Refresh(); $cpu = ($rgbd.TotalProcessorTime - $cpu0).TotalSeconds / ((Get-Date) - $t0).TotalSeconds / $cores * 100
$idle = Get-MB $rgbd

$results = @(
    @{ Name = "Growth over $Count opens"; Value = "$growth MB"; Ok = $growth -lt $MaxGrowthMB },
    @{ Name = "Idle memory"; Value = "$idle MB"; Ok = $idle -lt 30 },
    @{ Name = "Idle CPU over $IdleSeconds s"; Value = ("{0:N2} %" -f $cpu); Ok = $cpu -lt 1 }
)
foreach ($r in $results) { Write-Host ("{0,-28} {1,10}  {2}" -f $r.Name, $r.Value, $(if ($r.Ok) { "pass" } else { "FAIL" })) }
if ($results.Ok -contains $false) { exit 1 }
