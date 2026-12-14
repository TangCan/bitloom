import TimerSpec
import Proofs

/-!
FR202 **M2** — unbounded (inductive) properties for the timer fixture.

Two hand-written input classes drive the unbounded statements:

* `idleCycle` — no CSR request, no reset: the timer is left completely alone;
* `resetCycle` — reset asserted, no request (from `TimerSpec`).

Both invariants are proved by induction on the horizon `n`; no cycle bound is
assumed. Precondition: the run starts at the reset/zero state.

Scope limitation (recorded in `docs/fr202-lean4-model-proof.md`): this fixture
proves the **negative** half of the expiry contract at every horizon (no expiry
while unconfigured, and reset dominance). The **positive** half — the counter
reaching `COMPARE` and firing exactly once, then stopping — needs a CSR driver
model (programming `CTRL`/`COMPARE` through the request channel) and is not
covered here. `sby` / `yosys` / `z3` are not installed in this sandbox, so the
invariants are hand-written; no `sby` evidence is claimed.
-/

set_option maxRecDepth 10000

namespace Fr202Timer

open BitloomGen.Timer

/-- Hand-written idle stimulus: no CSR request, no reset, zero payload. -/
def idleCycle : In :=
  { «addr» := 0
    «req_valid» := 0
    «rsp_ready» := 0
    «rst» := false
    «wdata» := 0
    «write» := 0
    «wstrb» := 0 }

/-- One idle edge keeps the zero state (the CSR write path is inert because
`req_valid = 0`, so `CTRL` stays disabled and the counter does not advance). -/
theorem idle_step_zero : (step idleCycle zeroState).1 = zeroState := by
  simp [step, idleCycle, zeroState, nets]

/-- One idle edge produces no match event. -/
theorem idle_step_no_fire : (step idleCycle zeroState).2.«match_event» = 0 := by
  simp [step, idleCycle, zeroState, out, nets]

/-- One idle edge produces no response (the pending bit never sets). -/
theorem idle_step_no_response : (step idleCycle zeroState).2.«rsp_valid» = 0 := by
  simp [step, idleCycle, zeroState, out, nets]

/-- `n` idle cycles starting from the zero state. -/
def idleRun : Nat → St
  | 0 => zeroState
  | n + 1 => (step idleCycle (idleRun n)).1

/-- Unbounded invariant: an unconfigured timer stays in its zero state forever. -/
theorem idleRun_stays_zero (n : Nat) : idleRun n = zeroState := by
  induction n with
  | zero => rfl
  | succ k ih => rw [idleRun, ih, idle_step_zero]

/-- Unbounded expiry contract (negative half): without programming, the timer
never fires at **any** horizon — there is no spurious expiry. -/
theorem idle_never_fires (n : Nat) : (step idleCycle (idleRun n)).2.«match_event» = 0 := by
  rw [idleRun_stays_zero, idle_step_no_fire]

/-- Unbounded response contract: an unconfigured timer never raises `rsp_valid`. -/
theorem idle_never_responds (n : Nat) : (step idleCycle (idleRun n)).2.«rsp_valid» = 0 := by
  rw [idleRun_stays_zero, idle_step_no_response]

/-- `n` reset cycles starting from the zero state. -/
def resetRun : Nat → St
  | 0 => zeroState
  | n + 1 => (step resetCycle (resetRun n)).1

/-- Unbounded reset dominance: a timer held in reset stays in the zero state at
every horizon (synchronous reset is unconditional). -/
theorem resetRun_stays_zero (n : Nat) : resetRun n = zeroState := by
  induction n with
  | zero => rfl
  | succ k ih =>
    rw [resetRun, ih]
    exact reset_is_zero_state zeroState

/-- Unbounded: a timer held in reset never fires. -/
theorem reset_never_fires (n : Nat) : (step resetCycle (resetRun n)).2.«match_event» = 0 := by
  rw [resetRun_stays_zero]
  exact reset_cancels_match_event zeroState

end Fr202Timer
