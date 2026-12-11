#!/usr/bin/env bash
# LAB-012: Phase 3 exit run, end to end on the lab, from the repository root:
#   experiments/LAB-012/procedure/run.sh <run-name>
# Takes the lab lock, builds HEAD on the lab, and drives the real agent, service and writer through
# UI Automation in the console session (ed.ps1, probe.ps1; UAC prompts answered by FX-22's
# uac.ps1). A standard user (hostspd-user-a, credential prompt) and a temporary administrator
# (hostspd-admin-t, consent prompt) edit and save; flush and detection; refusals (approval
# cancelled, read-only, extra hard link, stale hash); a concurrent external edit; backups restored;
# the Defender case (ADR-0023 §6). Every check prints PASS or FAIL to raw/<run>/log.txt.
# The lock is released only if the state after equals the state before.
set -uo pipefail
# Text from the lab arrives in the console's code page: grep matches bytes (LC_ALL=C), never
# UTF-8 characters. Only grep: lab.sh's iconv must keep reading UTF-8.
grep() { LC_ALL=C command grep "$@"; }
RUN=${1:?run name}
cd "$(git rev-parse --show-toplevel)"
P=experiments/LAB-012/procedure; L=$P/lab.sh; OUT=experiments/LAB-012/raw/$RUN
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

say "LAB-012 $RUN commit $SHA $(date -Iseconds)"
"$L" ps "\$lock='C:\\AgentLab\\Workspace\\hostspd.lab.lock'; if (Test-Path \$lock) { 'lab busy: ' + (Get-Content \$lock); exit 3 }; \$info=@{owner='Division-x';item='LAB-012';run='$RUN';commit='$SHA';started=(Get-Date).ToString('o');expires=(Get-Date).AddHours(3).ToString('o');changes='LAB-012: service hostspd-lab012, Program Files/ProgramData hostspd, hosts fixture and saves, temporary admin hostspd-admin-t and its session, Defender detection then Remove-MpThreat'} | ConvertTo-Json -Compress; \$fs=[IO.File]::Open(\$lock,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write); \$w=[IO.StreamWriter]::new(\$fs); \$w.Write(\$info); \$w.Close(); 'LOCKED'" | grep -q LOCKED || { say "lock not acquired: not executed"; exit 3; }
STATE="\$h='C:\\Windows\\System32\\drivers\\etc\\hosts'; \$a=Get-Acl \$h; [ordered]@{ hosts=(Get-FileHash \$h).Hash; sddl=\$a.Sddl; attrs=[string](Get-Item -Force \$h).Attributes; pf=(Test-Path \"\$env:ProgramFiles\\hostspd\"); pd=(Test-Path \"\$env:ProgramData\\hostspd\"); admin=[bool](Get-LocalUser hostspd-admin-t -EA 0); services=@(Get-Service hostspd* -EA 0).Count; tasks=@(Get-ScheduledTask hostspd* -EA 0).Count; agents=@(Get-Process hostspd-agent,hostspd-writer -EA 0).Count; threats=@(Get-MpThreatDetection -EA 0 | ? { \$_.ThreatStatusID -eq 1 }).Count; narrator=@(Get-Process Narrator -EA 0).Count; console=((Get-CimInstance Win32_ComputerSystem).UserName -replace '^.*\\\\','') } | ConvertTo-Json -Compress"
"$L" ps "$STATE" | tail -1 > "$OUT/state-before.json"; cat "$OUT/state-before.json" >> "$LOG"
grep -q '"console":"hostspd-user-a"' "$OUT/state-before.json" || say "note: console user is not hostspd-user-a"

say "== build"; "$L" sync >/dev/null 2>&1; "$L" push >/dev/null
"$L" build 2>&1 | grep -aoE 'exit [0-9]+' | tee -a "$LOG" | grep -q 'exit 0' || { say "FAIL build"; FAILS=$((FAILS+1)); }
say "== setup"; ed setup; ed svc-start; ed admin-create
ed switch hostspd-user-a
FIX=$("$L" ed fixture | tail -1 | tr -d '\r')

