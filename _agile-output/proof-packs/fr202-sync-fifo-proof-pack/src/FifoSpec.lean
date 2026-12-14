import SyncFifo

/-!
Independent specification for the FR202 M1 FIFO fixture.

Hand-written closed forms; this file does **not** reuse the generated `nets`.
The fixture pins the depth-4 FIFO contract of `bitloom_prelude::ip::SyncFifo`:
occupancy 0 means empty, occupancy = capacity means full, and a reset edge
clears the datapath registers while the RAM keeps its contents (matching
`bitloom-sim`, which never clears memory on reset).
-/

namespace Fr202SyncFifo

open BitloomGen.SyncFifo

/-- Hand-written capacity of the fixture FIFO (depth 4). -/
def capacity : Nat := 4

/-- Hand-written: "empty" means the occupancy counter is zero. -/
def emptySpec (occupancy : BitVec 3) : Prop := occupancy = 0

/-- Hand-written: "full" means the occupancy counter reached the capacity. -/
def fullSpec (occupancy : BitVec 3) : Prop := occupancy = (4 : BitVec 3)

/-- Hand-written reset-cycle stimulus. -/
def resetCycle : In :=
  { «rst» := true, «wr_en» := 0, «rd_en» := 0, «data_in» := 0 }

/-- Hand-written idle stimulus: no push, no pop, no reset. -/
def idleCycle : In :=
  { «rst» := false, «wr_en» := 0, «rd_en» := 0, «data_in» := 0 }

end Fr202SyncFifo
