# Claims — fr202-sync-fifo-proof-pack

The generated SyncFifo model never reports empty/full inconsistently, keeps occupancy within capacity for any input sequence, and keeps the ring pointers consistent with occupancy; the data path itself is not covered.

| | |
| --- | --- |
| Fixture | `fr202_sync_fifo` |
| Example package | `lean_sync_fifo` |
| Generated model | `SyncFifo.lean` |
| Hand-written spec | `FifoSpec.lean` |
| Toolchain | `leanprover/lean4:v4.35.0` |
| Declaration card | [`docs/ip/fr202-sync-fifo-proof-pack.md`](../../../docs/ip/fr202-sync-fifo-proof-pack.md) |

## Kernel-checked theorems (M1, 5)

```
Fr202SyncFifo.reset_clears_registers
Fr202SyncFifo.reset_reports_empty
Fr202SyncFifo.empty_iff_occupancy_zero
Fr202SyncFifo.full_iff_occupancy_capacity
Fr202SyncFifo.idle_keeps_occupancy
```

## Unbounded / inductive theorems (M2, 5)

```
Fr202SyncFifo.fifoInv_reset
Fr202SyncFifo.fifoInv_step
Fr202SyncFifo.fifoInv_all
Fr202SyncFifo.occupancy_bounded
Fr202SyncFifo.pointers_track_occupancy
```

## Axiom surface

Captured in `axioms.txt`; allowed: `propext` / `Quot.sound` /
`Classical.choice`. No `sorryAx`, no `_native.bv_decide.ax_*`.

## Not claimed

- Not RTL equivalence: the theorems are about the Lean model only.
- Not the Rust `tick` simulator; not the emitted Verilog/FIRRTL/Chisel.
- Not unrestricted state spaces beyond what `axioms.txt` shows.

Recheck: `just lean-pack-check` (repo checkout) or `./recheck.sh` (this bundle).
