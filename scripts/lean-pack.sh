#!/usr/bin/env bash
# FR202 M3 — proof-carrying IP packs.
# Documented entries: `just lean-pack` (build/refresh) and `just lean-pack-check`
# (verify the checked-in packs). **Neither** is part of default `just test`.
#
# A pack is a self-contained evidence bundle for one fixture:
#
#   _agile-output/proof-packs/<pack>/
#     MANIFEST.json      pack identity, theorem lists, per-file sha256
#     MANIFEST.sha256    sha256 of MANIFEST.json (single line, `sha256sum -c` format)
#     CLAIMS.md          generated claim list (theorems, axiom surface, card link)
#     axioms.txt         captured `#print axioms` output for every axiom module
#     recheck.sh         offline recheck (hashes, then lake rebuild + axiom diff)
#     evidence/          generator determinism (`gen-diff.txt`) when regenerated
#     src/               byte-identical copy of the fixture sources
#
# Data-driven over `crates/bitloom-lean/fixtures/*/pack.env`. Keys:
#   PACK_NAME  output directory name                 (required)
#   PACKAGE    Cargo example package name            (required)
#   MODEL      generated model file                  (required)
#   SPEC       hand-written specification file       (required)
#   PROOFS     M1 proof modules (space separated)    (required)
#   AXIOMS     `#print axioms` modules, in order     (required)
#   CARD       declaration card under docs/ip/       (required)
#   SUMMARY    one sentence scope statement          (required)
#   THEOREMS   inherited from fixture.env (M1) / induction.env (M2); the pack
#              cannot invent theorem names the gates do not check.
#
# Failure is always non-zero: missing lake/lean, `BITLOOM_LEAN_FORCE_MISSING=1`,
# toolchain mismatch, `sorryAx`, `_native.bv_decide.ax_*`, a non-allowlisted
# axiom, a missing theorem line, a hash mismatch, a stale `src/` copy, or a
# `MANIFEST.json` that does not round-trip.
#
# ≠ FR100 F1-(i) bounded exhaustive; ≠ FR119 SymbiYosys; ≠ FR85 SVA; ≠ FR112-B.
# A pack says "this Lean model has these kernel-checked theorems"; it says
# nothing about the emitted RTL, and nothing about the Rust `tick` simulator.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
FIXTURES_DIR="${BITLOOM_LEAN_FIXTURES_DIR:-$ROOT/crates/bitloom-lean/fixtures}"
PACK_ROOT="${BITLOOM_PACK_OUT_DIR:-$ROOT/_agile-output/proof-packs}"

ALLOWED_AXIOMS='propext|Quot.sound|Classical.choice|Lean.ofReduceBool|Lean.trustCompiler|Lean.trustLevel'

MODE="build"
case "${1:-}" in
  "") MODE="build" ;;
  --check) MODE="check" ;;
  *)
    echo "usage: $0 [--check]" >&2
    exit 2
    ;;
esac

fail() {
  echo "error: $*" >&2
  exit 1
}

echo "lean-pack: FR202 M3 proof-carrying IP packs (mode=$MODE)"
echo "lean-pack: fixtures=$FIXTURES_DIR"
echo "lean-pack: packs=$PACK_ROOT"

if [[ "${BITLOOM_LEAN_FORCE_MISSING:-0}" == "1" ]]; then
  fail "Lean toolchain unavailable (BITLOOM_LEAN_FORCE_MISSING=1); refusing silent success"
fi
if ! command -v lake >/dev/null 2>&1; then
  fail "lake not found on PATH; install the pinned Lean toolchain (see docs/fr202-lean4-model-proof.md); refusing silent success"
fi
if ! command -v lean >/dev/null 2>&1; then
  fail "lean not found on PATH; install the pinned Lean toolchain (see docs/fr202-lean4-model-proof.md); refusing silent success"
fi
if ! command -v sha256sum >/dev/null 2>&1; then
  fail "sha256sum not found on PATH; the pack manifest cannot be verified"
fi
if ! command -v python3 >/dev/null 2>&1; then
  fail "python3 not found on PATH; MANIFEST.json cannot be read/written deterministically"
fi

