#!/usr/bin/env bash
# Clone scripture-kitchen at the pinned tag into platform-rs/_exp/kitchen: the gitignored path dependency of doc-kitchen, doc-canon
# and everything above them (doc-jobd, doc-shell). Needed to build or test the WHOLE workspace; NOT needed for doc-e2e, which is its own
# workspace (crates/doc-e2e). The Docker build does the same clone (containers/core.Dockerfile). Safe to re-run: it checks the pin.
# Pin: tag v0.1.29 = commit c1e0125053cd4aadbffc6ae023901dc8a6b1b5a2 (KITCHEN_REF and KITCHEN_REPO override, for experiments only).
set -euo pipefail
ref=${KITCHEN_REF:-v0.1.29}
repo=${KITCHEN_REPO:-https://github.com/WycliffeAssociates/scripture-kitchen}
want=c1e0125053cd4aadbffc6ae023901dc8a6b1b5a2
dest="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/_exp/kitchen"
if [ -d "$dest/.git" ]; then
  have=$(git -C "$dest" rev-parse HEAD)
else
  mkdir -p "$(dirname "$dest")"
  git clone --depth 1 --branch "$ref" "$repo" "$dest"
  have=$(git -C "$dest" rev-parse HEAD)
fi
echo "kitchen $ref at $have in $dest"
if [ "$ref" = v0.1.29 ] && [ "$have" != "$want" ]; then
  echo "fetch-kitchen: $dest is at $have, the pin is $want; remove $dest and run again" >&2
  exit 1
fi
