import Std.Tactic.BVDecide

/-!
FR202 M4 — width-parametric experiment.

Question: how much of a counter's contract can be stated and proved *once*, for
an arbitrary width `w`, instead of once per width?

This file is a standalone experiment (its own Lake package, not part of the
workspace build, **not** a product gate). It models the mathematical core of the
generated 8-bit counter — `step x = x + 1`, `iter n x` = `n` steps — at
arbitrary width and proves the nine statements listed in
`_agile-output/planning-artifacts/research/technical-fr202-m4-verilog-subset-parametric-width-2026-12-14/research.md`.

Scope: arbitrary-width arithmetic on `BitVec`. **No** RTL semantics, **no**
generated model, **no** claim that the FrozenHir generator is width-parametric
(it is not; it emits one concrete width per elaboration).

`decide` is used only on concrete widths; it is kernel-checked and adds no axiom.
-/

set_option maxRecDepth 10000

namespace BitloomWidthExperiment

/-- The mathematical content of one counter step at width `w`. -/
def step {w : Nat} (x : BitVec w) : BitVec w := x + 1

/-- `n` steps of `step`, i.e. `x + n` with wrap-around at `2^w`. -/
def iter {w : Nat} : Nat → BitVec w → BitVec w
  | 0, x => x
  | n + 1, x => step (iter n x)

/-- `step` is definitionally `+ 1` (the generated model's `count + 1` net). -/
theorem step_def {w : Nat} (x : BitVec w) : step x = x + 1 := rfl

/-- Zero steps do nothing. -/
theorem iter_zero {w : Nat} (x : BitVec w) : iter 0 x = x := rfl

/-- The successor equation: one more step is one more `step`. -/
theorem iter_succ {w : Nat} (n : Nat) (x : BitVec w) : iter (n + 1) x = step (iter n x) := rfl

/--
Closed form at **arbitrary** width: `n` steps add `n` as a `BitVec w`
(`BitVec.ofNat` performs the wrap). The proof needs `BitVec.ofNat_add_ofNat`
to keep `ofNat w k + 1` in the `ofNat` form that the induction hypothesis
produces.
-/
theorem iter_eq_add {w : Nat} (n : Nat) (x : BitVec w) :
    iter n x = x + BitVec.ofNat w n := by
  induction n with
  | zero => simp [iter]
  | succ k ih =>
    rw [iter_succ, ih, step_def, BitVec.add_assoc]
    congr 1
    rw [← BitVec.ofNat_add_ofNat (n := w) k 1]
    simp

/-- Splitting a run: `m + n` steps = `m` steps after `n` steps. -/
theorem iter_add {w : Nat} (m n : Nat) (x : BitVec w) :
    iter (m + n) x = iter m (iter n x) := by
  simp only [iter_eq_add]
  rw [BitVec.add_assoc, BitVec.ofNat_add_ofNat (n := w) n m]
  congr 1
  rw [Nat.add_comm m n]

/--
Wrap-around: incrementing the all-ones value of *any* width gives zero.
`w = 0` is a genuine case: `BitVec 0` is a singleton, so the statement is
trivially true and is closed by `decide`.
-/
theorem step_allOnes (w : Nat) : step (BitVec.allOnes w) = (0 : BitVec w) := by
  cases w with
  | zero => decide
  | succ k =>
    apply BitVec.eq_of_toNat_eq
    simp [step, BitVec.toNat_add, BitVec.toNat_allOnes,
      Nat.sub_add_cancel (Nat.one_le_two_pow)]

/--
Period at arbitrary width: `2^w` steps return to the same value. The proof
modularises the added offset with `Nat.add_mul_mod_self_left`; it needs no
positivity hypothesis because `BitVec.ofNat 0 _` is `0` on both sides.
-/
theorem iter_period {w : Nat} (n k : Nat) (x : BitVec w) :
    iter (n + k * 2 ^ w) x = iter n x := by
  rw [iter_eq_add, iter_eq_add]
  congr 1
  apply BitVec.eq_of_toNat_eq
  rw [BitVec.toNat_ofNat, BitVec.toNat_ofNat, Nat.mul_comm k (2 ^ w), Nat.add_mul_mod_self_left]

/-- Concrete instance: the 8-bit period is 256, checked by kernel evaluation. -/
theorem iter_256_bitvec8 : iter 256 (0 : BitVec 8) = 0 := by decide

/-- Concrete instance: the 4-bit period is 16, checked by kernel evaluation. -/
theorem iter_16_bitvec4 : iter 16 (0 : BitVec 4) = 0 := by decide

end BitloomWidthExperiment
