# FX-21: writing hosts on 26H2: what survives and what reacts. See ../README.md.
# Run elevated on the lab with the lab lock held:
#   powershell -NoProfile -ExecutionPolicy Bypass -File run.ps1 -Out <new dir>
# Every case starts from the baseline hosts and ends restored to it (bytes, owner, DACL,
# attributes); the run stops at the first restore that does not verify. Test names are
# fx21-*.hostspd.test (RFC 6761) mapped to 192.0.2.0/24 (RFC 5737). ASCII only (PowerShell 5.1).
param([Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
$Hosts = "$env:SystemRoot\System32\drivers\etc\hosts"; $Etc = Split-Path $Hosts
$Baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
New-Item -ItemType Directory -Force $Out | Out-Null
$Backup = "C:\AgentLab\Backups\hostspd\FX-21-$(Get-Date -Format yyyyMMddTHHmmss).hosts"
Add-Type @'
using System; using System.Runtime.InteropServices; using Microsoft.Win32.SafeHandles;
public static class Fx21 {
  [DllImport("kernel32.dll", SetLastError=true, CharSet=CharSet.Unicode)] static extern bool ReplaceFileW(string replaced, string replacement, string backup, uint flags, IntPtr a, IntPtr b);
  [DllImport("kernel32.dll", SetLastError=true, CharSet=CharSet.Unicode)] static extern bool MoveFileExW(string from, string to, uint flags);
  [DllImport("kernel32.dll", SetLastError=true, CharSet=CharSet.Unicode)] static extern SafeFileHandle CreateFileW(string n, uint acc, uint share, IntPtr sa, uint disp, uint flags, IntPtr t);
  [StructLayout(LayoutKind.Sequential, Pack=4)] struct BHFI { public uint Attr; public long C, A, W; public uint Vol, SizeHi, SizeLo, Links, IdHi, IdLo; }
  [DllImport("kernel32.dll", SetLastError=true)] static extern bool GetFileInformationByHandle(SafeFileHandle h, out BHFI i);
  [DllImport("advapi32.dll", SetLastError=true, CharSet=CharSet.Unicode)] static extern bool SetFileSecurityW(string f, uint info, byte[] sd);
  // Writes the descriptor as given (no inheritance recomputation), unlike SetSecurityInfo.
  public static int SetSd(string f, uint info, byte[] sd) { return SetFileSecurityW(f, info, sd) ? 0 : Marshal.GetLastWin32Error(); }
  public static int Replace(string target, string temp) { return ReplaceFileW(target, temp, null, 0, IntPtr.Zero, IntPtr.Zero) ? 0 : Marshal.GetLastWin32Error(); }
  public static int MoveOver(string temp, string target) { return MoveFileExW(temp, target, 1 | 8) ? 0 : Marshal.GetLastWin32Error(); }
  // Opened by handle for attributes only; with noFollow the reparse point itself is opened.
  public static string Info(string path, bool noFollow) {
    uint flags = 0x02000000 | (noFollow ? 0x00200000u : 0u);
    using (var h = CreateFileW(path, 0x80, 7, IntPtr.Zero, 3, flags, IntPtr.Zero)) {
      if (h.IsInvalid) return "open-error " + Marshal.GetLastWin32Error();
      BHFI i; if (!GetFileInformationByHandle(h, out i)) return "info-error " + Marshal.GetLastWin32Error();
      return string.Format("attr=0x{0:x} reparse={1} links={2} id={3:x8}{4:x8}", i.Attr, (i.Attr & 0x400) != 0, i.Links, i.IdHi, i.IdLo);
    }
  }
}
'@
$Log = "$Out\observations.tsv"
"case`tresult" | Set-Content $Log
function Note([string]$c, [string]$r) { "$c`t$r" | Add-Content $Log; [Console]::Out.WriteLine("$c :: $r") }
# Machine-specific SIDs never reach the evidence.
function Clean([string]$s) { $s -replace 'S-1-5-21-[0-9-]+', '<machine-sid>' }
function Meta { $a = Get-Acl $Hosts; [ordered]@{ owner = $a.Owner; sddl = $a.Sddl; dacl = $a.GetSecurityDescriptorSddlForm('Access'); attrs = [string](Get-Item $Hosts -Force).Attributes; info = [Fx21]::Info($Hosts, $true) } }
$Base = Meta; $BaseBytes = [IO.File]::ReadAllBytes($Hosts)
if ((Get-FileHash $Hosts).Hash -ne $Baseline) { throw 'hosts not at baseline' }
Copy-Item $Hosts $Backup
$Base.GetEnumerator() | ForEach-Object { "$($_.Key)=$(Clean $_.Value)" } | Set-Content "$Out\baseline.txt"
$raw = New-Object Security.AccessControl.RawSecurityDescriptor($Base.sddl); $BaseSd = New-Object byte[] $raw.BinaryLength; $raw.GetBinaryForm($BaseSd, 0)
"etc_owner=$((Get-Acl $Etc).Owner)" | Add-Content "$Out\baseline.txt"
function Restore([string]$c) {
    Get-ChildItem $Etc -Force -Filter 'fx21-*' | Remove-Item -Force
    Set-ItemProperty $Hosts -Name Attributes -Value 'Archive'
    [IO.File]::WriteAllBytes($Hosts, $BaseBytes)
    if ((Get-Acl $Hosts).Owner -ne $Base.owner) { icacls $Hosts /setowner 'NT AUTHORITY\SYSTEM' | Out-Null }
    $null = [Fx21]::SetSd($Hosts, 0x2 -bor 0x4, $BaseSd)   # group and DACL exactly as at baseline
    ipconfig /flushdns | Out-Null
    $m = Meta
    $ok = (Get-FileHash $Hosts).Hash -eq $Baseline -and $m.sddl -eq $Base.sddl -and $m.attrs -eq $Base.attrs
    if (-not $ok) { Note $c "RESTORE FAILED attrs=$($m.attrs) sddl=$(Clean $m.sddl)"; throw "restore failed after $c" }
}
function Resolves([string]$n) { try { @([Net.Dns]::GetHostAddresses($n) | ForEach-Object { $_.IPAddressToString }) -join ',' } catch { '' } }
# Polls until $n resolves to $ip; returns milliseconds, or -1 after $sec seconds.
function Pickup([string]$n, [string]$ip, [int]$sec = 20) {
    $sw = [Diagnostics.Stopwatch]::StartNew()
    do { if ((Resolves $n) -eq $ip) { return $sw.ElapsedMilliseconds }; Start-Sleep -Milliseconds 100 } while ($sw.Elapsed.TotalSeconds -lt $sec)
    -1
}
function Content([string]$extra, [string]$enc = 'ansi', [string]$eol = "`r`n") {
    $text = [Text.Encoding]::ASCII.GetString($BaseBytes).Replace("`r`n", "`n").Replace("`n", $eol) + $extra.Replace("`n", $eol)
    switch ($enc) {
        'ansi'   { [Text.Encoding]::Default.GetBytes($text) }
        'utf8'   { (New-Object Text.UTF8Encoding($false)).GetBytes($text) }
        'utf8bom' { [byte[]](0xEF, 0xBB, 0xBF) + (New-Object Text.UTF8Encoding($false)).GetBytes($text) }
        'utf16'  { [byte[]](0xFF, 0xFE) + [Text.Encoding]::Unicode.GetBytes($text) }
    }
}
# One write by $method; returns the Win32 error (0 = done).
# ERROR_SHARING_VIOLATION (32) is retried up to 5 times, 300 ms apart; $script:Tries records it.
function Write-Hosts([string]$method, [byte[]]$bytes) {
    $script:Tries = 0
    do { $script:Tries++; $e = Write-Once $method $bytes; if ($e -eq 32) { Start-Sleep -Milliseconds 300 } } while ($e -eq 32 -and $script:Tries -lt 5)
    $e
}
function Write-Once([string]$method, [byte[]]$bytes) {
    switch ($method) {
        'inplace' { try { [IO.File]::WriteAllBytes($Hosts, $bytes); 0 } catch { "refused: $($_.Exception.InnerException.GetType().Name)" } }
        'replace' { $t = "$Etc\fx21-$([guid]::NewGuid().ToString('N')).tmp"; [IO.File]::WriteAllBytes($t, $bytes); $e = [Fx21]::Replace($Hosts, $t); Remove-Item $t -Force -ErrorAction SilentlyContinue; $e }
        'replace+sd' { $t = "$Etc\fx21-$([guid]::NewGuid().ToString('N')).tmp"; [IO.File]::WriteAllBytes($t, $bytes); $e = [Fx21]::Replace($Hosts, $t); Remove-Item $t -Force -ErrorAction SilentlyContinue; if ($e -eq 0) { icacls $Hosts /setowner 'NT AUTHORITY\SYSTEM' | Out-Null; $e = [Fx21]::SetSd($Hosts, 0x2 -bor 0x4, $BaseSd) }; $e }
        'move'    { $t = "$Etc\fx21-$([guid]::NewGuid().ToString('N')).tmp"; [IO.File]::WriteAllBytes($t, $bytes); $e = [Fx21]::MoveOver($t, $Hosts); Remove-Item $t -Force -ErrorAction SilentlyContinue; $e }
    }
}
# id_kept compares with the file ID at the start of the run: after the first replace it stays false.
function Compare-Meta($m) { "owner=$($m.owner) owner_kept=$($m.owner -eq $Base.owner) dacl_aces_kept=$(($m.dacl -replace '^D:[A-Z]*', '') -eq ($Base.dacl -replace '^D:[A-Z]*', '')) sd_identical=$($m.sddl -eq $Base.sddl)$(if ($m.sddl -ne $Base.sddl) { ' sddl=' + (Clean $m.sddl) }) attrs=$($m.attrs) id_kept=$(($m.info -split ' ')[-1] -eq ($Base.info -split ' ')[-1]) $(($m.info -split ' ')[2])" }

$os = Get-CimInstance Win32_OperatingSystem; $cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
Note 'env' "$($os.Caption) $($cv.DisplayVersion) $($os.BuildNumber).$($cv.UBR); defender $((Get-MpComputerStatus).AMProductVersion) rt=$((Get-MpComputerStatus).RealTimeProtectionEnabled)"
$ip = 10
try {
    # 1. Write methods on a plain file, then with read-only and hidden set first.
    foreach ($attr in 'Archive', 'ReadOnly, Archive', 'Hidden, Archive') {
        foreach ($method in 'inplace', 'replace', 'replace+sd', 'move') {
            $ip++; $c = "write $method attrs=[$attr]"; $n = "fx21-w$ip.hostspd.test"
            Set-ItemProperty $Hosts -Name Attributes -Value $attr
            $want = Content "192.0.2.$ip $n`n"
            $e = Write-Hosts $method $want
            $bytesOk = $e -eq 0 -and (Compare-Object ([IO.File]::ReadAllBytes($Hosts)) $want -SyncWindow 0).Count -eq 0
            $p = if ($e -eq 0) { Pickup $n "192.0.2.$ip" } else { 'n/a' }
            Note $c "err=$e tries=$script:Tries bytes_ok=$bytesOk pickup_ms=$p $(Compare-Meta (Meta))"
            Restore $c
        }
    }
    # 2. Encodings and line endings (ReplaceFileW): does the resolver read the entry?
    foreach ($v in @(@('ansi', "`r`n"), @('ansi', "`n"), @('utf8', "`r`n"), @('utf8bom', "`r`n"), @('utf16', "`r`n"))) {
        $ip++; $c = "encoding $($v[0]) eol=$(if ($v[1] -eq "`n") { 'LF' } else { 'CRLF' })"; $n = "fx21-e$ip.hostspd.test"
        $e = Write-Hosts 'replace' (Content "# fx21 comment`n192.0.2.$ip $n`n" $v[0] $v[1])
        Note $c "err=$e pickup_ms=$(Pickup $n "192.0.2.$ip" 10)"
        Restore $c
    }
    # 3. Pickup with a negative answer already cached, without and with a flush.
    foreach ($method in 'inplace', 'replace') {
        $ip++; $c = "negative-cache $method"; $n = "fx21-n$ip.hostspd.test"
        $pre = Resolves $n
        $e = Write-Hosts $method (Content "192.0.2.$ip $n`n")
        $p = Pickup $n "192.0.2.$ip" 20
        $pf = if ($p -lt 0) { ipconfig /flushdns | Out-Null; Pickup $n "192.0.2.$ip" 5 } else { 'not needed' }
        Note $c "before=[$pre] err=$e pickup_no_flush_ms=$p after_flush_ms=$pf"
        Restore $c
    }
    # 4. Limits: aliases per line, line length, name length.
    foreach ($k in 8, 9, 10, 20, 40) {
        $ip++; $c = "aliases $k on one line"; $names = 1..$k | ForEach-Object { "fx21-a$ip-$_.hostspd.test" }
        $e = Write-Hosts 'replace' (Content "192.0.2.$ip $($names -join ' ')`n")
        $line = "192.0.2.$ip $($names -join ' ')"
        $first = Pickup $names[0] "192.0.2.$ip" 5; $last = Pickup $names[-1] "192.0.2.$ip" 5
        $ok = @($names | Where-Object { (Resolves $_) -eq "192.0.2.$ip" }).Count
        Note $c "err=$e line_chars=$($line.Length) first_ms=$first last_ms=$last resolved=$ok/$k"
        Restore $c
    }
    foreach ($len in 63, 64) {
        $ip++; $c = "label length $len"; $n = ('x' * $len) + '.fx21.hostspd.test'
        $e = Write-Hosts 'replace' (Content "192.0.2.$ip $n`n")
        Note $c "err=$e name_chars=$($n.Length) pickup_ms=$(Pickup $n "192.0.2.$ip" 5)"
        Restore $c
    }
    # 5. A second hard link to hosts: visible by handle; what a replace does to it.
    $link = "$Out\hosts-hardlink"
    cmd /c mklink /H "$link" "$Hosts" | Out-Null
    Note 'hardlink created' "hosts $([Fx21]::Info($Hosts, $true))"
    $ip++; $e = Write-Hosts 'replace' (Content "192.0.2.$ip fx21-h$ip.hostspd.test`n")
    Note 'hardlink then replace' "err=$e hosts $([Fx21]::Info($Hosts, $true)); link $([Fx21]::Info($link, $true)); link_still_old=$((Get-FileHash $link).Hash -eq $Baseline)"
    Remove-Item -Force $link
    Restore 'hardlink'
    Note 'hardlink removed' "hosts $([Fx21]::Info($Hosts, $true))"
    # 6. Reparse point detection, on scratch files only (hosts itself is never replaced by a link).
    $f = "$Out\scratch-target.txt"; 'x' | Set-Content $f
    cmd /c mklink "$Out\scratch-symlink" "$f" | Out-Null
    Note 'reparse: symlink opened without following' ([Fx21]::Info("$Out\scratch-symlink", $true))
    Note 'reparse: symlink opened following' ([Fx21]::Info("$Out\scratch-symlink", $false))
    New-Item -ItemType Junction "$Out\scratch-junction" -Target $Out | Out-Null
    Note 'reparse: junction opened without following' ([Fx21]::Info("$Out\scratch-junction", $true))
    Remove-Item -Force "$Out\scratch-symlink", $f; cmd /c rmdir "$Out\scratch-junction"
} catch {
    Note 'ERROR' "$($_.Exception.Message)"
} finally {
    try { Restore 'final' } catch { }
    $m = Meta
    Note 'final' "hash_ok=$((Get-FileHash $Hosts).Hash -eq $Baseline) $(Compare-Meta $m) temp_left=$(@(Get-ChildItem $Etc -Force -Filter 'fx21-*').Count) backup=$(Split-Path -Leaf $Backup)"
}
