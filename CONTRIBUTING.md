# Contributing

Thanks for helping. The project is in **feasibility research**: contributions are experiments,
evidence, documentation and tooling, not product features (see [AGENTS.md](AGENTS.md)).

## Before you start

- Read [AGENTS.md](AGENTS.md). It applies to people and AI agents alike.
- Pick an eligible item in [backlog/](backlog/README.md), or propose one. No item, no PR.
- Decisions live in [docs/adr/](docs/adr/README.md). To change an Accepted decision, write a new ADR.
- Everything in the repository is in English, except the original research inputs.

## Workflow

1. `git fetch && git switch -c <ITEM-ID>-<slug> origin/dev`
2. Claim the item (Owner, Status) in your first commit.
3. Do only that item. Discovered work → new backlog item.
4. Windows work: follow [docs/lab/windows-lab.md](docs/lab/windows-lab.md) (lock, restore) and
   [experiments/README.md](experiments/README.md) (evidence).
5. Run the checks (below). Report each as passed / failed / skipped / not executed.
6. Update the evidence matrix, docs, agent map and ADR links as needed.
7. Open a PR with the template. Small, coherent commits; Conventional Commit subjects
   (`docs:`, `exp:`, `ci:`, `fix:` …). No attribution trailers (`Co-authored-by`, `Signed-off-by`…).
8. Open the PR against `dev`. Merge only with green required checks and the required review.
   Never push to `dev` or `main`; `main` is updated only from `dev`.

## Checks

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny check
python3 scripts/check_doc_links.py
(cd docs/research && sha256sum -c inputs.sha256)
```

A skipped test, or one whose environment was missing, is **not** a passing test.

## Concurrent agents

- One branch per agent per item; never commit to another agent's branch.
- Lab work is serialized by the lab lock. If the lab is busy, report "not executed"; do not wait in a loop.
- Rebase on `origin/dev` before opening and before merging. Resolve conflicts in your branch only.
