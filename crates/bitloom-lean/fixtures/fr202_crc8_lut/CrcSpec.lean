import Crc8Lut

/-!
Independent specification for the FR202 M1 CRC-8 LUT fixture.

Hand-written constants; this file does **not** reuse the generated `nets`. The
design is `bitloom_prelude::ip::Crc8Lut` (CRC-8/ATM, polynomial `0x07`) with an
initialized `SyncReadMem`, so the fixture pins two things: the table contents
(`lut[0] = 0`, `lut[1] = 7`) and the one-edge read latency of `SyncReadMem`.
-/

namespace Fr202Crc8Lut

open BitloomGen.Crc8Lut

/-- Hand-written: the table has 256 entries (8-bit address). -/
def depth : Nat := 256

/-- Hand-written: CRC-8/ATM applied to the zero byte is zero. -/
def entry0 : BitVec 8 := 0

/-- Hand-written: CRC-8/ATM applied to byte `1` is `7` (polynomial `0x07`). -/
def entry1 : BitVec 8 := 7

/-- Hand-written reset-cycle stimulus (address `addr` sampled while reset is high). -/
def resetCycleAt (addr : BitVec 8) : In := { «rst» := true, «addr» := addr }

/-- Hand-written read stimulus for address `addr` (no reset). -/
def readCycle (addr : BitVec 8) : In := { «rst» := false, «addr» := addr }

end Fr202Crc8Lut
