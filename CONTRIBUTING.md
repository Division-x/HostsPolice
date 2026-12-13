# Contributing

Thanks for helping. The project is in **Phase 1 (detection core)**: contributions are the Phase 1
backlog items, experiments, evidence, documentation and tooling; user-facing features come later
(see [AGENTS.md](AGENTS.md)).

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

Windows-facing changes also need the **lab battery**
([ADR-0017](docs/adr/0017-testing-strategy-battery-scope.md) rules 8–13) on your own Windows lab
machine: run it on the final commit before opening the PR and paste its summary. How to run it,
its prerequisites and how to add checks: [testing/lab/README.md](testing/lab/README.md).
`python3 scripts/check_platform_independent.py --battery origin/dev` tells you whether your
branch needs it. Changes to platform-independent crates are proven by CI. A desktop or GUI
change is never opened as ready without a passed run; without a lab machine, open a draft.
The project lab in [docs/lab/windows-lab.md](docs/lab/windows-lab.md) is the owner's personal
machine and is not shared.

## External and fork PRs

You do not need a Windows lab machine. Open the PR with the CI checks; a code owner (`.github/CODEOWNERS`)
runs the lab battery for you on their own machine (ADR-0017 rule 12): they review the whole diff first (build scripts, proc macros,
`Cargo.lock`, dependencies, scripts, CI), fetch the PR head locally
(`git fetch origin pull/<N>/head:pr-<N>`), run the battery on that commit and post the result.
The PR is approved only if that commit passed; every new push needs a new run.

## Dependent items: stacked PRs

When item B needs item A's changes before A is merged:

1. Branch A from `origin/dev` as usual. Branch B **from A**, C from B, and so on. One item
   per branch; the item's claim is the branch's first commit.
2. Push each branch and open one PR per branch with the template. **Base = the previous
   branch** (A's PR targets `dev`, B's PR targets A, …). Each PR then shows only its own
   item's diff. Say in the description that it is stacked and on what.
3. Merge **bottom-up, only with `scripts/git/merge-stack.sh <PR> <PR> …`**, never with the
   GitHub buttons. When the stack is in `dev`, the script promotes `dev` to `main`
   (`scripts/git/release.sh`) and CI publishes the release (ADR-0029). `dev` accepts squash only (ruleset `protect-dev`), and after a squash the
   next branch shares no commit with `dev`. GitHub's **Update branch** then makes a real merge
   that conflicts on any file two items touched, and **Update with rebase** force-pushes and
   orphans every branch above. The script merges `dev` into the next branch keeping its tree
   (`-s ours`, safe because the branch already contains everything just squashed; if the branch
   below got a merge of `dev` first, the script merges that into this branch before), waits for
   CI and squash-merges. It stops if `dev` holds anything the stack does not.
4. A change needed lower in the stack goes into the lowest branch it belongs to. Then merge
   that branch into the one above it, and so on to the top, **in the same session**. No
   rebases and no force-pushes on a stack with open PRs. A branch whose tip is not contained in
   the branch above it breaks step 3.
5. **One author, one stack.** While you have an open PR, branch your next item from it, even if
   the items are independent. Almost every item edits the same shared indexes:
   `backlog/README.md`, `docs/adr/README.md`, `docs/architecture.md` and
   `docs/research/evidence-matrix.md`. Two PRs branched from `dev` side by side conflict as soon
   as one is squashed, and the script cannot merge them (GOV-04). Branch from `origin/dev` only
   when you have no open PR.
6. **Before handing PRs over**, and again after any of them changes or `dev` moves, run
   `scripts/git/merge-stack.sh --check <PR> <PR> …` with all your open PRs, bottom-up. It
   checks that they form one chain, that each branch contains the one below it, and that the
   bottom one merges into `dev` without conflicts. It changes nothing. If it fails, fix it:
   - merge `origin/dev` into the bottom branch and resolve;
   - carry the result up by merging each branch into the one above;
   - retarget a stray PR onto the top of the stack.

   Then hand over the exact command that passed. Never hand over PRs that fail the check.

**If work has already piled up on one branch** (several items, one branch):
- **Do not open one PR.**
- If the commits are already per item and in dependency order, create one branch at the last
  commit of each item. Then open the stacked PRs as above. No history is rewritten.
- If commits mix items, split them first: `git switch -c <ITEM>-<slug> <base>`,
  cherry-pick, and `git add -p` for files that mix items.
- Record the deviation (late claims, mixed commits) in each PR's description.

## Concurrent agents

- One branch per agent per item; never commit to another agent's branch.
- Lab work is serialized by the lab lock. If the lab is busy, report "not executed"; do not wait in a loop.
- Rebase on `origin/dev` before opening and before merging. Resolve conflicts in your branch only.
