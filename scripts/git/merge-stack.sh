#!/bin/bash
# Squash-merge a stack of PRs into dev, bottom-up: scripts/git/merge-stack.sh 7 8 9
# dev is squash-only (protect-dev). After each squash, dev's tree equals the merged branch's
# tip, which the next branch already contains, so dev is merged into the next branch with
# "-s ours" (tree unchanged). GitHub's "Update branch" does a real merge and can conflict.
# If the branch below got its own merge of dev, that merge is merged into this branch first
# (GOV-07). Test: scripts/git/test-merge-stack.sh.
#
# Preflight (GOV-04), before anything is merged: the PRs must form one chain (the first
# targets dev, each next one targets the previous one's branch and contains its tip), and the
# first must merge into dev without conflicts. Otherwise it stops and changes nothing.
# `--check` runs only the preflight: run it before handing PRs to the owner.
# After the last merge it runs scripts/git/release.sh: dev goes to main and CI publishes.
set -euo pipefail
# The checkouts below can rewrite this very file; run from a copy.
if [ -z "${MERGE_STACK_COPY:-}" ]; then
  t=$(mktemp); cp "$0" "$t"; MERGE_STACK_COPY=1 exec bash "$t" "$@"
fi
cd "$(git rev-parse --show-toplevel)"
git diff --quiet && git diff --cached --quiet || { echo "working tree not clean"; exit 1; }
check=""; [ "${1:-}" = --check ] && { check=1; shift; }
[ $# -gt 0 ] || { echo "usage: $0 [--check] <PR> [<PR> ...] (bottom-up)"; exit 1; }
git fetch -q --prune origin

# Preflight.
want=dev; below=""
for pr in "$@"; do
  read -r state base br < <(gh pr view "$pr" --json state,baseRefName,headRefName --jq '"\(.state) \(.baseRefName) \(.headRefName)"')
  [ "$state" = OPEN ] || { echo "#$pr is $state"; exit 1; }
  [ "$base" = "$want" ] || { echo "#$pr targets $base, expected $want: not one stack"; exit 1; }
  if [ -n "$below" ] && ! git merge-base --is-ancestor "origin/$below" "origin/$br"; then
    echo "#$pr ($br) does not contain the tip of $below: merge $below into $br first"; exit 1
  fi
  want=$br; below=$br
done
first=$(gh pr view "$1" --json headRefName --jq .headRefName)
if ! git merge-tree --write-tree origin/dev "origin/$first" >/dev/null; then
  echo "#$1 ($first) conflicts with dev: merge origin/dev into it and resolve first"; exit 1
fi
[ -z "$check" ] || { echo "ok: $* form one stack and #$1 merges cleanly into dev"; exit 0; }

prev=""
for pr in "$@"; do
  git fetch -q --prune origin
  br=$(gh pr view "$pr" --json headRefName --jq .headRefName)
  for _ in $(seq 60); do
    [ "$(gh pr view "$pr" --json baseRefName --jq .baseRefName)" = dev ] && break; sleep 5
  done
  [ "$(gh pr view "$pr" --json baseRefName --jq .baseRefName)" = dev ] || { echo "#$pr: base is not dev"; exit 1; }
  if [ -n "$prev" ] && [ "$(git rev-parse origin/dev^{tree})" != "$(git rev-parse "$prev^{tree}")" ]; then
    echo "#$pr: dev differs from the branch just merged; resolve by hand"; exit 1
  fi
  git checkout -q -B "$br" "origin/$br"
  if [ -n "$prev" ] && ! git merge-base --is-ancestor "$prev" HEAD; then
    # The previous branch got a merge of dev before its squash: this branch contains that
    # branch's own commits (preflight) but not the merge, nor whatever it brought from dev.
    # Take the merge first (GOV-07); it only adds what dev had beyond the stack.
    git merge -q --no-edit "$prev" || { git merge --abort; echo "#$pr conflicts with $prev; resolve by hand"; exit 1; }
  fi
  if ! git merge-base --is-ancestor origin/dev HEAD; then
    if [ -n "$prev" ] && git merge-base --is-ancestor "$prev" HEAD; then
      # dev == $prev's tree and this branch contains $prev: keeping our tree loses nothing.
      git merge -q -s ours -m "chore: merge dev after squash of the previous stacked PR" origin/dev
    else
      # Never "-s ours" here: it would drop whatever dev has that this branch lacks.
      git merge -q --no-edit origin/dev || { git merge --abort; echo "#$pr conflicts with dev; resolve by hand"; exit 1; }
    fi
    git push -q origin "$br"
    sleep 15
  fi
  tip=$(git rev-parse HEAD)
  gh pr checks "$pr" --watch --fail-fast >/dev/null || { echo "#$pr: checks failed"; exit 1; }
  gh pr merge "$pr" --squash --match-head-commit "$tip"
  echo "#$pr merged"
  prev=$tip
done

# The stack is in dev: promote dev to main, which releases (ADR-0029). No second command.
[ -n "${MERGE_STACK_NO_RELEASE:-}" ] || exec bash scripts/git/release.sh
