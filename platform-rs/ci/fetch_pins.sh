#!/usr/bin/env bash
# Check out the repositories the verse oracle was made from, each at its pinned commit: fetch_pins.sh <pins.json> <output dir>
# One directory per key of pins.json (`<output dir>/<key>/`), a shallow fetch of exactly that commit (no history, no branches).
set -euo pipefail
pins_json=${1:?pins.json}
out=${2:?output dir}
mkdir -p "$out"
jq -r 'to_entries[] | "\(.key) \(.value.url) \(.value.commit)"' "$pins_json" | while read -r key url sha; do
  [ -d "$out/$key/.git" ] && continue
  git init -q "$out/$key"
  git -C "$out/$key" fetch -q --depth=1 "$url" "$sha"
  git -C "$out/$key" checkout -q FETCH_HEAD
done
echo "pinned repositories: $(find "$out" -mindepth 1 -maxdepth 1 -type d | wc -l)"
