# FX-19: raise one toast from an unpackaged process (Windows PowerShell 5.1, interactive session).
#   -Register none|registry   none: AUMID never registered; registry: HKCU AppUserModelId key only
#   -Scenario default|reminder  reminder: scenario="reminder" with buttons (stays until dismissed)
#   -Cleanup                  remove what -Register registry created, and the toasts in history
# Prints one key=value line. The caller takes the screenshot.
param([ValidateSet('none', 'registry')][string]$Register = 'none', [ValidateSet('default', 'reminder')][string]$Scenario = 'default', [switch]$Cleanup)
$ErrorActionPreference = 'Stop'
$aumid = "HostsPolice.FX19.$Register"
$key = "HKCU:\Software\Classes\AppUserModelId\$aumid"
$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$null = [Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
if ($Cleanup) {
    foreach ($a in 'HostsPolice.FX19.none', 'HostsPolice.FX19.registry') { try { [Windows.UI.Notifications.ToastNotificationManager]::History.Clear($a) } catch {} }
    Remove-Item 'HKCU:\Software\Classes\AppUserModelId\HostsPolice.FX19.*' -Recurse -EA SilentlyContinue
    "cleanup keys_left=$(@(Get-ChildItem HKCU:\Software\Classes\AppUserModelId -EA SilentlyContinue | Where-Object PSChildName -like 'HostsPolice.FX19.*').Count)"
    return
}
if ($Register -eq 'registry') {
    New-Item $key -Force | Out-Null
    New-ItemProperty $key -Name DisplayName -Value 'hostspd (FX-19)' -Force | Out-Null
}
$actions = if ($Scenario -eq 'reminder') { '<actions><action content="Dismiss" arguments="dismiss" activationType="system"/><action content="Mute 15 min" arguments="mute"/></actions>' } else { '' }
$scen = if ($Scenario -eq 'reminder') { ' scenario="reminder"' } else { '' }
$xml = "<toast$scen><visual><binding template=`"ToastGeneric`"><text>example.test &#8594; 127.0.0.1</text><text>FX-19 $Register $Scenario</text></binding></visual>$actions</toast>"
$doc = New-Object Windows.Data.Xml.Dom.XmlDocument; $doc.LoadXml($xml)
$n = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($aumid)
$err = 'none'
try { $n.Show([Windows.UI.Notifications.ToastNotification]::new($doc)) } catch { $err = $_.Exception.Message.Split("`n")[0] }
Start-Sleep 1
$hist = @([Windows.UI.Notifications.ToastNotificationManager]::History.GetHistory($aumid)).Count
"register=$Register scenario=$Scenario setting=$($n.Setting) show_error=$err history=$hist time=$((Get-Date).ToString('HH:mm:ss'))"
