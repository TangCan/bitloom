import FifoSpec
import Std.Tactic.BVDecide

/-!
Kernel-checked properties for the FR202 M1 FIFO fixture.

Every theorem is stated against the hand-written specification in
`FifoSpec.lean` and the generated model in `SyncFifo.lean`. Scope: the Lean
model only — not the emitted Verilog, not pipelined CDC FIFOs, and not the
`bitloom-sim` interpreter.
-/

namespace Fr202SyncFifo

open BitloomGen.SyncFifo

/-- Reset contract: one reset edge clears every datapath register. -/
theorem reset_clears_registers (s : St) :
    (step resetCycle s).1.«count» = 0 ∧
      (step resetCycle s).1.«dout» = 0 ∧
        (step resetCycle s).1.«rd_ptr» = 0 ∧ (step resetCycle s).1.«wr_ptr» = 0 := by
  simp [step, resetCycle]

/-- Reset contract: after the reset edge the FIFO reports empty and not full. -/
theorem reset_reports_empty (s : St) :
    (step resetCycle s).2.«empty» = 1 ∧ (step resetCycle s).2.«full» = 0 := by
  simp [step, out, nets, resetCycle]

/-- Independent spec: `empty` is asserted exactly when the occupancy is zero. -/
theorem empty_iff_occupancy_zero (i : In) (s : St) :
    (out i s).«empty» = 1 ↔ emptySpec s.«count» := by
  obtain ⟨c, d, ram, rp, wp⟩ := s
  simp [out, nets, emptySpec]

/-- Independent spec: `full` is asserted exactly at capacity. -/
theorem full_iff_occupancy_capacity (i : In) (s : St) :
    (out i s).«full» = 1 ↔ fullSpec s.«count» := by
  obtain ⟨c, d, ram, rp, wp⟩ := s
  simp [out, nets, fullSpec]

/-- Idle cycles (no push, no pop, no reset) keep the occupancy counter. -/
theorem idle_keeps_occupancy (s : St) :
    (step idleCycle s).1.«count» = s.«count» := by
  obtain ⟨c, d, ram, rp, wp⟩ := s
  simp [step, nets, idleCycle]

end Fr202SyncFifo
