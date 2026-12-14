//! Minimal design fixture for the FR202 M0 Lean 4 model path.
//!
//! Eight-bit free-running up counter with a combinational wrap flag:
//!
//! - `q`   = current `count`;
//! - `ovf` = `count == 255` (true exactly when the next increment wraps to 0).
//!
//! Depends only on `bitloom-prelude` (AD-6). The Lean model emitted from this
//! design is checked in under `crates/bitloom-lean/fixtures/fr202_counter/`.

use bitloom_prelude::{Diagnostics, Elaboratable, ElaborateSession, FrozenHir, GroundType, Span};

/// 8-bit up counter with wrap flag.
pub struct LeanCounter;

impl Elaboratable for LeanCounter {
    fn elaborate() -> Result<FrozenHir, Diagnostics> {
        let mut s = ElaborateSession::new("LeanCounter");
        s.begin_module("LeanCounter", Span::default());
        s.add_input("clk", GroundType::Clock, Span::default());
        s.add_input("rst", GroundType::Reset, Span::default());
        s.add_output("q", GroundType::UInt { width: 8 }, Span::default());
        s.add_output("ovf", GroundType::Bool, Span::default());
        s.declare_wire("max", GroundType::UInt { width: 8 }, Span::default());
        s.declare_reg("count", GroundType::UInt { width: 8 }, Span::default());
        s.begin_combinational(Span::default());
        s.assign_lit("max", 255, Span::default());
        s.assign_net("q", "count", Span::default());
        s.assign_eq("ovf", "count", "max", Span::default());
        s.end_process();
        s.begin_sequential(Span::default());
        s.assign_reg_d_inc("count", Span::default());
        s.end_process();
        s.end_module();
        s.finish()
    }
}

/// Host entry for `cargo bitloom gen-lean --package lean_counter`.
pub fn rhdl_elaborate() -> Result<FrozenHir, Diagnostics> {
    LeanCounter::elaborate()
}

#[cfg(test)]
mod tests {
    use bitloom_prelude::{Elaboratable, PortValues};

    use super::*;

    #[test]
    fn reset_clears_and_counts_up() {
        let hir = LeanCounter::elaborate().expect("elaborate");
        assert_eq!(hir.abi_name, "LeanCounter");
        let mut sim = bitloom_sim::Sim::new(hir);
        let mut inputs = PortValues::default();
        inputs.set("rst", 1);
        sim.set_inputs(inputs.clone());
        sim.tick();
        assert_eq!(sim.ports().get("q"), Some(0));
        assert_eq!(sim.ports().get("ovf"), Some(0));

        inputs.set("rst", 0);
        sim.set_inputs(inputs.clone());
        sim.tick();
        assert_eq!(sim.ports().get("q"), Some(1));
        sim.tick();
        assert_eq!(sim.ports().get("q"), Some(2));
    }

    #[test]
    fn ovf_is_set_at_max() {
        let hir = LeanCounter::elaborate().expect("elaborate");
        let mut sim = bitloom_sim::Sim::new(hir);
        let mut inputs = PortValues::default();
        inputs.set("rst", 1);
        sim.set_inputs(inputs.clone());
        sim.tick();
        inputs.set("rst", 0);
        sim.set_inputs(inputs);
        for _ in 0..255 {
            sim.tick();
        }
        assert_eq!(sim.ports().get("q"), Some(255));
        assert_eq!(sim.ports().get("ovf"), Some(1));
    }
}
