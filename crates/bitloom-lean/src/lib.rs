//! FrozenHir → Lean 4 transition model (FR202 **M0** subset).
//!
//! Emits a per-design Lean 4 module with `St` / `In` / `Out` / `Nets` / `nets` /
//! `out` / `reset` / `step` from a single-module [`FrozenHir`]. The emitted
//! artifact is a **model**, never a proof: proofs are hand-written against an
//! independent specification and checked by the Lean kernel
//! (see `docs/fr202-lean4-model-proof.md`).
//!
//! M0 subset (documented and enforced):
//!
//! - exactly one module (no `Instance`, no hierarchy);
//! - no `MemDecl` (no `Mem` / `SyncReadMem`);
//! - no `async_reset` registers;
//! - no `InOut` / `Analog` ports;
//! - expressions: `Ref`, `Lit`, `Inc`, `Add`, `Sub`, `And`, `Or`, `Xor`, `Eq`,
//!   `Mux`. Everything else (`Ult`, `Slt`, shifts, slices, concat, extends,
//!   `MemRead`) fails with a readable diagnostic instead of emitting a model
//!   whose meaning would have to be guessed.
//!
//! Toolchain pin: [`LEAN_TOOLCHAIN`]. This crate only emits text; it never
//! invokes Lean, and it is not part of the default `just test` gate.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use bitloom_hir::{
    Artifact, AssignExpr, AssignTarget, EmittedFile, FrozenHir, GroundType, Module, PortDirection,
    ProcessKind, Stmt,
};

/// Lean toolchain pinned by the FR202 fixture (`lean-toolchain`).
pub const LEAN_TOOLCHAIN: &str = "leanprover/lean4:v4.35.0";

/// Human-readable statement of the M0 subset, reused by docs and diagnostics.
pub const MODEL_SUBSET: &str =
    "single module; no instances; no memories; no async reset; no InOut/Analog";

/// Expressions accepted by the M0 emitter.
pub const SUPPORTED_EXPRS: &str = "Ref, Lit, Inc, Add, Sub, And, Or, Xor, Eq, Mux";

/// Failure to turn a `FrozenHir` into a Lean model.
#[derive(Debug)]
pub enum LeanGenError {
    /// Construct outside the documented M0 subset.
    Unsupported { code: &'static str, message: String },
    /// Filesystem failure while writing the emitted model.
    Io(io::Error),
}

impl LeanGenError {
    /// Stable diagnostic code (`bitloom-lean::E0001` …).
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unsupported { code, .. } => code,
            Self::Io(_) => "bitloom-lean::E0100",
        }
    }

    fn unsupported(code: &'static str, message: impl Into<String>) -> Self {
        Self::Unsupported {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for LeanGenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported { code, message } => write!(f, "{code}: {message}"),
            Self::Io(e) => write!(f, "bitloom-lean::E0100: {e}"),
        }
    }
}

impl std::error::Error for LeanGenError {}

impl From<io::Error> for LeanGenError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

/// Emit `<Module>.lean` as an [`Artifact`] (parallel to `bitloom_vlog::emit`).
pub fn emit(hir: &FrozenHir) -> Result<Artifact, LeanGenError> {
    let source = emit_source(hir)?;
    let path = format!("{}.lean", lean_module_name(&hir.abi_name));
    Ok(Artifact {
        files: vec![EmittedFile {
            path: path.clone(),
            contents: source,
        }],
        filelist: vec![path],
    })
}

/// Emit the Lean model text without touching the filesystem.
pub fn emit_source(hir: &FrozenHir) -> Result<String, LeanGenError> {
    let design = Design::collect(hir)?;
    render(&design, hir)
}

