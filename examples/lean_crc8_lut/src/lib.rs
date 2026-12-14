//! FR202 M1 fixture: prelude [`Crc8Lut`] — `SyncReadMem` with elaborate-time
//! initialization, so the destination register carries one clock of read
//! latency (the model adds a hidden read-stage field).
//!
//! The Lean model emitted from this design is checked in under
//! `crates/bitloom-lean/fixtures/fr202_crc8_lut/`.

use bitloom_prelude::{Diagnostics, Elaboratable, FrozenHir, ip::Crc8Lut};

/// Host entry for `cargo bitloom gen-lean --package lean_crc8_lut`.
pub fn rhdl_elaborate() -> Result<FrozenHir, Diagnostics> {
    Crc8Lut::elaborate()
}

#[cfg(test)]
mod tests {
    use bitloom_prelude::Elaboratable;

    use super::*;

    #[test]
    fn crc_lut_elaborates_with_an_initialized_memory() {
        let hir = Crc8Lut::elaborate().expect("elaborate");
        assert_eq!(hir.abi_name, "Crc8Lut");
        assert!(
            hir.circuit().modules.iter().any(|m| m.body.iter().any(|s| {
                matches!(
                    s,
                    bitloom_hir::Stmt::MemDecl {
                        init: Some(_),
                        sync_read: true,
                        ..
                    }
                )
            })),
            "Crc8Lut is expected to declare an initialized SyncReadMem"
        );
    }
}
