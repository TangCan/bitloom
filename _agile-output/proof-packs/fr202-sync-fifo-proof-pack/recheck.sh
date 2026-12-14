#!/usr/bin/env bash
# Offline recheck for the fr202-sync-fifo-proof-pack bundle.
#
# 1. Verify every payload hash against MANIFEST.json (+ MANIFEST.sha256).
# 2. Rebuild the bundled sources with the pinned Lean toolchain.
# 3. Re-elaborate the `#print axioms` modules and diff them against axioms.txt.
#
# Missing lake/lean is a hard failure: a recheck that cannot run is not a pass.
set -euo pipefail
cd "$(dirname "$0")"
fail() { echo "error: $*" >&2; exit 1; }

python3 - <<'PY'
import hashlib, json, os, sys
with open("MANIFEST.json", encoding="utf-8") as fh:
    manifest = json.load(fh)
for rel, meta in manifest["files"].items():
    with open(rel, "rb") as fh:
        digest = hashlib.sha256(fh.read()).hexdigest()
    if digest != meta["sha256"]:
        sys.exit(f"hash mismatch for {rel}")
print(f"recheck: {len(manifest['files'])} file hashes OK")
PY

expected="$(awk '{print $1}' MANIFEST.sha256)"
actual="$(sha256sum MANIFEST.json | awk '{print $1}')"
[[ "$expected" == "$actual" ]] || fail "MANIFEST.json does not match MANIFEST.sha256"

command -v lake >/dev/null 2>&1 || fail "lake not found on PATH; cannot recheck proofs"
command -v lean >/dev/null 2>&1 || fail "lean not found on PATH; cannot recheck proofs"

work="$(mktemp -d "${TMPDIR:-/tmp}/bitloom-pack-recheck.XXXXXX")"
trap 'rm -rf "$work"' EXIT
cp -a src/. "$work"/
( cd "$work" && lake build )
{
  echo "# pack: fr202-sync-fifo-proof-pack"
  echo "# fixture: fr202_sync_fifo"
  echo "# toolchain: $(tr -d '\r\n' < src/lean-toolchain)"
  echo "# generated-by: scripts/lean-pack.sh (do not edit)"
  echo '## module Axioms.lean'
  ( cd "$work" && lake env lean "Axioms.lean" ) 2>&1
  echo '## module InductionAxioms.lean'
  ( cd "$work" && lake env lean "InductionAxioms.lean" ) 2>&1
} >"$work/axioms.txt"
diff -u axioms.txt "$work/axioms.txt" || fail "axiom capture does not reproduce"
echo "recheck: OK fr202-sync-fifo-proof-pack"
