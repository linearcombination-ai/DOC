#!/usr/bin/env bash
# Build the Rust core for wasm and generate the Node bindings.
#   core/pkg       the full module (worker: parse and assemble the document) .... default features
#   core/pkg-api   the light module (API: request keys, catalog and book lists) .. --no-default-features (no interleaver, markdown, USFM)
#   core/pkg-fault the full module plus a `debug_spin` op, for the test that proves a hung wasm call can be killed .... FAULT=1
#   WASM_ONLY=api   build only the light module (the API image)      WASM_ONLY=full   only the full module (the worker image)
#   LOCKED=0        do not pass --locked (the default passes it: Cargo.lock is the pinned dependency set)
# Needs: the Rust toolchain core/rust-toolchain.toml pins (rustup installs it, and the wasm32-unknown-unknown target, on the first cargo call in core/),
#        wasm-bindgen CLI 0.2.130 (the version Cargo.lock pins; WASM_BINDGEN=/path to override):
#          cargo install wasm-bindgen-cli --version 0.2.130 --locked
#        and vendor/kitchen, which this script fetches by itself (scripts/fetch-kitchen.sh, pinned commit) when it is missing.
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# a fresh clone has no vendor/kitchen (gitignored); the Dockerfiles and CI fetch it first, so this is a no-op for them
[ -f "$HERE/vendor/kitchen/canon/Cargo.toml" ] || bash "$HERE/scripts/fetch-kitchen.sh"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
cd "$HERE/core"
WBG="${WASM_BINDGEN:-wasm-bindgen}"
TARGET="${CARGO_TARGET_DIR:-target}"
WANT_WBG="$(awk '/^name = "wasm-bindgen"$/ {getline; gsub(/[^0-9.]/, "", $0); print; exit}' Cargo.lock)"
HAVE_WBG="$("$WBG" --version 2>/dev/null | awk '{print $2}' || true)"
if [ "$HAVE_WBG" != "$WANT_WBG" ]; then
  echo "build-wasm: wasm-bindgen CLI $WANT_WBG is required (Cargo.lock pins it); found: ${HAVE_WBG:-none}." >&2
  echo "  install it with: cargo install wasm-bindgen-cli --version $WANT_WBG --locked" >&2
  exit 1
fi
bind() { # <out dir>
  rm -rf "$1"
  "$WBG" --target nodejs --out-dir "$1" "$TARGET/wasm32-unknown-unknown/release/doc_wasm.wasm" 2>&1 | grep -v target_features || true
  # wasm-bindgen --target nodejs emits CommonJS; this package is "type":"module", so the output directory says so itself
  echo '{"type":"commonjs"}' > "$1/package.json"
  ls -l "$1/doc_wasm_bg.wasm"
}
LOCK=--locked; [ "${LOCKED:-1}" = "0" ] && LOCK=""
ONLY="${WASM_ONLY:-both}"
if [ "$ONLY" != "api" ]; then
  cargo build --release $LOCK -p doc-wasm --target wasm32-unknown-unknown
  bind pkg
fi
if [ "$ONLY" != "full" ]; then
  cargo build --release $LOCK -p doc-wasm --target wasm32-unknown-unknown --no-default-features
  bind pkg-api
fi
if [ "${FAULT:-0}" = "1" ]; then
  cargo build --release $LOCK -p doc-wasm --target wasm32-unknown-unknown --features fault-injection
  bind pkg-fault
  cargo build --release $LOCK -p doc-wasm --target wasm32-unknown-unknown   # leave the target directory holding the production build
fi
