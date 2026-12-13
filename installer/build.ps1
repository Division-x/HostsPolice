# Builds the HostsPolice MSI (ADR-0025): verified WiX, two builds, identical tables, ADR checks.
# Windows PowerShell 5.1 or pwsh.
# Usage: pwsh installer/build.ps1 -BinDir target\release -OutDir out
param([Parameter(Mandatory)][string]$BinDir, [Parameter(Mandatory)][string]$OutDir)
$ErrorActionPreference = 'Stop'
$Root = Split-Path $PSScriptRoot -Parent
$BinDir = (Resolve-Path $BinDir).Path
New-Item -ItemType Directory -Force $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path
function Fail($m) { Write-Host "INSTALLER FAIL: $m"; exit 1 }

# Version from the workspace; a tag must say the same.
$ver = (Select-String -Path "$Root\Cargo.toml" -Pattern '^version = "(.+)"$' | Select-Object -First 1).Matches[0].Groups[1].Value
if ($env:GITHUB_REF_TYPE -eq 'tag' -and $env:GITHUB_REF_NAME -ne "v$ver") { Fail "tag $env:GITHUB_REF_NAME is not v$ver" }
$pc = Get-Content "$Root\installer\product-codes.tsv" | Where-Object { $_ -match "^$([regex]::Escape($ver))\t" } | ForEach-Object { ($_ -split "`t")[1] }
if (-not $pc) { Fail "no ProductCode for $ver in installer/product-codes.tsv" }

# WiX and its Util extension: downloaded, checked against installer/tools.sha256, then used from
# a local feed only.
$feed = Join-Path $OutDir 'feed'; New-Item -ItemType Directory -Force $feed | Out-Null
foreach ($line in Get-Content "$Root\installer\tools.sha256") {
  $sha, $file = $line -split '\s+', 2
  $id, $v = $file -replace '\.nupkg$' -split '\.(?=\d)', 2
  $dst = Join-Path $feed $file
  Invoke-WebRequest -UseBasicParsing "https://api.nuget.org/v3-flatcontainer/$id/$v/$file" -OutFile $dst
  if ((Get-FileHash $dst -Algorithm SHA256).Hash -ne $sha.ToUpper()) { Fail "$file does not match its pinned SHA-256" }
}
$cfg = Join-Path $OutDir 'nuget.config'
"<configuration><packageSources><clear /><add key=`"local`" value=`"$feed`" /></packageSources></configuration>" | Set-Content $cfg
Push-Location $Root
try {
  dotnet tool restore --configfile $cfg | Out-Host
  if ($LASTEXITCODE) { Fail 'dotnet tool restore' }
  $ext = Join-Path $OutDir 'util'
  $zip = Join-Path $OutDir 'util.zip'  # Windows PowerShell's Expand-Archive wants .zip
  Copy-Item (Join-Path $feed 'wixtoolset.util.wixext.6.0.2.nupkg') $zip
  Expand-Archive -Force $zip $ext
  Remove-Item $zip
  $extDll = (Get-ChildItem $ext -Recurse -Filter WixToolset.Util.wixext.dll | Select-Object -First 1).FullName
  if (-not $extDll) { Fail 'Util extension DLL not found in its package' }

  # Two builds; their tables must be identical (ADR-0025 §1).
  foreach ($n in 'a', 'b') {
    dotnet wix build -arch x64 -pdbtype none -ext $extDll -d "Version=$ver" -d "ProductCode=$pc" `
      -d "BinDir=$BinDir" -d "RepoDir=$Root" installer\hostspd.wxs -o "$OutDir\$n.msi" | Out-Host
    if ($LASTEXITCODE) { Fail "wix build $n" }
    # Own process: Windows Installer's COM handle on the MSI closes when it exits.
    & (Get-Process -Id $PID).Path -NoProfile -ExecutionPolicy Bypass -File "$Root\installer\dump-tables.ps1" "$OutDir\$n.msi" "$OutDir\$n.tables.txt"
    if ($LASTEXITCODE) { Fail "table dump $n" }
  }
  if (Compare-Object (Get-Content "$OutDir\a.tables.txt") (Get-Content "$OutDir\b.tables.txt")) { Fail 'two builds gave different tables' }
  python -I installer\check_msi.py "$OutDir\a.tables.txt"
  if ($LASTEXITCODE) { Fail 'the tables do not match ADR-0025' }
} finally { Pop-Location }

$name = "HostsPolice-$ver-x64"
Move-Item -Force "$OutDir\a.msi" "$OutDir\$name.msi"
Move-Item -Force "$OutDir\a.tables.txt" "$OutDir\$name.tables.txt"
$h = (Get-FileHash "$OutDir\$name.msi" -Algorithm SHA256).Hash.ToLower()
"$h  $name.msi" | Set-Content -NoNewline "$OutDir\$name.msi.sha256"
Remove-Item -Recurse -Force "$OutDir\b.msi", "$OutDir\b.tables.txt", $feed, $ext, $cfg
Write-Host "INSTALLER OK: $name.msi $h"
