# ADR-0016: Process architecture and service identity

- **Status:** Accepted (owner, 2026-12-06; validation item 2, FX-14, still open: its results go into SVC-01 and may reopen this ADR)
- **Date:** 2026-12-06
- **Decision owner:** project owner
- **Related requirements:** R-03, R-04, R-05, R-07, R-08, R-09, F-21, F-41, F-42, F-43
- **Related experiments / work items:** FX-06, FX-07, FX-08, FX-12, FX-14, FX-15, ADR-ARCH, OD-07
- **Supersedes:** ADR-0007 and ADR-0008
- **Superseded by:** —

## Context
ADR-0007 kept three process models open and ADR-0008 set an order of preference for the
identity that consumes `Microsoft-Windows-DNS-Client`. The lab has since settled the questions
they hinged on (build 26300.9974):

- A standard user, and an admin without elevation, cannot start the real-time session
  (`0x80070005`, FX-07, C-25). One unprivileged process (A1) or an unprivileged monitor (A2)
  works only if the interactive user joins Performance Log Users. ADR-0008 forbids that,
  because the group lets its members control every ETW session.
- A service as LocalService **with a restricted service SID** is denied (`0x80070005`), with or
  without a minimal privilege list (FX-12 c, d, g). This was ADR-0008's first service choice.
- A service as LocalService with an **unrestricted** service SID and a required-privileges list
  of `SeChangeNotifyPrivilege` only starts the session and receives every event, with requester
  identity (FX-12 b, h; two runs each). Delivery matches LocalSystem.
- A virtual service account works only if added to Performance Log Users (FX-12 e, f).
- The owner accepts a per-machine MSI (OD-07, 2026-12-06), which a service needs (T-01).

## Decision
**A3: a least-privilege detector service, an unprivileged per-session agent, and an elevated
hosts writer that exists only for one operation.**

1. **Detector service.**
   - Runs as `NT AUTHORITY\LocalService` with `SERVICE_SID_TYPE_UNRESTRICTED`. Its
     required-privileges list is exactly `SeChangeNotifyPrivilege`. It is in no group added by us.
   - It owns the real-time ETW session and the classification (ADR-0004/0005).
   - It attributes every event to `(user SID, session ID)` from the 3006 extended data
     (ADR-0006) and routes it only to an agent of that same `(SID, session)`.
   - It never writes `hosts`, never resolves names, never opens user processes, never loads
     user-supplied code or paths, and needs no network access. Process identification (F-03,
     optional) is done by the agent for PIDs of its own session, so a process that already exited
     is shown without a name.
   - Starts automatically. The SCM recovery actions restart it on failure. Its behaviour across
     sleep, standby and session changes follows FX-14.
2. **Per-session agent** (the tray in Phase 2). One per interactive session, unprivileged,
   started at logon. It holds history and mutes in memory only (ADR-0012), and it never sees
   another session's data.
3. **IPC: a local named pipe from the agent to the service.**
   - The service creates the pipe with `FILE_FLAG_FIRST_PIPE_INSTANCE` and remote clients
     rejected. Its DACL lets interactive users connect and nobody else create an instance.
   - The service takes the client's SID and session **from the client's token** (identification
     level impersonation, or the client process token), never from a message.
   - A client receives only its own `(SID, session)`. There is no request that names another
     identity.
   - The agent verifies the server end belongs to the service (server process is the service's
     PID, or the pipe owner is the service SID) before trusting it, which defeats pipe squatting.
   - Messages are typed, versioned and size-bounded. Each client queue is bounded; a slow client
     drops with a counter and never blocks the ETW thread.
4. **Hosts writer** (Phase 3). A separate executable started by the agent through UAC for one
   save, then it exits. It accepts typed operations (new content plus the hash of the content it
   replaces), never paths or commands, and backs up before writing (invariant 7).
5. **Event provenance.** Events the detector acts on that the Dnscache service writes (3016,
   3018–3020) are accepted only if their header process ID is the Dnscache service process.
   Any process can register the provider GUID and write events, so a forged event would
   otherwise reach classification (FX-15: it did, as a false `Confirmed` for another user). The
   Dnscache PID comes from the SCM, never from an event. 3006 is accepted from any process: its
   header PID, SID and session come from the ETW runtime, not from the payload, so a forged 3006
   can only describe its writer.

Rejected: a permanently elevated UI; injection, hooking, drivers, DNS proxies (A5); the
persistent `DNS-Client/Operational` channel (A4, ADR-0012); adding the interactive user to
Performance Log Users.

## Alternatives
| Alternative | Why not |
|---|---|
| A1/A2: no service, the user's own process consumes ETW | Needs the user in Performance Log Users (FX-07): control over every ETW session, other users' included |
| LocalService with a restricted service SID | Denied on 26300.9974 (FX-12 c, d) |
| Restricted SID plus our SID added to the ETW security descriptors at install time | Changes system security configuration for a small gain over the chosen identity. Not tried. Reconsider if a restricted SID becomes the only acceptable option |
| Virtual service account in Performance Log Users | Works (FX-12 f) but grants control over every ETW session |
| LocalSystem | Works, far more privilege than needed |
| NetworkService | Not measured; has network credentials it does not need |

## Evidence
- LAB✓: FX-07 (standard user and non-elevated admin denied, C-25).
- LAB✓: FX-12 runs 1–4 (identities a–h, C-24).
- LAB✓: FX-06 (3006 extended data gives the requester, 0 leaks, C-04, C-22).
- LAB✓: FX-08/FX-11 (passivity and budget).
- LAB✓: FX-15. A standard user's forged 3018 events reach the consumer and, without rule 5,
  became `Confirmed` for another user's process. With rule 5: 0 of 400 forged events were
  classified and 0 genuine events were lost (C-33).
- DOC: `FILE_FLAG_FIRST_PIPE_INSTANCE`, `GetNamedPipeClientProcessId`,
  `ImpersonateNamedPipeClient` behave as documented. They are not lab-tested here.

## Consequences
- Per-machine MSI with a service (OD-07). Corporate deployment by Group Policy is possible.
- The service sees every user's resolutions in memory before routing. Isolation is code in the
  service, covered by negative tests and the FX-06 identities.
- Two processes and an IPC protocol to version. The workspace gets a service binary and an agent
  binary (ADR-0011 direction).
- ADR-0007 and ADR-0008 become Superseded when this is Accepted.

## Security implications
- The service is the most privileged resident component. It parses event payloads written by
  every process on the machine. Decoding is bounded and fuzzed (CORE-01, WIN-01), and nothing in
  a payload is used as a path, command or format string.
- LocalService has no network identity and no admin rights. A compromise gives that account plus
  this service's data: all users' resolutions in memory. That data never touches disk.
- Cross-user isolation rests on the token check at the pipe and on the routing key. A message
  never carries identity.
- The writer is the only elevated code; it is short-lived and typed.

## Validation requirements (before Accepted)
1. FX-12 b/h reproduced: done (4 runs).
2. FX-14: the service's behaviour across sleep, Modern Standby, user switching and Dnscache
   restart is known, and recovery rules are written into SVC-01.
3. A negative lab test: a process that registers the DNS-Client GUID and writes forged 3018
   events gets no `Confirmed` through the detector: done in the PoC
   ([FX-15](../../experiments/FX-15/README.md)); WIN-01 repeats it in its acceptance tests.
4. Owner acceptance: given 2026-12-06.

## Conditions for reconsideration
- A Windows build where LocalService is denied or a restricted SID is allowed.
- Owner preference for the restricted-SID + security-descriptor option.
- RDP or multi-session support (OD-10) adding session cases FX-14 did not cover.
