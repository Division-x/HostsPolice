# Rules for agents and contributors

HostsPolice (internal name `hostspd`, OD-02) is an open-source Windows tray utility, written in Rust,
that tells the user when a name resolution came from the Windows `hosts` file. These rules bind
**humans and AI agents alike**. `CLAUDE.md` and any other agent-specific file only point here.

## Project phase: preview (Phase 4)

Feasibility is **GO** (`docs/feasibility-decision.md`, owner approval 2026-12-06). Phase 1 built
the detection pipeline and closed on 2026-12-08 (GOV-08). Phase 2 built the per-session agent and
a minimal settings window and closed on 2026-12-10 (GOV-10). Phase 3 built hosts management and
closed on 2026-12-12 (GOV-11). Phase 4, authorized by the owner on 2026-12-12, builds the preview: the
MSI, installer tests, the manual update notice and benchmarks (`docs/roadmap.md`,
`backlog/README.md`, PLAN-04, OD-02, OD-11, OD-21, OD-22). The product name is **HostsPolice**.

- Allowed: experiments and PoC harnesses, test infrastructure, documentation, governance, CI,
  fixes to the Phase 1–3 crates, and the Phase 4 items: FX-25, INS-00, INS-01, LAB-014, CI-03,
  UPD-00, BEN-01, REL-01, LAB-015, and the items added since with the owner's decisions
  (`backlog/README.md`, Phase 4 table), UPD-01 (OD-26) among them.
- A product crate or binary is written only when its item is eligible: the ADRs it depends on
  are **Accepted** (not Proposed or Conditional). The installer is written only after INS-00 is
  Accepted.
- **Forbidden in Phase 4:** any updater other than ADR-0032's (signed, from the user's Update
  click, verified by the elevated writer; OD-26), telemetry, any network access beyond UPD-00's
  and ADR-0032's download (OD-21, OD-26), any write to `hosts` except through the writer after an
  explicit user save, any setting that relaxes a security barrier (T11), and any settings beyond
  AGT-02's, OD-15..OD-20's and UPD-00's off switch. Do not bypass the phase gate.
- PoC code stays under `poc/` in `poc-*` crates, and product crates never depend on it. Product
  code is written fresh against the ADRs; the PoC is a reference, not a source to copy.

## Before touching anything

1. Read `docs/requirements.md`, `docs/architecture.md`, `docs/adr/README.md` and every ADR the
   change touches, then the matching file in `docs/agent-map/`
   (`rg -in 'term' docs/agent-map`).
2. Identify your work item in `backlog/` (or the GitHub issue once tracking moves there). Read
   its scope, constraints and acceptance criteria. No item, no work.
3. Run `git status` and `git fetch`. Do not touch changes you did not make.

## Authority

| Source | Role |
|---|---|
| Owner-confirmed requirements (`docs/requirements.md`) | Authoritative on *what* |
| Accepted ADRs | Approved technical decisions |
| Tests | Executable behavioural contracts |
| Work item (backlog / issue) | The authorized scope of a change |
| Research (`docs/research/`), Proposed/Conditional ADRs | Evidence and proposals, **never authorization** |

When two sources conflict, **stop and report the conflict** (in the PR and in
`docs/research/contradictions.md` if it is a research conflict). Do not silently pick one.
Agreement between research reports is not evidence.

## Work rules

- One task, one short-lived branch from up-to-date `dev` (the integration branch; `main` only
  receives `dev`), or from the previous item's branch when it depends on unmerged work
  (stacked PRs, `CONTRIBUTING.md`): `<ITEM-ID>-<slug>`
  (e.g. `FX-01-provider-inventory`). Never work on another agent's branch.
- All your open PRs form **one stack**. While one is open, the next branch starts from it, even
  for an independent item: the shared indexes would conflict otherwise. Before reporting PRs as
  ready, `scripts/git/merge-stack.sh --check <PRs bottom-up>` must pass. Report that command.
- Stacked PRs are merged only with `scripts/git/merge-stack.sh`, never with GitHub's merge or
  Update-branch buttons; repository merge settings and rulesets are changed only by the owner.
- Claim the item first (set `Owner` and `Status: In progress` in its file, in your branch's first
  commit) so two agents do not take the same item.
- Never push to `dev` or `main`; never force-push a shared branch; never rewrite `dev` or `main`.
  Every change reaches `dev` through a PR.
- Commits and PRs carry **no** `Co-authored-by`, `Signed-off-by`, "Generated with" or any other
  attribution trailer or footer (owner decision, ADR-0002).
- Stay inside the item's scope. Record newly found work as a new backlog item, not in this PR.
- No architecture change without an ADR; no new dependency without the justification required by
  ADR-0010; no change to an Accepted ADR's text (supersede it instead).
- Never weaken tests, lints, CI, `deny.toml` or acceptance criteria to make something pass.
- Never mark an unexecuted or skipped test as passed. Never invent results, measurements,
  command output or experimental evidence. Negative results are valid results.
- Never commit secrets, tokens, real user data, real hostnames of the owner's networks, or
  unsanitized lab captures.
- Do not implement future features "while you are there".

## Windows laboratory

