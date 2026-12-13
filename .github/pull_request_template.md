## Work item

<!-- ID and link, e.g. backlog/items/FX-01.md (or the GitHub issue). One item per PR. -->

## What and why

## Results

<!-- For experiments: verdict per claim, link to experiments/<ID>/README.md. Negative results are results. -->

## Checks

| Check | Result (passed / failed / skipped / not executed) | Notes |
|---|---|---|
| `cargo fmt --all --check` | | |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | | |
| `cargo test --workspace --locked` | | |
| `cargo deny check` | | |
| `python3 scripts/check_doc_links.py` | | |
| `scripts/check_platform_independent.py --battery origin/dev` | | verdict: required / not required |
| Lab battery `testing/lab/` (ADR-0017 rule 10; only if required) | | commit: build: run by: |
| Windows lab steps required by the item | | build: |

**Not executed and why:**

## Checklist

- [ ] Branch is `<ITEM-ID>-<slug>` from current `dev`; only this item's changes.
- [ ] Agrees with `AGENTS.md`, `docs/requirements.md` and Accepted ADRs (or proposes a new ADR).
- [ ] Stack: this PR targets `dev` or the author's previous open PR. `scripts/git/merge-stack.sh --check <all open PRs, bottom-up>` passed (CONTRIBUTING, GOV-04).
- [ ] No new dependency, or ADR-0010 justification included.
- [ ] Evidence matrix / contradictions / docs / agent map updated where affected.
- [ ] Lab: lock released, state restored and verified (or N/A).
- [ ] Desktop/GUI change: lab battery **passed** on the final commit before this PR was opened or marked ready (ADR-0017 rule 11).
- [ ] No secrets, tokens, real user data or unsanitized captures.
- [ ] Security-sensitive paths touched? Human review: done / **pending** (say which).
