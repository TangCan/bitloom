import CounterSpec
import Std.Tactic.BVDecide

/-!
Kernel-checked properties for the FR202 M0 counter fixture.

Every theorem below is stated against the hand-written specification in
`CounterSpec.lean` and the generated model in `LeanCounter.lean`. Scope: the
Lean model only — not the emitted Verilog, not the Rust `tick` simulator.
-/

namespace Fr202Counter

open BitloomGen.LeanCounter

/-- Reset contract: a reset cycle clears the register and the wrap flag. -/
theorem reset_clears (s : St) :
    (step ⟨true⟩ s).2.«q» = 0 ∧ (step ⟨true⟩ s).2.«ovf» = false := by
  simp [step, out, nets, reset]

/-- Functional contract: one non-reset cycle increments the register. -/
theorem step_increments (s : St) :
    (step ⟨false⟩ s).1.«count» = s.«count» + 1 := by
  simp [step]

/-- Independent spec: an asserted wrap flag predicts that the *following*
increment lands on zero (the output flag is sampled with the post-edge state). -/
theorem ovf_predicts_wrap (s : St) :
    (step ⟨false⟩ s).2.«ovf» = true →
      wrapSpec (step ⟨false⟩ s).1.«count» := by
  obtain ⟨c⟩ := s
  simp only [step, out, nets, reset, wrapSpec]
  bv_decide

/-- Closed form: after `n` enabled cycles the register equals `n` mod 256. -/
theorem run_matches_spec (n : Nat) :
    (run n).«count» = specCount n := by
  induction n with
  | zero => rfl
  | succ k ih =>
    simp [run, step, specCount, ih]

end Fr202Counter
