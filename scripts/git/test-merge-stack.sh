#!/bin/bash
# Offline regression test for merge-stack.sh (GOV-07): a local bare remote and a stub `gh` that
# squash-merges like GitHub (and retargets PRs whose base branch it deletes).
# PRs A <- B <- C each rewrite the same line. Scenario "still": dev does not move (#23-#25,
# 2026-12-07). Scenario "moved": dev gains an unrelated commit after the stack branched.
# Expect: all three merged, dev == C's content (plus the unrelated commit).
set -euo pipefail
script=$(cd "$(dirname "$0")" && pwd)/merge-stack.sh
w=$(mktemp -d); trap 'rm -rf "$w"' EXIT
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@example.invalid GIT_COMMITTER_NAME=t
export GIT_COMMITTER_EMAIL=t@example.invalid GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
mkdir -p "$w/bin"

cat > "$w/bin/sleep" <<'EOF'
#!/bin/sh
EOF
cat > "$w/bin/gh" <<'EOF'
#!/bin/bash
# Stub of the gh calls merge-stack.sh makes. PR state: $STUB_PRS/<n> = "state base head".
set -euo pipefail
[ "$1 $2" = "pr view" ] || [ "$1 $2" = "pr checks" ] || [ "$1 $2" = "pr merge" ] || { echo "stub gh: $*" >&2; exit 2; }
n=$3; read -r state base head < "$STUB_PRS/$n"
case "$2" in
  view)
    case "${@: -1}" in
      .headRefName) echo "$head" ;;
      .baseRefName) echo "$base" ;;
      *) echo "$state $base $head" ;;
    esac ;;
  checks) ;;
  merge)
    m=$(mktemp -d); git clone -q "$STUB_REMOTE" "$m"; cd "$m"
    [ "$(git rev-parse "origin/$head")" = "${@: -1}" ] || { echo "stub gh: head moved" >&2; exit 1; }
    git checkout -q "$base"; git merge -q --squash "origin/$head"; git commit -qm "squash #$n"
    git push -q origin "$base"; git push -q origin --delete "$head"
    echo "MERGED $base $head" > "$STUB_PRS/$n"
    for f in "$STUB_PRS"/*; do
      read -r s b h < "$f"; [ "$b" = "$head" ] && echo "$s $base $h" > "$f"
    done
    rm -rf "$m" ;;
esac
EOF
chmod +x "$w/bin/gh" "$w/bin/sleep"
export PATH="$w/bin:$PATH" MERGE_STACK_NO_RELEASE=1

scenario() {
export STUB_REMOTE="$w/$1/remote.git" STUB_PRS="$w/$1/prs"
mkdir -p "$STUB_PRS"
git init -q --bare -b dev "$STUB_REMOTE"
git clone -q "$STUB_REMOTE" "$w/$1/repo" 2>/dev/null; cd "$w/$1/repo"
git checkout -q -b dev
printf 'line\nother\n' > shared.md; git add .; git commit -qm init; git push -q origin dev
prev=dev; n=1
for b in A B C; do
  git checkout -q -b "$b" "$prev"
  printf '%s\nother\n' "$b" > shared.md; git commit -qam "$b"; git push -q origin "$b"
  echo "OPEN $prev $b" > "$STUB_PRS/$n"; prev=$b; n=$((n + 1))
done
if [ "$1" = moved ]; then
  git checkout -q dev; echo x > unrelated.md; git add .; git commit -qm unrelated; git push -q origin dev
fi
git checkout -q C

"$script" 1 2 3 > "$w/$1/out" 2>&1 || { cat "$w/$1/out"; echo "FAIL ($1): merge-stack.sh exited non-zero"; exit 1; }
git fetch -q origin
for n in 1 2 3; do read -r s _ < "$STUB_PRS/$n"; [ "$s" = MERGED ] || { echo "FAIL: #$n $s"; exit 1; }; done
[ "$(git show origin/dev:shared.md | head -1)" = C ] || { echo "FAIL: dev lost C's change"; exit 1; }
[ "$1" = still ] || git cat-file -e origin/dev:unrelated.md || { echo "FAIL: dev lost its own commit"; exit 1; }
echo "ok ($1): stack of three merged"
}
scenario still
scenario moved