A dedicated Windows lab is reachable through the `windows-lab` MCP server. Read
`docs/lab/windows-lab.md` before any Windows-specific task: it holds the verified inventory, the
**lab lock** protocol and the recovery procedures. Connecting: export `WINLAB_MCP_TOKEN` (fetched
over `ssh winlab`, CR stripped, never stored) before starting your session so the project
`.mcp.json` server loads; otherwise use `scripts/lab/mcp_call.py`. The lab is a **physical
laptop with no snapshots**: every change is manual-rollback-only.

- Windows behaviour is established by running it in the lab, not by reasoning about it.
- Never use the lab without holding the lock; always restore what you changed; never touch the
  MCP transport or the lab's network access.
- Linux, WSL and GitHub's Windows Server runners do **not** validate Windows desktop behaviour.
- If the lab is unavailable, the Windows check is **not executed**: say so; it is not a pass.
- Every Windows-facing change runs the lab battery before its PR; desktop/GUI changes are never
  opened as ready without a passed run. Whether a branch needs it is decided by
  `python3 scripts/check_platform_independent.py --battery origin/dev`, never by judgement or
  exception (ADR-0017 rules 10–13). Platform-independent crates are proven by CI. External
  PRs: full diff review, then a lab run by a code owner on their own Windows machine
  (`.github/CODEOWNERS`; ADR-0017 rules 8–12). This lab is the owner's personal machine and is
  never shared.

## Security invariants (non-negotiable)

1. **Passive monitoring.** The monitor never performs DNS queries or calls resolution APIs, never
   alters resolver behaviour, never sits in the resolution path. Its failure must not affect
   connectivity.
2. **Verified evidence.** `Confirmed` requires a validated, causal provenance signal (ADR-0004).
   An inference is never presented as a confirmation. Unknown schemas, lost events or ambiguity
   degrade the classification, never upgrade it.
3. **User attribution.** An event that cannot be reliably attributed to the current user and
   session is discarded before it reaches any queue, UI, history, log or diagnostic.
4. **Cross-user isolation.** No event, count or hostname of another user or session crosses to
   this user's process.
5. **Least privilege.** Privileged operations are isolated in the smallest component, live only as
   long as needed, and accept typed operations, never paths or commands from a less privileged
   caller.
6. **No sensitive persistence.** Detection history and mutes live only in memory. Hostnames, IPs,
   process paths, SIDs and hosts content never go to logs, telemetry or config.
7. **No unauthorized hosts writes.** `hosts` is written only by an explicit user action through
   the isolated writer, after backup and concurrency check.
8. **No unauthenticated privileged updates.** Nothing downloaded is executed with privileges
   unless its authenticity was verified against a key the app ships with.

## Rust conventions

- `cargo fmt`; clippy with `-D warnings` and the workspace lints in `Cargo.toml` (no `unwrap`,
  `expect`, `panic!`, `todo!` or wildcard arms over enums in non-test code).
- Typed errors per crate; Win32 errors keep their code. No `anyhow` in libraries.
- Owned types across boundaries; explicit ownership of every handle (RAII wrappers, `Drop`).
- Bounded queues and channels only; a full queue drops with a counter, it never blocks a
  producer such as an ETW callback thread.
- Lifecycles are one explicit `enum` with transitions in one function; no boolean flag soups.
- Exhaustive `match` over our own enums.
- `unsafe` is forbidden workspace-wide. FFI may live only in a crate an accepted ADR allows to opt
  out; every `unsafe` block carries a `// SAFETY:` comment stating the invariant it relies on.
- No async runtime, GUI framework, database or new dependency without an ADR / ADR-0010 review.
- Every fixed defect gets a regression test; security-relevant logic gets negative tests.

## Checks before calling anything done

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny check
python3 scripts/check_doc_links.py
```

Plus whatever the work item requires in the Windows lab. Report every check as **passed,
failed, skipped or not executed**, with the reason for the last two.

## Definition of Done

A task is done only when:

- [ ] Its acceptance criteria are met, and the PR (into `dev`) links the work item.
- [ ] The relevant tests actually ran (locally, in CI, or in the lab) and their results are
      recorded; skipped and not-executed checks are listed with reasons.
- [ ] The required quality checks pass.
- [ ] For experiments: evidence is stored under `experiments/<ID>/` with the Git commit, the
      Windows build and raw evidence separate from interpretation; `docs/research/evidence-matrix.md`
      is updated.
- [ ] Relevant documentation, agent-map files and ADR links are updated; accepted ADRs respected.
- [ ] No unrelated changes.
- [ ] Changes to security-sensitive paths (see `.github/CODEOWNERS`) have the required human
      review, or the PR states plainly that it is still pending.

An experiment that disproves viability is a **successfully completed task**.

## Iterative protocol

Pick an eligible item (`backlog/README.md`: status Ready, dependencies Done) → read this file,
requirements, ADRs, agent map → branch → do only that item → run the checks → keep evidence →
update evidence matrix and docs → report results and limitations in the PR
(`.github/pull_request_template.md`) → get review → merge when gates pass → next item.
Details: `CONTRIBUTING.md`.

## Language

Code, comments, docs, commits and ADRs in English. The product UI will ship in English and
Spanish. Research inputs in `docs/research/llm-0*.md` stay in their original language.
