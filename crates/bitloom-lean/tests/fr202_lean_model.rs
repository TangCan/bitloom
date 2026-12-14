//! FR202 M1 ATDD: FrozenHir → Lean 4 model text.
//!
//! These tests never invoke Lean; the kernel-checked proof gate lives in
//! `scripts/lean-check.sh` (not part of `just test`).
//!
//! Coverage contract:
//!
//! - every `AssignExpr` variant has an emission test **and** a compile-time
//!   exhaustive match, so adding a HIR variant without teaching the generator
//!   is a compile error, not a silent omission;
//! - every `Stmt` kind (`WireDecl`, `RegDecl`, `Process`, `Instance`,
//!   `MemDecl`) reaches the model, with instances flattened and memories kept.

use std::collections::BTreeSet;

use bitloom_builder::ElaborateSession;
use bitloom_hir::{AssignExpr, GroundType, Span, Stmt};
use bitloom_lean::{LEAN_TOOLCHAIN, MODEL_SUBSET, SUPPORTED_EXPRS, emit, emit_source};

fn finish(session: ElaborateSession) -> bitloom_hir::FrozenHir {
    match session.finish() {
        Ok(hir) => hir,
        Err(diags) => panic!("fixture should freeze: {diags}"),
    }
}

/// Build a one-module design with `clk`/`rst` and emit its Lean model.
fn emit_module(name: &str, build: impl FnOnce(&mut ElaborateSession)) -> String {
    let mut session = ElaborateSession::new(name);
    session.begin_module(name, Span::default());
    session.add_input("clk", GroundType::Clock, Span::default());
    session.add_input("rst", GroundType::Reset, Span::default());
    build(&mut session);
    session.end_module();
    let hir = finish(session);
    emit_source(&hir).expect("emit")
}

fn u(width: u32) -> GroundType {
    GroundType::UInt { width }
}

fn s(width: u32) -> GroundType {
    GroundType::SInt { width }
}

/// Compile-time exhaustiveness: a new `AssignExpr` variant breaks this match.
fn expr_kind(expr: &AssignExpr) -> &'static str {
    match expr {
        AssignExpr::Ref(_) => "Ref",
        AssignExpr::Lit(_) => "Lit",
        AssignExpr::Inc(_) => "Inc",
        AssignExpr::Add(_, _) => "Add",
        AssignExpr::Sub(_, _) => "Sub",
        AssignExpr::And(_, _) => "And",
        AssignExpr::Or(_, _) => "Or",
        AssignExpr::Xor(_, _) => "Xor",
        AssignExpr::Shl(_, _) => "Shl",
        AssignExpr::Shr(_, _) => "Shr",
        AssignExpr::Ult { .. } => "Ult",
        AssignExpr::Slt { .. } => "Slt",
        AssignExpr::Sar { .. } => "Sar",
        AssignExpr::Slice { .. } => "Slice",
        AssignExpr::Concat { .. } => "Concat",
        AssignExpr::ZeroExtend { .. } => "ZeroExtend",
        AssignExpr::SignExtend { .. } => "SignExtend",
        AssignExpr::Eq(_, _) => "Eq",
        AssignExpr::Mux { .. } => "Mux",
        AssignExpr::MemRead { .. } => "MemRead",
    }
}

/// Compile-time exhaustiveness for `Stmt`.
fn stmt_kind(stmt: &Stmt) -> &'static str {
    match stmt {
        Stmt::WireDecl { .. } => "WireDecl",
        Stmt::RegDecl { .. } => "RegDecl",
        Stmt::Process(_) => "Process",
        Stmt::Instance(_) => "Instance",
        Stmt::MemDecl { .. } => "MemDecl",
    }
}

