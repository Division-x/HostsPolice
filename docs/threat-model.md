# Threat model

Scope: the product as candidate-designed (ADR-0004..0008, 0012, 0013) plus the development
pipeline and the lab. Updated whenever an ADR changes a trust boundary. The full STRIDE tables
proposed in the research are in llm-01 §N, llm-02 §N and llm-03 §N. This file keeps the merged,
prioritized view.

## Assets
Users' resolution history (names, IPs, processes); the `hosts` file (machine-wide); backups;
update channel and signing key; the repository and CI; the Windows lab (a real person's laptop).

## Trust boundaries
1. Other users/sessions ↔ this user's monitor (cross-user isolation).
2. Unprivileged UI ↔ any privileged component (writer, service).
3. The machine ↔ the update source.
4. Contributors/agents ↔ protected `main`.
5. Development host ↔ lab (SSH key, MCP bearer token).

## Threats (prioritized) and controls

| # | Threat | STRIDE | Control | Status |
|---|---|---|---|---|
| T1 | False `Confirmed` (collision, ambiguous event, unknown schema, lost events) | S/I | ADR-0004 degrade-only model; FX-04; tripwire tests | Design |
| T2 | Events of user B shown to user A; PID reuse misattribution | I/S | ADR-0006: drop before any queue, `(start key, PID)` keys; FX-06 zero-leak criterion | Design |
| T3 | Elevated writer abused (arbitrary path, reparse points, hard links, TOCTOU, DLL hijack) | E/T | Writer resolves the path itself, refuses reparse points and multi-link files, checks the hash under the same handle, uses `SetDefaultDllDirectories`, installs in Program Files, is short-lived | Design (post-GO) |
| T4 | Malicious or downgraded update | T/E | ADR-0013 signed manifest, anti-downgrade, key outside CI | Design |
| T5 | IPC spoofing / squatting (if A3) | S/E | DACL by SID, reject remote clients, first-instance flag, server PID check | Design (if A3) |
| T6 | Diagnostics/telemetry leak | I | ADR-0012 allowlist export, no persistence | Design |
| T7 | Event flood / ETW session exhaustion | D | Bounded queues with counters, degraded state shown; 8-session limit diagnosed | Design |
| T8 | Supply chain (crates, Actions) | T | ADR-0010: lockfile, cargo-deny, SHA pins, Dependabot + review | **Active** (CI config) |
| T9 | Agent/contributor weakens tests, CI or rules | T | AGENTS.md, CODEOWNERS on critical paths, human review | Partly: review **not enforced** until remote setup + OD-04 |
| T10 | Lab compromise or lab credentials leak | E/I | Lab never runs untrusted PR code; token only from verified SSH, never stored; lock protocol | **Incident 2026-12-04: token printed once in a session. Rotate (OD-12)** |
| T11 | Configuration tampering in AppData | T | No config value may relax a security barrier | Design |
| T12 | Defender reverts or flags a hosts write | D | Post-write verification and a specific message | Design (post-GO) |

Out of scope: a local administrator acting maliciously (they control hosts and the machine).