/// Write the Lean model into `out_dir` and return the written path.
///
/// Project scaffolding (`lakefile.toml`, `lean-toolchain`, proof modules) is
/// deliberately **not** generated: proofs must stay hand-written and independent.
pub fn emit_project(hir: &FrozenHir, out_dir: &Path) -> Result<PathBuf, LeanGenError> {
    let source = emit_source(hir)?;
    fs::create_dir_all(out_dir)?;
    let path = out_dir.join(format!("{}.lean", lean_module_name(&hir.abi_name)));
    fs::write(&path, source)?;
    Ok(path)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ty {
    Bv(u32),
    Bool,
}

impl Ty {
    fn lean(self) -> String {
        match self {
            Self::Bv(width) => format!("BitVec {width}"),
            Self::Bool => "Bool".to_string(),
        }
    }

    fn default_value(self) -> String {
        match self {
            Self::Bv(_) => "0".to_string(),
            Self::Bool => "false".to_string(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NetMode {
    /// Inside `nets`, where each net is a local `let n_<name>`.
    Local,
    /// Outside `nets`, where nets are fields of `n`.
    Record,
}

struct Design<'a> {
    module: &'a Module,
    reset_port: String,
    enable_port: Option<String>,
    inputs: BTreeMap<String, Ty>,
    outputs: BTreeMap<String, Ty>,
    regs: BTreeMap<String, Ty>,
    nets: BTreeMap<String, Ty>,
    /// Combinational drivers for nets (wires).
    comb_nets: BTreeMap<String, &'a AssignExpr>,
    /// Combinational drivers for output ports.
    comb_outputs: BTreeMap<String, &'a AssignExpr>,
    /// Sequential next-state drivers, with the per-register enable flag.
    seq: BTreeMap<String, (&'a AssignExpr, bool)>,
    /// Topological order of driven nets.
    net_order: Vec<String>,
}

impl<'a> Design<'a> {
    fn collect(hir: &'a FrozenHir) -> Result<Self, LeanGenError> {
        let modules = &hir.circuit().modules;
        if modules.is_empty() {
            return Err(LeanGenError::unsupported(
                "bitloom-lean::E0001",
                "circuit has no modules",
            ));
        }
        if modules.len() > 1 {
            return Err(LeanGenError::unsupported(
                "bitloom-lean::E0002",
                format!(
                    "M0 emits a single module; circuit has {} modules (hierarchy is out of subset)",
                    modules.len()
                ),
            ));
        }
        let module = &modules[0];

        let mut inputs = BTreeMap::new();
        let mut outputs = BTreeMap::new();
        let mut reset_port = None;
        for port in &module.ports {
            if matches!(port.ty, GroundType::Analog)
                || matches!(port.direction, PortDirection::InOut)
            {
                return Err(LeanGenError::unsupported(
                    "bitloom-lean::E0003",
                    format!(
                        "port `{}` is InOut/Analog; M0 covers digital single-clock designs only",
                        port.name
                    ),
                ));
            }
            match port.direction {
                PortDirection::Input => match &port.ty {
                    GroundType::Clock => {}
                    GroundType::Reset => {
                        reset_port = Some(port.name.clone());
                        inputs.insert(port.name.clone(), Ty::Bool);
                    }
                    GroundType::Bool => {
                        inputs.insert(port.name.clone(), Ty::Bool);
                    }
                    GroundType::UInt { width } | GroundType::SInt { width } => {
                        inputs.insert(port.name.clone(), Ty::Bv(*width));
                    }
                    GroundType::Analog => unreachable!("rejected above"),
                },
                PortDirection::Output => {
                    let ty = match &port.ty {
                        GroundType::Bool => Ty::Bool,
                        GroundType::UInt { width } | GroundType::SInt { width } => Ty::Bv(*width),
                        other => {
                            return Err(LeanGenError::unsupported(
                                "bitloom-lean::E0003",
                                format!(
                                    "output port `{}` has type {other:?}; M0 covers Bool/UInt/SInt outputs",
                                    port.name
                                ),
                            ));
                        }
                    };
                    outputs.insert(port.name.clone(), ty);
                }
                PortDirection::InOut => unreachable!("rejected above"),
            }
        }
        let reset_port = reset_port.ok_or_else(|| {
            LeanGenError::unsupported(
                "bitloom-lean::E0004",
                "module has no Reset input (freeze should have rejected it already)",
            )
        })?;

        let mut regs = BTreeMap::new();
        let mut nets = BTreeMap::new();
        let mut comb_nets = BTreeMap::new();
        let mut comb_outputs = BTreeMap::new();
        let mut seq = BTreeMap::new();
        let mut needs_enable = false;

        for stmt in &module.body {
            match stmt {
                Stmt::WireDecl { name, ty, .. } => {
                    nets.insert(name.clone(), ground_ty(ty, name)?);
                }
                Stmt::RegDecl {
                    name,
                    ty,
                    async_reset,
                    has_enable,
                    ..
                } => {
                    if *async_reset {
                        return Err(LeanGenError::unsupported(
                            "bitloom-lean::E0005",
                            format!(
                                "register `{name}` uses async reset; M0 models one synchronous edge only"
                            ),
                        ));
                    }
                    regs.insert(name.clone(), ground_ty(ty, name)?);
                    needs_enable |= *has_enable;
                }
                Stmt::MemDecl { name, .. } => {
                    return Err(LeanGenError::unsupported(
                        "bitloom-lean::E0006",
                        format!("memory `{name}`: Mem/SyncReadMem is outside the M0 subset"),
                    ));
                }
                Stmt::Instance(inst) => {
                    return Err(LeanGenError::unsupported(
                        "bitloom-lean::E0002",
                        format!(
                            "instance `{}` of `{}`: hierarchy is outside the M0 subset",
                            inst.name, inst.module
                        ),
                    ));
                }
                Stmt::Process(process) => {
                    for assign in &process.assigns {
                        match (&process.kind, &assign.target) {
                            (ProcessKind::Combinational, AssignTarget::Net(name)) => {
                                if nets.contains_key(name) {
                                    comb_nets.insert(name.clone(), &assign.expr);
                                } else if outputs.contains_key(name) {
                                    comb_outputs.insert(name.clone(), &assign.expr);
                                } else {
                                    return Err(LeanGenError::unsupported(
                                        "bitloom-lean::E0007",
                                        format!(
                                            "combinational target `{name}` is neither a wire nor an output port"
                                        ),
                                    ));
                                }
                            }
                            (ProcessKind::Sequential, AssignTarget::RegD(name)) => {
                                if !regs.contains_key(name) {
                                    return Err(LeanGenError::unsupported(
                                        "bitloom-lean::E0007",
                                        format!(
                                            "sequential target `{name}` is not a declared register"
                                        ),
                                    ));
                                }
                                let has_enable = module.body.iter().any(|s| {
                                    matches!(
                                        s,
                                        Stmt::RegDecl { name: n, has_enable: true, .. } if n == name
                                    )
                                });
                                seq.insert(name.clone(), (&assign.expr, has_enable));
                            }
                            (ProcessKind::Combinational, AssignTarget::RegD(name)) => {
                                return Err(LeanGenError::unsupported(
                                    "bitloom-lean::E0008",
                                    format!(
                                        "combinational process assigns `{name}.d`; M0 requires RegD in a sequential process"
                                    ),
                                ));
                            }
                            (ProcessKind::Sequential, AssignTarget::Net(name)) => {
                                return Err(LeanGenError::unsupported(
                                    "bitloom-lean::E0008",
                                    format!(
                                        "sequential process drives net `{name}`; M0 requires registers"
                                    ),
                                ));
                            }
                            (_, AssignTarget::MemWrite { mem, .. }) => {
                                return Err(LeanGenError::unsupported(
                                    "bitloom-lean::E0006",
                                    format!("memory write to `{mem}` is outside the M0 subset"),
                                ));
                            }
                        }
                    }
                }
            }
        }

        let enable_port = if needs_enable {
            let name = inputs
                .keys()
                .find(|n| n.as_str() == "en")
                .cloned()
                .ok_or_else(|| {
                    LeanGenError::unsupported(
                        "bitloom-lean::E0009",
                        "a register declares `has_enable` but the module has no `en` input port",
                    )
                })?;
            Some(name)
        } else {
            None
        };

        let net_order = topo_order(&comb_nets)?;

        Ok(Self {
            module,
            reset_port,
            enable_port,
            inputs,
            outputs,
            regs,
            nets,
            comb_nets,
            comb_outputs,
            seq,
            net_order,
        })
    }

    fn resolve(&self, name: &str, mode: NetMode) -> Option<(String, Ty)> {
        if let Some(ty) = self.regs.get(name) {
            return Some((format!("s.{}", q(name)), *ty));
        }
        if let Some(ty) = self.inputs.get(name) {
            return Some((format!("i.{}", q(name)), *ty));
        }
        if let Some(ty) = self.nets.get(name) {
            let access = match mode {
                NetMode::Local => net_local(name),
                NetMode::Record => format!("n.{}", q(name)),
            };
            return Some((access, *ty));
        }
        None
    }

    fn operand(&self, name: &str, mode: NetMode) -> Result<(String, Ty), LeanGenError> {
        self.resolve(name, mode).ok_or_else(|| {
            LeanGenError::unsupported(
                "bitloom-lean::E0010",
                format!("reference `{name}` is not a register, input, or combinational net"),
            )
        })
    }

    fn same_width(&self, name: &str, target: Ty, mode: NetMode) -> Result<String, LeanGenError> {
        let (text, ty) = self.operand(name, mode)?;
        match (ty, target) {
            (Ty::Bv(a), Ty::Bv(b)) if a == b => Ok(text),
            _ => Err(LeanGenError::unsupported(
                "bitloom-lean::E0011",
                format!(
                    "operand `{name}` has type {} but target is {}; M0 requires matching widths",
                    ty.lean(),
                    target.lean()
                ),
            )),
        }
    }

    fn expr(&self, expr: &AssignExpr, target: Ty, mode: NetMode) -> Result<String, LeanGenError> {
        match expr {
            AssignExpr::Ref(name) => {
                let (text, ty) = self.operand(name, mode)?;
                if ty == target {
                    Ok(text)
                } else {
                    Err(LeanGenError::unsupported(
                        "bitloom-lean::E0011",
                        format!(
                            "`{name}` has type {} but target is {}",
                            ty.lean(),
                            target.lean()
                        ),
                    ))
                }
            }
            AssignExpr::Lit(value) => Ok(match target {
                Ty::Bool => {
                    if *value == 0 {
                        "false".to_string()
                    } else {
                        "true".to_string()
                    }
                }
                Ty::Bv(width) => format!("({value} : BitVec {width})"),
            }),
            AssignExpr::Inc(name) => Ok(format!("({} + 1)", self.same_width(name, target, mode)?)),
            AssignExpr::Add(a, b) => Ok(format!(
                "({} + {})",
                self.same_width(a, target, mode)?,
                self.same_width(b, target, mode)?
            )),
            AssignExpr::Sub(a, b) => Ok(format!(
                "({} - {})",
                self.same_width(a, target, mode)?,
                self.same_width(b, target, mode)?
            )),
            AssignExpr::And(a, b) => Ok(format!(
                "({} &&& {})",
                self.same_width(a, target, mode)?,
                self.same_width(b, target, mode)?
            )),
            AssignExpr::Or(a, b) => Ok(format!(
                "({} ||| {})",
                self.same_width(a, target, mode)?,
                self.same_width(b, target, mode)?
            )),
            AssignExpr::Xor(a, b) => Ok(format!(
                "({} ^^^ {})",
                self.same_width(a, target, mode)?,
                self.same_width(b, target, mode)?
            )),
            AssignExpr::Eq(a, b) => {
                let (lhs, lty) = self.operand(a, mode)?;
                let (rhs, rty) = self.operand(b, mode)?;
                if lty != rty {
                    return Err(LeanGenError::unsupported(
                        "bitloom-lean::E0011",
                        format!("`{a} == {b}` compares {} with {}", lty.lean(), rty.lean()),
                    ));
                }
                Ok(match target {
                    Ty::Bool => format!("({lhs} == {rhs})"),
                    Ty::Bv(width) => {
                        format!("(if {lhs} == {rhs} then (1 : BitVec {width}) else 0)")
                    }
                })
            }
            AssignExpr::Mux { sel, t, f } => {
                let (sel_text, sel_ty) = self.operand(sel, mode)?;
                let (t_text, t_ty) = self.operand(t, mode)?;
                let (f_text, f_ty) = self.operand(f, mode)?;
                if t_ty != target || f_ty != target {
                    return Err(LeanGenError::unsupported(
                        "bitloom-lean::E0011",
                        format!(
                            "mux arms are {} / {} but target is {}",
                            t_ty.lean(),
                            f_ty.lean(),
                            target.lean()
                        ),
                    ));
                }
                Ok(match sel_ty {
                    Ty::Bool => format!("(if {sel_text} then {t_text} else {f_text})"),
                    Ty::Bv(_) => format!("(if {sel_text} != 0 then {t_text} else {f_text})"),
                })
            }
            other => Err(LeanGenError::unsupported(
                "bitloom-lean::E0013",
                format!("expression {other:?} is outside the M0 subset ({SUPPORTED_EXPRS})"),
            )),
        }
    }
}

fn ground_ty(ty: &GroundType, name: &str) -> Result<Ty, LeanGenError> {
    match ty {
        GroundType::Bool => Ok(Ty::Bool),
        GroundType::UInt { width } | GroundType::SInt { width } => Ok(Ty::Bv(*width)),
        GroundType::Clock | GroundType::Reset => Ok(Ty::Bool),
        GroundType::Analog => Err(LeanGenError::unsupported(
            "bitloom-lean::E0003",
            format!("signal `{name}` is Analog; M0 covers digital designs only"),
        )),
    }
}

fn topo_order(comb_nets: &BTreeMap<String, &AssignExpr>) -> Result<Vec<String>, LeanGenError> {
    let mut deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (name, expr) in comb_nets {
        let mut refs = BTreeSet::new();
        collect_refs(expr, &mut refs);
        let only_nets: BTreeSet<String> = refs
            .into_iter()
            .filter(|r| comb_nets.contains_key(r))
            .collect();
        deps.insert(name.clone(), only_nets);
    }
    let mut order = Vec::new();
    let mut done: BTreeSet<String> = BTreeSet::new();
    loop {
        let ready: Vec<String> = deps
            .iter()
            .filter(|(name, d)| !done.contains(*name) && d.iter().all(|x| done.contains(x)))
            .map(|(name, _)| name.clone())
            .collect();
        if ready.is_empty() {
            break;
        }
        for name in ready {
            done.insert(name.clone());
            order.push(name);
        }
    }
    if order.len() != deps.len() {
        let cycle: Vec<&String> = deps.keys().filter(|k| !done.contains(*k)).collect();
        return Err(LeanGenError::unsupported(
            "bitloom-lean::E0012",
            format!(
                "combinational cycle among nets {cycle:?}; M0 refuses to emit a non-settleable model"
            ),
        ));
    }
    Ok(order)
}

fn collect_refs(expr: &AssignExpr, out: &mut BTreeSet<String>) {
    match expr {
        AssignExpr::Ref(n) | AssignExpr::Inc(n) => {
            out.insert(n.clone());
        }
        AssignExpr::Add(a, b)
        | AssignExpr::Sub(a, b)
        | AssignExpr::And(a, b)
        | AssignExpr::Or(a, b)
        | AssignExpr::Xor(a, b)
        | AssignExpr::Eq(a, b) => {
            out.insert(a.clone());
            out.insert(b.clone());
        }
        AssignExpr::Ult { lhs, rhs, .. } | AssignExpr::Slt { lhs, rhs, .. } => {
            out.insert(lhs.clone());
            out.insert(rhs.clone());
        }
        AssignExpr::Sar { value, shamt, .. } => {
            out.insert(value.clone());
            out.insert(shamt.clone());
        }
        AssignExpr::Slice { src, .. }
        | AssignExpr::ZeroExtend { src, .. }
        | AssignExpr::SignExtend { src, .. } => {
            out.insert(src.clone());
        }
        AssignExpr::Concat { high, low, .. } => {
            out.insert(high.clone());
            out.insert(low.clone());
        }
        AssignExpr::Shl(a, b) | AssignExpr::Shr(a, b) => {
            out.insert(a.clone());
            out.insert(b.clone());
        }
        AssignExpr::Mux { sel, t, f } => {
            out.insert(sel.clone());
            out.insert(t.clone());
            out.insert(f.clone());
        }
        AssignExpr::MemRead { mem, addr } => {
            out.insert(mem.clone());
            out.insert(addr.clone());
        }
        AssignExpr::Lit(_) => {}
    }
}

fn q(name: &str) -> String {
    format!("«{name}»")
}

/// Plain (non-quoted) identifier for a net's local `let` binding.
///
/// Lean quoted identifiers cannot be spliced into the middle of a name, so the
/// local binding uses a prefixed, sanitised form while record fields keep the
/// original spelling via [`q`].
fn net_local(name: &str) -> String {
    let mut out = String::from("net_");
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        } else {
            out.push('_');
        }
    }
    out
}

/// Lean module/namespace component for an ABI name (`[A-Za-z0-9_]`, non-empty).
pub fn lean_module_name(abi: &str) -> String {
    let mut out: String = abi
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() {
        out.push_str("Design");
    }
    if out.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        out.insert_str(0, "Design_");
    }
    out
}

fn emit_struct(out: &mut String, name: &str, fields: &BTreeMap<String, Ty>, doc: &str) {
    if fields.is_empty() {
        out.push_str(&format!(
            "/-- {doc} (no fields). -/\nabbrev {name} := Unit\n\n"
        ));
        return;
    }
    out.push_str(&format!("/-- {doc} -/\nstructure {name} where\n"));
    for (field, ty) in fields {
        out.push_str(&format!("  {} : {}\n", q(field), ty.lean()));
    }
    out.push_str("  deriving Repr, DecidableEq\n\n");
}

fn render(design: &Design<'_>, hir: &FrozenHir) -> Result<String, LeanGenError> {
    let module_name = lean_module_name(&hir.abi_name);
    let mut s = String::new();
    s.push_str(&format!(
        "/-!\nGenerated by Bitloom (`cargo bitloom gen-lean`) from FrozenHir — do not edit.\n\n\
         Circuit: `{}` (abi_name `{}`).\nM0 subset: {}.\n\n\
         This file is a **model**, not a proof and not the emitted RTL.\n\
         Independent specifications and kernel-checked theorems live in hand-written\n\
         files; see `docs/fr202-lean4-model-proof.md`.\n-/\n\n",
        design.module.name, hir.abi_name, MODEL_SUBSET
    ));
    s.push_str(&format!("namespace BitloomGen.{module_name}\n\n"));

    emit_struct(
        &mut s,
        "St",
        &design.regs,
        "Register state observed before a rising clock edge.",
    );
    emit_struct(
        &mut s,
        "In",
        &design.inputs,
        "Non-clock input ports sampled at the edge.",
    );
    emit_struct(
        &mut s,
        "Out",
        &design.outputs,
        "Output ports after the edge settles.",
    );
    emit_struct(
        &mut s,
        "Nets",
        &design.nets,
        "Combinational nets recomputed after the edge.",
    );

    // reset
    s.push_str("/-- Synchronous active-high reset state. -/\ndef reset : St :=\n");
    if design.regs.is_empty() {
        s.push_str("  ()\n\n");
    } else {
        let fields: Vec<String> = design
            .regs
            .iter()
            .map(|(name, ty)| format!("{} := {}", q(name), ty.default_value()))
            .collect();
        s.push_str(&format!("  {{ {} }}\n\n", fields.join(", ")));
    }

    // nets
    if !design.nets.is_empty() {
        let nets_uses_i = design.comb_nets.values().any(|e| {
            let mut refs = BTreeSet::new();
            collect_refs(e, &mut refs);
            refs.iter().any(|r| design.inputs.contains_key(r))
        });
        let nets_uses_s = design.comb_nets.values().any(|e| {
            let mut refs = BTreeSet::new();
            collect_refs(e, &mut refs);
            refs.iter().any(|r| design.regs.contains_key(r))
        });
        s.push_str("/-- Combinational nets for one cycle (topologically ordered). -/\n");
        s.push_str(&format!(
            "def nets ({} : In) ({} : St) : Nets :=\n",
            if nets_uses_i { "i" } else { "_i" },
            if nets_uses_s { "s" } else { "_s" }
        ));
        for name in design.nets.keys() {
            if design.comb_nets.contains_key(name) {
                continue;
            }
            let ty = design.nets[name];
            s.push_str(&format!(
                "  let {} : {} := {}\n",
                net_local(name),
                ty.lean(),
                ty.default_value()
            ));
        }
        for name in &design.net_order {
            let ty = design.nets[name];
            let text = design.expr(design.comb_nets[name], ty, NetMode::Local)?;
            s.push_str(&format!(
                "  let {} : {} := {}\n",
                net_local(name),
                ty.lean(),
                text
            ));
        }
        let fields: Vec<String> = design
            .nets
            .keys()
            .map(|name| format!("{} := {}", q(name), net_local(name)))
            .collect();
        s.push_str(&format!("  {{ {} }}\n\n", fields.join(", ")));
    }

    // out
    let out_needs_nets = design.comb_outputs.values().any(|e| {
        let mut refs = BTreeSet::new();
        collect_refs(e, &mut refs);
        refs.iter().any(|r| design.nets.contains_key(r))
    });
    let out_uses_i = design.comb_outputs.values().any(|e| {
        let mut refs = BTreeSet::new();
        collect_refs(e, &mut refs);
        refs.iter().any(|r| design.inputs.contains_key(r))
    });
    let out_uses_s = design.comb_outputs.values().any(|e| {
        let mut refs = BTreeSet::new();
        collect_refs(e, &mut refs);
        refs.iter().any(|r| design.regs.contains_key(r))
    });
    if design.outputs.is_empty() {
        s.push_str("/-- Outputs (none declared). -/\ndef out (_i : In) (_s : St) : Out := ()\n\n");
    } else {
        s.push_str("/-- Outputs after the edge settles (combinational logic over `s`). -/\n");
        let i_name = if out_uses_i || out_needs_nets {
            "i"
        } else {
            "_i"
        };
        let s_name = if out_uses_s || out_needs_nets {
            "s"
        } else {
            "_s"
        };
        s.push_str(&format!(
            "def out ({i_name} : In) ({s_name} : St) : Out :=\n"
        ));
        if out_needs_nets {
            s.push_str("  let n := nets i s\n");
        }
        let mut fields = Vec::new();
        for (name, ty) in &design.outputs {
            let text = match design.comb_outputs.get(name) {
                Some(expr) => design.expr(expr, *ty, NetMode::Record)?,
                None => ty.default_value(),
            };
            fields.push(format!("{} := {}", q(name), text));
        }
        s.push_str(&format!("  {{ {} }}\n\n", fields.join(", ")));
    }

    // step
    let seq_needs_nets = design.seq.values().any(|(e, _)| {
        let mut refs = BTreeSet::new();
        collect_refs(e, &mut refs);
        refs.iter().any(|r| design.nets.contains_key(r))
    });
    s.push_str("/-- One rising clock edge: next state and settled outputs. -/\n");
    s.push_str("def step (i : In) (s : St) : St × Out :=\n");
    if seq_needs_nets {
        s.push_str("  let n := nets i s\n");
    }
    s.push_str("  let s' : St :=\n");
    s.push_str(&format!(
        "    if i.{} then reset else\n",
        q(&design.reset_port)
    ));
    if design.regs.is_empty() {
        s.push_str("      s\n");
    } else {
        let mut fields = Vec::new();
        for (name, ty) in &design.regs {
            let text = match design.seq.get(name) {
                Some((expr, has_enable)) => {
                    let next = design.expr(expr, *ty, NetMode::Record)?;
                    if *has_enable {
                        let enable = design.enable_port.as_deref().unwrap_or("en");
                        format!("if i.{} then {} else s.{}", q(enable), next, q(name))
                    } else {
                        next
                    }
                }
                None => format!("s.{}", q(name)),
            };
            fields.push(format!("{} := {}", q(name), text));
        }
        s.push_str(&format!("      {{ {} }}\n", fields.join(", ")));
    }
    s.push_str("  (s', out i s')\n\n");
    s.push_str(&format!("end BitloomGen.{module_name}\n"));
    Ok(s)
}
