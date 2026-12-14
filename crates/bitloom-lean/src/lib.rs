//! FrozenHir → Lean 4 transition model (FR202 **M1** subset).
//!
//! Emits a per-design Lean 4 module with `St` / `In` / `Out` / `Nets` / `nets` /
//! `out` / `reset` / `step` from a [`FrozenHir`]. The emitted artifact is a
//! **model**, never a proof: proofs are hand-written against an independent
//! specification and checked by the Lean kernel
//! (see `docs/fr202-lean4-model-proof.md`).
//!
//! Coverage (M1):
//!
//! - **all 20 [`AssignExpr`] variants** — the emitter match is exhaustive, so a
//!   new HIR variant breaks compilation instead of being silently skipped;
//! - **all 5 [`Stmt`] kinds** — `WireDecl`, `RegDecl`, `Process`
//!   (combinational + sequential), `MemDecl` and `Instance`. Instances are
//!   **flattened at model level** (each instance gets a `u0_` style name
//!   prefix), mirroring RTL elaboration; hierarchy is a model-structure
//!   question, not a semantic gap;
//! - memories: `MemDecl` becomes an `Array` field of `St`; `Mem` (async read)
//!   reads the pre-edge array, `SyncReadMem` adds one hidden read-stage field
//!   so the destination register sees the value sampled one edge earlier
//!   (`bitloom-sim`, `tick_sequential`); writes are ordered, guarded,
//!   read-before-write, and skipped while reset is asserted; `init` becomes the
//!   array literal of `reset`.
//!
//! Documented boundaries (enforced with a readable diagnostic, never guessed):
//!
//! - one clock and one synchronous active-high reset, traced through the
//!   instance connection chain; a second clock/reset domain fails `E0014`
//!   (CDC is out of scope);
//! - no `async_reset` registers (`E0005`);
//! - no `InOut` / `Analog` ports (`E0003`);
//! - `BitVec w` is exact while `bitloom-sim` works in `u64` and masks; the two
//!   agree for `w <= 64` and are **not** claimed equivalent above that.
//!
//! Toolchain pin: [`LEAN_TOOLCHAIN`]. This crate only emits text; it never
//! invokes Lean, and it is not part of the default `just test` gate.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use bitloom_hir::{
    Artifact, AssignExpr, AssignTarget, Circuit, EmittedFile, FrozenHir, GroundType, PortDirection,
    ProcessKind, Stmt,
};

/// Lean toolchain pinned by the FR202 fixtures (`lean-toolchain`).
pub const LEAN_TOOLCHAIN: &str = "leanprover/lean4:v4.35.0";

/// Human-readable statement of the M1 subset, reused by docs and diagnostics.
pub const MODEL_SUBSET: &str = "one clock + synchronous reset; instances flattened; \
memories with optional init (SyncReadMem = one-edge read stage); no async reset; no InOut/Analog";

/// Expressions accepted by the M1 emitter (all of them).
pub const SUPPORTED_EXPRS: &str = "all 20 AssignExpr variants";

/// Failure to turn a `FrozenHir` into a Lean model.
#[derive(Debug)]
pub enum LeanGenError {
    /// Construct outside the documented M1 subset.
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

    /// Bit width used when this type takes part in a `BitVec` operation.
    fn width(self) -> u64 {
        match self {
            Self::Bv(width) => u64::from(width),
            Self::Bool => 1,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NetMode {
    /// Inside `nets`, where each net is a local `let net_<name>`.
    Local,
    /// Outside `nets`, where nets are fields of `n`.
    Record,
}

#[derive(Clone, Debug)]
struct Mem {
    width: u32,
    addr_width: u32,
    sync_read: bool,
    init: Option<Vec<u64>>,
}

#[derive(Clone, Debug)]
struct StageRead {
    mem: String,
    addr: String,
}

#[derive(Clone, Debug)]
struct MemWrite {
    mem: String,
    addr: String,
    we: Option<String>,
    data: AssignExpr,
}

struct Design {
    top_module: String,
    reset_port: String,
    enable_port: Option<String>,
    inputs: BTreeMap<String, Ty>,
    outputs: BTreeMap<String, Ty>,
    regs: BTreeMap<String, Ty>,
    nets: BTreeMap<String, Ty>,
    /// Local `let` name for each net inside `nets`.
    locals: BTreeMap<String, String>,
    mems: BTreeMap<String, Mem>,
    /// Destination register → hidden read-stage field (`SyncReadMem` only).
    stage_of: BTreeMap<String, String>,
    stages: BTreeMap<String, StageRead>,
    comb: BTreeMap<String, AssignExpr>,
    seq: BTreeMap<String, AssignExpr>,
    mem_writes: Vec<MemWrite>,
    /// Topological order of driven nets.
    net_order: Vec<String>,
}

/// One synchronous clock/reset domain, traced through instance connections.
struct ClockCtx {
    clock_port: String,
    reset_port: String,
    clock_nets: BTreeSet<String>,
    reset_nets: BTreeSet<String>,
}

impl Design {
    fn collect(hir: &FrozenHir) -> Result<Self, LeanGenError> {
        let circuit = hir.circuit();
        if circuit.modules.is_empty() {
            return Err(LeanGenError::unsupported(
                "bitloom-lean::E0001",
                "circuit has no modules",
            ));
        }
        let top_idx = top_module(circuit)?;
        let top = &circuit.modules[top_idx];

        let mut design = Self {
            top_module: top.name.clone(),
            reset_port: String::new(),
            enable_port: None,
            inputs: BTreeMap::new(),
            outputs: BTreeMap::new(),
            regs: BTreeMap::new(),
            nets: BTreeMap::new(),
            locals: BTreeMap::new(),
            mems: BTreeMap::new(),
            stage_of: BTreeMap::new(),
            stages: BTreeMap::new(),
            comb: BTreeMap::new(),
            seq: BTreeMap::new(),
            mem_writes: Vec::new(),
            net_order: Vec::new(),
        };

        let mut clock_port = None;
        for port in &top.ports {
            if matches!(port.ty, GroundType::Analog)
                || matches!(port.direction, PortDirection::InOut)
            {
                return Err(LeanGenError::unsupported(
                    "bitloom-lean::E0003",
                    format!(
                        "port `{}` is InOut/Analog; FR202 covers digital single-clock designs only",
                        port.name
                    ),
                ));
            }
            match port.direction {
                PortDirection::Input => match &port.ty {
                    GroundType::Clock => {
                        if clock_port.replace(port.name.clone()).is_some() {
                            return Err(LeanGenError::unsupported(
                                "bitloom-lean::E0014",
                                format!(
                                    "module `{}` declares more than one Clock input; multi-clock designs are outside FR202",
                                    top.name
                                ),
                            ));
                        }
                    }
                    GroundType::Reset => {
                        design.reset_port = port.name.clone();
                        design.inputs.insert(port.name.clone(), Ty::Bool);
                    }
                    GroundType::Bool => {
                        design.inputs.insert(port.name.clone(), Ty::Bool);
                    }
                    GroundType::UInt { width } | GroundType::SInt { width } => {
                        design.inputs.insert(port.name.clone(), Ty::Bv(*width));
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
                                    "output port `{}` has type {other:?}; FR202 covers Bool/UInt/SInt outputs",
                                    port.name
                                ),
                            ));
                        }
                    };
                    design.outputs.insert(port.name.clone(), ty);
                    // Output ports are readable inside the module, so they are
                    // also nets; `out` then just republishes them.
                    design.nets.insert(port.name.clone(), ty);
                }
                PortDirection::InOut => unreachable!("rejected above"),
            }
        }
        if design.reset_port.is_empty() {
            return Err(LeanGenError::unsupported(
                "bitloom-lean::E0004",
                format!(
                    "module `{}` has no Reset input (freeze should have rejected it already)",
                    top.name
                ),
            ));
        }
        let clock_port = clock_port.ok_or_else(|| {
            LeanGenError::unsupported(
                "bitloom-lean::E0004",
                format!(
                    "module `{}` has no Clock input (freeze should have rejected it already)",
                    top.name
                ),
            )
        })?;