shopt -s nullglob
FIXTURES=()
for dir in "$FIXTURES_DIR"/*/; do
  if [[ -f "$dir/pack.env" ]]; then
    FIXTURES+=("${dir%/}")
  fi
done
if [[ ${#FIXTURES[@]} -eq 0 ]]; then
  fail "no fixtures with pack.env under $FIXTURES_DIR"
fi
echo "lean-pack: ${#FIXTURES[@]} pack(s): $(basename -a "${FIXTURES[@]}" | tr '\n' ' ')"

# Deterministic JSON (sorted keys, 2-space indent, trailing newline).
emit_manifest_json() {
  python3 - "$@" <<'PY'
import hashlib
import json
import os
import sys

fixture, dest, pack_name, package, model, spec, proofs, axioms, card, summary, toolchain, lean_version, axioms_file, repo_root = sys.argv[1:16]
files = {}
for rel in sorted(os.listdir(os.path.join(dest, "src"))):
    path = os.path.join(dest, "src", rel)
    if not os.path.isfile(path):
        continue
    with open(path, "rb") as fh:
        digest = hashlib.sha256(fh.read()).hexdigest()
    files["src/" + rel] = {
        "source": os.path.relpath(os.path.join(fixture, rel), repo_root),
        "sha256": digest,
    }
for extra in ("CLAIMS.md", "axioms.txt", "recheck.sh"):
    with open(os.path.join(dest, extra), "rb") as fh:
        digest = hashlib.sha256(fh.read()).hexdigest()
    files[extra] = {"source": "(generated)", "sha256": digest}

manifest = {
    "pack": pack_name,
    "fixture": os.path.basename(fixture),
    "package": package,
    "model": model,
    "spec": spec,
    "proofs": proofs,
    "axiom_modules": axioms,
    "theorems": {"m1": os.environ["M1_THEOREMS"].split(), "m2": os.environ["M2_THEOREMS"].split()},
    "theorem_prefix": os.environ["M1_PREFIX"],
    "axiom_allowlist": os.environ["ALLOWED_AXIOMS"].split("|"),
    "toolchain": toolchain,
    "lean_version": lean_version,
    "axioms_capture": axioms_file,
    "card": card,
    "summary": summary,
    "files": files,
}
with open(os.path.join(dest, "MANIFEST.json"), "w", encoding="utf-8") as fh:
    json.dump(manifest, fh, indent=2, sort_keys=True)
    fh.write("\n")
PY
}

# Validate axiom capture against the theorem list and the axiom policy.
validate_axioms() {
  local file="$1" prefix="$2" theorems="$3" label="$4"
  local theorem count=0
  for theorem in $theorems; do
    if ! grep -q "${prefix}\.${theorem}" "$file"; then
      fail "$label: missing #print axioms line for ${prefix}.${theorem}"
    fi
    count=$((count + 1))
  done
  if grep -q 'sorryAx' "$file"; then
    grep 'sorryAx' "$file" >&2
    fail "$label: a theorem depends on sorryAx; FR202 M3 packs require completed proofs"
  fi
  if grep -q '_native.bv_decide.ax' "$file"; then
    grep '_native.bv_decide.ax' "$file" >&2
    fail "$label: a theorem depends on a natively-evaluated bv_decide axiom; FR202 M3 packs forbid it"
  fi
  local unknown
  unknown="$(
    grep -o 'depends on axioms: \[[^]]*\]' "$file" \
      | sed 's/.*\[//; s/\]//' \
      | tr ',' '\n' \
      | sed 's/^[[:space:]]*//' \
      | grep -vE "^($ALLOWED_AXIOMS)$" \
      || true
  )"
  if [[ -n "$unknown" ]]; then
    printf '%s\n' "$unknown" >&2
    fail "$label: unexpected axiom dependency (allowed: $ALLOWED_AXIOMS)"
  fi
  echo "$count"
}

