#!/usr/bin/env bash
# FR202 M0 — Lean 4 model + kernel-checked proof gate.
# Documented entry: `just lean-check`. **Not** part of default `just test`.
#
# Steps:
#   1. Require `lean` / `lake` on PATH, at the version pinned by the fixture's
#      `lean-toolchain` (default leanprover/lean4:v4.35.0).
#   2. Regenerate the model from `examples/lean_counter` and diff it against the
#      checked-in fixture (generator determinism; no silent model drift).
#   3. `lake build` the fixture (generated model + hand-written spec + proofs).
#   4. Re-elaborate `Axioms.lean` for `#print axioms`; refuse `sorryAx`, refuse
#      `sorry`/`admit`, refuse `axiom` declarations, refuse unknown axioms.
#   5. Missing toolchain / FORCE_MISSING=1 / version mismatch / drift → non-zero
#      (never silent success).
#
# ≠ FR100 F1-(i) bounded exhaustive; ≠ FR119 SymbiYosys; ≠ FR85 SVA; ≠ FR112-B.
# The theorems are about the *Lean model*, not the emitted RTL.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FIXTURE="${BITLOOM_LEAN_FIXTURE_DIR:-$ROOT/crates/bitloom-lean/fixtures/fr202_counter}"
TOOLCHAIN_FILE="$FIXTURE/lean-toolchain"
EXPECTED_VERSION="$(sed 's/.*:v//' "$TOOLCHAIN_FILE" | tr -d '[:space:]')"
EVIDENCE_DIR="${BITLOOM_LEAN_EVIDENCE_DIR:-}"

echo "lean-check: FR202 M0 Lean 4 model + kernel-checked proof gate"
echo "lean-check: fixture=$FIXTURE expected Lean $EXPECTED_VERSION"

if [[ -n "$EVIDENCE_DIR" ]]; then
  mkdir -p "$EVIDENCE_DIR"
else
  EVIDENCE_DIR="$(mktemp -d "${TMPDIR:-/tmp}/bitloom-lean-check.XXXXXX")"
fi
echo "lean-check: evidence dir=$EVIDENCE_DIR"

fail() {
  echo "error: $*" >&2
  exit 1
}

if [[ "${BITLOOM_LEAN_FORCE_MISSING:-0}" == "1" ]]; then
  fail "Lean toolchain unavailable (BITLOOM_LEAN_FORCE_MISSING=1); refusing silent success"
fi

if ! command -v lake >/dev/null 2>&1; then
  fail "lake not found on PATH; install Lean $EXPECTED_VERSION (see docs/fr202-lean4-model-proof.md); refusing silent success"
fi
if ! command -v lean >/dev/null 2>&1; then
  fail "lean not found on PATH; install Lean $EXPECTED_VERSION (see docs/fr202-lean4-model-proof.md); refusing silent success"
fi
if ! command -v cargo >/dev/null 2>&1; then
  fail "cargo not found on PATH; the model generator is a Rust toolchain crate; refusing silent success"
fi

echo "lean-check: lake=$(command -v lake) lean=$(command -v lean)"
VERSION_LINE="$( (cd "$FIXTURE" && lake env lean --version) 2>&1 | grep -m1 'version' || true )"
echo "lean-check: $VERSION_LINE"
case "$VERSION_LINE" in
  *"$EXPECTED_VERSION"*) ;;
  *)
    fail "Lean version mismatch: expected $EXPECTED_VERSION, got '${VERSION_LINE:-<none>}' (pin lives in $TOOLCHAIN_FILE)"
    ;;
esac

# Step 1: generator determinism (checked-in model == freshly generated model).
GEN_DIR="$EVIDENCE_DIR/generated"
rm -rf "$GEN_DIR"
mkdir -p "$GEN_DIR"
echo "lean-check: regenerating model from examples/lean_counter"
cargo run -q -p bitloom -- gen-lean \
  --package lean_counter \
  --out-dir "$GEN_DIR" \
  --manifest-dir "$ROOT" 2>&1 | tee "$EVIDENCE_DIR/gen.txt"

if [[ ! -f "$GEN_DIR/LeanCounter.lean" ]]; then
  fail "generator produced no LeanCounter.lean under $GEN_DIR"
fi
if ! diff -u "$FIXTURE/LeanCounter.lean" "$GEN_DIR/LeanCounter.lean" >"$EVIDENCE_DIR/gen-diff.txt"; then
  cat "$EVIDENCE_DIR/gen-diff.txt" >&2
  fail "checked-in Lean model drifted from the FrozenHir generator (see gen-diff.txt); refresh the fixture deliberately"
fi
echo "lean-check: model matches generator output (LeanCounter.lean)"

# Step 2: source hygiene (no placeholders, no new axioms).
if grep -RnE '\b(sorry|admit)\b' "$FIXTURE"/*.lean >"$EVIDENCE_DIR/sorry-scan.txt"; then
  cat "$EVIDENCE_DIR/sorry-scan.txt" >&2
  fail "fixture contains sorry/admit; FR202 proofs must be complete"
fi
if grep -RnE '^[[:space:]]*axiom[[:space:]]' "$FIXTURE"/*.lean >"$EVIDENCE_DIR/axiom-scan.txt"; then
  cat "$EVIDENCE_DIR/axiom-scan.txt" >&2
  fail "fixture declares a new axiom; only kernel-checked proofs are in scope"
fi
echo "lean-check: no sorry/admit/axiom declarations"

# Step 3: lake build.
echo "lean-check: lake build (fixture)"
( cd "$FIXTURE" && lake build ) 2>&1 | tee "$EVIDENCE_DIR/lake-build.txt"

# Step 4: #print axioms evidence.
echo "lean-check: #print axioms"
( cd "$FIXTURE" && lake env lean Axioms.lean ) 2>&1 | tee "$EVIDENCE_DIR/axioms.txt"

for theorem in reset_clears step_increments ovf_predicts_wrap run_matches_spec; do
  if ! grep -q "Fr202Counter.$theorem" "$EVIDENCE_DIR/axioms.txt"; then
    fail "missing #print axioms line for Fr202Counter.$theorem"
  fi
done

if grep -q 'sorryAx' "$EVIDENCE_DIR/axioms.txt"; then
  fail "a theorem depends on sorryAx; FR202 requires completed proofs"
fi

ALLOWED_AXIOMS='propext|Quot.sound|Classical.choice|Lean.ofReduceBool|Lean.trustCompiler|Lean.trustLevel'
UNKNOWN_AXIOMS="$(
  grep -o 'depends on axioms: \[[^]]*\]' "$EVIDENCE_DIR/axioms.txt" \
    | sed 's/.*\[//; s/\]//' \
    | tr ',' '\n' \
    | sed 's/^[[:space:]]*//' \
    | grep -vE "^($ALLOWED_AXIOMS)$" \
    || true
)"
if [[ -n "$UNKNOWN_AXIOMS" ]]; then
  printf '%s\n' "$UNKNOWN_AXIOMS" >&2
  fail "unexpected axiom dependency (allowed: $ALLOWED_AXIOMS)"
fi

echo "lean-check: OK model=LeanCounter theorems=4 expected-lean=$EXPECTED_VERSION evidence=$EVIDENCE_DIR"
