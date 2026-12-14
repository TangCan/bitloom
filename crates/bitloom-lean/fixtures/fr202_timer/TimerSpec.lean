import Timer

/-!
Independent specification for the FR202 M1 timer fixture.

Hand-written constants and predicates; this file does **not** reuse the
generated `nets`. `Timer` is a two-module design (`Timer` + its CSR leaf), so
this fixture is the composition-layer one: the generator flattens the child
instance into a single state machine.
-/

namespace Fr202Timer

open BitloomGen.Timer

/-- Hand-written reset value of every state register. -/
def zeroState : St :=
  { «count_value» := 0
    «csr__csr_data» := 0
    «csr__csr_error» := 0
    «csr__csr_pending» := 0
    «csr__csr_value2» := 0
    «csr__csr_value3» := 0
    «ctrl_value» := 0 }

/-- Hand-written reset-cycle stimulus: reset high, no request. -/
def resetCycle : In :=
  { «addr» := 0
    «req_valid» := 0
    «rsp_ready» := 0
    «rst» := true
    «wdata» := 0
    «write» := 0
    «wstrb» := 0 }

/-- Hand-written: CTRL bit 0 is the enable bit of the timer. -/
def enabledSpec (ctrl : BitVec 32) : Prop := ctrl &&& 1 = 1

/-- Hand-written: CTRL bit 1 selects periodic (auto-reload) mode. -/
def periodicSpec (ctrl : BitVec 32) : Prop := ctrl &&& 2 = 2

/-- Hand-written: a CSR address is word aligned (the leaf compares words). -/
def alignedSpec (addr : BitVec 16) : Prop := addr &&& 3 = 0

end Fr202Timer
