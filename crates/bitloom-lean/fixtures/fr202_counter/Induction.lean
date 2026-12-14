import Proofs

/-!
FR202 **M2** — unbounded / inductive properties for the counter fixture.

Preconditions are explicit: every statement quantifies over an arbitrary number
of enabled cycles starting from `reset`. There is no cycle bound and no
`n < 256` side condition; `k` ranges over all `Nat`.

Invariant discovery: `sby` / `yosys` / `z3` are **not installed** in this
sandbox, so the periodicity invariant (`specCount (n + 256) = specCount n`) was
constructed by hand and is proved by induction here. No `sby` evidence is
claimed anywhere.
-/

set_option maxRecDepth 10000

namespace Fr202Counter

open BitloomGen.LeanCounter

/-- Definitional unfolding of the spec at a successor index. -/
theorem specCount_succ (n : Nat) : specCount (n + 1) = specCount n + 1 := rfl

/-- Single-register states are equal when their registers are equal. -/
theorem st_eq_of_count {x y : St} (h : x.«count» = y.«count») : x = y := by
  cases x
  cases y
  simpa using h

/-- Hand-written invariant: 256 enabled cycles are invisible in byte arithmetic. -/
theorem specCount_add_256 (n : Nat) : specCount (n + 256) = specCount n := by
  induction n with
  | zero => decide
  | succ k ih =>
    rw [show k + 1 + 256 = (k + 256) + 1 from by omega]
    rw [specCount_succ, ih, specCount_succ]

/-- Unbounded periodicity of the register state: `run` is 256-periodic. -/
theorem run_periodic (n : Nat) : run (n + 256) = run n := by
  apply st_eq_of_count
  rw [run_matches_spec, run_matches_spec, specCount_add_256]

/-- Closed form at the wrap boundary: after 254 cycles the register is 254. -/
theorem run_254 : run 254 = ⟨(254 : BitVec 8)⟩ := by
  apply st_eq_of_count
  rw [run_matches_spec]
  decide

/-- Unbounded: the wrap flag is asserted at **every** 256-cycle boundary,
for all `k` — the assertion is periodic, not a bounded-run artefact. -/
theorem ovf_at_every_wrap (k : Nat) :
    (step ⟨false⟩ (run (254 + 256 * k))).2.«ovf» = true := by
  have h : run (254 + 256 * k) = run 254 := by
    induction k with
    | zero => simp
    | succ j ih =>
      rw [show 254 + 256 * (j + 1) = 254 + 256 * j + 256 from by omega]
      rw [run_periodic, ih]
  rw [h, run_254]
  simp [step, out, nets]

/-- Unbounded: the wrap flag is **not** asserted on multiples of 256 cycles. -/
theorem ovf_not_at_cycle_multiple (k : Nat) :
    (step ⟨false⟩ (run (256 * k))).2.«ovf» = false := by
  have h : run (256 * k) = reset := by
    induction k with
    | zero => simp [run]
    | succ j ih =>
      rw [show 256 * (j + 1) = 256 * j + 256 from by omega]
      rw [run_periodic, ih]
  rw [h]
  simp [step, out, nets, reset]

/-- Unbounded consequence of the M1 wrap contract: at every wrap boundary the
register is one increment away from zero, for all `k`. -/
theorem wrap_predicts_zero (k : Nat) :
    wrapSpec (step ⟨false⟩ (run (254 + 256 * k))).1.«count» := by
  have h : run (254 + 256 * k) = run 254 := by
    induction k with
    | zero => simp
    | succ j ih =>
      rw [show 254 + 256 * (j + 1) = 254 + 256 * j + 256 from by omega]
      rw [run_periodic, ih]
  rw [h, run_254]
  simp [step, wrapSpec]

end Fr202Counter
