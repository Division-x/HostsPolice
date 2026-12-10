# FX-22 test "agent" (not product code): run by a scheduled task in a user's session with that
# user's limited token, as the real agent runs. It checks that the writer lives in a protected
# folder, serves a pipe only elevated administrators and SYSTEM may open, starts the writer
# through ShellExecuteExW "runas", accepts only the process it started, sends the content and
# records the answer. ASCII only (PowerShell 5.1).
#   -Mode normal   check, then launch only if protected
#   -Mode nocheck  launch even if the check refuses (to see what UAC shows for that path)
#   -Mode squat    a child process serves the pipe name first: the agent must fail to create
#                  it, and the writer must refuse the child's pipe
param([Parameter(Mandatory)][string]$Writer, [Parameter(Mandatory)][string]$Out, [ValidateSet('normal', 'nocheck', 'squat')][string]$Mode = 'normal')
$ErrorActionPreference = 'Stop'
$o = New-Object Collections.ArrayList
function Say([string]$t) { [void]$o.Add($t) }
Add-Type @'
using System; using System.Runtime.InteropServices; using System.Text; using Microsoft.Win32.SafeHandles;
public static class Fx22 {
  [StructLayout(LayoutKind.Sequential)] public struct SA { public int n; public IntPtr sd; public bool inherit; }
  [DllImport("advapi32.dll", SetLastError=true, CharSet=CharSet.Unicode)] static extern bool ConvertStringSecurityDescriptorToSecurityDescriptorW(string s, uint rev, out IntPtr sd, IntPtr len);
  [DllImport("kernel32.dll", SetLastError=true, CharSet=CharSet.Unicode)] static extern SafePipeHandle CreateNamedPipeW(string name, uint open, uint mode, uint max, uint outb, uint inb, uint timeout, ref SA sa);
  [DllImport("kernel32.dll", SetLastError=true)] public static extern bool GetNamedPipeClientProcessId(SafePipeHandle p, out uint pid);
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] public struct SEI { public int cb; public uint mask; public IntPtr hwnd; public string verb; public string file; public string parms; public string dir; public int show; public IntPtr inst; public IntPtr idl; public string cls; public IntPtr key; public uint hotkey; public IntPtr icon; public IntPtr proc; }
  [DllImport("shell32.dll", SetLastError=true, CharSet=CharSet.Unicode)] static extern bool ShellExecuteExW(ref SEI e);
  [DllImport("kernel32.dll")] static extern uint GetProcessId(IntPtr h);
  [DllImport("kernel32.dll", SetLastError=true)] static extern IntPtr OpenProcess(uint acc, bool inh, uint pid);
  [DllImport("kernel32.dll", SetLastError=true, CharSet=CharSet.Unicode)] static extern bool QueryFullProcessImageNameW(IntPtr h, uint f, StringBuilder s, ref uint n);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  // FILE_FLAG_FIRST_PIPE_INSTANCE: fails if anyone already serves this name (squatting).
  public static SafePipeHandle Create(string name, string sddl, out int err) {
    IntPtr sd; ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl, 1, out sd, IntPtr.Zero);
    var sa = new SA { n = Marshal.SizeOf(typeof(SA)), sd = sd, inherit = false };
    var h = CreateNamedPipeW(@"\\.\pipe\" + name, 3 | 0x00080000 | 0x40000000, 0, 1, 65536, 65536, 0, ref sa);
    err = h.IsInvalid ? Marshal.GetLastWin32Error() : 0; return h;
  }
  public static int Elevate(string file, out uint pid) {
    var e = new SEI { cb = Marshal.SizeOf(typeof(SEI)), mask = 0x40, verb = "runas", file = file, show = 0 };
    pid = 0; if (!ShellExecuteExW(ref e)) return Marshal.GetLastWin32Error();
    pid = GetProcessId(e.proc); CloseHandle(e.proc); return 0;
  }
  public static string Image(uint pid) {
    IntPtr h = OpenProcess(0x1000, false, pid); if (h == IntPtr.Zero) return "open-error " + Marshal.GetLastWin32Error();
    var s = new StringBuilder(1024); uint n = 1024; bool ok = QueryFullProcessImageNameW(h, 0, s, ref n); CloseHandle(h);
    return ok ? s.ToString() : "query-error " + Marshal.GetLastWin32Error();
  }
}
'@
# Protected (OD-15): nobody but SYSTEM, Administrators or TrustedInstaller owns, or can change,
# what this path runs. Rights that count, by level:
#   the file           any write-type right (replace or patch the writer)
#   its folder         add files or folders (plant a DLL beside it), delete, change ACL or owner
#   folders above it   delete, delete children, change ACL or owner (rename or swap the path);
#                      creating new sibling folders (Authenticated Users on C:\) does not count
function Test-Protected([string]$path) {
    $trusted = 'S-1-5-18', 'S-1-5-32-544', 'S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464'
    $R = [Security.AccessControl.FileSystemRights]
    $sets = @(
        ($R::WriteData -bor $R::AppendData -bor $R::WriteExtendedAttributes -bor $R::WriteAttributes -bor $R::Delete -bor $R::ChangePermissions -bor $R::TakeOwnership),
        ($R::WriteData -bor $R::AppendData -bor $R::Delete -bor $R::DeleteSubdirectoriesAndFiles -bor $R::ChangePermissions -bor $R::TakeOwnership),
        ($R::Delete -bor $R::DeleteSubdirectoriesAndFiles -bor $R::ChangePermissions -bor $R::TakeOwnership))
    $p = $path; $level = 0
    while ($p) {
        $acl = Get-Acl -LiteralPath $p
        $own = (New-Object Security.Principal.NTAccount($acl.Owner)).Translate([Security.Principal.SecurityIdentifier]).Value
        if ($own -notin $trusted) { return $false, "owner of $p is not trusted" }
        $bad = $sets[[Math]::Min($level, 2)]
        foreach ($r in $acl.GetAccessRules($true, $true, [Security.Principal.SecurityIdentifier])) {
            if ($r.AccessControlType -ne 'Allow' -or $r.PropagationFlags -band [Security.AccessControl.PropagationFlags]::InheritOnly) { continue }
            if ($r.IdentityReference.Value -notin $trusted -and ($r.FileSystemRights -band $bad)) { return $false, "$($r.IdentityReference.Value) has $($r.FileSystemRights) on $p" }
        }
        $parent = Split-Path -Parent $p; if (-not $parent -or $parent -eq $p) { break }; $p = $parent; $level++
    }
    $true, 'protected'
}
$name = "hostspd-fx22-$PID"
$sddl = 'D:P(A;;GA;;;SY)(A;;GA;;;BA)'   # elevated administrators and SYSTEM only
Say "agent pid=$PID user_admin_role=$(([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) mode=$Mode writer=$Writer"
try {
    $chk = Test-Protected $Writer; Say "protected_check=$($chk[0]) reason=[$($chk[1])]"
    if (-not $chk[0] -and $Mode -eq 'normal') { Say 'RESULT refused to elevate (writer not in a protected folder)'; return }
    $squat = $null
    if ($Mode -eq 'squat') {
        # Another process of the same user serves the name first, with a permissive DACL.
        $code = "`$ps = New-Object IO.Pipes.PipeSecurity; `$ps.AddAccessRule((New-Object IO.Pipes.PipeAccessRule((New-Object Security.Principal.SecurityIdentifier('S-1-5-32-544')), 'FullControl', 'Allow'))); `$ps.AddAccessRule((New-Object IO.Pipes.PipeAccessRule([Security.Principal.WindowsIdentity]::GetCurrent().User, 'FullControl', 'Allow'))); `$s = New-Object IO.Pipes.NamedPipeServerStream('$name', 'InOut', 1, 'Byte', 'Asynchronous', 4096, 4096, `$ps); `$t = `$s.BeginWaitForConnection(`$null, `$null); [void]`$t.AsyncWaitHandle.WaitOne(60000); if (`$s.IsConnected) { `$b = New-Object byte[] 4; [void]`$s.Read(`$b, 0, 4) }; Start-Sleep 2"
        $squat = Start-Process powershell -PassThru -WindowStyle Hidden -ArgumentList "-NoProfile -Command $code"
        $t = Get-Date; while (-not ([IO.Directory]::GetFiles('\\.\pipe\') -contains "\\.\pipe\$name") -and ((Get-Date) - $t).TotalSeconds -lt 20) { Start-Sleep -Milliseconds 200 }
        Say "squatter pid=$($squat.Id) serves $name`: $([IO.Directory]::GetFiles('\\.\pipe\') -contains "\\.\pipe\$name")"
    }
    $err = 0; $h = [Fx22]::Create($name, $sddl, [ref]$err)
    Say "agent creates pipe: $(if ($err) { "failed err=$err" } else { 'ok' })"
    if ($err -and $Mode -ne 'squat') { Say 'RESULT pipe not created'; return }
    if (-not $err) {
        # Negative: another process with this user's own (limited) token tries to open the pipe.
        $probe = powershell -NoProfile -Command "try { `$c = New-Object IO.Pipes.NamedPipeClientStream('.', '$name', 'InOut'); `$c.Connect(2000); 'connected' } catch { 'refused: ' + `$_.Exception.InnerException.GetType().Name + ' ' + `$_.Exception.GetType().Name }"
        Say "same-user limited process opens the pipe: $probe"
    }
    $t0 = Get-Date; $wpid = 0; $e = [Fx22]::Elevate($Writer, [ref]$wpid)
    Say ("runas: err=$e writer_pid=$wpid after {0:N1} s" -f ((Get-Date) - $t0).TotalSeconds)
    if ($e) { Say "RESULT elevation not done (err $e)"; return }
    if ($Mode -eq 'squat') {
        $rep = "C:\ProgramData\hostspd-fx22\writer-$wpid.txt"
        $t = Get-Date; while (-not (Test-Path $rep) -and ((Get-Date) - $t).TotalSeconds -lt 30) { Start-Sleep -Milliseconds 300 }
        Start-Sleep 1; Say "squatter exited: $($squat.HasExited); writer running: $([bool](Get-Process -Id $wpid -ErrorAction SilentlyContinue))"
        Say "writer report: $((Get-Content $rep -ErrorAction SilentlyContinue) -join ' / ')"
        Say 'RESULT squat case done'; return
    }
    $s = New-Object IO.Pipes.NamedPipeServerStream('InOut', $true, $false, $h)   # created overlapped
    $w = $s.BeginWaitForConnection($null, $null)
    if (-not $w.AsyncWaitHandle.WaitOne(30000)) { Say 'RESULT writer never connected'; return }
    $s.EndWaitForConnection($w)
    $cpid = 0; [void][Fx22]::GetNamedPipeClientProcessId($h, [ref]$cpid)
    $img = [Fx22]::Image($cpid)
    Say "client pid=$cpid is_started_writer=$($cpid -eq $wpid) image=$img image_matches=$($img -eq $Writer)"
    if ($cpid -ne $wpid -or $img -ne $Writer) { Say 'RESULT refused: client is not the writer this agent started'; $s.Dispose(); return }
    $content = [Text.Encoding]::ASCII.GetBytes("# FX-22 test content`r`n192.0.2.222 fx22.hostspd.test`r`n")
    $s.Write([BitConverter]::GetBytes($content.Length), 0, 4); $s.Write($content, 0, $content.Length); $s.Flush()
    $len = New-Object byte[] 4; [void]$s.Read($len, 0, 4); $n = [BitConverter]::ToInt32($len, 0)
    $buf = New-Object byte[] $n; $got = 0; while ($got -lt $n) { $r = $s.Read($buf, $got, $n - $got); if ($r -le 0) { break }; $got += $r }
    $sha = [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($content)).Replace('-', '')
    $ans = [Text.Encoding]::ASCII.GetString($buf, 0, $got)
    Say "writer answer: $($ans -replace "`n", ' / ')"
    Say "RESULT content delivered: $($ans -match "sha256=$sha")"
    $s.Dispose()
} catch {
    Say "RESULT error $($_.Exception.Message)"
} finally {
    if ($squat -and -not $squat.HasExited) { Stop-Process -Id $squat.Id -Force }
    $o | Set-Content $Out
}