#[test]
fn assign_expr_inventory_is_twenty_variants() {
    let variants = vec![
        AssignExpr::Ref("a".into()),
        AssignExpr::Lit(1),
        AssignExpr::Inc("a".into()),
        AssignExpr::Add("a".into(), "a".into()),
        AssignExpr::Sub("a".into(), "a".into()),
        AssignExpr::And("a".into(), "a".into()),
        AssignExpr::Or("a".into(), "a".into()),
        AssignExpr::Xor("a".into(), "a".into()),
        AssignExpr::Shl("a".into(), "a".into()),
        AssignExpr::Shr("a".into(), "a".into()),
        AssignExpr::Ult {
            lhs: "a".into(),
            rhs: "a".into(),
            width: 8,
        },
        AssignExpr::Slt {
            lhs: "a".into(),
            rhs: "a".into(),
            width: 8,
        },
        AssignExpr::Sar {
            value: "a".into(),
            shamt: "a".into(),
            width: 8,
        },
        AssignExpr::Slice {
            src: "a".into(),
            lo: 0,
            width: 4,
        },
        AssignExpr::Concat {
            high: "a".into(),
            low: "a".into(),
            low_width: 8,
        },
        AssignExpr::ZeroExtend {
            src: "a".into(),
            from_width: 8,
            to_width: 16,
        },
        AssignExpr::SignExtend {
            src: "a".into(),
            from_width: 8,
            to_width: 16,
        },
        AssignExpr::Eq("a".into(), "a".into()),
        AssignExpr::Mux {
            sel: "a".into(),
            t: "a".into(),
            f: "a".into(),
        },
        AssignExpr::MemRead {
            mem: "m".into(),
            addr: "a".into(),
        },
    ];
    let kinds: BTreeSet<&str> = variants.iter().map(expr_kind).collect();
    assert_eq!(kinds.len(), 20, "{kinds:?}");
    assert_eq!(SUPPORTED_EXPRS, "all 20 AssignExpr variants");
}

