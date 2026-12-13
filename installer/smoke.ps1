# Silent install and uninstall of the MSI, checked against ADR-0025 §4, §5 and §7 through the
# registry and the file system (language-independent). Needs an elevated shell. Not desktop
# validation (ADR-0017): on GitHub's runner it proves the package, not the product.
# Usage: smoke.ps1 <msi> [-Step both|install|uninstall] (LAB-014 installs, uses, then uninstalls)
param([Parameter(Mandatory)][string]$Msi, [ValidateSet('both', 'install', 'uninstall')][string]$Step = 'both')
$ErrorActionPreference = 'Stop'
$Msi = (Resolve-Path $Msi).Path
$script:fails = 0
function Check($ok, $what) { if ($ok) { "passed  $what" } else { "FAILED  $what"; $script:fails++ } }
$svcKey = 'HKLM:\SYSTEM\CurrentControlSet\Services\hostspd-detector'
$dir = Join-Path $env:ProgramFiles 'hostspd'
$lnk = Join-Path $env:ProgramData 'Microsoft\Windows\Start Menu\Programs\HostsPolice.lnk'
$arp = { Get-ChildItem 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall' | Where-Object { (Get-ItemProperty $_.PSPath).DisplayName -eq 'HostsPolice' } }

if ($Step -ne 'uninstall') {
$p = Start-Process msiexec -ArgumentList '/i', "`"$Msi`"", '/qn', '/norestart', '/l*v', 'install.log' -Wait -PassThru
Check ($p.ExitCode -eq 0) "install exit code $($p.ExitCode)"
if ($p.ExitCode -ne 0) { Get-Content install.log | Select-String 'Return value 3|Error \d{4}' -Context 3, 0 | Select-Object -First 5 | Out-String | Write-Host }

$k = Get-ItemProperty $svcKey -ErrorAction SilentlyContinue
Check ($k.ObjectName -eq 'NT AUTHORITY\LocalService') "service account LocalService ($($k.ObjectName))"
Check ($k.Start -eq 2 -and $k.Type -eq 16) "service automatic, own process (Start=$($k.Start) Type=$($k.Type))"
Check ($k.ServiceSidType -eq 1) "service SID unrestricted (ServiceSidType=$($k.ServiceSidType))"
Check ((@($k.RequiredPrivileges) -join ',') -eq 'SeChangeNotifyPrivilege') "required privileges exactly SeChangeNotifyPrivilege ($(@($k.RequiredPrivileges) -join ','))"
# FailureActions: SERVICE_FAILURE_ACTIONS in its registry form: reset period, two unused fields,
# action count, unused, then (type, delay) pairs. SC_ACTION_RESTART = 1, SC_ACTION_NONE = 0.
$fa = $k.FailureActions
if ($fa) {
  $u = { param($o) [BitConverter]::ToUInt32($fa, $o) }
  $acts = 0..((& $u 12) - 1) | ForEach-Object { '{0}/{1}' -f (& $u (20 + 8 * $_)), (& $u (24 + 8 * $_)) }
  Check ((& $u 0) -eq 86400 -and ($acts -join ' ') -eq '1/5000 1/5000 0/0') "recovery: restart, restart, none; reset 1 day (reset=$(& $u 0) actions=$($acts -join ' '))"
} else { Check $false 'recovery configured (no FailureActions value)' }
$svc = Get-Service hostspd-detector -ErrorAction SilentlyContinue
"info    service state after install: $($svc.Status)"
$acl = Get-Acl $dir
Check ($acl.AreAccessRulesProtected) 'install folder DACL protected (nothing inherited)'
$rules = ($acl.Access | ForEach-Object { '{0}:{1}' -f $_.IdentityReference.Translate([Security.Principal.SecurityIdentifier]).Value, [int]$_.FileSystemRights } | Sort-Object -Unique) -join ' '
Check ($rules -eq 'S-1-5-18:2032127 S-1-5-32-544:2032127 S-1-5-32-545:1179817') "install folder DACL SYSTEM/Admins full, Users read+execute ($rules)"
$files = (Get-ChildItem $dir -File | ForEach-Object Name | Sort-Object) -join ','
Check ($files -eq 'hostspd-agent.exe,hostspd-service.exe,hostspd-writer.exe,LICENSE.txt') "files ($files)"
Check (Test-Path $lnk) 'Start menu shortcut HostsPolice'
Check (-not (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Run' -Name 'hostspd-agent' -ErrorAction SilentlyContinue)) 'no machine-wide sign-in entry'
Check ($null -eq (Get-Process hostspd-agent -ErrorAction SilentlyContinue)) 'the MSI started no agent'
Check ([bool](& $arp)) 'listed in Installed apps as HostsPolice'

}
if ($Step -ne 'install') {
$p = Start-Process msiexec -ArgumentList '/x', "`"$Msi`"", '/qn', '/norestart', '/l*v', 'uninstall.log' -Wait -PassThru
Check ($p.ExitCode -eq 0) "uninstall exit code $($p.ExitCode)"
Check (-not (Test-Path $svcKey)) 'service removed'
Check (-not (Test-Path $dir)) 'install folder removed'
Check (-not (Test-Path $lnk)) 'shortcut removed'
Check (-not (& $arp)) 'gone from Installed apps'
}
if ($script:fails) { "SMOKE: FAIL ($script:fails)"; exit 1 } else { 'SMOKE: PASS' }
