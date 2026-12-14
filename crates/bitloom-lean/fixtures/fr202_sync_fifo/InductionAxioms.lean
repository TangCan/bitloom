import Induction

/-!
`#print axioms` evidence surface for the FR202 **M2** unbounded FIFO theorems.

The list must stay free of `sorryAx` and of `_native.bv_decide.ax_*` axioms;
`scripts/lean-induction-check.sh` enforces that.
-/

#print axioms Fr202SyncFifo.fifoInv_reset
#print axioms Fr202SyncFifo.fifoInv_step
#print axioms Fr202SyncFifo.fifoInv_all
#print axioms Fr202SyncFifo.occupancy_bounded
#print axioms Fr202SyncFifo.pointers_track_occupancy
