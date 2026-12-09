# ADR-0020: Agent–service protocol: framing, versioning and messages

- **Status:** Accepted (owner, 2026-12-09)
- **Date:** 2026-12-09
- **Decision owner:** project owner
- **Related requirements:** F-02, F-21, R-03, R-08, invariants 2 and 4 (`AGENTS.md`)
- **Related experiments / work items:** IPC-01, FX-17, SVC-02, AGT-01
- **Supersedes:** —
- **Superseded by:** —

## Context
ADR-0016 rule 3 fixes the pipe between the per-session agent and the detector service and its
security: the client's SID and session come from its token, never from a message, and messages
are "typed, versioned and size-bounded". [FX-17](../../experiments/FX-17/README.md) (C-43)
verified that transport on 26300.9974. It did not fix the messages. They must carry, for one
`(SID, session)`: its resolutions (ADR-0004 `Confirmed` or `Inferred`), the service-side events
the agent must show or act on (service restart for F-21, lost events, `hosts` changed for F-02),
and the agent's requests. The service parses bytes from any interactive user's process, and the
agent parses bytes from the service, so decoding is an attack surface on both sides.

## Decision
1. **Place.** The protocol is the module `hostspd_core::ipc`: std only, no `unsafe`, no new
   crate (ADR-0011: no split without a reason; both binaries already depend on the core) and no
   new dependency (ADR-0010).
2. **Frame.** Every message is one self-delimiting frame:
   `version: u8 | kind: u8 | len: u16 little-endian | body: len bytes`. Frames work on a byte-mode
   or message-mode pipe alike.
3. **Version.** Every frame carries the protocol version, `1` now. A receiver rejects a frame of
   any other version. There is no negotiation: the agent and the service ship together in one
   MSI, so a mismatch means a broken install, and the agent shows it as a degraded state
   ("service unavailable"), never as silence and never by guessing at the frame. A future
   incompatible change raises the version; it is decided in a new ADR.
4. **Size.** Each kind has a maximum body length. The receiver rejects a larger `len` from the
   4-byte header alone, so it never buffers more than the largest frame (1,356 bytes: a
   resolution with a 255-byte name and 64 IPv6 addresses). Names longer than 255 UTF-8 bytes or
   more than 64 addresses are not encoded: the sender drops the message and counts it.
5. **Strict decoding.** Rejected with a typed error: a truncated frame, another version, an
   unknown kind, an oversize body, and a malformed body (unknown class or address family, bad
   UTF-8, a count past the data, bytes left over). An accepted frame re-encodes to the same bytes.
   Kinds below `0x80` go from the service to the agent and kinds from `0x80` the other way, so a
   frame sent in the wrong direction is an unknown kind. A receiver that rejects a frame closes
   the connection; the agent then shows the degraded state and reconnects.
6. **Messages, service → agent.**

   | Kind | Message | Body |
   |---|---|---|
   | `0x01` | `Hello { instance }` | `u64`. Sent first, in answer to the agent's `Hello`. `instance` is new each time the service starts: another value after a reconnect means the service restarted (F-21 reset) |
   | `0x02` | `Resolution { pid, name, qtype, class, addrs }` | `pid u32`, `qtype u16`, `class u8` (1 `Inferred`, 2 `Confirmed` S1, 3 `Confirmed` S2; `Unknown` is never sent), name length `u8` + UTF-8, address count `u8` + each address as family `4`/`6` + 4 or 16 bytes |
   | `0x03` | `EventsLost` | empty. The ETW session lost or could not decode events: some resolutions may be missing |
   | `0x04` | `Dropped { count }` | `u32`. This connection's bounded queue was full and dropped `count` resolutions |
   | `0x05` | `HostsChanged` | empty. The `hosts` file changed (F-02); its content is never sent (ADR-0012) |

7. **Messages, agent → service.** `0x80 Hello`, empty: the first frame of a connection. The
   service sends nothing before a valid one. No request carries a SID, session, user name or any
   other identity field, and none is ever added: the service routes by the token's `(SID,
   session)` only (ADR-0016 rule 3). A test lists every request's fields and breaks when one is
   added.
8. **No identity on the wire.** A resolution is a core `Detection` without its identity. The
   route already chose the one agent that may receive it.

## Alternatives
| Alternative | Why not |
|---|---|
| A serialization library (serde with bincode, postcard, protobuf) | A new dependency and a larger decoder for six fixed messages; ADR-0010 prefers writing it. Strictness and size limits would still need our own checks |
| JSON or another text format | Larger, slower to parse, and needs a parser dependency or more hand-written code for no reader benefit |
| Version negotiation (the agent offers a range) | Agent and service always ship together (OD-07 MSI); negotiation is code for a case that is a broken install. Reconsider if they ever ship apart |
| One version per message kind | More states to test; one protocol version is enough while the set is this small |
| A separate `hostspd-ipc` crate | No dependency, security or reuse boundary justifies it (ADR-0011) |
| Relying on message-mode pipe boundaries instead of a length | Ties the protocol to one pipe mode and still needs a size limit |
| Identity in the hello, checked against the token | A field the service must ignore is a field someone will one day trust. FX-17 showed forged claims are harmless only because they are ignored |

## Evidence
- LAB✓: FX-17 run 3 (C-43): identity from the token at identification level; forged claims in a
  request changed nothing; routing key `(SID, session)`.
- Tests (`crates/core/src/ipc.rs`, CI on Linux and Windows Server): round trip of every message,
  every truncation, other versions, unknown and wrong-direction kinds, oversize from the header,
  malformed bodies, no identity on the wire, the request field list, and a fixed-seed fuzz run
  of 300,000 inputs in which every accepted frame re-encodes to its own bytes.
- HYP: no lab run is needed for this ADR: the module is platform-independent
  (`scripts/check_platform_independent.py`, ADR-0017). SVC-02 and AGT-01 exercise it on the pipe
  in the lab.

## Consequences
- SVC-02 and AGT-01 share one encoder and decoder, so they cannot disagree on the format.
- Adding a message kind that old receivers do not know is an incompatible change for them
  (unknown kind closes the connection), which is acceptable because both ship together.
- Process start keys, process names and counters other than `Dropped` are not on the wire. The
  agent names processes itself (F-03, ADR-0016 rule 1).

## Security implications
- Both decoders take input from a less trusted side: the service from any interactive user's
  process, the agent from whatever owns the pipe (FX-17's owner check comes first). Decoding is
  bounded (header-first size check, at most 1,356 bytes buffered), never panics, and is fuzzed.
- Nothing decoded is used as a path, command or format string.
- No message can name an identity, so a client cannot ask for another `(SID, session)`
  (invariant 4); the type definitions and tests enforce it.
- Unknown or malformed input degrades (closed connection, degraded state); a class is never
  upgraded or guessed (invariant 2).
- Hostnames and addresses cross the pipe only to the agent of their own user and session; the
  protocol adds no logging of them (ADR-0012).

## Validation requirements
- The IPC-01 tests pass in CI (Linux and Windows Server).
- Owner acceptance: given 2026-12-09.

## Conditions for reconsideration
- The agent and the service ship or update separately.
- SVC-02 or AGT-01 needs a message this set lacks (a new ADR adds it, with a version decision).
- A measured need for a larger name or address limit.
