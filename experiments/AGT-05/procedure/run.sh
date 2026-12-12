#!/usr/bin/env bash
# AGT-05: with the LAB-012 tools, end consent.exe while the editor waits for the elevation and check
# that the editor reports the save as not done, Windows shows no "Restrictions" box of its own, and
# hosts is unchanged. From the repository root: experiments/AGT-05/procedure/run.sh <run-name>
set -uo pipefail
# Text from the lab arrives in the console's code page: grep matches bytes (LC_ALL=C), never
# UTF-8 characters. Only grep: lab.sh's iconv must keep reading UTF-8.
grep() { LC_ALL=C command grep "$@"; }
RUN=${1:?run name}
cd "$(git rev-parse --show-toplevel)"
P=experiments/LAB-012/procedure; L=$P/lab.sh; OUT=experiments/AGT-05/raw/$RUN
mkdir -p "$OUT"; LOG=$OUT/log.txt; : > "$LOG"
SHA=$(git rev-parse HEAD); FAILS=0
say() { echo "$*" | tee -a "$LOG"; }
ed() { "$L" ed "$@" 2>&1 | grep -av 'CLIXML\|<Objs' | tee -a "$LOG"; }
probe() { "$L" ed probe "'$1'" 2>&1 | grep -av 'CLIXML\|<Objs'; }
# check <label> <command output> <extended regex>
check() { if grep -Eq -- "$3" <<<"$2"; then say "PASS $1"; else say "FAIL $1 [$(tr '\n' ' ' <<<"$2" | cut -c1-300)]"; FAILS=$((FAILS+1)); fi; }
# Waits up to 30 s for a UI Automation dump matching a regex; prints the last dump.
ui_wait() { local d t=0; while :; do d=$(probe uia); grep -Eq -- "$1" <<<"$d" && break; t=$((t+3)); [ $t -ge 30 ] && break; sleep 3; done; echo "$d"; }
# Answers the next prompt in the background, presses <button>, waits for the answer.
press_with_uac() { probe "front::Archivo hosts" >> "$LOG"; "$L" ed uac "$1" > "$OUT/uac.tmp" 2>&1 & local u=$!; sleep 4; probe "act::$2" >/dev/null; wait $u; grep -E 'pressed|still' "$OUT/uac.tmp" >> "$LOG"; }
# add_entry <address> <names> [comment]: Add, then each field once the row exists, each value
# checked; then waits until Save is enabled.
add_entry() {
    probe "act::＋ Añadir entrada" >/dev/null
    ui_wait 'Edit\|Direcc' >/dev/null
    local f v i
    for f in "Dirección=$1" "Nombres=$2" ${3:+"Comentario=$3"}; do
        v=${f#*=}
        for i in 1 2 3; do probe "set::$f" | grep -qF "set: $v" && break; sleep 2; done
    done
    ui_wait 'Button\|Guardar\|focusable=True\|enabled=True' >/dev/null
}
state() { "$L" ed state 2>&1 | grep -a '^hosts' | sed 's/^hosts //'; }
hostsha() { state | sed 's/ .*//; s/sha256=//'; }

say "AGT-05 $RUN commit $SHA $(date -Iseconds)"
"$L" ps "\$lock='C:\\AgentLab\\Workspace\\hostspd.lab.lock'; if (Test-Path \$lock) { 'lab busy: ' + (Get-Content \$lock); exit 3 }; \$info=@{owner='Division-x';item='AGT-05';run='$RUN';commit='$SHA';started=(Get-Date).ToString('o');expires=(Get-Date).AddHours(3).ToString('o');changes='AGT-05 (LAB-012 tools): service hostspd-lab012, Program Files/ProgramData hostspd, hosts fixture, temporary admin hostspd-admin-t, consent.exe ended once'} | ConvertTo-Json -Compress; \$fs=[IO.File]::Open(\$lock,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write); \$w=[IO.StreamWriter]::new(\$fs); \$w.Write(\$info); \$w.Close(); 'LOCKED'" | grep -q LOCKED || { say "lock not acquired: not executed"; exit 3; }
STATE="\$h='C:\\Windows\\System32\\drivers\\etc\\hosts'; \$a=Get-Acl \$h; [ordered]@{ hosts=(Get-FileHash \$h).Hash; sddl=\$a.Sddl; attrs=[string](Get-Item -Force \$h).Attributes; pf=(Test-Path \"\$env:ProgramFiles\\hostspd\"); pd=(Test-Path \"\$env:ProgramData\\hostspd\"); admin=[bool](Get-LocalUser hostspd-admin-t -EA 0); services=@(Get-Service hostspd* -EA 0).Count; tasks=@(Get-ScheduledTask hostspd* -EA 0).Count; agents=@(Get-Process hostspd-agent,hostspd-writer -EA 0).Count; threats=@(Get-MpThreatDetection -EA 0 | ? { \$_.ThreatStatusID -eq 1 }).Count; narrator=@(Get-Process Narrator -EA 0).Count; console=((Get-CimInstance Win32_ComputerSystem).UserName -replace '^.*\\\\','') } | ConvertTo-Json -Compress"
"$L" ps "$STATE" | tail -1 > "$OUT/state-before.json"; cat "$OUT/state-before.json" >> "$LOG"
grep -q '"console":"hostspd-user-a"' "$OUT/state-before.json" || say "note: console user is not hostspd-user-a"

say "== build"; "$L" sync >/dev/null 2>&1; "$L" push >/dev/null
"$L" build 2>&1 | grep -aoE 'exit [0-9]+' | tee -a "$LOG" | grep -q 'exit 0' || { say "FAIL build"; FAILS=$((FAILS+1)); }
say "== setup"; ed setup; ed svc-start; ed admin-create
ed switch hostspd-user-a
FIX=$("$L" ed fixture | tail -1 | tr -d '\r')

say "== consent process ended while the editor waits (hostspd-user-a, credential prompt)"
ed agent; "$L" ed show editor >/dev/null; sleep 3
check "editor opens" "$(ui_wait 'lab012-fx-a')" 'Activa: lab012-fx-a'
BEFORE=$(hostsha)
probe "act::Activa: lab012-fx-v6.hostspd.test" >/dev/null
probe "front::Archivo hosts" >> "$LOG"
probe "act::Guardar" >/dev/null
W=$("$L" ps "\$t=0; while (-not (Get-Process consent -EA 0) -and \$t -lt 30) { Start-Sleep 1; \$t++ }; if (Get-Process consent -EA 0) { Start-Sleep 2; Get-Process consent | Stop-Process -Force; 'consent ended' } else { 'no consent process' }" | tail -1)
say "$W"
check "the elevation prompt appeared and was ended" "$W" 'consent ended'
sleep 5
D=$(ui_wait 'No se guard')
check "the editor reports the save as not done" "$D" 'No se guard'
check "no shell error box (Restricciones)" "$(grep -c 'Restricciones' <<<"$D")" '^0$'
check "hosts unchanged" "$(hostsha)" "^$BEFORE$"
"$L" ed probe "'capture'" >/dev/null; "$L" pull capture-0.png "$OUT/editor-after.png" 2>/dev/null
ed agent-stop

say "== teardown"
ed switch hostspd-user-a; ed logoff hostspd-admin-t; sleep 10
ed teardown
"$L" ps "$STATE" | tail -1 > "$OUT/state-after.json"; cat "$OUT/state-after.json" >> "$LOG"
if cmp -s "$OUT/state-before.json" "$OUT/state-after.json"; then
    say "PASS restore (state after == state before)"
    "$L" ps "Remove-Item 'C:\\AgentLab\\Workspace\\hostspd.lab.lock'; 'lock released'" >> "$LOG"
else
    say "FAIL restore: state differs, lock KEPT (docs/lab/windows-lab.md §6)"; FAILS=$((FAILS+1))
fi
rm -f "$OUT/uac.tmp"
say "RESULT: $([ $FAILS -eq 0 ] && echo PASS || echo "FAIL ($FAILS)")"
