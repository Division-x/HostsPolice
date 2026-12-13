#!/usr/bin/env bash
# BEN-01: the installed product measured on the lab (F-40), from the repository root:
#   experiments/BEN-01/procedure/run.sh <run> <ci-run-id>
# The CI-built MSI (artefact "msi"): install and uninstall timed 3 times; then installed with
# LAB-014's fixture; hostspd-user-a's agent (update check already done today, so it stays quiet)
# measured idle, the editor's open time, both processes under load, idle again after it; the writer
# during one save through the editor (temporary administrator's credentials). Teardown and the
# LAB-014 state check. Reuses LAB-014's lab.sh, ed.ps1, probe.ps1 and SVC-01's load worker.
set -uo pipefail
grep() { LC_ALL=C command grep "$@"; }
RUN=${1:?run name}; CI=${2:?CI run id with the msi artefact}
cd "$(git rev-parse --show-toplevel)"
L=experiments/LAB-014/procedure/lab.sh; P=experiments/BEN-01/procedure; OUT=experiments/BEN-01/raw/$RUN
mkdir -p "$OUT"; LOG=$OUT/log.txt; : > "$LOG"; FAILS=0
W='C:\AgentLab\Workspace\hostspd\LAB-014'
say() { echo "$*" | tee -a "$LOG"; }
ed() { "$L" ed "$@" 2>&1 | grep -av 'CLIXML\|<Objs'; }
ben() { "$L" ps "& '$W\\ben.ps1' $*" 2>&1 | grep -av 'CLIXML\|<Objs' | tee -a "$LOG"; }
probe() { "$L" ed probe "'$1'" 2>&1 | grep -av 'CLIXML\|<Objs'; }
check() { if grep -Eq -- "$3" <<<"$2"; then say "PASS $1"; else say "FAIL $1 [$(tr '\n' ' ' <<<"$2" | cut -c1-300)]"; FAILS=$((FAILS+1)); fi; }
ui_wait() { local d t=0; while :; do d=$(probe uia); grep -Eq -- "$1" <<<"$d" && break; t=$((t+3)); [ $t -ge 30 ] && break; sleep 3; done; echo "$d"; }

say "BEN-01 $RUN commit $(git rev-parse HEAD) $(date -Iseconds)"
rm -rf "$OUT/ci"; gh run download "$CI" -n msi -D "$OUT/ci" >/dev/null || { say "FAIL no msi artefact"; exit 1; }
MSI=$(cd "$OUT/ci" && ls *.msi)
[[ $MSI =~ ^HostsPolice-[0-9]+\.[0-9]+\.[0-9]+-x64\.msi$ ]] || { say "FAIL unexpected artefact name"; exit 1; }
say "msi $MSI from CI run $CI ($(gh run view "$CI" --json headSha -q .headSha)) sha256 $(sha256sum "$OUT/ci/$MSI" | cut -c1-64) size $(stat -c %s "$OUT/ci/$MSI")"
"$L" ps "\$l='C:\\AgentLab\\Workspace\\hostspd.lab.lock'; if (Test-Path \$l) { 'busy'; exit 3 }; Set-Content \$l '{\"owner\":\"Division-x\",\"item\":\"BEN-01\",\"run\":\"$RUN\",\"changes\":\"HostsPolice MSI installed and uninstalled, hosts fixture and one save, temporary admin hostspd-admin-t, hostspd-user-a settings and agent\"}'; 'LOCKED'" | grep -q LOCKED || { say "lock not acquired: not executed"; exit 3; }
STATE=$(cat experiments/LAB-014/procedure/state.ps1)
"$L" ps "$STATE" | tail -1 > "$OUT/state-before.json"
"$L" push >/dev/null
for f in "$P/ben.ps1" "$P/editor-time.ps1" experiments/SVC-01/procedure/load-worker.ps1; do scp -q -o LogLevel=ERROR "$f" "winlab:C:/AgentLab/Workspace/hostspd/LAB-014/$(basename "$f")"; done
"$L" ps "New-Item -ItemType Directory -Force '$W\\msi' | Out-Null" >/dev/null
scp -q -o LogLevel=ERROR "$OUT/ci/$MSI" "winlab:C:/AgentLab/Workspace/hostspd/LAB-014/msi/$MSI"
M="$W\\msi\\$MSI"
say "windows $("$L" ps '$v=Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion"; "$((Get-CimInstance Win32_OperatingSystem).Caption) $($v.DisplayVersion) $($v.CurrentBuild).$($v.UBR)"; "cores " + [Environment]::ProcessorCount; "power " + (Get-CimInstance Win32_Battery -EA 0 | % { if ($_.BatteryStatus -eq 2) { "AC" } else { "battery" } })' | tr '\n' ' ')"