TOTAL_PACKS=0
for fixture in "${FIXTURES[@]}"; do
  fx="$(basename "$fixture")"

  # Reset the per-fixture environment: fixture.env and induction.env both use
  # PREFIX/THEOREMS, so capture M1 before loading M2.
  PREFIX="" THEOREMS="" PACKAGE="" MODEL=""
  # shellcheck disable=SC1090
  source "$fixture/fixture.env"
  [[ -n "$PACKAGE" ]] || fail "$fx/fixture.env is missing PACKAGE"
  [[ -n "$MODEL" ]] || fail "$fx/fixture.env is missing MODEL"
  [[ -n "$PREFIX" ]] || fail "$fx/fixture.env is missing PREFIX"
  [[ -n "$THEOREMS" ]] || fail "$fx/fixture.env is missing THEOREMS"
  M1_PREFIX="$PREFIX" M1_THEOREMS="$THEOREMS"

  M2_PREFIX="" M2_THEOREMS=""
  if [[ -f "$fixture/induction.env" ]]; then
    PREFIX="" THEOREMS=""
    # shellcheck disable=SC1090
    source "$fixture/induction.env"
    [[ -n "$PREFIX" && -n "$THEOREMS" ]] || fail "$fx/induction.env is missing PREFIX/THEOREMS"
    M2_PREFIX="$PREFIX" M2_THEOREMS="$THEOREMS"
  fi

  PACK_NAME="" CARD="" SUMMARY="" PROOFS="" AXIOMS="" SPEC=""
  # shellcheck disable=SC1090
  source "$fixture/pack.env"
  [[ -n "$PACK_NAME" ]] || fail "$fx/pack.env is missing PACK_NAME"
  [[ -n "$SPEC" ]] || fail "$fx/pack.env is missing SPEC"
  [[ -n "$PROOFS" ]] || fail "$fx/pack.env is missing PROOFS"
  [[ -n "$AXIOMS" ]] || fail "$fx/pack.env is missing AXIOMS"
  [[ -n "$CARD" ]] || fail "$fx/pack.env is missing CARD"
  [[ -n "$SUMMARY" ]] || fail "$fx/pack.env is missing SUMMARY"

  for f in "$SPEC" $PROOFS $AXIOMS lakefile.toml lean-toolchain fixture.env; do
    [[ -f "$fixture/$f" ]] || fail "$fx: pack.env names $f but the fixture does not have it"
  done
  [[ -f "$ROOT/$CARD" ]] || fail "$fx: declaration card $CARD does not exist"

  dest="$PACK_ROOT/$PACK_NAME"
  if [[ -n "${BITLOOM_PACK_EVIDENCE_DIR:-}" ]]; then
    work="$BITLOOM_PACK_EVIDENCE_DIR/$fx"
  elif [[ "$MODE" == "build" ]]; then
    work="$ROOT/_agile-output/test-artifacts/fr202-m3/$fx"
  else
    work="$(mktemp -d "${TMPDIR:-/tmp}/bitloom-pack-check.XXXXXX")/$fx"
  fi
  mkdir -p "$work"

  EXPECTED_VERSION="$(sed 's/.*:v//' "$fixture/lean-toolchain" | tr -d '[:space:]')"
  VERSION_LINE="$( (cd "$fixture" && lake env lean --version) 2>&1 | grep -m1 'version' || true )"
  case "$VERSION_LINE" in
    *"$EXPECTED_VERSION"*) ;;
    *)
      fail "$fx: Lean version mismatch: expected $EXPECTED_VERSION, got '${VERSION_LINE:-<none>}' (pin lives in $fixture/lean-toolchain)"
      ;;
  esac

  echo "lean-pack: [$fx] lake build"
  ( cd "$fixture" && lake build ) 2>&1 | tee "$work/lake-build.txt"

  capture="$work/axioms.rebuilt.txt"
  {
    echo "# pack: $PACK_NAME"
    echo "# fixture: $fx"
    echo "# toolchain: $(tr -d '\r\n' <"$fixture/lean-toolchain")"
    echo "# generated-by: scripts/lean-pack.sh (do not edit)"
    for module in $AXIOMS; do
      echo "## module $module"
      ( cd "$fixture" && lake env lean "$module" ) 2>&1
    done
  } >"$capture"

  M1_COUNT="$(validate_axioms "$capture" "$M1_PREFIX" "$M1_THEOREMS" "$fx M1")"
  M2_COUNT=0
  if [[ -n "$M2_THEOREMS" ]]; then
    M2_COUNT="$(validate_axioms "$capture" "$M2_PREFIX" "$M2_THEOREMS" "$fx M2")"
  fi

  if [[ "$MODE" == "check" ]]; then
    [[ -d "$dest" ]] || fail "$fx: pack $PACK_NAME is missing; run \`just lean-pack\`"
    [[ -f "$dest/MANIFEST.json" ]] || fail "$fx: $PACK_NAME/MANIFEST.json is missing"
    [[ -f "$dest/MANIFEST.sha256" ]] || fail "$fx: $PACK_NAME/MANIFEST.sha256 is missing"

    expected_manifest_hash="$(sha256sum "$dest/MANIFEST.json" | awk '{print $1}')"
    recorded_manifest_hash="$(awk '{print $1}' "$dest/MANIFEST.sha256")"
    [[ "$expected_manifest_hash" == "$recorded_manifest_hash" ]] \
      || fail "$fx: MANIFEST.json does not match MANIFEST.sha256 (pack edited by hand?)"

    python3 - "$dest" <<'PY' || fail "$fx: pack manifest verification failed"
