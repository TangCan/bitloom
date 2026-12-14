import Proofs

/-!
`#print axioms` evidence surface for the FR202 M1 FIFO fixture.
-/

#print axioms Fr202SyncFifo.reset_clears_registers
#print axioms Fr202SyncFifo.reset_reports_empty
#print axioms Fr202SyncFifo.empty_iff_occupancy_zero
#print axioms Fr202SyncFifo.full_iff_occupancy_capacity
#print axioms Fr202SyncFifo.idle_keeps_occupancy
