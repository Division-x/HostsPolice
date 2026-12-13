#!/usr/bin/env bash
# Publishes the release CI built on a push to main (ADR-0029): run by CI's release job, with the
# MSI artefact in <dir> and GH_TOKEN, GITHUB_REPOSITORY and GITHUB_SHA set.
#   publish.sh <dir>
# Signs the MSI first (ADR-0032 §1, sign.py: fails without RELEASE_SIGNING_KEY or with a key
# that is not installer/release-signing.pub.pem's). Then creates tag v<version> on the pushed
# commit and a GitHub release with the MSI, its signature, its SHA-256 and its table dump. Below 1.0.0 it is a pre-release marked preview (OD-22). Notes: the version's
# own docs/releases/v<version>.md when there is one, else the standing preview notice followed by
# the pull requests merged since the last release (GitHub's generated notes).
set -euo pipefail
D=${1:?artefact dir}
msi=$(cd "$D" && ls HostsPolice-*-x64.msi)
[[ $msi =~ ^HostsPolice-(([0-9]+)\.[0-9]+\.[0-9]+)-x64\.msi$ ]] || { echo "unexpected MSI name: $msi"; exit 1; }
v=${BASH_REMATCH[1]}; major=${BASH_REMATCH[2]}; tag="v$v"
(cd "$D" && sha256sum -c "$msi.sha256")
if gh release view "$tag" -R "$GITHUB_REPOSITORY" >/dev/null 2>&1; then echo "$tag is already released"; exit 1; fi
python3 -I scripts/release/sign.py "$D/$msi" "$v" installer/release-signing.pub.pem

notes=$(mktemp)
if [ -f "docs/releases/$tag.md" ]; then
  cat "docs/releases/$tag.md" > "$notes"
else
  {
    sed -n '1,/^## Español/p' docs/releases/preview-notice.md | sed '$d'
    echo
    gh api "repos/$GITHUB_REPOSITORY/releases/generate-notes" -f tag_name="$tag" -f target_commitish="$GITHUB_SHA" -q .body
    echo
    sed -n '/^## Español/,$p' docs/releases/preview-notice.md
  } > "$notes"
fi
flags=()
if [ "$major" = 0 ]; then flags=(--prerelease); title="HostsPolice $v (preview)"; else title="HostsPolice $v"; fi
gh release create "$tag" -R "$GITHUB_REPOSITORY" --target "$GITHUB_SHA" --title "$title" \
  --notes-file "$notes" "${flags[@]}" "$D/$msi" "$D/$msi.sig" "$D/$msi.sha256" "$D/HostsPolice-$v-x64.tables.txt"
echo "released $tag"
