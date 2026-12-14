//! FR202 M1 fixture: prelude [`Timer`] — a two-module hierarchy
//! (`Timer` + its CSR leaf), slices, 32-bit arithmetic and instance connects.
//!
//! The Lean model emitted from this design is checked in under
//! `crates/bitloom-lean/fixtures/fr202_timer/`. It is the composition-layer
//! fixture: the generator flattens the child instance into one state machine.

use bitloom_prelude::{Diagnostics, Elaboratable, FrozenHir, ip::Timer};

/// Host entry for `cargo bitloom gen-lean --package lean_timer`.
pub fn rhdl_elaborate() -> Result<FrozenHir, Diagnostics> {
    Timer::elaborate()
}

#[cfg(test)]
mod tests {
    use bitloom_prelude::Elaboratable;

    use super::*;

    #[test]
    fn timer_elaborates_a_two_module_hierarchy() {
        let hir = Timer::elaborate().expect("elaborate");
        assert_eq!(hir.abi_name, "Timer");
        assert!(
            hir.circuit().modules.len() >= 2,
            "Timer is expected to instantiate its CSR leaf"
        );
        assert!(
            hir.circuit().modules.iter().any(|m| m
                .body
                .iter()
                .any(|s| matches!(s, bitloom_hir::Stmt::Instance(_)))),
            "Timer is expected to instantiate a child module"
        );
    }
}
