# FX-17 cleanup, run over SSH by the lab account after the logs were copied back.
# Removes the service, the task, any harness process and the whole FX-17 work folder
# (credentials, events, ACLs go with it), then prints the final state for comparison.
param([Parameter(Mandatory)][string]$Root)   # <LAB_ROOT>\Workspace\hostspd\FX-17
$svc = 'hostspd-fx17'
# Stop the task's running instance first: unregistering a task does not stop it (run 1 left an
# orphan run.ps1 that later reconfigured and stopped run 2's service).
Stop-ScheduledTask 'hostspd-fx17-run' -ErrorAction SilentlyContinue
$me = @($PID, (Get-CimInstance Win32_Process -Filter "ProcessId=$PID").ParentProcessId)
Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -like '*\FX-17\*' -and $_.Name -ne 'sshd.exe' -and $me -notcontains $_.ProcessId } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
if (Get-Service $svc -ErrorAction SilentlyContinue) { sc.exe stop $svc | Out-Null; Start-Sleep 2; sc.exe delete $svc | Out-Null }
Get-ScheduledTask 'hostspd-fx17-*' -ErrorAction SilentlyContinue | Unregister-ScheduledTask -Confirm:$false
Get-Process fx17, fx17-harness -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep 1
Remove-Item $Root -Recurse -Force
[ordered]@{
    services         = @(Get-Service 'hostspd*' -ErrorAction SilentlyContinue | ForEach-Object Name)
    tasks            = @(Get-ScheduledTask 'hostspd*' -ErrorAction SilentlyContinue | ForEach-Object TaskName)
    pipes            = @(Get-ChildItem '\\.\pipe\' | Where-Object Name -like 'hostspd*' | ForEach-Object Name)
    fx17_processes   = @(Get-Process fx17 -ErrorAction SilentlyContinue).Count
    test_accounts    = @(Get-LocalUser 'hostspd-user-*' | ForEach-Object { "$($_.Name) enabled=$($_.Enabled)" })
    lanmanserver     = "$((Get-Service LanmanServer).Status)"
    work_folder_gone = -not (Test-Path $Root)
} | ConvertTo-Json
