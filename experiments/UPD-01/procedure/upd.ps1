# UPD-01 lab driver (ADR-0032), run elevated over SSH with the lab lock held by run.sh. Test
# harness, not product code. Shared verbs (before, install-qn, uninstall, uac, admin-create,
# switch, logoff, restore, teardown, agents) are INS-04's ed.ps1. ASCII only (PowerShell 5.1).
#   build <ver>           cargo build (test key) + MSI of the source tree src-<ver>
#   drive <args>          writer-drive <args> as the console user, started through the shell
#                         (as the agent is), output to out\drive.txt; does not wait (UAC next)
#   drive-wait            waits up to 120 s for writer-drive's last line, prints its output
#   state                 installed version, the update folder, msiexec processes
#   upgrade-wait <ver>    waits up to 240 s for <ver> to be installed, then 60 s for agents
#   agent-start           starts the installed agent as the console user, through the shell
param([string]$Cmd, [string]$Arg = '')
$W = 'C:\AgentLab\Workspace\hostspd\UPD-01'
$Un = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*'
$user = (Get-CimInstance Win32_ComputerSystem).UserName
function Product { Get-ItemProperty $Un -ErrorAction SilentlyContinue | Where-Object DisplayName -eq 'HostsPolice' }
function Shell([string]$target, [string]$argv, [string]$task) {
  $l = (New-Object -ComObject WScript.Shell).CreateShortcut("$W\out\$task.lnk")
  $l.TargetPath = $target; $l.Arguments = $argv; $l.Save()
  $a = New-ScheduledTaskAction -Execute "$env:SystemRoot\explorer.exe" -Argument "`"$W\out\$task.lnk`""
  $p = New-ScheduledTaskPrincipal -UserId $user -LogonType Interactive -RunLevel Limited
  Register-ScheduledTask -TaskName "hostspd-upd01-$task" -Action $a -Principal $p -Force | Out-Null
  Start-ScheduledTask -TaskName "hostspd-upd01-$task"; Start-Sleep 3
  Unregister-ScheduledTask -TaskName "hostspd-upd01-$task" -Confirm:$false -ErrorAction SilentlyContinue
}
switch ($Cmd) {
  'build' {
    $src = "$W\src-$Arg"; Push-Location $src
    try {
      $env:CARGO_TARGET_DIR = "$W\target"; $env:RUSTFLAGS = '--cfg hostspd_update_test_key'
      cargo metadata --format-version 1 > $null
      cargo build --release --locked -p hostspd-service -p hostspd-agent -p hostspd-writer 2>&1 | Select-Object -Last 2
      cargo build --release --locked -p hostspd-win --features ui --example writer-drive 2>&1 | Select-Object -Last 1
      if ($LASTEXITCODE) { "build failed"; exit 1 }
      Copy-Item "$W\target\release\examples\writer-drive.exe" "$W\writer-drive.exe" -Force
      & .\installer\build.ps1 -BinDir "$W\target\release" -OutDir "$W\msi-$Arg" | Select-Object -Last 3
      Copy-Item "$W\msi-$Arg\HostsPolice-$Arg-x64.msi" "$W\" -Force
      "built HostsPolice-$Arg-x64.msi sha256=$((Get-FileHash "$W\HostsPolice-$Arg-x64.msi").Hash)"
    } finally { Pop-Location }
  }
  'drive' {
    New-Item -ItemType Directory -Force "$W\out" | Out-Null
    icacls "$W\out" /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
    icacls $W /grant '*S-1-5-32-545:(OI)(CI)RX' | Out-Null
    Remove-Item "$W\out\drive.txt" -ErrorAction SilentlyContinue
    Shell "$env:SystemRoot\System32\cmd.exe" "/c `"`"$W\writer-drive.exe`" $Arg > `"$W\out\drive.txt`" 2>&1`"" 'drive'
    "writer-drive $Arg started as $($user -replace '^.*\\', '' -replace '^(?!hostspd-).*$', '<owner>')"
  }
  'drive-wait' {
    $t = Get-Date
    do { Start-Sleep 2; $o = Get-Content "$W\out\drive.txt" -ErrorAction SilentlyContinue } while (-not ($o -match '^(writer_exit|failure)=') -and ((Get-Date) - $t).TotalSeconds -lt 120)
    if (-not $o) { 'drive: no output in 120 s' } else { $o }
    Get-Process writer-drive, consent -ErrorAction SilentlyContinue | Stop-Process -Force
  }
  'state' {
    $p = Product; "installed: $(if ($p) { $p.DisplayVersion } else { 'none' })"
    $u = "$env:ProgramData\hostspd\update"
    if (Test-Path $u) {
      "update folder: owner=$((Get-Acl $u).Owner -replace '^.*\\', '') sddl=$((Get-Acl $u).Sddl)"
      Get-ChildItem $u | ForEach-Object { "  $($_.Name) size=$($_.Length) sha256=$((Get-FileHash $_.FullName).Hash)" }
    } else { 'update folder: none' }
    "msiexec running: $(@(Get-Process msiexec -ErrorAction SilentlyContinue).Count)"
  }
  'upgrade-wait' {
    $t = Get-Date
    do { Start-Sleep 3; $v = (Product).DisplayVersion } while ($v -ne $Arg -and ((Get-Date) - $t).TotalSeconds -lt 240)
    "installed: $v after $([int]((Get-Date) - $t).TotalSeconds) s"
    $t = Get-Date
    do { Start-Sleep 3; $a = @(Get-Process hostspd-agent -IncludeUserName -ErrorAction SilentlyContinue | Where-Object UserName -eq $user) } while (-not $a -and ((Get-Date) - $t).TotalSeconds -lt 60)
    foreach ($x in $a) { "agent of the console user started $($x.StartTime.ToString('HH:mm:ss')) exe sha256=$((Get-FileHash $x.Path).Hash)" }
    "installed agent sha256=$((Get-FileHash "$env:ProgramFiles\hostspd\hostspd-agent.exe").Hash)"
  }
  'agent-start' {
    Shell "$env:ProgramFiles\hostspd\hostspd-agent.exe" '' 'agent'; Start-Sleep 5
    $a = @(Get-Process hostspd-agent -IncludeUserName -ErrorAction SilentlyContinue | Where-Object UserName -eq $user)
    "agents of the console user: $($a.Count) started $(($a | ForEach-Object { $_.StartTime.ToString('HH:mm:ss') }) -join ',')"
  }
}