        let mut ctx = ClockCtx {
            clock_port,
            reset_port: design.reset_port.clone(),
            clock_nets: BTreeSet::new(),
            reset_nets: BTreeSet::new(),
        };
        walk(circuit, top_idx, "", &mut design, &mut ctx)?;

        let needs_enable = circuit.modules.iter().any(|m| {
            m.body.iter().any(|s| {
                matches!(
                    s,
                    Stmt::RegDecl {
                        has_enable: true,
                        ..
                    }
                )
            })
        });
        if needs_enable {
            let name = design
                .inputs
                .keys()
                .find(|n| n.as_str() == "en")
                .cloned()
                .ok_or_else(|| {
                    LeanGenError::unsupported(
                        "bitloom-lean::E0009",
                        "a register declares `has_enable` but the module has no `en` input port",
                    )
                })?;
            design.enable_port = Some(name);
        }

        let net_names: Vec<String> = design.nets.keys().cloned().collect();
        let locals = net_locals(&net_names);
        design.locals = net_names.into_iter().zip(locals).collect();
        design.net_order = topo_order(&design.comb, &design.nets)?;
        Ok(design)
    }

    fn add_net(&mut self, key: String, ty: Ty) -> Result<(), LeanGenError> {
        if self.nets.contains_key(&key)
            || self.regs.contains_key(&key)
            || self.mems.contains_key(&key)
        {
            return Err(LeanGenError::unsupported(
                "bitloom-lean::E0015",
                format!("flattened net name `{key}` collides with another flattened signal"),
            ));
        }
        self.nets.insert(key, ty);
        Ok(())
    }

    fn add_reg(&mut self, key: String, ty: Ty) -> Result<(), LeanGenError> {
        if self.nets.contains_key(&key)
            || self.regs.contains_key(&key)
            || self.mems.contains_key(&key)
        {
            return Err(LeanGenError::unsupported(
                "bitloom-lean::E0015",
                format!("flattened register name `{key}` collides with another flattened signal"),
            ));
        }
        self.regs.insert(key, ty);
        Ok(())
    }

    fn add_mem(
        &mut self,
        key: String,
        depth: u32,
        width: u32,
        sync_read: bool,
        init: Option<Vec<u64>>,
    ) -> Result<(), LeanGenError> {
        if depth == 0 || width == 0 {
            return Err(LeanGenError::unsupported(
                "bitloom-lean::E0015",
                format!("memory `{key}` has depth/width 0; freeze should have rejected it"),
            ));
        }
        if self.nets.contains_key(&key)
            || self.regs.contains_key(&key)
            || self.mems.contains_key(&key)
        {
            return Err(LeanGenError::unsupported(
                "bitloom-lean::E0015",
                format!("flattened memory name `{key}` collides with another flattened signal"),
            ));
        }
        let addr_width = ceil_log2(u64::from(depth));
        if addr_width > 32 {
            return Err(LeanGenError::unsupported(
                "bitloom-lean::E0015",
                format!(
                    "memory `{key}` needs a {addr_width}-bit address; FR202 models at most 32 address bits"
                ),
            ));
        }
        if let Some(values) = &init {
            if (1u64 << addr_width) > 65_536 {
                return Err(LeanGenError::unsupported(
                    "bitloom-lean::E0015",
                    format!(
                        "memory `{key}` has {} initialized words; FR202 enumerates at most 65536",
                        values.len()
                    ),
                ));
            }
            if values.len() != depth as usize {
                return Err(LeanGenError::unsupported(
                    "bitloom-lean::E0015",
                    format!(
                        "memory `{key}` init has {} words but depth is {depth}",
                        values.len()
                    ),
                ));
            }
        }
        self.mems.insert(
            key,
            Mem {
                width,
                addr_width: u32::try_from(addr_width).unwrap_or(32),
                sync_read,
                init,
            },
        );
        Ok(())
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
                NetMode::Local => self
                    .locals
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| format!("net_{name}")),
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
                format!(
                    "reference `{name}` is not a register, input, combinational net, or memory"
                ),
            )
        })
    }

    /// Insert the `BitVec` coercion needed to view `text : from` as `to`.
    fn coerce(&self, text: String, from: Ty, to: Ty) -> String {
        match (from, to) {
            (Ty::Bool, Ty::Bool) => text,
            (Ty::Bv(a), Ty::Bv(b)) if a == b => text,
            (Ty::Bool, Ty::Bv(width)) => format!("(if {text} then (1 : BitVec {width}) else 0)"),
            (Ty::Bv(_), Ty::Bool) => format!("({text} != 0)"),
            (Ty::Bv(_), Ty::Bv(width)) => format!("(BitVec.setWidth {width} {text})"),
        }
    }

    fn binary(
        &self,
        a: &str,
        b: &str,
        target: Ty,
        mode: NetMode,
        symbol: &str,
    ) -> Result<String, LeanGenError> {
        let (a_text, a_ty) = self.operand(a, mode)?;
        let (b_text, b_ty) = self.operand(b, mode)?;
        let width = a_ty.width().max(b_ty.width()).max(target.width());
        let width = u32::try_from(width).map_err(|_| width_overflow(a, b))?;
        let a_text = self.coerce(a_text, a_ty, Ty::Bv(width));
        let b_text = self.coerce(b_text, b_ty, Ty::Bv(width));
        Ok(self.coerce(
            format!("({a_text} {symbol} {b_text})"),
            Ty::Bv(width),
            target,
        ))
    }

    fn shift(
        &self,
        a: &str,
        b: &str,
        target: Ty,
        mode: NetMode,
        symbol: &str,
    ) -> Result<String, LeanGenError> {
        let (a_text, a_ty) = self.operand(a, mode)?;
        let width = a_ty.width().max(target.width());
        let width = u32::try_from(width).map_err(|_| width_overflow(a, b))?;
        let a_text = self.coerce(a_text, a_ty, Ty::Bv(width));
        let amount = self.shift_amount(b, mode, width)?;
        Ok(self.coerce(
            format!("({a_text} {symbol} {amount})"),
            Ty::Bv(width),
            target,
        ))
    }

    /// `Nat`-valued shift amount, clamped to the operand width (large shifts are
    /// zero/sign fill in both `bitloom-sim` and `BitVec`).
    fn shift_amount(&self, name: &str, mode: NetMode, width: u32) -> Result<String, LeanGenError> {
        let (text, ty) = self.operand(name, mode)?;
        Ok(match ty {
            Ty::Bool => format!("(min (if {text} then 1 else 0) {width})"),
            Ty::Bv(_) => format!("(min ({text}).toNat {width})"),
        })
    }

    /// `Nat` memory index; out-of-range reads yield zero and writes are dropped.
    fn index_nat(&self, name: &str, mode: NetMode) -> Result<String, LeanGenError> {
        let (text, ty) = self.operand(name, mode)?;
        Ok(match ty {
            Ty::Bool => format!("(if {text} then 1 else 0)"),
            Ty::Bv(_) => format!("({text}).toNat"),
        })
    }

    /// All 20 [`AssignExpr`] variants. The match is deliberately exhaustive (no
    /// wildcard): a new HIR variant is a compile error, never a silent omission.
    fn expr(&self, expr: &AssignExpr, target: Ty, mode: NetMode) -> Result<String, LeanGenError> {
        match expr {
            AssignExpr::Ref(name) => {
                let (text, ty) = self.operand(name, mode)?;
                Ok(self.coerce(text, ty, target))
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
            AssignExpr::Inc(name) => {
                let (text, ty) = self.operand(name, mode)?;
                let width = ty.width().max(target.width());
                let width = u32::try_from(width).map_err(|_| width_overflow(name, "1"))?;
                let text = self.coerce(text, ty, Ty::Bv(width));
                Ok(self.coerce(format!("({text} + 1)"), Ty::Bv(width), target))
            }
            AssignExpr::Add(a, b) => self.binary(a, b, target, mode, "+"),
            AssignExpr::Sub(a, b) => self.binary(a, b, target, mode, "-"),
            AssignExpr::And(a, b) => self.binary(a, b, target, mode, "&&&"),
            AssignExpr::Or(a, b) => self.binary(a, b, target, mode, "|||"),
            AssignExpr::Xor(a, b) => self.binary(a, b, target, mode, "^^^"),
            AssignExpr::Shl(a, b) => self.shift(a, b, target, mode, "<<<"),
            AssignExpr::Shr(a, b) => self.shift(a, b, target, mode, ">>>"),
            AssignExpr::Ult { lhs, rhs, width } => {
                self.compare(lhs, rhs, *width, target, mode, false)
            }
            AssignExpr::Slt { lhs, rhs, width } => {
                self.compare(lhs, rhs, *width, target, mode, true)
            }
            AssignExpr::Sar {
                value,
                shamt,
                width,
            } => {
                if *width == 0 {
                    return Err(LeanGenError::unsupported(
                        "bitloom-lean::E0011",
                        "Sar with width 0 has no Lean model",
                    ));
                }
                let (text, ty) = self.operand(value, mode)?;
                let text = self.coerce(text, ty, Ty::Bv(*width));
                let amount = self.shift_amount(shamt, mode, *width)?;
                Ok(self.coerce(
                    format!("(BitVec.sshiftRight {text} {amount})"),
                    Ty::Bv(*width),
                    target,
                ))
            }
            AssignExpr::Slice { src, lo, width } => {
                let (text, ty) = self.operand(src, mode)?;
                let extract = lo.checked_add(*width).ok_or_else(|| {
                    LeanGenError::unsupported(
                        "bitloom-lean::E0011",
                        format!("Slice on `{src}` overflows: lo={lo} width={width}"),
                    )
                })?;
                if extract == 0 {
                    return Err(LeanGenError::unsupported(
                        "bitloom-lean::E0011",
                        format!("Slice on `{src}` extracts zero bits"),
                    ));
                }
                let text = self.coerce(text, ty, Ty::Bv(extract));
                Ok(self.coerce(format!("({text} >>> {lo})"), Ty::Bv(extract), target))
            }
            AssignExpr::Concat {
                high,
                low,
                low_width,
            } => {
                let (high_text, high_ty) = self.operand(high, mode)?;
                let (low_text, low_ty) = self.operand(low, mode)?;
                let width = high_ty
                    .width()
                    .checked_add(u64::from(*low_width))
                    .filter(|w| *w > 0)
                    .ok_or_else(|| {
                        LeanGenError::unsupported(
                            "bitloom-lean::E0011",
                            format!("Concat of `{high}`/`{low}` has no representable width"),
                        )
                    })?;
                let width = u32::try_from(width).map_err(|_| width_overflow(high, low))?;
                let high_text = self.coerce(high_text, high_ty, Ty::Bv(width));
                let low_text = self.coerce(low_text, low_ty, Ty::Bv(width));
                Ok(self.coerce(
                    format!("(({high_text} <<< {low_width}) ||| {low_text})"),
                    Ty::Bv(width),
                    target,
                ))
            }
            AssignExpr::ZeroExtend { src, to_width, .. } => {
                if *to_width == 0 {
                    return Err(LeanGenError::unsupported(
                        "bitloom-lean::E0011",
                        format!("ZeroExtend of `{src}` to width 0 has no Lean model"),
                    ));
                }
                let (text, ty) = self.operand(src, mode)?;
                let text = self.coerce(text, ty, Ty::Bv(*to_width));
                Ok(self.coerce(text, Ty::Bv(*to_width), target))
            }
            AssignExpr::SignExtend {
                src,
                from_width,
                to_width,
            } => {
                if *from_width == 0 || *to_width == 0 {
                    return Err(LeanGenError::unsupported(
                        "bitloom-lean::E0011",
                        format!("SignExtend of `{src}` with a zero width has no Lean model"),
                    ));
                }
                let (text, ty) = self.operand(src, mode)?;
                let text = self.coerce(text, ty, Ty::Bv(*from_width));
                Ok(self.coerce(
                    format!("(BitVec.signExtend {to_width} {text})"),
                    Ty::Bv(*to_width),
                    target,
                ))
            }
            AssignExpr::Eq(a, b) => {
                let (a_text, a_ty) = self.operand(a, mode)?;
                let (b_text, b_ty) = self.operand(b, mode)?;
                let width = a_ty.width().max(b_ty.width());
                let width = u32::try_from(width).map_err(|_| width_overflow(a, b))?;
                let a_text = self.coerce(a_text, a_ty, Ty::Bv(width));
                let b_text = self.coerce(b_text, b_ty, Ty::Bv(width));
                Ok(self.coerce(format!("({a_text} == {b_text})"), Ty::Bool, target))
            }
            AssignExpr::Mux { sel, t, f } => {
                let (sel_text, sel_ty) = self.operand(sel, mode)?;
                let (t_text, t_ty) = self.operand(t, mode)?;
                let (f_text, f_ty) = self.operand(f, mode)?;
                let t_text = self.coerce(t_text, t_ty, target);
                let f_text = self.coerce(f_text, f_ty, target);
                let condition = match sel_ty {
                    Ty::Bool => sel_text,
                    Ty::Bv(_) => format!("({sel_text} != 0)"),
                };
                Ok(format!("(if {condition} then {t_text} else {f_text})"))
            }
            AssignExpr::MemRead { mem, addr } => {
                let spec = self.mems.get(mem).ok_or_else(|| {
                    LeanGenError::unsupported(
                        "bitloom-lean::E0010",
                        format!("memory read of `{mem}` but no such MemDecl is in the design"),
                    )
                })?;
                let index = self.index_nat(addr, mode)?;
                Ok(self.coerce(
                    format!("(memGet s.{} {index})", q(mem)),
                    Ty::Bv(spec.width),
                    target,
                ))
            }
        }
    }

    fn compare(
        &self,
        lhs: &str,
        rhs: &str,
        width: u32,
        target: Ty,
        mode: NetMode,
        signed: bool,
    ) -> Result<String, LeanGenError> {
        if width == 0 {
            return Err(LeanGenError::unsupported(
                "bitloom-lean::E0011",
                format!("comparison of `{lhs}`/`{rhs}` with width 0 has no Lean model"),
            ));
        }
        let (lhs_text, lhs_ty) = self.operand(lhs, mode)?;
        let (rhs_text, rhs_ty) = self.operand(rhs, mode)?;
        let lhs_text = self.coerce(lhs_text, lhs_ty, Ty::Bv(width));
        let rhs_text = self.coerce(rhs_text, rhs_ty, Ty::Bv(width));
        let text = if signed {
            format!("(BitVec.slt {lhs_text} {rhs_text})")
        } else {
            format!("({lhs_text} < {rhs_text})")
        };
        Ok(self.coerce(text, Ty::Bool, target))
    }

    fn uses_input<'a>(&self, exprs: impl Iterator<Item = &'a AssignExpr>) -> bool {
        exprs.into_iter().any(|e| {
            let mut refs = BTreeSet::new();
            collect_refs(e, &mut refs);
            refs.iter().any(|r| self.inputs.contains_key(r))
        })
    }

    fn uses_state<'a>(&self, exprs: impl Iterator<Item = &'a AssignExpr>) -> bool {
        exprs.into_iter().any(|e| {
            let mut refs = BTreeSet::new();
            collect_refs(e, &mut refs);
            refs.iter()
                .any(|r| self.regs.contains_key(r) || self.mems.contains_key(r))
        })
    }

    fn uses_nets<'a>(&self, exprs: impl Iterator<Item = &'a AssignExpr>) -> bool {
        exprs.into_iter().any(|e| {
            let mut refs = BTreeSet::new();
            collect_refs(e, &mut refs);
            refs.iter().any(|r| self.nets.contains_key(r))
        })
    }

    fn stage_expr(&self, stage: &StageRead) -> Result<String, LeanGenError> {
        let index = self.index_nat(&stage.addr, NetMode::Record)?;
        Ok(format!("(memGet s.{} {index})", q(&stage.mem)))
    }

    fn mem_write_chain(&self, mem: &str, mem_ty: &Mem) -> Result<String, LeanGenError> {
        let writes: Vec<&MemWrite> = self.mem_writes.iter().filter(|w| w.mem == mem).collect();
        if writes.is_empty() {
            return Ok(format!("s.{}", q(mem)));
        }
        let mut chain = String::new();
        let mut current = format!("s.{}", q(mem));
        for (i, write) in writes.iter().enumerate() {
            let index = self.index_nat(&write.addr, NetMode::Record)?;
            let data = self.expr(&write.data, Ty::Bv(mem_ty.width), NetMode::Record)?;
            let next = format!("memSet {current} {index} {data}");
            let next = match &write.we {
                Some(we) => {
                    let (we_text, we_ty) = self.operand(we, NetMode::Record)?;
                    let condition = match we_ty {
                        Ty::Bool => we_text,
                        Ty::Bv(_) => format!("({we_text} != 0)"),
                    };
                    format!("if {condition} then {next} else {current}")
                }
                None => next,
            };
            chain.push_str(&format!("let m{i} := {next}; "));
            current = format!("m{i}");
        }
        Ok(format!("({chain}{current})"))
    }
}

