import FifoSpec
import Proofs

/-!
FR202 **M2** — unbounded (inductive) properties for the FIFO fixture.

Two hand-written invariants are combined into `fifoInv`:

* `capInv` — the occupancy counter never exceeds the depth;
* `ptrInv` — the ring distance `wr_ptr - rd_ptr` (modulo the depth) equals the
  occupancy, i.e. the two pointers stay consistent with the fill level.

Precondition: a run starts at `reset` (the hardware contract, `fifoInv_reset`).
`fifoInv_step` is the induction step for **arbitrary** inputs and states
satisfying the invariant, so `fifoInv_all` holds at every horizon `n` for every
input sequence. No cycle bound is assumed.

Axiom discipline: the induction step is discharged by `decide` over the finite
control alphabet (occupancy 3 bit, two enable bits, reset, two pointers) — a
kernel-checked proof with no extra axioms. `bv_decide` is deliberately **not**
used here: in this Lean version it discharges goals through a natively
evaluated certificate and records `_native.bv_decide.ax_*` axioms, which would
pollute the axiom surface of an inductive proof.

Invariant discovery: `sby` / `yosys` / `z3` are not installed in this sandbox,
so the invariant was constructed by hand and is proved here. No `sby` evidence
is claimed.
-/

namespace Fr202SyncFifo

open BitloomGen.SyncFifo

/-- Hand-written invariant: the occupancy counter never exceeds the capacity. -/
abbrev capInv (c : BitVec 3) : Prop :=
  c = 0 ∨ c = 1 ∨ c = 2 ∨ c = 3 ∨ c = 4

/-- Hand-written pointer invariant: the ring distance tracks the occupancy
modulo the depth (`4` entries, two-bit pointers). -/
abbrev ptrInv (c : BitVec 3) (rp wp : BitVec 2) : Prop :=
  (wp - rp).setWidth 3 = c % 4

/-- Combined reachable-state invariant. -/
abbrev fifoInv (s : St) : Prop :=
  capInv s.«count» ∧ ptrInv s.«count» s.«rd_ptr» s.«wr_ptr»

/-- Occupancy and pointers only (memory contents and read data zeroed). -/
def canonState (c : BitVec 3) (rp wp : BitVec 2) : St :=
  { «count» := c, «dout» := 0, «ram» := Array.replicate 4 0, «rd_ptr» := rp, «wr_ptr» := wp }

/-- Control inputs only (write payload zeroed). -/
def canonIn (i : In) : In :=
  { «data_in» := 0, «rd_en» := i.«rd_en», «rst» := i.«rst», «wr_en» := i.«wr_en» }

/-- The occupancy/pointer transition is insensitive to memory contents, read
data and the write payload: those fields never reach the three next-state
projections below. -/
theorem nets_proj_canon (i : In) (s : St) :
    (nets i s).«next_count» =
        (nets (canonIn i) (canonState s.«count» s.«rd_ptr» s.«wr_ptr»)).«next_count» ∧
      (nets i s).«next_rd» =
        (nets (canonIn i) (canonState s.«count» s.«rd_ptr» s.«wr_ptr»)).«next_rd» ∧
      (nets i s).«next_wr» =
        (nets (canonIn i) (canonState s.«count» s.«rd_ptr» s.«wr_ptr»)).«next_wr» := by
  obtain ⟨c, d, ram, rp, wp⟩ := s
  simp only [nets, canonIn, canonState]
  exact ⟨rfl, rfl, rfl⟩

/-- Projection of one edge: occupancy and both pointers are either the reset
values or the corresponding next-state net. -/
theorem step_proj (i : In) (s : St) :
    (step i s).1.«count» = (if i.«rst» then 0 else (nets i s).«next_count») ∧
      (step i s).1.«rd_ptr» = (if i.«rst» then 0 else (nets i s).«next_rd») ∧
      (step i s).1.«wr_ptr» = (if i.«rst» then 0 else (nets i s).«next_wr») := by
  simp only [step]
  refine ⟨?_, ?_, ?_⟩ <;> split <;> rfl

/-- Finite induction step, stated over the closed control alphabet. `decide`
enumerates all 1024 combinations (occupancy × enables × reset × pointers). -/
theorem fifoInv_canon :
    ∀ (c : BitVec 3) (rd : BitVec 1) (rst : Bool) (wr : BitVec 1) (rp wp : BitVec 2),
      fifoInv (canonState c rp wp) →
        (let n := nets ⟨0, rd, rst, wr⟩ (canonState c rp wp)
         capInv (if rst then 0 else n.«next_count») ∧
           ptrInv (if rst then 0 else n.«next_count»)
             (if rst then 0 else n.«next_rd») (if rst then 0 else n.«next_wr»)) := by
  decide

/-- Induction step: one edge from any invariant state stays inside the
invariant, for **every** input combination (reset, push, pop, both, neither). -/
theorem fifoInv_step (i : In) (s : St) (h : fifoInv s) : fifoInv (step i s).1 := by
  obtain ⟨hs1, hs2, hs3⟩ := step_proj i s
  obtain ⟨hn1, hn2, hn3⟩ := nets_proj_canon i s
  show capInv (step i s).1.«count» ∧ ptrInv (step i s).1.«count» (step i s).1.«rd_ptr» (step i s).1.«wr_ptr»
  rw [hs1, hs2, hs3, hn1, hn2, hn3]
  exact fifoInv_canon s.«count» i.«rd_en» i.«rst» i.«wr_en» s.«rd_ptr» s.«wr_ptr» h

/-- Base case: the reset state satisfies the invariant. -/
theorem fifoInv_reset : fifoInv reset := by
  refine ⟨?_, ?_⟩ <;> simp [capInv, ptrInv, reset]

/-- `n` cycles driven by an arbitrary input sequence, starting from reset. -/
def runWith (f : Nat → In) : Nat → St
  | 0 => reset
  | n + 1 => (step (f n) (runWith f n)).1

/-- Unbounded invariant: for every horizon `n` and every input sequence. -/
theorem fifoInv_all (f : Nat → In) (n : Nat) : fifoInv (runWith f n) := by
  induction n with
  | zero => exact fifoInv_reset
  | succ k ih => exact fifoInv_step (f k) (runWith f k) ih

/-- Unbounded corollary in `Nat` form: occupancy ≤ capacity at every horizon. -/
theorem occupancy_bounded (f : Nat → In) (n : Nat) :
    (runWith f n).«count».toNat ≤ capacity := by
  have h := (fifoInv_all f n).1
  rw [capInv] at h
  rcases h with h | h | h | h | h <;> simp [h, capacity]

/-- Unbounded corollary: the ring distance equals the occupancy modulo the depth
at every horizon (pointer/occupancy consistency, not just a range bound). -/
theorem pointers_track_occupancy (f : Nat → In) (n : Nat) :
    ((runWith f n).«wr_ptr» - (runWith f n).«rd_ptr»).setWidth 3 =
      (runWith f n).«count» % 4 :=
  (fifoInv_all f n).2

end Fr202SyncFifo
