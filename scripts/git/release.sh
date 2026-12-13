#!/usr/bin/env bash
# Run by merge-stack.sh after every merge (ADR-0029), or by hand: opens the dev -> main PR, or takes the open one, waits for its checks and
# merges it with a merge commit. The push to main makes CI tag and publish the release.
#   scripts/git/release.sh
set -euo pipefail
pr=$(gh pr list --base main --head dev --state open --json number -q '.[0].number')
if [ -z "$pr" ]; then
  url=$(gh pr create --base main --head dev --title "Release: dev into main" \
    --body "ADR-0029: merging this PR makes CI tag and publish the next release.")
  pr=${url##*/}
fi
gh pr checks "$pr" --watch --interval 30
gh pr merge "$pr" --merge
echo "#$pr merged into main; CI's release job tags and publishes it (gh run list --branch main)"