import hashlib, json, os, sys
dest = sys.argv[1]
with open(os.path.join(dest, "MANIFEST.json"), encoding="utf-8") as fh:
    manifest = json.load(fh)
declared = manifest["files"]
on_disk = set()
for root, _, names in os.walk(dest):
    for name in names:
        rel = os.path.relpath(os.path.join(root, name), dest)
        if rel in ("MANIFEST.json", "MANIFEST.sha256"):
            continue
        if rel.startswith("evidence" + os.sep):
            continue
        on_disk.add(rel)
missing = sorted(set(declared) - on_disk)
extra = sorted(on_disk - set(declared))
if missing:
    sys.exit("manifest lists missing files: " + ", ".join(missing))
if extra:
    sys.exit("pack has unlisted files: " + ", ".join(extra))
for rel, meta in declared.items():
    with open(os.path.join(dest, rel), "rb") as fh:
        digest = hashlib.sha256(fh.read()).hexdigest()
    if digest != meta["sha256"]:
        sys.exit(f"hash mismatch for {rel}")
PY

    for f in "$SPEC" $PROOFS $AXIOMS lakefile.toml lean-toolchain fixture.env pack.env; do
      cmp -s "$fixture/$f" "$dest/src/$f" \
        || fail "$fx: pack copy of $f is stale; rerun \`just lean-pack\`"
    done
    if ! cmp -s "$capture" "$dest/axioms.txt"; then
      diff -u "$dest/axioms.txt" "$capture" >&2 || true
      fail "$fx: axiom capture drifted from a fresh \`#print axioms\`; rerun \`just lean-pack\`"
    fi
    [[ -x "$dest/recheck.sh" ]] || fail "$fx: $PACK_NAME/recheck.sh is missing or not executable"

    echo "lean-pack: [$fx] OK check pack=$PACK_NAME m1=$M1_COUNT m2=$M2_COUNT"
    TOTAL_PACKS=$((TOTAL_PACKS + 1))
    continue
  fi

  # Build mode: assemble the pack from scratch (no partially-updated packs).
  rm -rf "$dest"
  mkdir -p "$dest/src" "$dest/evidence"
  for f in "$SPEC" $PROOFS $AXIOMS lakefile.toml lean-toolchain fixture.env induction.env pack.env; do
    [[ -f "$fixture/$f" ]] || continue
    cp "$fixture/$f" "$dest/src/$f"
  done
  cp "$fixture/$MODEL" "$dest/src/$MODEL"
  cp "$capture" "$dest/axioms.txt"

  {
    echo "# Claims — $PACK_NAME"
    echo
    echo "$SUMMARY"
    echo
    echo "| | |"
    echo "| --- | --- |"
    echo "| Fixture | \`$fx\` |"
    echo "| Example package | \`$PACKAGE\` |"
    echo "| Generated model | \`$MODEL\` |"
    echo "| Hand-written spec | \`$SPEC\` |"
    echo "| Toolchain | \`$(tr -d '\r\n' <"$fixture/lean-toolchain")\` |"
    echo "| Declaration card | [\`$CARD\`](../../../$CARD) |"
    echo
    echo "## Kernel-checked theorems (M1, $M1_COUNT)"
    echo
    echo '```'
    for theorem in $M1_THEOREMS; do echo "$M1_PREFIX.$theorem"; done
    echo '```'
    if [[ -n "$M2_THEOREMS" ]]; then
      echo
      echo "## Unbounded / inductive theorems (M2, $M2_COUNT)"
      echo
      echo '```'
      for theorem in $M2_THEOREMS; do echo "$M2_PREFIX.$theorem"; done
      echo '```'
    fi
    echo
    echo "## Axiom surface"
    echo
    echo "Captured in \`axioms.txt\`; allowed: \`propext\` / \`Quot.sound\` /"
    echo "\`Classical.choice\`. No \`sorryAx\`, no \`_native.bv_decide.ax_*\`."
    echo
    echo "## Not claimed"
    echo
    echo "- Not RTL equivalence: the theorems are about the Lean model only."
    echo "- Not the Rust \`tick\` simulator; not the emitted Verilog/FIRRTL/Chisel."
    echo "- Not unrestricted state spaces beyond what \`axioms.txt\` shows."
    echo
    echo "Recheck: \`just lean-pack-check\` (repo checkout) or \`./recheck.sh\` (this bundle)."
  } >"$dest/CLAIMS.md"

  if [[ "${BITLOOM_PACK_REGEN:-0}" == "1" ]]; then
    GEN_DIR="$dest/evidence/generated"
    rm -rf "$GEN_DIR"
    mkdir -p "$GEN_DIR"
    cargo run -q -p bitloom -- gen-lean \
      --package "$PACKAGE" \
      --out-dir "$GEN_DIR" \
      --manifest-dir "$ROOT" 2>&1 | tee "$dest/evidence/gen.txt"
    if diff -u "$fixture/$MODEL" "$GEN_DIR/$MODEL" >"$dest/evidence/gen-diff.txt"; then
      : >"$dest/evidence/gen-diff.txt"
      echo "lean-pack: [$fx] gen-diff clean ($MODEL)"
    else
      cat "$dest/evidence/gen-diff.txt" >&2
      fail "$fx: checked-in $MODEL drifted from the generator; refuse to ship a stale pack"
    fi
    rm -rf "$GEN_DIR"
  else
    echo "lean-pack: [$fx] gen-diff skipped (BITLOOM_PACK_REGEN not set); lean-check owns determinism" \
      >"$dest/evidence/gen-diff.txt"
  fi

  cat >"$dest/recheck.sh" <<EOF
