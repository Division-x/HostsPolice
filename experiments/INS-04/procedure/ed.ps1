# INS-04 lab driver, run elevated over SSH with the lab lock held by run.sh. Test harness, not
# product code. Usage: ed.ps1 <cmd> [arg]. ASCII only (PowerShell 5.1). Account names other than
# the hostspd-* test accounts print as <owner>.
#   before            what is installed and running; remembers the console user for restore
#   install-ui <msi>  msiexec /i <msi> with the full UI, started as the console user with a
#                     limited token, as a double-click does (does not wait: UAC comes next)
#   install-qn <msi>  msiexec /i <msi> /qn as the SSH administrator (silent install)
#   uninstall         msiexec /x /qn of the installed HostsPolice
#   wait-install      waits for the last install to end, then up to 30 s for an agent
#   agents            every hostspd-agent: user, session, elevation, integrity, parent
#   icon              the Start menu shortcut's and Installed apps' icon files and hashes
#   shot              Start search for "HostsPolice" captured to out\start.png (not evidence)
#   uac yes|credentials, admin-create, switch <user>, logoff <user>, esc: as LAB-012's ed.ps1
#   restore <msi>     console back to the user from before, that MSI reinstalled silently, the
#                     agent started again in that user's session if it ran before
#   teardown          temporary administrator, tasks and secrets removed; what is left
param([string]$Cmd, [string]$Arg = '')
$W = 'C:\AgentLab\Workspace\hostspd\INS-04'
$PsExec = 'C:\AgentLab\Tools\PSTools\PsExec64.exe'
$Lnk = "$env:ProgramData\Microsoft\Windows\Start Menu\Programs\HostsPolice.lnk"
$Un = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*'
$user = (Get-CimInstance Win32_ComputerSystem).UserName
function Nm([string]$u) { $u = $u -replace '^.*\\', ''; if ($u -like 'hostspd-*') { $u } else { '<owner>' } }
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class Tok {
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint a, bool i, int p);
  [DllImport("advapi32.dll")] static extern bool OpenProcessToken(IntPtr h, uint a, out IntPtr t);
  [DllImport("advapi32.dll")] static extern bool GetTokenInformation(IntPtr t, int c, IntPtr i, int l, out int r);
  [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthority(IntPtr s, uint n);
  [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthorityCount(IntPtr s);
  public static string Info(int pid) {
    IntPtr t; if (!OpenProcessToken(OpenProcess(0x1000, false, pid), 8, out t)) return "token=?";
    IntPtr b = Marshal.AllocHGlobal(256); int r;
    GetTokenInformation(t, 20, b, 4, out r); int elev = Marshal.ReadInt32(b);
    GetTokenInformation(t, 25, b, 256, out r); IntPtr sid = Marshal.ReadIntPtr(b);
    int n = Marshal.ReadByte(GetSidSubAuthorityCount(sid));
    int il = Marshal.ReadInt32(GetSidSubAuthority(sid, (uint)(n - 1)));
    return "elevated=" + elev + " integrity=0x" + il.ToString("x");
  }
}
"@
function InSession([string]$exe, [string]$argv, [string]$task, [string]$as = $user) {
  $a = if ($argv) { New-ScheduledTaskAction -Execute $exe -Argument $argv } else { New-ScheduledTaskAction -Execute $exe }
  $p = New-ScheduledTaskPrincipal -UserId $as -LogonType Interactive -RunLevel Limited
  $s = New-ScheduledTaskSettingsSet -ExecutionTimeLimit (New-TimeSpan -Hours 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
  Register-ScheduledTask -TaskName $task -Action $a -Principal $p -Settings $s -Force | Out-Null
  Start-ScheduledTask -TaskName $task
}
function Product { Get-ItemProperty $Un -ErrorAction SilentlyContinue | Where-Object DisplayName -eq 'HostsPolice' }
function Agents {
  $l = @(Get-CimInstance Win32_Process -Filter "Name='hostspd-agent.exe'")
  if (-not $l) { 'agents: none' }
  foreach ($p in $l) {
    $par = Get-CimInstance Win32_Process -Filter "ProcessId=$($p.ParentProcessId)"
    $po = if ($par) { "$($par.Name)/$(Nm (Invoke-CimMethod -InputObject $par -MethodName GetOwner).User) session=$($par.SessionId)" } else { 'gone' }
    "agent user=$(Nm (Invoke-CimMethod -InputObject $p -MethodName GetOwner).User) session=$($p.SessionId) $([Tok]::Info([int]$p.ProcessId)) path=$($p.ExecutablePath) parent=$po"
  }
}
switch ($Cmd) {
  'before' {
    New-Item -ItemType Directory -Force "$W\out", "$W\state" | Out-Null
    icacls "$W\out" /grant '*S-1-5-32-545:(OI)(CI)M' | Out-Null
    icacls "$W\new.msi" /grant '*S-1-5-32-545:R' | Out-Null
    if (-not (Test-Path "$W\state\console.txt")) {
      Set-Content "$W\state\console.txt" $user
      Set-Content "$W\state\agent.txt" ([bool](Get-Process hostspd-agent -IncludeUserName -ErrorAction SilentlyContinue | Where-Object UserName -eq $user))
    }
    $p = Product; "installed: $(if ($p) { "$($p.DisplayName) $($p.DisplayVersion)" } else { 'none' })"
    "console: $(Nm $user)"; Agents
  }
  'install-ui' {
    # As a double-click: the shell starts it. A task's process has no foreground rights, so a
    # msiexec it starts stays behind other windows, and UAC only flashes in the taskbar (run3).
    # The shell opens a shortcut to msiexec /i <msi> /l*v <log>, which carries the log switch.
    Remove-Item "$W\out\install-ui.log" -ErrorAction SilentlyContinue
    $l = (New-Object -ComObject WScript.Shell).CreateShortcut("$W\out\install.lnk")
    $l.TargetPath = "$env:SystemRoot\System32\msiexec.exe"; $l.Arguments = "/i `"$Arg`" /l*v `"$W\out\install-ui.log`""; $l.Save()
    InSession "$env:SystemRoot\explorer.exe" "`"$W\out\install.lnk`"" 'hostspd-ins04-msi'
    "started as $(Nm $user), through the shell"
  }
  'install-qn' {
    $p = Start-Process msiexec -ArgumentList '/i', "`"$Arg`"", '/qn', '/norestart', '/l*v', "`"$W\out\install-qn.log`"" -Wait -PassThru
    "msiexec exit $($p.ExitCode)"
    Start-Sleep 15; Agents
    "LaunchAgent in the log: $(@(Select-String -Path "$W\out\install-qn.log" -Pattern 'Action start .*LaunchAgent' -ErrorAction SilentlyContinue).Count)"
  }
  'uninstall' {
    $p = Product; if (-not $p) { 'not installed'; break }
    $x = Start-Process msiexec -ArgumentList '/x', $p.PSChildName, '/qn', '/norestart' -Wait -PassThru
    "uninstall exit $($x.ExitCode)"; Start-Sleep 10; Agents
  }
  'wait-install' {
    $log = "$W\out\install-ui.log"; $t = Get-Date
    do { Start-Sleep 2; $done = (Test-Path $log) -and (Select-String -Path $log -Pattern 'Installation success or error status' -Quiet) } while (-not $done -and ((Get-Date) - $t).TotalSeconds -lt 180)
    if (-not $done) {
      # Never leave a pending install behind: it blocks every later one (run3: 1618).
      'install did not finish in 180 s: cancelled'
      Get-Process msiexec -IncludeUserName -ErrorAction SilentlyContinue | Where-Object UserName -eq $user | Stop-Process -Force
      Get-Process consent -ErrorAction SilentlyContinue | Stop-Process -Force
    }
    Select-String -Path $log -Pattern 'Installation success or error status|UILevel = |Action start .*(LaunchAgent|ExecuteAction)|Action ended .*LaunchAgent' -ErrorAction SilentlyContinue | ForEach-Object { $_.Line -replace '^MSI \([cs]\) \([0-9A-F:]+\) \[[0-9:]+\]: ', '' -replace 'Product: HostsPolice -- ', '' }
    $t = Get-Date; do { Start-Sleep 2 } while (-not (Get-Process hostspd-agent -ErrorAction SilentlyContinue) -and ((Get-Date) - $t).TotalSeconds -lt 30)
    Start-Sleep 3
    "console user: $(Nm $user) session=$((Get-Process explorer -IncludeUserName | Where-Object UserName -eq $user | Select-Object -First 1).SessionId)"
    Agents
    Get-ScheduledTask 'hostspd-ins04-msi' -ErrorAction SilentlyContinue | ForEach-Object { Unregister-ScheduledTask $_.TaskName -Confirm:$false }
  }
  'agents' { Agents }
  'icon' {
    if (-not (Test-Path $Lnk)) { 'no shortcut'; break }
    $ico = ((New-Object -ComObject WScript.Shell).CreateShortcut($Lnk).IconLocation) -replace ',-?\d+$', ''
    "shortcut icon: $(if (Test-Path $ico) { "$(Split-Path $ico -Leaf) sha256=$((Get-FileHash $ico).Hash)" } else { "missing [$ico]" })"
    # Installed apps takes an MSI product's icon from ProductIcon (ARPPRODUCTICON), not DisplayIcon.
    $d = (Get-ChildItem 'HKLM:\SOFTWARE\Classes\Installer\Products' | ForEach-Object { Get-ItemProperty $_.PSPath } | Where-Object ProductName -eq 'HostsPolice').ProductIcon
    "installed apps icon: $(if ($d -and (Test-Path $d)) { "$(Split-Path $d -Leaf) sha256=$((Get-FileHash $d).Hash)" } else { "missing [$d]" })"
  }
  'shot' {
    $c = @"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
`$sh = New-Object -ComObject WScript.Shell; `$sh.SendKeys('^{ESC}'); Start-Sleep 2; `$sh.SendKeys('HostsPolice'); Start-Sleep 4
`$b = [Windows.Forms.Screen]::PrimaryScreen.Bounds; `$bmp = New-Object Drawing.Bitmap `$b.Width, `$b.Height
[Drawing.Graphics]::FromImage(`$bmp).CopyFromScreen(`$b.Location, [Drawing.Point]::Empty, `$b.Size); `$bmp.Save('$W\out\start.png')
`$sh.SendKeys('{ESC}')
"@
    $e = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($c))
    InSession 'powershell.exe' "-NoProfile -WindowStyle Hidden -EncodedCommand $e" 'hostspd-ins04-shot'
    $t = Get-Date; do { Start-Sleep 1 } while ((Get-ScheduledTask 'hostspd-ins04-shot').State -eq 'Running' -and ((Get-Date) - $t).TotalSeconds -lt 30)
    Unregister-ScheduledTask 'hostspd-ins04-shot' -Confirm:$false; "shot: $(Test-Path "$W\out\start.png")"
  }
  'esc' {
    $c = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes("(New-Object -ComObject WScript.Shell).SendKeys('{ESC}')"))
    InSession 'powershell.exe' "-NoProfile -WindowStyle Hidden -EncodedCommand $c" 'hostspd-ins04-esc'; Start-Sleep 3
    Unregister-ScheduledTask 'hostspd-ins04-esc' -Confirm:$false -ErrorAction SilentlyContinue; 'escaped'
  }
  'uac' {
    $sess = (Get-Process explorer -IncludeUserName -ErrorAction SilentlyContinue | Where-Object { $_.UserName -eq $user } | Select-Object -First 1).SessionId
    $uOut = "$W\out\uac-$Arg.txt"; Remove-Item $uOut -ErrorAction SilentlyContinue
    $more = ''
    if ($Arg -eq 'credentials') {
      $pf = "$W\secrets\pw-$([guid]::NewGuid().ToString('N')).txt"; Copy-Item "$W\secrets\admin.txt" $pf
      $more = " -AdminUser hostspd-admin-t -PwFile `"$pf`""
    }
    Start-Process $PsExec -Wait -WindowStyle Hidden -ArgumentList "-accepteula -nobanner -s -i $sess -x powershell -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$W\uac.ps1`" -Action $Arg -Out `"$uOut`" -WaitSec 90$more"
    Get-ChildItem "$W\secrets" -Filter 'pw-*' -ErrorAction SilentlyContinue | Remove-Item -Force
    Get-Content $uOut -ErrorAction SilentlyContinue | Where-Object { $_ -notmatch '^\s+\[' }
  }
  'admin-create' {
    # Never reuse a leftover account: its password is not the one in secrets\ (run2, case B).
    if (Get-LocalUser hostspd-admin-t -ErrorAction SilentlyContinue) { 'admin exists: run teardown first'; exit 1 }
    New-Item -ItemType Directory -Force "$W\secrets" | Out-Null
    icacls "$W\secrets" /inheritance:r /grant:r '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F' | Out-Null
    $pw = -join ((48..57) + (65..90) + (97..122) | Get-Random -Count 20 | ForEach-Object { [char]$_ }) + '!7a'
    [IO.File]::WriteAllText("$W\secrets\admin.txt", $pw)
    New-LocalUser hostspd-admin-t -Password (ConvertTo-SecureString $pw -AsPlainText -Force) -PasswordNeverExpires -AccountNeverExpires -Description 'hostspd INS-04 test administrator (temporary)' | Out-Null
    Add-LocalGroupMember -SID 'S-1-5-32-544' -Member hostspd-admin-t
    'admin created'
  }
  'switch' {
    $to = if ($Arg -eq 'before') { (Get-Content "$W\state\console.txt") -replace '^.*\\', '' } else { $Arg }
    $more = @{}
    if ($to -eq 'hostspd-admin-t' -and -not (Get-Process explorer -IncludeUserName -ErrorAction SilentlyContinue | Where-Object { $_.UserName -like '*\hostspd-admin-t' })) {
      $pf = "$W\secrets\pw-switch.txt"; Copy-Item "$W\secrets\admin.txt" $pf; $more = @{ PasswordFile = $pf }
    }
    & C:\AgentLab\Tools\session.ps1 switch $to @more 2>&1 | Select-Object -Last 1 | ForEach-Object { $_ -replace [regex]::Escape($to), (Nm $to) }
    Remove-Item "$W\secrets\pw-switch.txt" -ErrorAction SilentlyContinue
    $t = Get-Date; do { Start-Sleep 2 } while (-not (Get-Process explorer -IncludeUserName -ErrorAction SilentlyContinue | Where-Object { $_.UserName -like "*\$to" }) -and ((Get-Date) - $t).TotalSeconds -lt 90)
    Start-Sleep 10
    "console user: $(Nm (Get-CimInstance Win32_ComputerSystem).UserName)"
  }
  'logoff' { & C:\AgentLab\Tools\session.ps1 logoff $Arg 2>&1 | Select-Object -Last 1 }
  'restore' {
    $p = Start-Process msiexec -ArgumentList '/i', "`"$Arg`"", '/qn', '/norestart' -Wait -PassThru
    "reinstall exit $($p.ExitCode)"
    $was = Get-Content "$W\state\console.txt"
    $running = Get-Process hostspd-agent -IncludeUserName -ErrorAction SilentlyContinue | Where-Object UserName -eq $was
    if ((Get-Content "$W\state\agent.txt") -eq 'True' -and $user -eq $was -and -not $running) {
      InSession "$env:ProgramFiles\hostspd\hostspd-agent.exe" '' 'hostspd-ins04-agent' $was; Start-Sleep 5
      Unregister-ScheduledTask 'hostspd-ins04-agent' -Confirm:$false -ErrorAction SilentlyContinue
    }
    & $PSCommandPath before
  }
  'teardown' {
    # The test users' agents: a restore's reinstall restarts them into the old version (ADR-0027).
    Get-Process hostspd-agent -IncludeUserName -ErrorAction SilentlyContinue | Where-Object UserName -like '*\hostspd-*' | Stop-Process -Force
    Get-ScheduledTask 'hostspd-ins04*' -ErrorAction SilentlyContinue | ForEach-Object { Stop-ScheduledTask $_.TaskName -ErrorAction SilentlyContinue; Unregister-ScheduledTask $_.TaskName -Confirm:$false }
    if (Get-LocalUser hostspd-admin-t -ErrorAction SilentlyContinue) { Remove-LocalUser hostspd-admin-t }
    Get-CimInstance Win32_UserProfile | Where-Object { $_.LocalPath -like '*\hostspd-admin-t' } | Remove-CimInstance -ErrorAction SilentlyContinue
    Remove-Item -Recurse -Force "$W\secrets", "$W\state" -ErrorAction SilentlyContinue
    "left: admin=$([bool](Get-LocalUser hostspd-admin-t -ErrorAction SilentlyContinue)) test agents=$(@(Get-Process hostspd-agent -IncludeUserName -ErrorAction SilentlyContinue | Where-Object UserName -like '*\hostspd-*').Count) tasks=$(@(Get-ScheduledTask -TaskName 'hostspd-ins04*' -ErrorAction SilentlyContinue).Count)"
  }
}
