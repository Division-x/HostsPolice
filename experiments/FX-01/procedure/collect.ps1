# FX-01 collection script. READ-ONLY: no ETW session, no setting change, no hosts access.
# Usage (Windows PowerShell 5.1): powershell -NoProfile -ExecutionPolicy Bypass -File collect.ps1 -Out <dir>
param([Parameter(Mandatory = $true)][string]$Out)
$ErrorActionPreference = 'Stop'
$p = 'Microsoft-Windows-DNS-Client'
$utf8 = New-Object System.Text.UTF8Encoding($false)
New-Item -ItemType Directory -Force -Path $Out | Out-Null
function W($name, $text) { [IO.File]::WriteAllText((Join-Path $Out $name), $text, $utf8) }

# 1. Build
$cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
W 'build.json' ([ordered]@{
    DisplayVersion = $cv.DisplayVersion; CurrentBuild = $cv.CurrentBuild; UBR = $cv.UBR
    EditionID = $cv.EditionID; ProductName = $cv.ProductName
    Caption = (Get-CimInstance Win32_OperatingSystem).Caption
    Arch = $env:PROCESSOR_ARCHITECTURE
} | ConvertTo-Json)

# 2. Full manifest via wevtutil (cmd redirect keeps wevtutil's own bytes)
cmd /c "wevtutil gp $p /ge:true /gm:true /f:xml > `"$(Join-Path $Out 'provider-manifest.xml')`""
if ($LASTEXITCODE -ne 0) { throw "wevtutil exit $LASTEXITCODE" }

# 3. Event list via Get-WinEvent -ListProvider, flattened to plain values for stable JSON
$prov = Get-WinEvent -ListProvider $p
function F($o) { if ($null -eq $o) { $null } else { [ordered]@{ Name = $o.Name; Value = $o.Value; DisplayName = $o.DisplayName } } }
$events = foreach ($e in ($prov.Events | Sort-Object Id, Version)) {
    [ordered]@{
        Id = $e.Id; Version = $e.Version
        LogLink = $(if ($e.LogLink) { $e.LogLink.LogName } else { $null })
        Level = F $e.Level; Opcode = F $e.Opcode; Task = F $e.Task
        Keywords = @($e.Keywords | Sort-Object Value | ForEach-Object { F $_ })
        Template = $e.Template; Description = $e.Description
    }
}
W 'events.json' (ConvertTo-Json -InputObject @($events) -Depth 5)

# 4. logman view (keywords / levels)
W 'logman-provider.txt' ((logman query providers $p) -join "`r`n")

# 5. Binary versions: resolver DLLs + the provider's registered message/resource files
$pub = Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\WINEVT\Publishers\{1c95126e-7eea-49a9-a3fe-a378b03ddb4d}"
$files = @("$env:SystemRoot\System32\dnsapi.dll", "$env:SystemRoot\System32\dnsrslvr.dll",
    [Environment]::ExpandEnvironmentVariables([string]$pub.MessageFileName),
    [Environment]::ExpandEnvironmentVariables([string]$pub.ResourceFileName)) | Select-Object -Unique
W 'file-versions.json' (ConvertTo-Json -Depth 3 -InputObject @(foreach ($f in $files) {
    $i = Get-Item -LiteralPath $f
    [ordered]@{ Path = $f; FileVersion = $i.VersionInfo.FileVersion
        ProductVersion = $i.VersionInfo.ProductVersion; Length = $i.Length
        SHA256 = (Get-FileHash -LiteralPath $f -Algorithm SHA256).Hash }
}))
W 'publisher-registration.json' ([ordered]@{
    Name = $pub.'(default)'; MessageFileName = $pub.MessageFileName; ResourceFileName = $pub.ResourceFileName
} | ConvertTo-Json)
