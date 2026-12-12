# Soak test (docs/testing.md): samples the background program (rgbd) every -IntervalSeconds for
# -Hours: private bytes, handle count and thread count, into a CSV. Then, after the -WarmupHours,
# fits a straight line to each and prints the slopes with pass or FAIL: private bytes must grow by
# less than -MaxSlopeMB per hour, handles by less than -MaxHandleSlope per hour.
# Start Shimmer RGB first with the lighting to test (an effect at full frame rate), close the window,
# then run this from the project folder. Stopping it early (Ctrl+C) keeps the CSV; run again with
# -Report <csv> to get the slopes of what was recorded.
param(
    [double]$Hours = 72,
    [int]$IntervalSeconds = 60,
    [double]$WarmupHours = 1,
    [double]$MaxSlopeMB = 1.0,
    [double]$MaxHandleSlope = 1.0,
    [string]$Csv = (Join-Path (Split-Path $PSScriptRoot) ("target\soak\soak-{0:yyyyMMdd-HHmm}.csv" -f (Get-Date))),
    [string]$Report = ""
)
$ErrorActionPreference = "Stop"

# Least-squares slope of y over x.
function Get-Slope([double[]]$x, [double[]]$y) {
    $n = $x.Count
    if ($n -lt 2) { return [double]::NaN }
    $mx = ($x | Measure-Object -Average).Average
    $my = ($y | Measure-Object -Average).Average
    $num = 0.0; $den = 0.0
    for ($i = 0; $i -lt $n; $i++) {
        $num += ($x[$i] - $mx) * ($y[$i] - $my)
        $den += ($x[$i] - $mx) * ($x[$i] - $mx)
    }
    if ($den -eq 0) { return 0.0 }
    $num / $den
}

function Show-Report([string]$path) {
    # the file is written with invariant numbers; read them the same way
    [Threading.Thread]::CurrentThread.CurrentCulture = [cultureinfo]::InvariantCulture
    $rows = @(Import-Csv $path | Where-Object { [double]$_.Hours -ge $WarmupHours })
    if ($rows.Count -lt 10) { Write-Host "Not enough samples after the $WarmupHours h warm-up ($($rows.Count))."; return }
    $x = [double[]]($rows | ForEach-Object { [double]$_.Hours })
    $mb = Get-Slope $x ([double[]]($rows | ForEach-Object { [double]$_.PrivateMB }))
    $handles = Get-Slope $x ([double[]]($rows | ForEach-Object { [double]$_.Handles }))
    $threads = Get-Slope $x ([double[]]($rows | ForEach-Object { [double]$_.Threads }))
    $span = [math]::Round($x[-1] - $x[0], 1)
    $verdict = { param($ok) if ($ok) { "pass" } else { "FAIL" } }
    Write-Host ("Samples: {0} over {1} h after warm-up ({2})" -f $rows.Count, $span, $path)
    Write-Host ("Private bytes: {0:N3} MB/h  {1}" -f $mb, (& $verdict ($mb -lt $MaxSlopeMB)))
    Write-Host ("Handles: {0:N2} per hour  {1}" -f $handles, (& $verdict ($handles -lt $MaxHandleSlope)))
    Write-Host ("Threads: {0:N2} per hour" -f $threads)
}

if ($Report) { Show-Report $Report; return }

$p = @(Get-Process rgbd -ErrorAction SilentlyContinue)
if ($p.Count -ne 1) { throw "Expected one running rgbd, found $($p.Count). Start Shimmer RGB first." }
$rgbd = $p[0]
New-Item -ItemType Directory -Force (Split-Path $Csv) | Out-Null
"Time,Hours,PrivateMB,Handles,Threads" | Out-File -Encoding utf8 $Csv
$start = Get-Date
Write-Host "Sampling rgbd (process $($rgbd.Id)) every $IntervalSeconds s for $Hours h into $Csv"
while (((Get-Date) - $start).TotalHours -lt $Hours) {
    $rgbd.Refresh()
    if ($rgbd.HasExited) { throw "rgbd ended after $([math]::Round(((Get-Date) - $start).TotalHours, 2)) h; the CSV keeps what was recorded." }
    $h = ((Get-Date) - $start).TotalHours
    [string]::Format([cultureinfo]::InvariantCulture, "{0:s},{1:F4},{2:F2},{3},{4}", (Get-Date), $h, ($rgbd.PrivateMemorySize64 / 1MB), $rgbd.HandleCount, $rgbd.Threads.Count) | Out-File -Append -Encoding utf8 $Csv
    Start-Sleep -Seconds $IntervalSeconds
}
Show-Report $Csv
