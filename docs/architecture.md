# Architecture

**Status: Phase 1 detection core decided** (ADR-0004, ADR-0005, ADR-0006, ADR-0011, ADR-0016
accepted 2026-12-06). Feasibility is GO ([FEAS-001](feasibility-decision.md), 2026-12-06). Everything the
user sees comes in later phases, through their own ADRs.
This document says what is fixed, what is a candidate, and what is unknown. It changes only
through ADRs.

## Fixed (Accepted ADRs and owner requirements)

- Rust (ADR-0001), Windows 11 26H2 x64 only (ADR-0014), tray-resident, EN/ES, MSI (requirements P-01..P-07).
- Feasibility gates decide whether anything gets built (ADR-0015).
- Passive monitoring only: nothing on the resolution path, no queries (R-04, R-05, R-07).

| Concern | Decision | ADR | Evidence |
|---|---|---|---|
| Detection source | Real-time ETW consumer of `Microsoft-Windows-DNS-Client`, TDH decoding, Dnscache provenance | 0005 (Accepted) | FX-01, FX-02, FX-04, FX-08, FX-09, FX-11, FX-15 |
| Evidence model | Confirmed (S1/S2) / Inferred / Unknown, per address, degrade-only | 0004 (Accepted) | FX-02, FX-04, FX-11, OD-01 |
| Attribution | 3006 extended data (SID, TS session); bind by PID + name + type, keyed by Process Start Key; one user+session | 0006 (Accepted) | FX-06, FX-13, FX-15 |
| Processes | **A3**: LocalService detector service + per-session agent + per-operation elevated writer (A1/A2 need Performance Log Users, FX-07) | 0016 (Accepted) | FX-12, FX-14 |
| Privileges | LocalService, unrestricted service SID, `SeChangeNotifyPrivilege` only (restricted SID denied, FX-12) | 0016 (Accepted) | FX-12 |
| Crates | Platform-independent core + one FFI crate (all `unsafe`); `poc-*` crates apart, never depended on | 0011 (Accepted) | — |

## Candidates (not approved)

None for the Phase 1 detection core. The ETW binding is decided in [ADR-0018](adr/0018-etw-binding.md) (DEP-01): own bindings on `windows-sys`, no `ferrisetw`, loss consumed from `RT_LostEvent` and the session counters.

## Data flow every candidate shares (conceptual, not a design)

```
resolver activity ──(passive observation)──▶ raw events
  ▶ attribution filter (drop anything not this user+session)  ── before any queue or UI
  ▶ correlation (per query, no cross-process time windows)
  ▶ classification (Confirmed | Inferred | Unknown; degrade-only)
  ▶ per-session presentation (in-memory history ≤ 100, mutes, popup)
hosts file changes ──(directory watch)──▶ independent notification
```

## Known out-of-scope / blind spots

Measured in [FX-09](../experiments/FX-09/README.md) (build 26300.9974):
- Chrome with secure DoH reads hosts itself and is invisible.
- `nslookup` never uses hosts.
- Single-family requests (curl, `ping -4`, `gethostbyname`) can only be `Inferred`.
- In-app DNS caches (.NET Framework) hide repeat lookups.

Default Chrome, Edge and Firefox use the system resolver and are covered.

Not measured: WSL, containers, VMs, direct-IP connections. Users will be told about all of
these.

## Current repository reality

Two product crates exist: `crates/core` (`hostspd-core`, CORE-01), the platform-independent detection core (event model, requester binding, ADR-0004 classifier, `hosts` parser), and `crates/win` (`hostspd-win`, WIN-01), the Windows ETW crate that turns the DNS-Client session into core events (ADR-0005, ADR-0006, ADR-0016 rule 5, ADR-0018). `crates/service` (`hostspd-service`, SVC-01) is the detector service of ADR-0016: LocalService, one session for its life, power and session controls handed to the core; in Phase 1 its only output is a lab-only sink (`lab-sink` feature), and per-session routing to the agent is Phase 2. The agent–service protocol (IPC-01, ADR-0020) is the core module `hostspd_core::ipc`. `crates/agent` (`hostspd-agent`, AGT-01) is the per-session agent of ADR-0016: unprivileged, no network, it checks that the pipe's owner is the service SID before trusting it, and shows CORE-03's decisions with Slint (ADR-0019: software renderer, AccessKit) in a tray icon, menu, popup and history window, in English and Spanish; its Win32 calls (tray, quiet state, own-session process names) are `hostspd_win::ui` behind the `ui` feature. `crates/writer` (`hostspd-writer`, WRT-01) is the per-operation elevated writer of ADR-0023: safe code, no input but the pipe its parent serves, the write sequence of rule 4 and the backups of rule 5; its FFI is `hostspd_win::writer` (feature `writer`) and `hostspd_win::files`, the agent side `hostspd_win::ui::writer`, and the protocol and decisions `hostspd_core::writer`. The experimental PoC crate (`poc/hostspd-monitor`, POC-01) is never a product dependency. See `docs/roadmap.md` and `docs/feasibility-decision.md`.
