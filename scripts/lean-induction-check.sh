#!/usr/bin/env bash
# FR202 M2 — Lean 4 unbounded (inductive) property gate.
# Documented entry: `just lean-induction-check`. **Not** part of default
# `just test` / `just check`.
#
# Every directory under `crates/bitloom-lean/fixtures/*/` that carries an
# `induction.env` participates. Per fixture:
#   1. Source hygiene: refuse `sorry` / `admit` / `axiom` declarations in the
#      induction modules (no proof may be completed by asserting it).
#   2. `lake build` of the whole fixture package (model + spec + M1 proofs +
#      M2 induction modules).
#   3. Re-elaborate `InductionAxioms.lean` for `#print axioms`; every listed
#      theorem must appear, must not depend on `sorryAx`, and must not depend on
#      any axiom outside the kernel allowlist. `_native.bv_decide.ax_*` axioms
#      are rejected explicitly: an inductive proof may not smuggle in a
#      natively-evaluated SAT certificate.
#
# Missing toolchain / FORCE_MISSING=1 / version mismatch / build failure →
# non-zero (never silent success).
#
# Invariant discovery tooling (`sby` / `yosys` / `z3`) is reported, never
# assumed: when absent the script prints the gap and the hand-written invariant
# has to stand on its own. No `sby` evidence is claimed anywhere.
#
# ≠ FR100 F1-(i) bounded exhaustive; ≠ FR119 SymbiYosys; ≠ FR85 SVA.
# The theorems are about the *Lean model*, not the emitted RTL.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FIXTURES_DIR="${BITLOOM_LEAN_FIXTURES_DIR:-$ROOT/crates/bitloom-lean/fixtures}"
EVIDENCE_DIR="${BITLOOM_LEAN_INDUCTION_EVIDENCE_DIR:-}"

ALLOWED_AXIOMS='propext|Quot.sound|Classical.choice|Lean.ofReduceBool|Lean.trustCompiler|Lean.trustLevel'

if [[ -n "$EVIDENCE_DIR" ]]; then
  mkdir -p "$EVIDENCE_DIR"
else
  EVIDENCE_DIR="$(mktemp -d "${TMPDIR:-/tmp}/bitloom-lean-induction-check.XXXXXX")"
fi

echo "lean-induction-check: FR202 M2 unbounded/inductive proof gate"
echo "lean-induction-check: fixtures=$FIXTURES_DIR"
echo "lean-induction-check: evidence dir=$EVIDENCE_DIR"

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

# Invariant-discovery tooling: report the real state of the sandbox.
for tool in sby yosys z3; do
  if command -v "$tool" >/dev/null 2>&1; then
    echo "lean-induction-check: invariant tool $tool=$(command -v "$tool")"
  else
    echo "lean-induction-check: invariant tool $tool=MISSING (invariants are hand-written; no $tool evidence claimed)"
  fi
done

shopt -s nullglob
FIXTURES=()
for dir in "$FIXTURES_DIR"/*/; do
  if [[ -f "$dir/induction.env" ]]; then
    FIXTURES+=("${dir%/}")
  fi
done
if [[ ${#FIXTURES[@]} -eq 0 ]]; then
  fail "no fixtures with induction.env under $FIXTURES_DIR"
fi
echo "lean-induction-check: ${#FIXTURES[@]} fixture(s): $(basename -a "${FIXTURES[@]}" | tr '\n' ' ')"

echo "lean-induction-check: lake=$(command -v lake) lean=$(command -v lean)"

TOTAL_THEOREMS=0
for fixture in "${FIXTURES[@]}"; do
  name="$(basename "$fixture")"
  PREFIX=""
  THEOREMS=""
  # shellcheck disable=SC1090
  source "$fixture/induction.env"
  [[ -n "$PREFIX" ]] || fail "$name/induction.env is missing PREFIX"
  [[ -n "$THEOREMS" ]] || fail "$name/induction.env is missing THEOREMS"
  [[ -f "$fixture/Induction.lean" ]] || fail "$name: induction.env present but Induction.lean missing"
  [[ -f "$fixture/InductionAxioms.lean" ]] || fail "$name: induction.env present but InductionAxioms.lean missing"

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

  # 1. Source hygiene (induction modules only: the gate owns M2 files).
  if grep -nE '\b(sorry|admit)\b' "$fixture/Induction.lean" "$fixture/InductionAxioms.lean" \
      >"$work/sorry-scan.txt"; then
    cat "$work/sorry-scan.txt" >&2
    fail "$name: induction modules contain sorry/admit; FR202 M2 proofs must be complete"
  fi
  if grep -nE '^[[:space:]]*axiom[[:space:]]' "$fixture/Induction.lean" "$fixture/InductionAxioms.lean" \
      >"$work/axiom-scan.txt"; then
    cat "$work/axiom-scan.txt" >&2
    fail "$name: induction modules declare a new axiom; only kernel-checked proofs are in scope"
  fi

  # 2. lake build (model + spec + M1 + M2).
  echo "lean-induction-check: [$name] lake build"
  ( cd "$fixture" && lake build ) 2>&1 | tee "$work/lake-build.txt"

  # 3. #print axioms evidence.
  echo "lean-induction-check: [$name] #print axioms"
  ( cd "$fixture" && lake env lean InductionAxioms.lean ) 2>&1 | tee "$work/axioms.txt"

  count=0
  for theorem in $THEOREMS; do
    if ! grep -q "$PREFIX.$theorem" "$work/axioms.txt"; then
      fail "$name: missing #print axioms line for $PREFIX.$theorem"
    fi
    count=$((count + 1))
  done
  if grep -q 'sorryAx' "$work/axioms.txt"; then
    fail "$name: an inductive theorem depends on sorryAx; FR202 M2 requires completed proofs"
  fi
  if grep -q '_native.bv_decide.ax' "$work/axioms.txt"; then
    grep '_native.bv_decide.ax' "$work/axioms.txt" >&2
    fail "$name: an inductive theorem depends on a natively-evaluated bv_decide axiom (trusted SAT certificate); FR202 M2 forbids it"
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
  echo "lean-induction-check: [$name] OK theorems=$count"
done

echo "lean-induction-check: OK fixtures=${#FIXTURES[@]} theorems=$TOTAL_THEOREMS evidence=$EVIDENCE_DIR"
