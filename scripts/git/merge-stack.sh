#!/bin/bash
# Squash-merge a stack of PRs into dev, bottom-up: scripts/git/merge-stack.sh 7 8 9
# dev is squash-only (protect-dev). After each squash, dev's tree equals the merged branch's
# tip, which the next branch already contains, so dev is merged into the next branch with
# "-s ours" (tree unchanged). GitHub's "Update branch" does a real merge and can conflict.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
git diff --quiet && git diff --cached --quiet || { echo "working tree not clean"; exit 1; }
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
  if ! git merge-base --is-ancestor origin/dev HEAD; then
    git merge -q -s ours -m "chore: merge dev after squash of the previous stacked PR" origin/dev
    git push -q origin "$br"
    sleep 15
  fi
  tip=$(git rev-parse HEAD)
  gh pr checks "$pr" --watch --fail-fast >/dev/null || { echo "#$pr: checks failed"; exit 1; }
  gh pr merge "$pr" --squash --match-head-commit "$tip"
  echo "#$pr merged"
  prev=$tip
done
