# FX-18: a borderless window covering the primary screen for -Sec seconds, to trigger the
# "full-screen app" automatic Do Not Disturb rule. Windows PowerShell 5.1, desktop session.
param([int]$Sec = 15)
Add-Type -AssemblyName System.Windows.Forms
$f = New-Object Windows.Forms.Form
$f.FormBorderStyle = 'None'; $f.WindowState = 'Maximized'; $f.TopMost = $true; $f.BackColor = 'Black'; $f.Text = 'FX-18 full screen'
$f.Show(); $end = (Get-Date).AddSeconds($Sec)
while ((Get-Date) -lt $end) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 100 }
$f.Close()