fn width_overflow(a: &str, b: &str) -> LeanGenError {
    LeanGenError::unsupported(
        "bitloom-lean::E0011",
        format!("width of `{a}`/`{b}` does not fit in u32"),
    )
}

fn top_module(circuit: &Circuit) -> Result<usize, LeanGenError> {
    if let Some(index) = circuit.modules.iter().position(|m| m.name == circuit.name) {
        return Ok(index);
    }
    let instantiated: BTreeSet<&str> = circuit
        .modules
        .iter()
        .flat_map(|m| m.body.iter())
        .filter_map(|s| match s {
            Stmt::Instance(inst) => Some(inst.module.as_str()),
            _ => None,
        })
        .collect();
    let roots: Vec<usize> = circuit
        .modules
        .iter()
        .enumerate()
        .filter(|(_, m)| !instantiated.contains(m.name.as_str()))
        .map(|(i, _)| i)
        .collect();
    match roots.as_slice() {
        [only] => Ok(*only),
        _ => Err(LeanGenError::unsupported(
            "bitloom-lean::E0002",
            format!(
                "circuit has no module named `{}` and {} candidate roots; FR202 needs one top",
                circuit.name,
                roots.len()
            ),
        )),
    }
}

fn walk(
    circuit: &Circuit,
    index: usize,
    prefix: &str,
    design: &mut Design,
    ctx: &mut ClockCtx,
) -> Result<(), LeanGenError> {
    let module = &circuit.modules[index];

    // 1. Declarations.
    for stmt in &module.body {
        match stmt {
            Stmt::WireDecl { name, ty, .. } => {
                design.add_net(flat(prefix, name), ground_ty(ty, name)?)?;
            }
            Stmt::RegDecl {
                name,
                ty,
                async_reset,
                ..
            } => {
                if *async_reset {
                    return Err(LeanGenError::unsupported(
                        "bitloom-lean::E0005",
                        format!(
                            "register `{}` uses async reset; FR202 models one synchronous edge only",
                            flat(prefix, name)
                        ),
                    ));
                }
                design.add_reg(flat(prefix, name), ground_ty(ty, name)?)?;
            }
            Stmt::MemDecl {
                name,
                depth,
                width,
                sync_read,
                init,
                ..
            } => {
                design.add_mem(flat(prefix, name), *depth, *width, *sync_read, init.clone())?;
            }
            Stmt::Process(_) | Stmt::Instance(_) => {}
        }
    }

    // 2. Processes.
    for stmt in &module.body {
        let Stmt::Process(process) = stmt else {
            continue;
        };
        for assign in &process.assigns {
            let expr = rewrite_expr(&assign.expr, prefix);
            match (&process.kind, &assign.target) {
                (ProcessKind::Combinational, AssignTarget::Net(name)) => {
                    let key = flat(prefix, name);
                    let known = design.nets.contains_key(&key)
                        || (prefix.is_empty() && design.outputs.contains_key(&key));
                    if !known {
                        return Err(LeanGenError::unsupported(
                            "bitloom-lean::E0007",
                            format!(
                                "combinational target `{key}` is neither a wire nor a top-level output port"
                            ),
                        ));
                    }
                    design.comb.insert(key, expr);
                }
                (ProcessKind::Sequential, AssignTarget::RegD(name)) => {
                    let key = flat(prefix, name);
                    if !design.regs.contains_key(&key) {
                        return Err(LeanGenError::unsupported(
                            "bitloom-lean::E0007",
                            format!("sequential target `{key}` is not a declared register"),
                        ));
                    }
                    if let AssignExpr::MemRead { mem, addr } = &expr {
                        let sync_read =
                            design.mems.get(mem).map(|m| m.sync_read).ok_or_else(|| {
                                LeanGenError::unsupported(
                                    "bitloom-lean::E0010",
                                    format!(
                                        "memory read of `{mem}` but no such MemDecl is in the design"
                                    ),
                                )
                            })?;
                        if sync_read {
                            let stage = format!("{key}__read_stage");
                            design.stages.insert(
                                stage.clone(),
                                StageRead {
                                    mem: mem.clone(),
                                    addr: addr.clone(),
                                },
                            );
                            design.stage_of.insert(key.clone(), stage);
                        }
                    }
                    design.seq.insert(key, expr);
                }
                (ProcessKind::Combinational, AssignTarget::RegD(name)) => {
                    return Err(LeanGenError::unsupported(
                        "bitloom-lean::E0008",
                        format!(
                            "combinational process assigns `{}.d`; FR202 requires RegD in a sequential process",
                            flat(prefix, name)
                        ),
                    ));
                }
                (ProcessKind::Sequential, AssignTarget::Net(name)) => {
                    return Err(LeanGenError::unsupported(
                        "bitloom-lean::E0008",
                        format!(
                            "sequential process drives net `{}`; FR202 requires registers",
                            flat(prefix, name)
                        ),
                    ));
                }
                (_, AssignTarget::MemWrite { mem, addr, we }) => {
                    let mem_key = flat(prefix, mem);
                    if !design.mems.contains_key(&mem_key) {
                        return Err(LeanGenError::unsupported(
                            "bitloom-lean::E0007",
                            format!("memory write to undeclared memory `{mem_key}`"),
                        ));
                    }
                    design.mem_writes.push(MemWrite {
                        mem: mem_key,
                        addr: flat(prefix, addr),
                        we: we.as_ref().map(|w| flat(prefix, w)),
                        data: expr,
                    });
                }
            }
        }
    }

    // 3. Instances (flattened into the same state machine).
    for stmt in &module.body {
        let Stmt::Instance(inst) = stmt else {
            continue;
        };
        let child_index = circuit
            .modules
            .iter()
            .position(|m| m.name == inst.module)
            .ok_or_else(|| {
                LeanGenError::unsupported(
                    "bitloom-lean::E0002",
                    format!(
                        "instance `{}` refers to unknown module `{}`",
                        inst.name, inst.module
                    ),
                )
            })?;
        let child = &circuit.modules[child_index];
        // `inst.params` is deliberately not modelled: HIR modules are already the
        // elaborated per-configuration bodies (as in `bitloom-vlog`, which emits
        // no `#(.P(...))` overrides either), so flattening the child body is the
        // faithful interpretation. Recorded as a known gap in FR202 §11.
        let child_prefix = format!("{prefix}{}_", inst.name);
        for connect in &inst.connects {
            let Some(port) = child.ports.iter().find(|p| p.name == connect.child_port) else {
                continue;
            };
            let child_key = flat(&child_prefix, &port.name);
            let parent_key = flat(prefix, &connect.parent_net);
            match port.direction {
                PortDirection::Input => {
                    if matches!(port.ty, GroundType::Clock) {
                        if connect.dangling {
                            continue;
                        }
                        if !is_root_clock(&parent_key, ctx) {
                            return Err(LeanGenError::unsupported(
                                "bitloom-lean::E0014",
                                format!(
                                    "instance `{}.{}` clock is driven by `{parent_key}`, not the single root clock `{}`; multi-clock/CDC is outside FR202",
                                    inst.name, port.name, ctx.clock_port
                                ),
                            ));
                        }
                        ctx.clock_nets.insert(child_key);
                        continue;
                    }
                    if matches!(port.ty, GroundType::Reset) {
                        if connect.dangling {
                            continue;
                        }
                        if !is_root_reset(&parent_key, ctx) {
                            return Err(LeanGenError::unsupported(
                                "bitloom-lean::E0014",
                                format!(
                                    "instance `{}.{}` reset is driven by `{parent_key}`, not the single root reset `{}`; multi-reset domains are outside FR202",
                                    inst.name, port.name, ctx.reset_port
                                ),
                            ));
                        }
                        ctx.reset_nets.insert(child_key.clone());
                    }
                    let ty = ground_ty(&port.ty, &port.name)?;
                    design.add_net(child_key.clone(), ty)?;
                    if !connect.dangling {
                        design.comb.insert(child_key, AssignExpr::Ref(parent_key));
                    }
                }
                PortDirection::Output => {
                    let ty = ground_ty(&port.ty, &port.name)?;
                    design.add_net(child_key.clone(), ty)?;
                    if connect.dangling {
                        continue;
                    }
                    let known = design.nets.contains_key(&parent_key)
                        || (prefix.is_empty() && design.outputs.contains_key(&parent_key));
                    if !known {
                        return Err(LeanGenError::unsupported(
                            "bitloom-lean::E0007",
                            format!(
                                "instance `{}.{}` drives `{parent_key}`, which is not a wire or top-level output",
                                inst.name, port.name
                            ),
                        ));
                    }
                    design.comb.insert(parent_key, AssignExpr::Ref(child_key));
                }
                PortDirection::InOut => unreachable!("rejected at the top module"),
            }
        }
        walk(circuit, child_index, &child_prefix, design, ctx)?;
    }
    Ok(())
}