#[test]
fn every_assign_expr_variant_reaches_the_model() {
    // (variant, model snippet, design builder)
    let cases: Vec<(&str, &str, fn(&mut ElaborateSession))> = vec![
        ("Ref", "let net_y : BitVec 8 := i.«a»", |session| {
            session.add_input("a", u(8), Span::default());
            session.add_output("y", u(8), Span::default());
            session.begin_combinational(Span::default());
            session.assign_net("y", "a", Span::default());
            session.end_process();
        }),
        ("Lit", "(200 : BitVec 8)", |session| {
            session.add_output("y", u(8), Span::default());
            session.begin_combinational(Span::default());
            session.assign_lit("y", 200, Span::default());
            session.end_process();
        }),
        ("Inc", "(s.«c» + 1)", |session| {
            session.declare_reg("c", u(8), Span::default());
            session.add_output("y", u(8), Span::default());
            session.begin_combinational(Span::default());
            session.assign_net("y", "c", Span::default());
            session.end_process();
            session.begin_sequential(Span::default());
            session.assign_reg_d_inc("c", Span::default());
            session.end_process();
        }),
        ("Add", "(i.«a» + i.«b»)", |session| {
            session.add_input("a", u(8), Span::default());
            session.add_input("b", u(8), Span::default());
            session.add_output("y", u(8), Span::default());
            session.begin_combinational(Span::default());
            session.assign_add("y", "a", "b", Span::default());
            session.end_process();
        }),
        ("Sub", "(i.«a» - i.«b»)", |session| {
            session.add_input("a", u(8), Span::default());
            session.add_input("b", u(8), Span::default());
            session.add_output("y", u(8), Span::default());
            session.begin_combinational(Span::default());
            session.assign_sub("y", "a", "b", Span::default());
            session.end_process();
        }),
        ("And", "(i.«a» &&& i.«b»)", |session| {
            session.add_input("a", u(8), Span::default());
            session.add_input("b", u(8), Span::default());
            session.add_output("y", u(8), Span::default());
            session.begin_combinational(Span::default());
            session.assign_and("y", "a", "b", Span::default());
            session.end_process();
        }),
        ("Or", "(i.«a» ||| i.«b»)", |session| {
            session.add_input("a", u(8), Span::default());
            session.add_input("b", u(8), Span::default());
            session.add_output("y", u(8), Span::default());
            session.begin_combinational(Span::default());
            session.assign_or("y", "a", "b", Span::default());
            session.end_process();
        }),
        ("Xor", "(i.«a» ^^^ i.«b»)", |session| {
            session.add_input("a", u(8), Span::default());
            session.add_input("b", u(8), Span::default());
            session.add_output("y", u(8), Span::default());
            session.begin_combinational(Span::default());
            session.assign_xor("y", "a", "b", Span::default());
            session.end_process();
        }),
        ("Shl", "<<< (min (i.«b»).toNat 8)", |session| {
            session.add_input("a", u(8), Span::default());
            session.add_input("b", u(8), Span::default());
            session.add_output("y", u(8), Span::default());
            session.begin_combinational(Span::default());
            session.assign_shl("y", "a", "b", Span::default());
            session.end_process();
        }),
        ("Shr", ">>> (min (i.«b»).toNat 8)", |session| {
            session.add_input("a", u(8), Span::default());
            session.add_input("b", u(8), Span::default());
            session.add_output("y", u(8), Span::default());
            session.begin_combinational(Span::default());
            session.assign_shr("y", "a", "b", Span::default());
            session.end_process();
        }),
        ("Ult", "(i.«a» < i.«b»)", |session| {
            session.add_input("a", u(8), Span::default());
            session.add_input("b", u(8), Span::default());
            session.add_output("y", GroundType::Bool, Span::default());
            session.begin_combinational(Span::default());
            session.assign_ult("y", "a", "b", Span::default());
            session.end_process();
        }),
        ("Slt", "(BitVec.slt i.«a» i.«b»)", |session| {
            session.add_input("a", s(8), Span::default());
            session.add_input("b", s(8), Span::default());
            session.add_output("y", GroundType::Bool, Span::default());
            session.begin_combinational(Span::default());
            session.assign_slt("y", "a", "b", Span::default());
            session.end_process();
        }),
        (
            "Sar",
            "(BitVec.sshiftRight i.«a» (min (i.«b»).toNat 8))",
            |session| {
                session.add_input("a", s(8), Span::default());
                session.add_input("b", u(8), Span::default());
                session.add_output("y", s(8), Span::default());
                session.begin_combinational(Span::default());
                session.assign_sar("y", "a", "b", Span::default());
                session.end_process();
            },
        ),
        ("Slice", ">>> 2)", |session| {
            session.add_input("a", u(8), Span::default());
            session.add_output("y", u(4), Span::default());
            session.begin_combinational(Span::default());
            session.assign_slice("y", "a", 2, 4, Span::default());
            session.end_process();
        }),
        ("Concat", "<<< 8) ||| ", |session| {
            session.add_input("hi", u(8), Span::default());
            session.add_input("lo", u(8), Span::default());
            session.add_output("y", u(16), Span::default());
            session.begin_combinational(Span::default());
            session.assign_concat("y", "hi", "lo", Span::default());
            session.end_process();
        }),
        ("ZeroExtend", "(BitVec.setWidth 16 i.«a»)", |session| {
            session.add_input("a", u(8), Span::default());
            session.add_output("y", u(16), Span::default());
            session.begin_combinational(Span::default());
            session.assign_zero_extend("y", "a", 16, Span::default());
            session.end_process();
        }),
        ("SignExtend", "(BitVec.signExtend 16 ", |session| {
            session.add_input("a", s(8), Span::default());
            session.add_output("y", s(16), Span::default());
            session.begin_combinational(Span::default());
            session.assign_sign_extend("y", "a", 16, Span::default());
            session.end_process();
        }),
        ("Eq", "(i.«a» == i.«b»)", |session| {
            session.add_input("a", u(8), Span::default());
            session.add_input("b", u(8), Span::default());
            session.add_output("y", GroundType::Bool, Span::default());
            session.begin_combinational(Span::default());
            session.assign_eq("y", "a", "b", Span::default());
            session.end_process();
        }),
        (
            "Mux",
            "(if (i.«sel» != 0) then i.«a» else i.«b»)",
            |session| {
                session.add_input("sel", u(1), Span::default());
                session.add_input("a", u(8), Span::default());
                session.add_input("b", u(8), Span::default());
                session.add_output("y", u(8), Span::default());
                session.begin_combinational(Span::default());
                session.assign_mux("y", "sel", "a", "b", Span::default());
                session.end_process();
            },
        ),
        (
            "MemRead",
            "(memGet s.«ram» (i.«addr»).toNat)",
            |session| {
                session.declare_mem("ram", 4, 8, Span::default());
                session.add_input("addr", u(2), Span::default());
                session.add_output("y", u(8), Span::default());
                session.begin_combinational(Span::default());
                session.assign_mem_read("y", "ram", "addr", Span::default());
                session.end_process();
            },
        ),
    ];

    let mut variant_names = BTreeSet::new();
    let mut missing = Vec::new();
    for (index, (variant, snippet, build)) in cases.iter().enumerate() {
        variant_names.insert(*variant);
        let src = emit_module(&format!("Case{index}"), *build);
        if !src.contains(snippet) {
            missing.push(format!("{variant}: expected `{snippet}` in\n{src}"));
        }
    }
    assert!(missing.is_empty(), "{}", missing.join("\n\n"));
    assert_eq!(
        variant_names.len(),
        20,
        "each variant needs exactly one case: {variant_names:?}"
    );
}

