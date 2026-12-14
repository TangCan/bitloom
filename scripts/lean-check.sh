#!/usr/bin/env bash
# FR202 M1 — Lean 4 model + kernel-checked proof gate.
# Documented entry: `just lean-check`. **Not** part of default `just test`.
#
# Every directory under `crates/bitloom-lean/fixtures/*/` that carries a
# `fixture.env` is a fixture; the loop is data-driven so adding a fixture is a
# new directory, not a new script branch.
#
# Per fixture:
#   1. Regenerate the model from its example package and diff it against the
#      checked-in file (generator determinism; no silent model drift).
#   2. Source hygiene: refuse `sorry` / `admit` / `axiom` declarations.
#   3. `lake build` (generated model + hand-written spec + proofs).
#   4. Re-elaborate `Axioms.lean` for `#print axioms`; refuse `sorryAx` and any
#      axiom outside the allowlist.
#
# Missing toolchain / FORCE_MISSING=1 / version mismatch / drift → non-zero
# (never silent success).
#
# ≠ FR100 F1-(i) bounded exhaustive; ≠ FR119 SymbiYosys; ≠ FR85 SVA; ≠ FR112-B.
# The theorems are about the *Lean model*, not the emitted RTL.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FIXTURES_DIR="${BITLOOM_LEAN_FIXTURES_DIR:-$ROOT/crates/bitloom-lean/fixtures}"
EVIDENCE_DIR="${BITLOOM_LEAN_EVIDENCE_DIR:-}"

ALLOWED_AXIOMS='propext|Quot.sound|Classical.choice|Lean.ofReduceBool|Lean.trustCompiler|Lean.trustLevel'

if [[ -n "$EVIDENCE_DIR" ]]; then
  mkdir -p "$EVIDENCE_DIR"
else
  EVIDENCE_DIR="$(mktemp -d "${TMPDIR:-/tmp}/bitloom-lean-check.XXXXXX")"
fi

echo "lean-check: FR202 M1 Lean 4 model + kernel-checked proof gate"
echo "lean-check: fixtures=$FIXTURES_DIR"
echo "lean-check: evidence dir=$EVIDENCE_DIR"

fail() {
  echo "error: $*" >&2
  exit 1
}

if [[ "${BITLOOM_LEAN_FORCE_MISSING:-0}" == "1" ]]; then
  fail "Lean toolchain unavailable (BITLOOM_LEAN_FORCE_MISSING=1); refusing silent success"
fi

if ! command -v lake >/dev/null 2>&1; then
  fail "lake not found on PATH; install the pinned Lean toolchain (see docs/fr202-lean4-model-proof.md); refusing silent success"
fi
if ! command -v lean >/dev/null 2>&1; then
  fail "lean not found on PATH; install the pinned Lean toolchain (see docs/fr202-lean4-model-proof.md); refusing silent success"
fi
if ! command -v cargo >/dev/null 2>&1; then
  fail "cargo not found on PATH; the model generator is a Rust toolchain crate; refusing silent success"
fi