fn is_root_clock(key: &str, ctx: &ClockCtx) -> bool {
    key == ctx.clock_port || ctx.clock_nets.contains(key)
}

fn is_root_reset(key: &str, ctx: &ClockCtx) -> bool {
    key == ctx.reset_port || ctx.reset_nets.contains(key)
}

fn flat(prefix: &str, name: &str) -> String {
    format!("{prefix}{name}")
}

/// Prefix every signal reference; the variant match is exhaustive on purpose.
fn rewrite_expr(expr: &AssignExpr, prefix: &str) -> AssignExpr {
    if prefix.is_empty() {
        return expr.clone();
    }
    let f = |name: &str| format!("{prefix}{name}");
    match expr {
        AssignExpr::Ref(name) => AssignExpr::Ref(f(name)),
        AssignExpr::Lit(value) => AssignExpr::Lit(*value),
        AssignExpr::Inc(name) => AssignExpr::Inc(f(name)),
        AssignExpr::Add(a, b) => AssignExpr::Add(f(a), f(b)),
        AssignExpr::Sub(a, b) => AssignExpr::Sub(f(a), f(b)),
        AssignExpr::And(a, b) => AssignExpr::And(f(a), f(b)),
        AssignExpr::Or(a, b) => AssignExpr::Or(f(a), f(b)),
        AssignExpr::Xor(a, b) => AssignExpr::Xor(f(a), f(b)),
        AssignExpr::Shl(a, b) => AssignExpr::Shl(f(a), f(b)),
        AssignExpr::Shr(a, b) => AssignExpr::Shr(f(a), f(b)),
        AssignExpr::Ult { lhs, rhs, width } => AssignExpr::Ult {
            lhs: f(lhs),
            rhs: f(rhs),
            width: *width,
        },
        AssignExpr::Slt { lhs, rhs, width } => AssignExpr::Slt {
            lhs: f(lhs),
            rhs: f(rhs),
            width: *width,
        },
        AssignExpr::Sar {
            value,
            shamt,
            width,
        } => AssignExpr::Sar {
            value: f(value),
            shamt: f(shamt),
            width: *width,
        },
        AssignExpr::Slice { src, lo, width } => AssignExpr::Slice {
            src: f(src),
            lo: *lo,
            width: *width,
        },
        AssignExpr::Concat {
            high,
            low,
            low_width,
        } => AssignExpr::Concat {
            high: f(high),
            low: f(low),
            low_width: *low_width,
        },
        AssignExpr::ZeroExtend {
            src,
            from_width,
            to_width,
        } => AssignExpr::ZeroExtend {
            src: f(src),
            from_width: *from_width,
            to_width: *to_width,
        },
        AssignExpr::SignExtend {
            src,
            from_width,
            to_width,
        } => AssignExpr::SignExtend {
            src: f(src),
            from_width: *from_width,
            to_width: *to_width,
        },
        AssignExpr::Eq(a, b) => AssignExpr::Eq(f(a), f(b)),
        AssignExpr::Mux { sel, t, f: other } => AssignExpr::Mux {
            sel: f(sel),
            t: f(t),
            f: f(other),
        },
        AssignExpr::MemRead { mem, addr } => AssignExpr::MemRead {
            mem: f(mem),
            addr: f(addr),
        },
    }
}

