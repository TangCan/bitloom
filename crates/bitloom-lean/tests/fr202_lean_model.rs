//! FR202 M0 ATDD: FrozenHir → Lean 4 model text.
//!
//! These tests never invoke Lean; the kernel-checked proof gate lives in
//! `scripts/lean-check.sh` (not part of `just test`).

use bitloom_builder::ElaborateSession;
use bitloom_hir::{FrozenHir, GroundType, Span};
use bitloom_lean::{LEAN_TOOLCHAIN, MODEL_SUBSET, emit, emit_source, lean_module_name};

fn counter_hir() -> FrozenHir {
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
    s.finish().expect("counter HIR")
}

#[test]
fn emits_state_step_and_ports() {
    let src = emit_source(&counter_hir()).expect("emit");
    assert!(src.contains("namespace BitloomGen.LeanCounter"), "{src}");
    assert!(src.contains("structure St where"), "{src}");
    assert!(src.contains("«count» : BitVec 8"), "{src}");
    assert!(src.contains("«rst» : Bool"), "{src}");
    assert!(src.contains("«q» : BitVec 8"), "{src}");
    assert!(src.contains("«ovf» : Bool"), "{src}");
    assert!(src.contains("def reset : St :="), "{src}");
    assert!(
        src.contains("def nets (") && src.contains(": Nets :="),
        "{src}"
    );
    assert!(src.contains("def out ("), "{src}");
    assert!(
        src.contains("def step (i : In) (s : St) : St × Out :="),
        "{src}"
    );
    assert!(src.contains("if i.«rst» then reset else"), "{src}");
    assert!(src.contains("(s.«count» + 1)"), "{src}");
    assert!(src.contains("(s.«count» == n.«max»)"), "{src}");
    assert!(src.contains("(255 : BitVec 8)"), "{src}");
    assert!(src.contains(MODEL_SUBSET), "{src}");
}

#[test]
fn emission_is_deterministic_and_artifact_named_after_abi() {
    let hir = counter_hir();
    let first = emit_source(&hir).expect("emit");
    let second = emit_source(&hir).expect("emit");
    assert_eq!(first, second);
    let art = emit(&hir).expect("artifact");
    assert_eq!(art.filelist, vec!["LeanCounter.lean".to_string()]);
    assert_eq!(art.files[0].contents, first);
}

#[test]
fn toolchain_pin_is_named_in_the_contract() {
    assert_eq!(LEAN_TOOLCHAIN, "leanprover/lean4:v4.35.0");
}

#[test]
fn memories_are_rejected_with_a_readable_code() {
    let mut s = ElaborateSession::new("MemDesign");
    s.begin_module("MemDesign", Span::default());
    s.add_input("clk", GroundType::Clock, Span::default());
    s.add_input("rst", GroundType::Reset, Span::default());
    s.declare_sync_read_mem("mem", 4, 8, Span::default());
    s.end_module();
    let hir = match s.finish() {
        Ok(hir) => hir,
        Err(diags) => panic!("fixture should freeze: {diags}"),
    };
    let err = emit_source(&hir).expect_err("memories are outside M0");
    assert_eq!(err.code(), "bitloom-lean::E0006");
    assert!(err.to_string().contains("mem"), "{err}");
}

#[test]
fn async_reset_registers_are_rejected() {
    let mut s = ElaborateSession::new("AsyncDesign");
    s.begin_module("AsyncDesign", Span::default());
    s.add_input("clk", GroundType::Clock, Span::default());
    s.add_input("rst", GroundType::Reset, Span::default());
    s.add_output("q", GroundType::UInt { width: 4 }, Span::default());
    s.declare_reg_ex(
        "q_reg",
        GroundType::UInt { width: 4 },
        true,
        false,
        Span::default(),
    );
    s.begin_combinational(Span::default());
    s.assign_net("q", "q_reg", Span::default());
    s.end_process();
    s.end_module();
    let hir = match s.finish() {
        Ok(hir) => hir,
        Err(diags) => panic!("fixture should freeze: {diags}"),
    };
    let err = emit_source(&hir).expect_err("async reset is outside M0");
    assert_eq!(err.code(), "bitloom-lean::E0005");
}

#[test]
fn unsupported_expressions_are_rejected_not_guessed() {
    let mut s = ElaborateSession::new("ShiftDesign");
    s.begin_module("ShiftDesign", Span::default());
    s.add_input("clk", GroundType::Clock, Span::default());
    s.add_input("rst", GroundType::Reset, Span::default());
    s.add_input("a", GroundType::UInt { width: 8 }, Span::default());
    s.add_output("y", GroundType::UInt { width: 8 }, Span::default());
    s.declare_wire("sh", GroundType::UInt { width: 8 }, Span::default());
    s.begin_combinational(Span::default());
    s.assign_shl("sh", "a", "a", Span::default());
    s.assign_net("y", "sh", Span::default());
    s.end_process();
    s.end_module();
    let hir = match s.finish() {
        Ok(hir) => hir,
        Err(diags) => panic!("fixture should freeze: {diags}"),
    };
    let err = emit_source(&hir).expect_err("Shl is outside M0");
    assert_eq!(err.code(), "bitloom-lean::E0013");
}

#[test]
fn abi_names_are_sanitised_for_lean_modules() {
    assert_eq!(lean_module_name("LeanCounter"), "LeanCounter");
    assert_eq!(lean_module_name("a-b.c"), "a_b_c");
    assert_eq!(lean_module_name(""), "Design");
    assert_eq!(lean_module_name("8bit"), "Design_8bit");
}
