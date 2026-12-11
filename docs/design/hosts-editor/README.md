# Hosts editor design (DES-01)

The proposed design of the hosts editor in the agent (AGT-04): the table, validation, save, the
F-35 conflict dialog and the backups list (OD-17). It follows the agreed agent style
([agent-ui](../agent-ui/README.md)): same card, colours, type and EN/ES tables. **Status:
proposed, waiting for the owner's approval**; AGT-04 starts only after it.

- [`mockup.html`](mockup.html): the reference page (open it in a browser);
  [`mockup.png`](mockup.png) is its rendering. Each section has a caption with the behaviour.

## What the mockup decides

| # | Section | Decisions |
|---|---|---|
| 1 | Editor, dark, EN | Opens from a new tray item `Edit hosts file…`. Loads `hosts` read-only as the user (OD-18). One row per entry: enabled, address, names, comment (F-32, OD-19). Disabled = the line commented out. Validation as the user types, message under the field. Comment, blank and ignored lines are counted, never shown as rows, kept byte for byte (CORE-04). Save carries the Windows shield, is disabled while a row has a problem, and the footer says it asks for an administrator's approval and makes a backup first. While the writer runs, a sheet says Windows is waiting for approval. |
| 2 | Editor, light, ES | Filter by name (OD-19) over enabled and disabled entries. Saved banner. Closing with unsaved changes asks to save or discard. Unsaved edits are not stored anywhere (invariant 6). |
| 3 | Save results | One banner per ADR-0023 result code, EN and ES, in the ADR's order. Mint: in use. Amber: in place, needs a look. Red: not written, or possibly wrong. An unknown code or no result is never shown as success. `Conflict` opens section 4. Defender note (T12). |
| 4 | Conflict (F-35) | Shows the external change as removed/added lines. Choices: keep editing (focused), reload and discard mine, save mine anyway (new approval, against the file just read). Also offered when `HostsChanged` arrives with unsaved edits; without edits the editor reloads. |
| 5 | Backups (OD-16, OD-17) | `Backups…` asks for approval once; the writer lists (`ListBackups`) and keeps that approval for one `Restore`. Date, size, and “Same as now” by hash. Contents are not shown (the agent cannot read the folder). Restore warns about unsaved edits; the current file is backed up first. The list closes after 5 minutes, when the writer stops waiting. |
| 6 | Messages | One message per CORE-04 check, EN and ES, naming the value and the fix. `Duplicate` is an amber warning that does not block saving; the rest block it. |

## Open points for the owner

- **Duplicate entries:** shown as a warning, not an error, because Windows reads them without
  harm. Say if they should block saving.
- **Backups need approval to be listed.** The folder is for administrators only (OD-16), so the
  list itself goes through the writer and UAC. The alternative, a list the agent can read, would
  relax OD-16 and is not proposed.

The mockup is a design reference, not product code. AGT-04 draws it with Slint (ADR-0019).