say "== standard user (hostspd-user-a, credential prompt)"
ed agent; "$L" ed show editor >/dev/null; sleep 3
check "editor opens, reads hosts as the user" "$(ui_wait 'lab012-fx-a')" 'Activa: lab012-fx-a'
# U1: a new name, resolved (and failing) before the save, saved, then resolved and detected.
check "new name does not resolve before the save" "$(probe resolve::lab012-u.hostspd.test)" 'addrs fail'
add_entry 192.0.2.60 lab012-u.hostspd.test 'lab012 user'
press_with_uac credentials Guardar
check "U1 saved (banner)" "$(ui_wait 'Guardado\. Se hizo')" 'Guardado\. Se hizo'
check "U1 line written" "$("$L" ed has '192.0.2.60 lab012-u.hostspd.test')" 'has 1'
check "U1 descriptor kept, one backup" "$("$L" ed state)" 'backups: 1'
check "U1 flush: a later resolution sees the new address" "$(probe resolve::lab012-u.hostspd.test)" 'addrs 192\.0\.2\.60'
check "U1 the product detects it from the hosts file" "$(probe card::lab012-u.hostspd.test)" 'Confirmado.*lab012-u|lab012-u.*Confirmado'
U1=$(hostsha)
# U2: approval cancelled.
probe "act::Activa: lab012-fx-v6.hostspd.test" >/dev/null
press_with_uac no Guardar
check "U2 cancelled: banner" "$(ui_wait 'se cancel')" 'No se guard.*se cancel'
check "U2 cancelled: hosts unchanged" "$(hostsha)" "^$U1$"
# U3: read-only hosts.
ed readonly on
press_with_uac credentials Guardar
check "U3 read-only: refused (banner)" "$(ui_wait 'solo lectura')" 'solo lectura'
check "U3 read-only: hosts unchanged" "$(hostsha)" "^$U1$"
ed readonly off
# U4: an extra hard link to hosts.
ed hardlink on
press_with_uac credentials Guardar
check "U4 hard link: refused as unsafe (banner)" "$(ui_wait 'no est.{1,3}n donde')" 'no est.{1,3}n donde'
check "U4 hard link: hosts unchanged" "$(hostsha)" "^$U1$"
ed hardlink off
# U5: another program edits hosts while an edit is pending.
ed external "'192.0.2.61 lab012-ext.hostspd.test'"
EXT=$(hostsha)
check "U5 concurrent edit: confirmation with the external line" "$(ui_wait 'Otro programa cambi')" 'lab012-ext'
probe "act::Seguir editando" >/dev/null
press_with_uac credentials Guardar
check "U5 stale save refused (Conflict): the dialog again" "$(ui_wait 'Otro programa cambi')" 'Otro programa cambi'
check "U5 stale save: hosts unchanged" "$(hostsha)" "^$EXT$"
probe "act::Recargar y descartar los míos" >/dev/null
check "U5 reload: no changes left" "$(ui_wait 'Sin cambios')" 'Text\|Sin cambios'
# U6: backups, restore the oldest (the fixture).
"$L" ed uac credentials > "$OUT/uac.tmp" 2>&1 & u=$!; sleep 4; probe "act::Copias de seguridad…" >/dev/null; wait $u
BK=$(ui_wait 'Restaurar')
check "U6 backups listed" "$BK" 'Restaurar'
N=$(grep -c 'Button|Restaurar' <<<"$BK")
probe "act::Restaurar…#$N" >/dev/null; probe "act::Restaurar" >/dev/null
check "U6 restored (banner)" "$(ui_wait 'Copia restaurada')" 'Copia restaurada'
check "U6 restore gives the fixture's bytes" "$(hostsha)" "^$FIX$"
"$L" ed probe "'capture'" >/dev/null; "$L" pull capture-0.png "$OUT/user-final.png" 2>/dev/null
ed agent-stop

say "== administrator (hostspd-admin-t, consent prompt)"
if ! ed switch hostspd-admin-t | grep -q 'console user: hostspd-admin-t'; then
    say "FAIL administrator part: hostspd-admin-t did not reach the console (skipped)"; FAILS=$((FAILS+1))
else
sleep 10; ed esc >/dev/null; sleep 2
ed agent; "$L" ed show editor >/dev/null; sleep 3
check "admin: editor opens" "$(ui_wait 'lab012-fx-a')" 'Activa: lab012-fx-a'
add_entry 192.0.2.62 lab012-adm.hostspd.test
press_with_uac yes Guardar
check "A1 saved (banner)" "$(ui_wait 'Guardado\. Se hizo')" 'Guardado\. Se hizo'
check "A1 flush: a later resolution sees it" "$(probe resolve::lab012-adm.hostspd.test)" 'addrs 192\.0\.2\.62'
check "A1 one more backup" "$("$L" ed state)" 'backups: [2-9]'
# A2: Defender (ADR-0023 §6, FX-21): an entry that blocks a Microsoft name.
if ! grep -q '"threats":0' "$OUT/state-before.json"; then say "SKIP A2 Defender case: an active threat existed before the run"; else
ed defender-mark
add_entry 0.0.0.0 settings-win.data.microsoft.com
press_with_uac yes Guardar
check "A2 Defender case: saved with the Defender note" "$(ui_wait 'Defender puede avisar')" 'Defender puede avisar'
sleep 20
# Whether Defender raises event 1116 is Defender's choice (FX-21 saw it, 2 s after a PowerShell
# write); it is recorded, not checked. ADR-0023 §6 asks that the save stands with the note.
say "note A2 Defender events since the save: $("$L" ed defender-events | tr '\n' ' ')"
check "A2 Defender did not revert it" "$("$L" ed has 'settings-win.data.microsoft.com')" 'has 1'
probe "act::Más acciones: settings-win.data.microsoft.com" >/dev/null
sleep 1; probe "act::Eliminar" >/dev/null
check "A2 entry deleted in the editor" "$(ui_wait 'cambio sin guardar')" 'cambio sin guardar'
press_with_uac yes Guardar
check "A2 removal saved (banner)" "$(ui_wait 'Guardado\. Se hizo')" 'Guardado\. Se hizo'
check "A2 entry removed again" "$("$L" ed has 'settings-win.data.microsoft.com')" 'has 0'
check "A2 Defender threat cleaned" "$("$L" ed defender-clean)" 'active threats: 0'
fi
"$L" ed probe "'capture'" >/dev/null; "$L" pull capture-0.png "$OUT/admin-final.png" 2>/dev/null
ed agent-stop
fi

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
