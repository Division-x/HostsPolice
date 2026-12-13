# AGT-05: no shell error box when the writer's elevation fails

| Field | Value |
|---|---|
| Backlog item | [backlog/items/AGT-05.md](../../backlog/items/AGT-05.md) |
| Question | With `SEE_MASK_FLAG_NO_UI`, does ending the consent process while the editor waits leave only the editor's own result, with no Windows error box and `hosts` unchanged? |
| Related ADRs | ADR-0023, ADR-0024 |
| Git commit | first line of `raw/run1/log.txt` |
| Windows | Windows 11 Home 26H2, build 26300.10251 |
| Date / operator | 2026-12-11 / Division-x (agent) |
| Lab lock | taken and released by [`procedure/run.sh`](procedure/run.sh) (LAB-012's tools) |

## Before
LAB-012 (2026-12-11, while debugging run 4): with the writer launched without
`SEE_MASK_FLAG_NO_UI`, ending `consent.exe` made Windows show its "Restricciones" box ("Esta
operación ha sido cancelada debido a las restricciones especificadas para este equipo") in the
agent's process, over the editor. The box blocked the next Save until it was dismissed.

## Change
`crates/win/src/ui/writer.rs`: the launch flags are one constant, `LAUNCH_MASK`, which now
includes `SEE_MASK_FLAG_NO_UI`. A unit test pins the three flags (it runs on Windows: CI's Windows
job and the lab battery). The failure keeps its existing mapping: `ShellExecuteExW` fails →
`Failure::Launch` → the editor's "not saved: could not start saving" result (`Cancelled` if Windows
reports `ERROR_CANCELLED`).

## Procedure
[`procedure/run.sh`](procedure/run.sh) `run1`, from LAB-012's driver:
1. Take the lock and record the state.
2. Build on the lab, set up the test service and writer, open the editor as `hostspd-user-a`.
3. Toggle one entry, bring the editor to the front and press Save.
4. Wait for `consent.exe`, then end it.
5. Read every agent window through UI Automation, then tear down and compare the state.

## Result: PASS
- The prompt appeared and was ended (`consent ended`).
- The editor shows "No se guardó: no se pudo empezar a guardar (el escritor no está instalado en
  una carpeta protegida, o no respondió). No cambió nada."
  ([`raw/run1/editor-after.png`](raw/run1/editor-after.png)).
- No "Restricciones" window among the agent's windows. `hosts` is unchanged, the state after
  equals the state before, and the lock was released.

## Limitations
- The result text names the two usual causes, not the ended prompt. Accurate enough, since the
  writer did not respond, so the text is left as it is.
- One lab, one build.