fn ground_ty(ty: &GroundType, name: &str) -> Result<Ty, LeanGenError> {
    match ty {
        GroundType::Bool => Ok(Ty::Bool),
        GroundType::UInt { width } | GroundType::SInt { width } => Ok(Ty::Bv(*width)),
        GroundType::Clock | GroundType::Reset => Ok(Ty::Bool),
        GroundType::Analog => Err(LeanGenError::unsupported(
            "bitloom-lean::E0003",
            format!("signal `{name}` is Analog; FR202 covers digital designs only"),
        )),
    }
}

fn topo_order(
    comb: &BTreeMap<String, AssignExpr>,
    nets: &BTreeMap<String, Ty>,
) -> Result<Vec<String>, LeanGenError> {
    let mut deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (name, expr) in comb {
        if !nets.contains_key(name) {
            // Top-level output ports are driven by comb too, but they are not
            // `Nets` fields and therefore have no local `let`.
            continue;
        }
        let mut refs = BTreeSet::new();
        collect_refs(expr, &mut refs);
        let only_nets: BTreeSet<String> =
            refs.into_iter().filter(|r| nets.contains_key(r)).collect();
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
                "combinational cycle among nets {cycle:?}; FR202 refuses to emit a non-settleable model"
            ),
        ));
    }
    Ok(order)
}

