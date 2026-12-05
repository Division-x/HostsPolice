# FX-06: cross-user / cross-session attribution of the PoC monitor. Lab lock required.
# Phase 1: monitor = interactive user, session 1, elevated. Phase 2: monitor = hostspd-plu,
# session 1, NOT admin (Performance Log Users). Stimuli from 6-7 identities run concurrently.
param([Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
$root = 'C:\ProgramData\hostspd-poc'; $o = "$root\out"
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
$baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
$exe = "$root\poc-hostspd-monitor.exe"
New-Item -ItemType Directory -Force $Out | Out-Null
Copy-Item (Join-Path $PSScriptRoot 'stim.ps1'), (Join-Path $PSScriptRoot 'launch-as.ps1') $root -Force
if ((Get-FileHash $hosts).Hash -ne $baseline) { throw 'hosts not at baseline' }
$me = (Get-CimInstance Win32_ComputerSystem).UserName
function NewPw { (-join ((48..57) + (65..90) + (97..122) | Get-Random -Count 24 | % { [char]$_ })) + '!a1' }
$pw = @{ 'hostspd-std' = (NewPw); 'hostspd-plu' = (NewPw) }
foreach ($u in $pw.Keys) { Set-LocalUser $u -Password (ConvertTo-SecureString $pw[$u] -AsPlainText -Force) }
function Task($name, $cmd, $user, $logon, $run = 'Highest') {
  $a = New-ScheduledTaskAction -Execute 'powershell.exe' -Argument "-NoProfile -ExecutionPolicy Bypass $cmd" -WorkingDirectory $root
  $s = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -ExecutionTimeLimit (New-TimeSpan -Minutes 5)
  if ($logon -eq 'Password') { Register-ScheduledTask -TaskName $name -Action $a -Settings $s -User $user -Password $pw[$user] -Force | Out-Null }
  else { $p = New-ScheduledTaskPrincipal -UserId $user -LogonType $logon -RunLevel $run; Register-ScheduledTask -TaskName $name -Action $a -Settings $s -Principal $p -Force | Out-Null }
  Start-ScheduledTask $name
}
function Secret($lines) { $f = "$root\secret-$(Get-Random).txt"; Set-Content $f $lines; icacls $f /inheritance:r /grant '*S-1-5-32-544:F' | Out-Null; $f }
function Stims($phase) {
  $st = "-File $root\stim.ps1"
  Task "hostspd-fx06-s1admin" "$st -Name own-a.hostspd.test -Label $phase-s1-me-elevated" $me 'Interactive' 'Highest'
  Task "hostspd-fx06-s1lim" "$st -Name own-b.hostspd.test -Label $phase-s1-me-limited" $me 'Interactive' 'Limited'
  Task "hostspd-fx06-sys" "$st -Name x-sys.hostspd.test -Label $phase-s0-system" 'NT AUTHORITY\SYSTEM' 'ServiceAccount'
  Task "hostspd-fx06-plub" "$st -Name x-plub.hostspd.test -Label $phase-s0-plu-batch" 'hostspd-plu' 'Password'
  $sec = Secret @("hostspd-std|$($pw['hostspd-std'])|$st -Name x-std.hostspd.test -Label $phase-s1-std",
                  "hostspd-plu|$($pw['hostspd-plu'])|$st -Name plu-self.hostspd.test -Label $phase-s1-plu")
  Task "hostspd-fx06-launch" "-File $root\launch-as.ps1 -Secret $sec" $me 'Interactive' 'Highest'
  & "$root\stim.ps1" -Name x-ssh.hostspd.test -Label "$phase-s0-ssh"
  Start-Sleep 12
}
try {
  Remove-Item "$o\*" -Force -ErrorAction SilentlyContinue
  $fix = "`r`n# hostspd FX-06 fixture`r`n" + ((@('own-a','own-b','x-sys','x-plub','x-std','plu-self','x-ssh') | % { $i = 70 + [array]::IndexOf(@('own-a','own-b','x-sys','x-plub','x-std','plu-self','x-ssh'), $_); "192.0.2.$i $_.hostspd.test" }) -join "`r`n")
  Add-Content -LiteralPath $hosts -Value $fix -Encoding ascii
  Start-Sleep 2; ipconfig /flushdns | Out-Null
  # The monitor is a GUI-subsystem binary: only Start-Process -Redirect* captures its output.
  # Phase 1: monitor as the interactive user, elevated, session 1.
  Task 'hostspd-fx06-mon' "-Command `"Start-Process '$exe' -ArgumentList '--console','--for','40' -RedirectStandardOutput '$o\m1.out' -RedirectStandardError '$o\m1.err' -WindowStyle Hidden -Wait`"" $me 'Interactive' 'Highest'
  Start-Sleep 4; Stims 'p1'; Start-Sleep 30
  # Phase 2: monitor as hostspd-plu (not admin), session 1, started via secondary logon.
  ipconfig /flushdns | Out-Null
  $sec = Secret @("hostspd-plu|$($pw['hostspd-plu'])|-Command `"Start-Process '$exe' -ArgumentList '--console','--for','40' -RedirectStandardOutput '$o\m2.out' -RedirectStandardError '$o\m2.err' -WindowStyle Hidden -Wait`"")
  Task 'hostspd-fx06-mon2' "-File $root\launch-as.ps1 -Secret $sec" $me 'Interactive' 'Highest'
  Start-Sleep 6; Stims 'p2'; Start-Sleep 35
}
finally {
  Get-ScheduledTask | ? TaskName -like 'hostspd-fx06*' | Unregister-ScheduledTask -Confirm:$false
  Get-Process poc-hostspd-monitor -ErrorAction SilentlyContinue | Stop-Process -Force
  logman stop hostspd-poc -ets 2>&1 | Out-Null
  Remove-Item "$root\secret-*" -Force -ErrorAction SilentlyContinue
  Copy-Item $backup $hosts -Force; ipconfig /flushdns | Out-Null
  "hosts restored match=$((Get-FileHash $hosts).Hash -eq $baseline)" | Tee-Object "$Out\restore.txt"
  Copy-Item "$o\*" $Out -Force
}
