# AGT-01 OD-14 measurement: samples the running hostspd-agent every -Every seconds for -Sec
# seconds and prints CSV (t, cpu % of all cores over the interval, working set MB, private MB,
# handles, threads). Run elevated or as the agent's user. Prints no names.
param([int]$Sec = 300, [int]$Every = 10, [string]$Label = 'idle')
[Threading.Thread]::CurrentThread.CurrentCulture = [Globalization.CultureInfo]::InvariantCulture # decimal points, whatever the lab locale
$p = Get-Process hostspd-agent -ErrorAction Stop | Select-Object -First 1
$cores = [Environment]::ProcessorCount
'label,t,cpu_pct,ws_mb,private_mb,handles,threads'
$p.Refresh(); $c0 = $p.TotalProcessorTime.TotalSeconds; $t0 = Get-Date; $prev = $c0; $tp = $t0
while (((Get-Date) - $t0).TotalSeconds -lt $Sec) {
    Start-Sleep -Seconds $Every
    $p.Refresh(); $now = Get-Date; $c = $p.TotalProcessorTime.TotalSeconds
    $cpu = 100 * ($c - $prev) / (($now - $tp).TotalSeconds * $cores)
    '{0},{1:F0},{2:F3},{3:F1},{4:F1},{5},{6}' -f $Label, ($now - $t0).TotalSeconds, $cpu, ($p.WorkingSet64 / 1MB), ($p.PrivateMemorySize64 / 1MB), $p.HandleCount, $p.Threads.Count
    $prev = $c; $tp = $now
}
$p.Refresh()
'# {0}: mean cpu {1:N3} % of {2} cores over {3:N0} s; peak working set {4:N1} MB' -f $Label, (100 * ($p.TotalProcessorTime.TotalSeconds - $c0) / (((Get-Date) - $t0).TotalSeconds * $cores)), $cores, ((Get-Date) - $t0).TotalSeconds, ($p.PeakWorkingSet64 / 1MB)