shopt -s nullglob
FIXTURES=()
for dir in "$FIXTURES_DIR"/*/; do
  if [[ -f "$dir/fixture.env" ]]; then
    FIXTURES+=("${dir%/}")
  fi
done
if [[ ${#FIXTURES[@]} -eq 0 ]]; then
  fail "no fixtures with fixture.env under $FIXTURES_DIR"
fi
echo "lean-check: ${#FIXTURES[@]} fixture(s): $(basename -a "${FIXTURES[@]}" | tr '\n' ' ')"

echo "lean-check: lake=$(command -v lake) lean=$(command -v lean)"

TOTAL_THEOREMS=0
for fixture in "${FIXTURES[@]}"; do
  name="$(basename "$fixture")"
  PACKAGE=""
  MODEL=""
  THEOREMS=""
  PREFIX=""
  # shellcheck disable=SC1090
  source "$fixture/fixture.env"
  [[ -n "$PACKAGE" ]] || fail "$name/fixture.env is missing PACKAGE"
  [[ -n "$MODEL" ]] || fail "$name/fixture.env is missing MODEL"
  [[ -n "$PREFIX" ]] || fail "$name/fixture.env is missing PREFIX"
  [[ -n "$THEOREMS" ]] || fail "$name/fixture.env is missing THEOREMS"

  work="$EVIDENCE_DIR/$name"
  mkdir -p "$work"

  EXPECTED_VERSION="$(sed 's/.*:v//' "$fixture/lean-toolchain" | tr -d '[:space:]')"
  VERSION_LINE="$( (cd "$fixture" && lake env lean --version) 2>&1 | grep -m1 'version' || true )"
  case "$VERSION_LINE" in
    *"$EXPECTED_VERSION"*) ;;
    *)
      fail "$name: Lean version mismatch: expected $EXPECTED_VERSION, got '${VERSION_LINE:-<none>}' (pin lives in $fixture/lean-toolchain)"
      ;;
  esac
  echo "$VERSION_LINE" >"$work/lean-version.txt"

  # 1. Generator determinism.
  GEN_DIR="$work/generated"
  rm -rf "$GEN_DIR"
  mkdir -p "$GEN_DIR"
  echo "lean-check: [$name] regenerating model from package $PACKAGE"
  cargo run -q -p bitloom -- gen-lean \
    --package "$PACKAGE" \
    --out-dir "$GEN_DIR" \
    --manifest-dir "$ROOT" 2>&1 | tee "$work/gen.txt"
  if [[ ! -f "$GEN_DIR/$MODEL" ]]; then
    fail "$name: generator produced no $MODEL under $GEN_DIR"
  fi
  if ! diff -u "$fixture/$MODEL" "$GEN_DIR/$MODEL" >"$work/gen-diff.txt"; then
    cat "$work/gen-diff.txt" >&2
    fail "$name: checked-in $MODEL drifted from the FrozenHir generator (see $work/gen-diff.txt); refresh the fixture deliberately"
  fi
  echo "lean-check: [$name] model matches generator output ($MODEL)"

  # 2. Source hygiene.
  if grep -RnE '\b(sorry|admit)\b' "$fixture"/*.lean >"$work/sorry-scan.txt"; then
    cat "$work/sorry-scan.txt" >&2
    fail "$name: fixture contains sorry/admit; FR202 proofs must be complete"
  fi
  if grep -RnE '^[[:space:]]*axiom[[:space:]]' "$fixture"/*.lean >"$work/axiom-scan.txt"; then
    cat "$work/axiom-scan.txt" >&2
    fail "$name: fixture declares a new axiom; only kernel-checked proofs are in scope"
  fi

  # 3. lake build.
  echo "lean-check: [$name] lake build"
  ( cd "$fixture" && lake build ) 2>&1 | tee "$work/lake-build.txt"

  # 4. #print axioms evidence.
  echo "lean-check: [$name] #print axioms"
  ( cd "$fixture" && lake env lean Axioms.lean ) 2>&1 | tee "$work/axioms.txt"

  count=0
  for theorem in $THEOREMS; do
    if ! grep -q "$PREFIX.$theorem" "$work/axioms.txt"; then
      fail "$name: missing #print axioms line for $PREFIX.$theorem"
    fi
    count=$((count + 1))
  done
  if grep -q 'sorryAx' "$work/axioms.txt"; then
    fail "$name: a theorem depends on sorryAx; FR202 requires completed proofs"
  fi
  UNKNOWN_AXIOMS="$(
    grep -o 'depends on axioms: \[[^]]*\]' "$work/axioms.txt" \
      | sed 's/.*\[//; s/\]//' \
      | tr ',' '\n' \
      | sed 's/^[[:space:]]*//' \
      | grep -vE "^($ALLOWED_AXIOMS)$" \
      || true
  )"
  if [[ -n "$UNKNOWN_AXIOMS" ]]; then
    printf '%s\n' "$UNKNOWN_AXIOMS" >&2
    fail "$name: unexpected axiom dependency (allowed: $ALLOWED_AXIOMS)"
  fi

  TOTAL_THEOREMS=$((TOTAL_THEOREMS + count))
  echo "lean-check: [$name] OK model=$MODEL theorems=$count"
done

echo "lean-check: OK fixtures=${#FIXTURES[@]} theorems=$TOTAL_THEOREMS evidence=$EVIDENCE_DIR"
