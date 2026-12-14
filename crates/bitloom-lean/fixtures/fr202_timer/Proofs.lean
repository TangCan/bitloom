import TimerSpec

/-!
Kernel-checked properties for the FR202 M1 timer fixture.

Scope: the flattened Lean model only — not the emitted Verilog, not the CSR
software contract, not the `bitloom-sim` interpreter.
-/

set_option maxRecDepth 10000

namespace Fr202Timer

open BitloomGen.Timer

/-- Reset contract: a reset edge drives every state register to its reset value. -/
theorem reset_is_zero_state (s : St) : (step resetCycle s).1 = zeroState := by
  simp [step, resetCycle, reset, zeroState]

/-- Reset contract: a reset edge cancels the combinational match event. -/
theorem reset_cancels_match_event (s : St) :
    (step resetCycle s).2.«match_event» = 0 := by
  simp [step, resetCycle, reset, out, nets]

/-- Reset contract: a reset edge drops the response valid of the CSR leaf. -/
theorem reset_clears_rsp_valid (s : St) : (step resetCycle s).2.«rsp_valid» = 0 := by
  simp [step, resetCycle, reset, out, nets]

/-- Reset contract: a reset edge leaves the timer stopped (`CTRL` bit 0 clear). -/
theorem reset_stops_timer (s : St) :
    (step resetCycle s).1.«ctrl_value» &&& 1 = 0 := by
  simp [step, resetCycle, reset]

end Fr202Timer
