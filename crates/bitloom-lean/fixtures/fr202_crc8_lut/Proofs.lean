import CrcSpec

/-!
Kernel-checked properties for the FR202 M1 CRC-8 LUT fixture.

Scope: the Lean model only — not the emitted Verilog, not the `bitloom-sim`
interpreter, and not a CRC correctness proof of the polynomial.
-/

set_option maxRecDepth 10000

namespace Fr202Crc8Lut

open BitloomGen.Crc8Lut

/-- Reset contract: a reset edge clears the registered read value. -/
theorem reset_clears_q (s : St) : (step (resetCycleAt 0) s).1.«q» = 0 := by
  simp [step, resetCycleAt]

/-- Reset contract: reset never clears the initialized table. -/
theorem reset_keeps_table (s : St) : (step (resetCycleAt 0) s).1.«lut» = s.«lut» := by
  simp [step, resetCycleAt]

/-- Independent spec: the initialized table maps address 0 to the zero CRC. -/
theorem lut_zero_address : reset.«lut».getD 0 0 = entry0 := by
  simp [entry0]
  decide

/-- Independent spec: the initialized table maps address 1 to `0x07`. -/
theorem lut_one_address : reset.«lut».getD 1 0 = entry1 := by
  simp [entry1]
  decide

/-- Core property: `SyncReadMem` has one edge of read latency, so the registered
value only becomes `lut[addr]` on the edge **after** the address was sampled. -/
theorem read_latency_one (s : St) (h : s.«lut» = reset.«lut») :
    (step (readCycle 1) (step (resetCycleAt 1) s).1).1.«q» = entry1 := by
  simp [step, resetCycleAt, readCycle, memGet, h, reset, entry1]

end Fr202Crc8Lut
