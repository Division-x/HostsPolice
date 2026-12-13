# ADR-0012: Privacy and data handling

- **Status:** Accepted (owner, 2026-12-06)
- **Date:** 2026-12-04
- **Decision owner:** project owner
- **Related requirements:** R-08, F-19, F-20, F-31, F-48, F-49
- **Related experiments / work items:** —
- **Supersedes:** —
- **Superseded by:** —

## Context
The monitor sees names a user resolves: sensitive data. The underlying provider sees every user.

## Decision
1. Detection history (≤ 100 events) and mutes live only in memory; nothing about resolutions is
   written to disk, the registry, logs, or the Event Log by the product.
2. The product does not enable the persistent `DNS-Client/Operational` channel.
3. Logs and errors never contain hostnames, IPs, process paths, SIDs, user names or hosts content.
4. Telemetry: none before v1.0. From v1.0, opt-in, off by default, aggregate counters only
   (version, build, error codes, counts per evidence class).
5. Diagnostic export: manual, allowlist-based (not "redact after the fact"), previewed before
   saving. Hostnames are replaced by ephemeral per-export identifiers; hashing alone is not
   anonymization (dictionary attacks). Golden tests check that sensitive inputs never appear.
6. Lab evidence committed to the repo uses synthetic names and addresses (RFC 6761/2606 names,
   RFC 5737/3849 addresses) and is sanitized before commit.

## Alternatives
Hashing hostnames (rejected as insufficient, llm-03 §P).

## Evidence
Owner requirements; llm-01 §P, llm-02 §P, llm-03 §P.

## Consequences
Less debugging data; diagnostics need careful design.

## Security implications
Limits impact of a compromised user profile; avoids cross-user exposure via disk.

## Validation requirements
Owner acceptance; redaction tests when diagnostics exist.

## Conditions for reconsideration
—
