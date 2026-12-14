import LeanCounter

/-!
Independent specification for the FR202 M0 counter fixture.

This file is **hand-written** and deliberately does not reuse the generated
model's expressions: it states the contract in closed form (a number is
"maximal" iff incrementing wraps; after `n` enabled cycles the register is
`n mod 256`). The generated model lives in `LeanCounter.lean`.

Trust boundary: statements here are hand-written by a human; only the proofs in
`Proofs.lean` are machine-checked.
-/

namespace Fr202Counter

open BitloomGen.LeanCounter

/-- Hand-written closed form for "incrementing `x` wraps to zero". -/
def wrapSpec (x : BitVec 8) : Prop := x + 1 = 0

/-- Closed form: register value after `n` enabled cycles from reset (mod 256). -/
def specCount : Nat → BitVec 8
  | 0 => 0
  | n + 1 => specCount n + 1

/-- `n` consecutive enabled cycles (reset deasserted) starting from reset. -/
def run : Nat → St
  | 0 => reset
  | n + 1 => (step ⟨false⟩ (run n)).1

end Fr202Counter