#[test]
fn every_stmt_kind_reaches_the_model() {
    // WireDecl + RegDecl + Process.
    let leaf = emit_module("Leaf", |session| {
        session.declare_wire("w", u(8), Span::default());
        session.declare_reg("c", u(8), Span::default());
        session.add_input("i", u(8), Span::default());
        session.add_output("o", u(8), Span::default());
        session.begin_combinational(Span::default());
        session.assign_net("w", "i", Span::default());
        session.assign_net("o", "w", Span::default());
        session.end_process();
        session.begin_sequential(Span::default());
        session.assign_reg_d_from("c", "w", Span::default());
        session.end_process();
    });
    assert!(leaf.contains("structure St where"), "{leaf}");
    assert!(leaf.contains("«c» : BitVec 8"), "{leaf}");
    assert!(leaf.contains("«w» : BitVec 8"), "{leaf}");
    assert!(
        leaf.contains("def step (i : In) (s : St) : St × Out :="),
        "{leaf}"
    );

    // MemDecl (async read) + MemWrite + Instance, flattened into one model.
    let mut session = ElaborateSession::new("Composed");
    session.begin_module("Child", Span::default());
    session.add_input("clk", GroundType::Clock, Span::default());
    session.add_input("rst", GroundType::Reset, Span::default());
    session.add_input("i", u(8), Span::default());
    session.add_output("o", u(8), Span::default());
    session.begin_combinational(Span::default());
    session.assign_net("o", "i", Span::default());
    session.end_process();
    session.end_module();
    session.begin_module("Composed", Span::default());
    session.add_input("clk", GroundType::Clock, Span::default());
    session.add_input("rst", GroundType::Reset, Span::default());
    session.add_input("x", u(8), Span::default());
    session.add_output("y", u(8), Span::default());
    session.add_output("q", u(8), Span::default());
    session.declare_wire("w", u(8), Span::default());
    session.declare_mem("ram", 4, 8, Span::default());
    session.declare_reg("addr", u(2), Span::default());
    session.begin_combinational(Span::default());
    session.assign_net("w", "x", Span::default());
    session.end_process();
    session.begin_sequential(Span::default());
    session.assign_reg_d_inc("addr", Span::default());
    session.assign_mem_write("ram", "addr", "w", Span::default());
    session.end_process();
    session.begin_combinational(Span::default());
    session.assign_mem_read("q", "ram", "addr", Span::default());
    session.end_process();
    session.add_instance(
        "u0",
        "Child",
        vec![
            ("clk".into(), "clk".into()),
            ("rst".into(), "rst".into()),
            ("i".into(), "w".into()),
            ("o".into(), "y".into()),
        ],
        vec![],
        Span::default(),
    );
    session.end_module();
    let hir = finish(session);
    let src = emit_source(&hir).expect("emit composed design");

    let kinds: BTreeSet<&str> = hir
        .circuit()
        .modules
        .iter()
        .flat_map(|m| m.body.iter())
        .map(stmt_kind)
        .collect();
    assert_eq!(
        kinds,
        BTreeSet::from(["WireDecl", "RegDecl", "Process", "Instance", "MemDecl"]),
        "every Stmt kind must appear in the fixture design"
    );

    // Instance flattening: child ports become parent-scope aliases.
    assert!(src.contains("let net_u0_i : BitVec 8 := net_w"), "{src}");
    assert!(src.contains("let net_y : BitVec 8 := net_u0_o"), "{src}");
    assert!(src.contains("let net_u0_o : BitVec 8 := net_u0_i"), "{src}");
    // Memory in state, guarded writes and total reads.
    assert!(src.contains("«ram» : Array (BitVec 8)"), "{src}");
    assert!(src.contains("def memGet"), "{src}");
    assert!(src.contains("memSet s.«ram»"), "{src}");
}

#[test]
fn sync_read_memory_gets_a_one_edge_read_stage() {
    let src = emit_module("SyncRead", |session| {
        session.declare_sync_read_mem("lut", 4, 8, Span::default());
        session.add_input("addr", u(2), Span::default());
        session.add_output("q", u(8), Span::default());
        session.declare_reg("q_reg", u(8), Span::default());
        session.begin_combinational(Span::default());
        session.assign_net("q", "q_reg", Span::default());
        session.end_process();
        session.begin_sequential(Span::default());
        session.assign_reg_d_mem_read("q_reg", "lut", "addr", Span::default());
        session.end_process();
    });
    assert!(src.contains("«q_reg__read_stage» : BitVec 8"), "{src}");
    assert!(src.contains("«q_reg__read_stage» := 0"), "{src}");
    assert!(
        src.contains("«q_reg» := s.«q_reg__read_stage»"),
        "registered read must take the stage value: {src}"
    );
}

