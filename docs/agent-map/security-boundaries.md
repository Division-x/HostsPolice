# Security boundaries

- **Responsibilities:** keep the invariants of `AGENTS.md` enforceable as code appears.
- **Today:** classification and attribution are code in `crates/core` (CORE-01): `Detector::attribute` (invariant 3) and `classify` (invariant 2), with tripwire tests in `crates/core/src/tests.rs`. The rest is still documentary: `docs/threat-model.md`, ADR-0004 (evidence), ADR-0006 (attribution), ADR-0008 (privileges), ADR-0012 (privacy), ADR-0013 (updates).
- **Agent–service pipe (ADR-0016 rule 3):** lab-verified by [FX-17](../../experiments/FX-17/README.md) (C-43): the DACL mask without `FILE_CREATE_PIPE_INSTANCE`, the owner set to the service SID, `FILE_FLAG_FIRST_PIPE_INSTANCE`, `PIPE_REJECT_REMOTE_CLIENTS`, identity from the identification-level token only, routing key `(SID, session)`, and the pipe owner as the agent's primary squatter check. IPC-01, SVC-02 and AGT-01 implement these.
- **Paths that will need CODEOWNERS review** (listed in `.github/CODEOWNERS`, pending owners): classification and attribution code, any FFI crate, privileged writer, IPC, updater, `.github/workflows/`, `deny.toml`, `Cargo.lock`, `AGENTS.md`, `docs/adr/`, `docs/requirements.md`, `.github/CODEOWNERS`.
- **Invariants:** passive only; inference never shown as confirmation; unattributed events dropped before any queue; no cross-user data; privileged code accepts typed operations only; no sensitive persistence; no unauthenticated privileged updates.
- **Required validation (when code exists):** negative tests per invariant ("tripwire" tests that fail if a rule is relaxed); lab tests for attribution and privileges.
- **Known limitations:** review enforcement is **not active** until the remote settings in `docs/github-setup.md` exist and OD-04 is decided.