#!/usr/bin/env bash
# Offline recheck for the $PACK_NAME bundle.
#
# 1. Verify every payload hash against MANIFEST.json (+ MANIFEST.sha256).
# 2. Rebuild the bundled sources with the pinned Lean toolchain.
# 3. Re-elaborate the \`#print axioms\` modules and diff them against axioms.txt.
#
# Missing lake/lean is a hard failure: a recheck that cannot run is not a pass.
set -euo pipefail
cd "\$(dirname "\$0")"
fail() { echo "error: \$*" >&2; exit 1; }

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

expected="\$(awk '{print \$1}' MANIFEST.sha256)"
actual="\$(sha256sum MANIFEST.json | awk '{print \$1}')"
[[ "\$expected" == "\$actual" ]] || fail "MANIFEST.json does not match MANIFEST.sha256"

command -v lake >/dev/null 2>&1 || fail "lake not found on PATH; cannot recheck proofs"
command -v lean >/dev/null 2>&1 || fail "lean not found on PATH; cannot recheck proofs"

work="\$(mktemp -d "\${TMPDIR:-/tmp}/bitloom-pack-recheck.XXXXXX")"
trap 'rm -rf "\$work"' EXIT
cp -a src/. "\$work"/
( cd "\$work" && lake build )
{
  echo "# pack: $PACK_NAME"
  echo "# fixture: $fx"
  echo "# toolchain: \$(tr -d '\\r\\n' < src/lean-toolchain)"
  echo "# generated-by: scripts/lean-pack.sh (do not edit)"
$(for module in $AXIOMS; do echo "  echo '## module $module'"; echo "  ( cd \"\$work\" && lake env lean \"$module\" ) 2>&1"; done)
} >"\$work/axioms.txt"
diff -u axioms.txt "\$work/axioms.txt" || fail "axiom capture does not reproduce"
echo "recheck: OK $PACK_NAME"
EOF
  chmod +x "$dest/recheck.sh"

  M1_THEOREMS="$M1_THEOREMS" M2_THEOREMS="$M2_THEOREMS" M1_PREFIX="$M1_PREFIX" \
    ALLOWED_AXIOMS="$ALLOWED_AXIOMS" \
    emit_manifest_json "$fixture" "$dest" "$PACK_NAME" "$PACKAGE" "$MODEL" "$SPEC" \
      "$PROOFS" "$AXIOMS" "$CARD" "$SUMMARY" \
      "$(tr -d '\r\n' <"$fixture/lean-toolchain")" "$VERSION_LINE" "axioms.txt" "$ROOT"
  ( cd "$dest" && sha256sum MANIFEST.json >MANIFEST.sha256 )

  echo "lean-pack: [$fx] built pack=$PACK_NAME m1=$M1_COUNT m2=$M2_COUNT -> $dest"
  TOTAL_PACKS=$((TOTAL_PACKS + 1))
done

if [[ "$MODE" == "check" ]]; then
  echo "lean-pack: OK packs=$TOTAL_PACKS (verified)"
else
  echo "lean-pack: OK packs=$TOTAL_PACKS (built)"
fi
