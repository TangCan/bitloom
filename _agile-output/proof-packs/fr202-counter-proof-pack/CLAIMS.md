# Claims — fr202-counter-proof-pack

The generated 8-bit counter model satisfies its hand-written closed-form specification after any number of enabled cycles, reports its wrap flag exactly at wrap boundaries, and never depends on an axiom outside the kernel allowlist.

| | |
| --- | --- |
| Fixture | `fr202_counter` |
| Example package | `lean_counter` |
| Generated model | `LeanCounter.lean` |
| Hand-written spec | `CounterSpec.lean` |
| Toolchain | `leanprover/lean4:v4.35.0` |
| Declaration card | [`docs/ip/fr202-counter-proof-pack.md`](../../../docs/ip/fr202-counter-proof-pack.md) |

## Kernel-checked theorems (M1, 4)

```
Fr202Counter.reset_clears
Fr202Counter.step_increments
Fr202Counter.ovf_predicts_wrap
Fr202Counter.run_matches_spec
```

## Unbounded / inductive theorems (M2, 6)

```
Fr202Counter.specCount_add_256
Fr202Counter.run_periodic
Fr202Counter.run_254
Fr202Counter.ovf_at_every_wrap
Fr202Counter.ovf_not_at_cycle_multiple
Fr202Counter.wrap_predicts_zero
```

## Axiom surface

Captured in `axioms.txt`; allowed: `propext` / `Quot.sound` /
`Classical.choice`. No `sorryAx`, no `_native.bv_decide.ax_*`.

## Not claimed

- Not RTL equivalence: the theorems are about the Lean model only.
- Not the Rust `tick` simulator; not the emitted Verilog/FIRRTL/Chisel.
- Not unrestricted state spaces beyond what `axioms.txt` shows.

Recheck: `just lean-pack-check` (repo checkout) or `./recheck.sh` (this bundle).
