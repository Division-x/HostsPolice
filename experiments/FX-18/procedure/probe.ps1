# FX-18: read-only probe of every candidate Do Not Disturb signal, one line of key=value.
# Run in the interactive user's session with Windows PowerShell 5.1 (WinRT projection):
#   powershell -NoProfile -ExecutionPolicy Bypass -File probe.ps1 -Label <state>
# Documented: SHQueryUserNotificationState, FocusSessionManager, ToastNotifier.Setting.
# Undocumented (lab harness only, never product): WNF quiet-hours profile state.
param([string]$Label = 'unlabelled')
$ErrorActionPreference = 'Stop'
Add-Type -Namespace P -Name N -MemberDefinition @'
[DllImport("shell32.dll")] public static extern int SHQueryUserNotificationState(out int state);
[DllImport("ntdll.dll")] public static extern int NtQueryWnfStateData(ref ulong name, System.IntPtr type, System.IntPtr scope, out uint stamp, byte[] buf, ref uint size);
'@
$r = [ordered]@{ label = $Label; time = (Get-Date).ToString('HH:mm:ss') }

$q = 0
$hr = [P.N]::SHQueryUserNotificationState([ref]$q)
$names = @{ 1 = 'NOT_PRESENT'; 2 = 'BUSY'; 3 = 'RUNNING_D3D_FULL_SCREEN'; 4 = 'PRESENTATION_MODE'; 5 = 'ACCEPTS_NOTIFICATIONS'; 6 = 'QUIET_TIME'; 7 = 'APP' }
$r.quns = if ($hr -eq 0) { $names[$q] } else { 'hr=0x{0:x8}' -f $hr }

try {
    $null = [Windows.UI.Shell.FocusSessionManager, Windows.UI.Shell, ContentType = WindowsRuntime]
    $r.focus_supported = [Windows.UI.Shell.FocusSessionManager]::IsSupported
    $r.focus_active = if ($r.focus_supported) { [Windows.UI.Shell.FocusSessionManager]::GetDefault().IsFocusActive } else { 'n/a' }
} catch { $r.focus_active = 'error: ' + $_.Exception.Message.Split("`n")[0] }

try {
    $null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
    $ps = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'
    $r.toast_setting = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($ps).Setting
} catch { $r.toast_setting = 'error: ' + $_.Exception.Message.Split("`n")[0] }

# WNF_SHEL_QUIETHOURS_ACTIVE_PROFILE_CHANGED: active quiet-hours profile id (undocumented).
$wnf = [uint64]0x0d83063ea3bf1c75; $buf = New-Object byte[] 16; $size = [uint32]16; $stamp = [uint32]0
$st = [P.N]::NtQueryWnfStateData([ref]$wnf, [IntPtr]::Zero, [IntPtr]::Zero, [ref]$stamp, $buf, [ref]$size)
$r.wnf_quiet_profile = if ($st -eq 0 -and $size -ge 4) { [BitConverter]::ToUInt32($buf, 0) } else { 'status=0x{0:x8} size={1}' -f $st, $size }

$k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings'
$r.noc_global_toasts = (Get-ItemProperty $k -EA SilentlyContinue).NOC_GLOBAL_SETTING_TOASTS_ENABLED
($r.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)" }) -join ' '
