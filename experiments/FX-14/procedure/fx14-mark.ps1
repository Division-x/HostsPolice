# FX-14: record a transition in results\transitions.log, and perform the remote ones.
#   -Label <text>        only record (e.g. a transition done by the owner at the console)
#   -Label dnscache-kill end the Dnscache process; the SCM restarts it (recovery: restart, 1 s)
#   -Label lock          lock the owner's interactive session
param([Parameter(Mandatory)][string]$Out, [Parameter(Mandatory)][string]$Label)
$log = "$Out\results\transitions.log"
$mark = { param($l) [IO.File]::AppendAllText($log, "$([DateTime]::UtcNow.ToFileTimeUtc())`t$l`r`n") }
switch ($Label) {
  'dnscache-kill' {
    $old = (Get-CimInstance Win32_Service -Filter "Name='Dnscache'").ProcessId
    $shared = @(Get-CimInstance Win32_Service | Where-Object ProcessId -eq $old).Count
    if ($shared -ne 1) { & $mark "dnscache-kill-skipped shared_services=$shared"; "skipped: Dnscache shares its process"; break }
    & $mark "dnscache-kill old_pid=$old"
    Stop-Process -Id $old -Force
    $t0 = Get-Date
    do { Start-Sleep -Milliseconds 200; $new = (Get-CimInstance Win32_Service -Filter "Name='Dnscache'") } while (($new.State -ne 'Running' -or $new.ProcessId -eq $old) -and ((Get-Date) - $t0).TotalSeconds -lt 60)
    & $mark "dnscache-running new_pid=$($new.ProcessId) state=$($new.State)"
    "old=$old new=$($new.ProcessId) state=$($new.State) after_s=$([int]((Get-Date) - $t0).TotalSeconds)"
  }
  'lock' {
    $owner = (Get-CimInstance Win32_ComputerSystem).UserName
    Register-ScheduledTask 'hostspd-fx14-lock' -Action (New-ScheduledTaskAction -Execute 'rundll32.exe' -Argument 'user32.dll,LockWorkStation') -Principal (New-ScheduledTaskPrincipal -UserId $owner -LogonType Interactive -RunLevel Limited) -Force | Out-Null
    & $mark 'lock'
    Start-ScheduledTask 'hostspd-fx14-lock'; Start-Sleep 3
    Unregister-ScheduledTask 'hostspd-fx14-lock' -Confirm:$false
    "locked"
  }
  default { & $mark $Label; "marked $Label" }
}