/// Every signal referenced by an expression; exhaustive on purpose.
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
        | AssignExpr::Eq(a, b)
        | AssignExpr::Shl(a, b)
        | AssignExpr::Shr(a, b) => {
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

fn ceil_log2(value: u64) -> u64 {
    let mut width = 0;
    let mut capacity = 1u64;
    while capacity < value {
        capacity <<= 1;
        width += 1;
    }
    width.max(1)
}

fn q(name: &str) -> String {
    format!("«{name}»")
}

/// Deterministic, collision-free local `let` names for every net.
fn net_locals(names: &[String]) -> Vec<String> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    names
        .iter()
        .map(|name| {
            let mut candidate = String::from("net_");
            for c in name.chars() {
                if c.is_ascii_alphanumeric() || c == '_' {
                    candidate.push(c);
                } else {
                    candidate.push('_');
                }
            }
            let base = candidate.clone();
            let mut suffix = 2;
            while !seen.insert(candidate.clone()) {
                candidate = format!("{base}_{suffix}");
                suffix += 1;
            }
            candidate
        })
        .collect()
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

fn emit_struct(out: &mut String, name: &str, fields: &BTreeMap<String, String>, doc: &str) {
    if fields.is_empty() {
        out.push_str(&format!(
            "/-- {doc} (no fields). -/\nabbrev {name} := Unit\n\n"
        ));
        return;
    }
    out.push_str(&format!("/-- {doc} -/\nstructure {name} where\n"));
    for (field, ty) in fields {
        out.push_str(&format!("  {} : {ty}\n", q(field)));
    }
    out.push_str("  deriving Repr\n\n");
}

fn ty_fields(fields: &BTreeMap<String, Ty>) -> BTreeMap<String, String> {
    fields
        .iter()
        .map(|(name, ty)| (name.clone(), ty.lean()))
        .collect()
}

/// `St` fields: registers, hidden read stages (if any), memories (if any).
fn state_fields(design: &Design) -> BTreeMap<String, String> {
    let mut fields = ty_fields(&design.regs);
    for (name, stage) in &design.stages {
        let width = design.mems.get(&stage.mem).map(|m| m.width).unwrap_or(1);
        fields.insert(name.clone(), format!("BitVec {width}"));
    }
    for (name, mem) in &design.mems {
        fields.insert(name.clone(), format!("Array (BitVec {})", mem.width));
    }
    fields
}

fn render(design: &Design, hir: &FrozenHir) -> Result<String, LeanGenError> {
    let module_name = lean_module_name(&hir.abi_name);
    let mut s = String::new();
    s.push_str(&format!(
        "/-!\nGenerated by Bitloom (`cargo bitloom gen-lean`) from FrozenHir — do not edit.\n\n\
         Circuit: `{}` (abi_name `{}`).\nFR202 M1 subset: {}.\n\n\
         This file is a **model**, not a proof and not the emitted RTL.\n\
         Independent specifications and kernel-checked theorems live in hand-written\n\
         files; see `docs/fr202-lean4-model-proof.md`.\n-/\n\n",
        design.top_module, hir.abi_name, MODEL_SUBSET
    ));
    // Derived `DecidableEq`/`Repr` instances for designs with dozens of nets nest
    // deeply; the default elaboration depth is not enough for them.
    s.push_str("set_option maxRecDepth 10000\n\n");
    s.push_str(&format!("namespace BitloomGen.{module_name}\n\n"));

    if !design.mems.is_empty() {
        s.push_str(
            "/-- Total memory read: out-of-range addresses read as zero (matches `bitloom-sim`). -/\n\
             def memGet {w : Nat} (a : Array (BitVec w)) (i : Nat) : BitVec w :=\n\
             \x20 a.getD i 0\n\n\
             /-- In-bounds memory write; out-of-range writes are dropped (matches `bitloom-sim`). -/\n\
             def memSet {w : Nat} (a : Array (BitVec w)) (i : Nat) (v : BitVec w) :\n\
             \x20   Array (BitVec w) :=\n\
             \x20 if h : i < a.size then a.set i v h else a\n\n",
        );
    }

    emit_struct(
        &mut s,
        "St",
        &state_fields(design),
        "Register state observed before a rising clock edge.",
    );
    emit_struct(
        &mut s,
        "In",
        &ty_fields(&design.inputs),
        "Non-clock input ports sampled at the edge.",
    );
    emit_struct(
        &mut s,
        "Out",
        &ty_fields(&design.outputs),
        "Output ports after the edge settles.",
    );
    emit_struct(
        &mut s,
        "Nets",
        &ty_fields(&design.nets),
        "Combinational nets recomputed after the edge.",
    );

    // reset
    s.push_str(
        "/-- Synchronous active-high reset state (memories hold their initial contents). -/\n",
    );
    s.push_str("def reset : St :=\n");
    if design.regs.is_empty() && design.stages.is_empty() && design.mems.is_empty() {
        s.push_str("  ()\n\n");
    } else {
        let mut fields: Vec<String> = Vec::new();
        for (name, ty) in &design.regs {
            fields.push(format!("{} := {}", q(name), ty.default_value()));
        }
        for name in design.stages.keys() {
            fields.push(format!("{} := 0", q(name)));
        }
        for (name, mem) in &design.mems {
            fields.push(format!("{} := {}", q(name), mem_initial_value(mem)));
        }
        s.push_str(&format!("  {{ {} }}\n\n", fields.join(", ")));
    }

    // nets
    if !design.nets.is_empty() {
        let net_exprs: Vec<&AssignExpr> = design.comb.values().collect();
        let nets_uses_i = design.uses_input(net_exprs.iter().copied());
        let nets_uses_s = design.uses_state(net_exprs.iter().copied());
        s.push_str("/-- Combinational nets for one cycle (topologically ordered). -/\n");
        s.push_str(&format!(
            "def nets ({} : In) ({} : St) : Nets :=\n",
            if nets_uses_i { "i" } else { "_i" },
            if nets_uses_s { "s" } else { "_s" }
        ));
        for (name, ty) in &design.nets {
            if design.comb.contains_key(name) {
                continue;
            }
            let local = &design.locals[name];
            s.push_str(&format!(
                "  let {} : {} := {}\n",
                local,
                ty.lean(),
                ty.default_value()
            ));
        }
        for name in &design.net_order {
            let ty = design.nets[name];
            let text = design.expr(&design.comb[name], ty, NetMode::Local)?;
            let local = &design.locals[name];
            s.push_str(&format!("  let {} : {} := {}\n", local, ty.lean(), text));
        }
        let fields: Vec<String> = design
            .nets
            .keys()
            .map(|name| format!("{} := {}", q(name), design.locals[name]))
            .collect();
        s.push_str(&format!("  {{ {} }}\n\n", fields.join(", ")));
    }

    // out
    let out_needs_nets = design
        .outputs
        .keys()
        .any(|name| design.comb.contains_key(name));
    if design.outputs.is_empty() {
        s.push_str("/-- Outputs (none declared). -/\ndef out (_i : In) (_s : St) : Out := ()\n\n");
    } else {
        s.push_str("/-- Outputs after the edge settles (combinational logic over `s`). -/\n");
        let i_name = if out_needs_nets { "i" } else { "_i" };
        let s_name = if out_needs_nets { "s" } else { "_s" };
        s.push_str(&format!(
            "def out ({i_name} : In) ({s_name} : St) : Out :=\n"
        ));
        if out_needs_nets {
            s.push_str("  let n := nets i s\n");
        }
        let mut fields = Vec::new();
        for (name, ty) in &design.outputs {
            let text = if design.comb.contains_key(name) {
                format!("n.{}", q(name))
            } else {
                ty.default_value()
            };
            fields.push(format!("{} := {}", q(name), text));
        }
        s.push_str(&format!("  {{ {} }}\n\n", fields.join(", ")));
    }

    // step
    render_step(&mut s, design)?;
    s.push_str(&format!("end BitloomGen.{module_name}\n"));
    Ok(s)
}

fn mem_initial_value(mem: &Mem) -> String {
    let size = 1usize << mem.addr_width;
    let width = mem.width;
    match &mem.init {
        Some(words) => {
            let mut values: Vec<String> = words.iter().map(|value| format!("{value}")).collect();
            while values.len() < size {
                values.push("0".to_string());
            }
            format!(
                "(([{}] : List (BitVec {width})).toArray)",
                values.join(", ")
            )
        }
        None => format!("(Array.replicate {size} (0 : BitVec {width}))"),
    }
}

fn render_step(s: &mut String, design: &Design) -> Result<(), LeanGenError> {
    let seq_exprs: Vec<&AssignExpr> = design.seq.values().collect();
    let needs_nets = design.uses_nets(seq_exprs.iter().copied())
        || design.mem_writes.iter().any(|w| {
            design.uses_nets(std::iter::once(&w.data))
                || design.nets.contains_key(&w.addr)
                || w.we
                    .as_deref()
                    .is_some_and(|we| design.nets.contains_key(we))
        })
        || design
            .stages
            .values()
            .any(|stage| design.nets.contains_key(&stage.addr));
    s.push_str("/-- One rising clock edge: next state and settled outputs. -/\n");
    s.push_str("def step (i : In) (s : St) : St × Out :=\n");
    if needs_nets {
        s.push_str("  let n := nets i s\n");
    }
    s.push_str("  let s' : St :=\n");
    if design.mems.is_empty() {
        s.push_str(&format!(
            "    if i.{} then reset else\n",
            q(&design.reset_port)
        ));
        s.push_str("      ");
        s.push_str(&render_state_record(design, false)?);
        s.push('\n');
    } else {
        s.push_str(&format!("    if i.{} then\n      ", q(&design.reset_port)));
        s.push_str(&render_state_record(design, true)?);
        s.push_str("\n    else\n      ");
        s.push_str(&render_state_record(design, false)?);
        s.push('\n');
    }
    s.push_str("  (s', out i s')\n\n");
    Ok(())
}

/// Render one `St` record.
///
/// `reset_branch`: registers take their reset value, read stages still sample
/// (as in `bitloom-sim`), and memories keep the incoming state because reset
/// never clears memory.
fn render_state_record(design: &Design, reset_branch: bool) -> Result<String, LeanGenError> {
    let mut fields: Vec<String> = Vec::new();
    for (name, ty) in &design.regs {
        let text = if reset_branch {
            ty.default_value()
        } else if let Some(stage) = design.stage_of.get(name) {
            let next = format!("s.{}", q(stage));
            match &design.enable_port {
                Some(enable) => {
                    let condition = enable_condition(design, enable);
                    format!("if {condition} then {next} else s.{}", q(name))
                }
                None => next,
            }
        } else {
            match design.seq.get(name) {
                Some(expr) => {
                    let next = design.expr(expr, *ty, NetMode::Record)?;
                    match &design.enable_port {
                        Some(enable) => {
                            let condition = enable_condition(design, enable);
                            format!("if {condition} then {next} else s.{}", q(name))
                        }
                        None => next,
                    }
                }
                None => format!("s.{}", q(name)),
            }
        };
        fields.push(format!("{} := {}", q(name), text));
    }
    for (name, stage) in &design.stages {
        let text = design.stage_expr(stage)?;
        fields.push(format!("{} := {}", q(name), text));
    }
    for (name, mem) in &design.mems {
        let text = if reset_branch {
            format!("s.{}", q(name))
        } else {
            design.mem_write_chain(name, mem)?
        };
        fields.push(format!("{} := {}", q(name), text));
    }
    if fields.is_empty() {
        return Ok("()".to_string());
    }
    Ok(format!("{{ {} }}", fields.join(", ")))
}

fn enable_condition(design: &Design, enable: &str) -> String {
    match design.inputs.get(enable) {
        Some(Ty::Bv(_)) => format!("(i.{} != 0)", q(enable)),
        _ => format!("i.{}", q(enable)),
    }
}

#[cfg(test)]
mod tests {
    use super::ceil_log2;

    #[test]
    fn address_width_rounds_up() {
        assert_eq!(ceil_log2(1), 1);
        assert_eq!(ceil_log2(2), 1);
        assert_eq!(ceil_log2(3), 2);
        assert_eq!(ceil_log2(4), 2);
        assert_eq!(ceil_log2(5), 3);
        assert_eq!(ceil_log2(256), 8);
    }
}