#[test]
fn memory_init_becomes_the_reset_array_literal() {
    let src = emit_module("InitMem", |session| {
        session.declare_mem_with_init("ram", 2, 4, vec![1, 0xF], Span::default());
        session.add_input("addr", u(1), Span::default());
        session.add_output("y", u(4), Span::default());
        session.begin_combinational(Span::default());
        session.assign_mem_read("y", "ram", "addr", Span::default());
        session.end_process();
    });
    assert!(
        src.contains("(([1, 15] : List (BitVec 4)).toArray)"),
        "{src}"
    );
}

#[test]
fn emission_is_deterministic_and_artifact_named_after_abi() {
    let mut session = ElaborateSession::new("Det");
    session.begin_module("Det", Span::default());
    session.add_input("clk", GroundType::Clock, Span::default());
    session.add_input("rst", GroundType::Reset, Span::default());
    session.add_output("q", u(8), Span::default());
    session.begin_combinational(Span::default());
    session.assign_lit("q", 3, Span::default());
    session.end_process();
    session.end_module();
    let hir = finish(session);
    let first = emit_source(&hir).expect("emit");
    let second = emit_source(&hir).expect("emit");
    assert_eq!(first, second);
    let art = emit(&hir).expect("artifact");
    assert_eq!(art.filelist, vec!["Det.lean".to_string()]);
    assert_eq!(art.files[0].contents, first);
}

#[test]
fn toolchain_and_subset_are_named_in_the_contract() {
    assert_eq!(LEAN_TOOLCHAIN, "leanprover/lean4:v4.35.0");
    assert!(
        MODEL_SUBSET.contains("instances flattened"),
        "{MODEL_SUBSET}"
    );
    assert!(MODEL_SUBSET.contains("no async reset"), "{MODEL_SUBSET}");
}

#[test]
fn async_reset_registers_are_rejected() {
    let mut session = ElaborateSession::new("AsyncDesign");
    session.begin_module("AsyncDesign", Span::default());
    session.add_input("clk", GroundType::Clock, Span::default());
    session.add_input("rst", GroundType::Reset, Span::default());
    session.add_output("q", u(4), Span::default());
    session.declare_reg_ex("q_reg", u(4), true, false, Span::default());
    session.begin_combinational(Span::default());
    session.assign_net("q", "q_reg", Span::default());
    session.end_process();
    session.end_module();
    let hir = finish(session);
    let err = emit_source(&hir).expect_err("async reset is outside FR202");
    assert_eq!(err.code(), "bitloom-lean::E0005");
}

#[test]
fn multi_clock_designs_never_reach_the_model() {
    let mut session = ElaborateSession::new("TwoClocks");
    session.begin_module("TwoClocks", Span::default());
    session.add_input("clk", GroundType::Clock, Span::default());
    session.add_input("clk2", GroundType::Clock, Span::default());
    session.add_input("rst", GroundType::Reset, Span::default());
    session.add_output("q", u(8), Span::default());
    session.begin_combinational(Span::default());
    session.assign_lit("q", 0, Span::default());
    session.end_process();
    session.end_module();
    match session.finish() {
        // Freeze already rejects the second clock domain (`rhdl::E0120`).
        Err(_) => {}
        // If an imported/hand-built HIR ever gets here, the emitter refuses it.
        Ok(hir) => {
            let err = emit_source(&hir).expect_err("multi-clock is outside FR202");
            assert_eq!(err.code(), "bitloom-lean::E0014");
        }
    }
}

#[test]
fn a_combinational_cycle_is_rejected() {
    let mut session = ElaborateSession::new("Cycle");
    session.begin_module("Cycle", Span::default());
    session.add_input("clk", GroundType::Clock, Span::default());
    session.add_input("rst", GroundType::Reset, Span::default());
    session.declare_wire("a", u(8), Span::default());
    session.declare_wire("b", u(8), Span::default());
    session.add_output("y", u(8), Span::default());
    session.begin_combinational(Span::default());
    session.assign_net("a", "b", Span::default());
    session.assign_net("b", "a", Span::default());
    session.assign_net("y", "a", Span::default());
    session.end_process();
    session.end_module();
    let hir = finish(session);
    let err = emit_source(&hir).expect_err("a combinational cycle has no settle order");
    assert_eq!(err.code(), "bitloom-lean::E0012");
}

#[test]
fn abi_names_are_sanitised_for_lean_modules() {
    assert_eq!(bitloom_lean::lean_module_name("LeanCounter"), "LeanCounter");
    assert_eq!(bitloom_lean::lean_module_name("a-b.c"), "a_b_c");
    assert_eq!(bitloom_lean::lean_module_name(""), "Design");
    assert_eq!(bitloom_lean::lean_module_name("8bit"), "Design_8bit");
}
