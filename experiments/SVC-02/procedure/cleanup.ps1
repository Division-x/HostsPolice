# SVC-02 cleanup, over SSH by the lab account after the logs were copied back. Stops the task
# instances first (unregistering does not stop them), kills the run's processes, removes the
# service and the tasks, restores hosts byte-exact from the backup, removes the work folder, and
# prints the final state for comparison with state-before.json.
param([Parameter(Mandatory)][string]$Root, [Parameter(Mandatory)][string]$W)
$hosts = "$env:SystemRoot\System32\drivers\etc\hosts"
foreach ($t in 'hostspd-svc02-run', 'hostspd-svc02-owner') { Stop-ScheduledTask $t -ErrorAction SilentlyContinue }
# The service first, through the SCM: killing its process would leave its ETW session behind.
$stop = 'no service'
if (Get-Service hostspd-detector -ErrorAction SilentlyContinue) {
    sc.exe stop hostspd-detector | Out-Null
    $t = Get-Date; while ((Get-Service hostspd-detector).Status -ne 'Stopped' -and ((Get-Date) - $t).TotalSeconds -lt 30) { Start-Sleep -Milliseconds 200 }
    $s = Get-CimInstance Win32_Service -Filter "Name='hostspd-detector'"
    $stop = "$($s.State) exit $($s.ExitCode)/$($s.ServiceSpecificExitCode)"
    sc.exe delete hostspd-detector | Out-Null
}
$me = @($PID, (Get-CimInstance Win32_Process -Filter "ProcessId=$PID").ParentProcessId)
Get-CimInstance Win32_Process | Where-Object { ($_.CommandLine -like '*\SVC-02\*' -or $_.ExecutablePath -like "$Root\*") -and $_.Name -ne 'sshd.exe' -and $me -notcontains $_.ProcessId } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
Get-ScheduledTask 'hostspd-svc02-*' -ErrorAction SilentlyContinue | Unregister-ScheduledTask -Confirm:$false
if (Test-Path "$W\private\hosts.backup") { [IO.File]::WriteAllBytes($hosts, [IO.File]::ReadAllBytes("$W\private\hosts.backup")); ipconfig /flushdns | Out-Null }
Start-Sleep 1
Remove-Item $Root -Recurse -Force
[ordered]@{
    service_stop     = $stop
    hosts            = (Get-FileHash $hosts).Hash
    services         = @(Get-Service 'hostspd*' -ErrorAction SilentlyContinue | ForEach-Object Name)
    tasks            = @(Get-ScheduledTask 'hostspd*' -ErrorAction SilentlyContinue | ForEach-Object TaskName)
    pipes            = @(Get-ChildItem '\\.\pipe\' | Where-Object Name -like 'hostspd*' | ForEach-Object Name)
    sessions         = @(logman query -ets | Where-Object { $_ -match '^\s*hostspd' })
    test_accounts    = @(Get-LocalUser 'hostspd-user-*' | ForEach-Object { "$($_.Name) enabled=$($_.Enabled)" })
    dnscache         = "$((Get-Service Dnscache).Status)"
    work_folder_gone = -not (Test-Path $Root)
} | ConvertTo-Json
