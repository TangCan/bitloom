//! FR202 M1 fixture: prelude [`SyncFifo`] — single clock, `Mem` async read,
//! memory writes, pointer/count arithmetic.
//!
//! The Lean model emitted from this design is checked in under
//! `crates/bitloom-lean/fixtures/fr202_sync_fifo/`. The RTL is the shipped IP;
//! the fixture is evidence that the FrozenHir → Lean generator covers
//! `MemDecl` / `MemRead` / `MemWrite`, not a new claim about the FIFO.

use bitloom_prelude::{Diagnostics, Elaboratable, FrozenHir, ip::SyncFifo};

/// Host entry for `cargo bitloom gen-lean --package lean_sync_fifo`.
pub fn rhdl_elaborate() -> Result<FrozenHir, Diagnostics> {
    SyncFifo::elaborate()
}

#[cfg(test)]
mod tests {
    use bitloom_prelude::{Elaboratable, PortValues};

    use super::*;

    #[test]
    fn write_then_read_round_trips_through_the_fifo() {
        let hir = SyncFifo::elaborate().expect("elaborate");
        let mut sim = bitloom_sim::Sim::new(hir);
        let mut inputs = PortValues::default();
        inputs.set("rst", 1);
        sim.set_inputs(inputs.clone());
        sim.tick();
        inputs.set("rst", 0);
        inputs.set("wr_en", 1);
        inputs.set("data_in", 0x5a);
        sim.set_inputs(inputs.clone());
        sim.tick();
        inputs.set("wr_en", 0);
        inputs.set("rd_en", 1);
        sim.set_inputs(inputs);
        sim.tick();
        assert_eq!(sim.ports().get("data_out"), Some(0x5a));
    }
}