say "== MSI install and uninstall time (3 cycles)"
ben msi-time "'$M'" 3 >/dev/null
check "msi cycles: 3, every exit 0" "$(grep -ac '^cycle [0-9] install_ms [0-9]* exit 0 uninstall_ms [0-9]* exit 0' "$LOG")" '^3$'

say "== installed, hostspd-user-a's agent"
check "install with the fixture" "$(ed setup "'$M'")" 'SMOKE: PASS'
ed switch hostspd-user-a >/dev/null
check "console is hostspd-user-a" "$("$L" ps '(Get-CimInstance Win32_ComputerSystem).UserName')" 'hostspd-user-a'
CFG='C:\Users\hostspd-user-a\AppData\Roaming\hostspd\settings.ini'
"$L" ps "New-Item -ItemType Directory -Force (Split-Path '$CFG') | Out-Null; [IO.File]::WriteAllText('$CFG', \"version = 1\`nupdate_check = on\`nupdate_checked = \$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())\`n\")" >/dev/null
check "agent started" "$(ed agent)" 'pid [0-9]+ session'
sleep 60

say "== idle, 300 s (agent started 60 s before)"
ben sample idle 300 >/dev/null
say "== editor open time (5 opens)"
ben editor-time 5 >/dev/null
check "editor opened 5 times" "$(grep -ac '^open [0-9] ms' "$LOG")" '^5$'
say "== under load: 2 workers x 30000 lookups of a fixture name, sampled 120 s"
ben load lab014-fx-a.hostspd.test 30000 >/dev/null
ben sample load 120 >/dev/null
ben load-done >/dev/null
check "load: 2 workers, no lookup failed" "$(grep -ac '^worker .* ok 30000 failed 0 in' "$LOG")" '^2$'
say "== idle again, 120 s"
ben sample after 120 >/dev/null

say "== writer during one save (hostspd-admin-t's credentials)"
ed admin-create >/dev/null
"$L" ed show editor >/dev/null; sleep 3
check "editor open" "$(ui_wait 'lab014-fx-a')" 'lab014-fx-a'
probe "act::＋ Añadir entrada" >/dev/null; ui_wait 'Direcc' >/dev/null
for f in "Dirección=192.0.2.80" "Nombres=ben01.hostspd.test"; do for i in 1 2 3; do probe "set::$f" | grep -qF "set: ${f#*=}" && break; sleep 2; done; done
"$L" ps "& '$W\\ben.ps1' writer-watch 90" 2>&1 | grep -av 'CLIXML\|<Objs' > "$OUT/writer.tmp" & WPID=$!
probe "front::Archivo hosts" >/dev/null
"$L" ed uac credentials > "$OUT/uac.tmp" 2>&1 & U=$!; sleep 4; probe "act::Guardar" >/dev/null; wait $U
check "save done (banner)" "$(ui_wait 'Guardado\. Se hizo')" 'Guardado\. Se hizo'
wait $WPID; cat "$OUT/writer.tmp" >> "$LOG"; rm -f "$OUT/writer.tmp" "$OUT/uac.tmp"
check "writer seen" "$(grep -a '^writer processes' "$LOG")" 'writer processes [1-9]'

say "== teardown"
for f in idle load after; do scp -q -o LogLevel=ERROR "winlab:C:/AgentLab/Workspace/hostspd/LAB-014/out/$f.csv" "$OUT/$f.csv" 2>/dev/null; done
"$L" ps "Get-ScheduledTask hostspd-ben01* -EA 0 | % { Stop-ScheduledTask \$_.TaskName -EA 0; Unregister-ScheduledTask \$_.TaskName -Confirm:\$false }; Remove-Item -Force '$W\\out\\*.csv', '$W\\out\\load-*.txt', '$W\\out\\editor-time.txt' -EA 0" >/dev/null
ed teardown >/dev/null
"$L" ps "$STATE" | tail -1 > "$OUT/state-after.json"
if cmp -s "$OUT/state-before.json" "$OUT/state-after.json"; then
  say "PASS restore"; "$L" ps "Remove-Item 'C:\\AgentLab\\Workspace\\hostspd.lab.lock'" >/dev/null
else say "FAIL restore: lock KEPT"; FAILS=$((FAILS+1)); fi
rm -rf "$OUT/ci"
sed -i 's/192\.168\.[0-9.]*/<lab>/g' "$LOG"
[ $FAILS -eq 0 ] && say "RESULT: PASS" || say "RESULT: FAIL ($FAILS)"
