# IPC-01: Agent–service protocol

- **Status:** In review
- **Owner:** Division-x
- **Type:** Product (Phase 2)

## Objective
The typed, versioned, size-bounded messages between the detector service and the agent, as a platform-independent crate, with its ADR.

## Context
ADR-0016 rule 3 fixes the transport and its security, not the messages. The protocol carries detections for one `(SID, session)`, service-side events (service restart, loss, hosts file changed: F-02) and the agent's requests (none of which may name an identity). [FX-17](../../experiments/FX-17/README.md) settled the transport's security on 26300.9974 (DACL mask, flags, identification-level token, owner-SID check as the agent's primary squatter check).

## Related requirements / ADRs
F-02, F-21, R-03, R-08, invariant 4 / ADR-0012, ADR-0016

## Constraints
No new dependency without ADR-0010 review. Decoding never panics; unknown versions degrade, never upgrade (invariant 2).

## Dependencies
FX-17

## Expected artifacts
A crate (or core module) with encode/decode and fuzz-style tests; an ADR for framing and versioning.

## Acceptance criteria
- [x] Every message has a version and a maximum size; oversize, truncated or unknown messages are rejected with a typed error (negative tests).
- [x] No request carries a SID, session or user name; identity is never read from a message (test on the type definitions).
- [x] Round-trip tests for every message; a decoder fuzz run in CI time limits.
- [ ] ADR Accepted by the owner ([ADR-0020](../../docs/adr/0020-agent-service-protocol.md), Proposed: pending).

## Result
`hostspd_core::ipc` (`crates/core/src/ipc.rs`) and [ADR-0020](../../docs/adr/0020-agent-service-protocol.md). Tests inline: round trip of every message, every truncation, other versions, unknown and wrong-direction kinds, oversize from the header, malformed bodies, the request field list, no identity on the wire, and a fixed-seed decoder fuzz of 300,000 inputs (about 0.3 s in a debug build). Platform-independent: no lab run (ADR-0017).

## Definition of Done
See `AGENTS.md` → Definition of Done.
