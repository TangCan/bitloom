---
title: 'technical research: Lean 4 与 Bitloom 整合及「IP + Lean 4 证明」可行性'
type: 'technical'
topic: 'Lean 4 能力边界；FrozenHir→Lean 4 整合路径；IP 同时产出 Lean 4 证明的可宣称边界；落地顺序'
decision: '是否以及如何把 Lean 4 引入 Bitloom 的验证/交付面；「生成 IP 同时声称 Lean 4 证明」需要哪些前置与限定'
source: 'native-run'
status: complete
created: '2026-12-14'
updated: '2026-12-14'
---

# Lean 4 × Bitloom 整合调研

> **性质：** 纯调研与分析。本文**未修改任何代码、未提交、未发布**，也不代表任何 FR 已关闭。
> **产品：** Bitloom（与 `samitbasu/rhdl` 无关）。品牌与包名纪律见 `AGENTS.md`（AD-2 / `bitloom-*`）。

## 决策摘要（TL;DR）

1. **可以整合，且起点应当是 `FrozenHir`，不是生成的 Verilog。** HIR 是一个窄而显式的 IR（`GroundType` / `Stmt` / `AssignExpr` 全部封闭枚举），逐设计生成 Lean 4 状态转移模型是机械工作；反之把 Verilog 翻译进 Lean 需要自建 Verilog 语义，属于研究级投入且会引入新的可信基础。
2. **「生成 IP 的同时产出 Lean 4 证明」可行，但只能以「模型级 + 性质级 + 内核检查」的口径交付**：证明对象是 *由 FrozenHir 机械生成的 Lean 模型*，不是生成的 RTL、不是 Rust `tick` 仿真器、不是硅后行为。把「Lean 证明」写成「该 IP 的 RTL 已被证明正确」属于过度声称。
3. **Lean 的甜点区是固定宽度的组合等价与小状态机的归纳性质**（`bv_decide`：位爆破 → SAT → LRAT → Lean 内已验证检查器）。深时序无界性质需要人工/LLM 提供不变量，且**不变量质量决定成败**；这与既有 `sby` 路径是互补关系，不是替代关系。
4. **最大陷阱是「同义反复」**：若 Lean 模型与「参考模型」都从同一个 `FrozenHir` 生成，二者互相等价不构成任何正确性证据。可行的规格必须独立于 HIR（手写规格、协议时序性质、或来自 CSR 合同文档的语义断言）。
5. **建议的最小可行验证（M0）**：`FrozenHir → Lean 文本` 发射器 + `lean` 编译通过 + 1 个 IP 的 1 条性质（组合等价或计数器回绕）+ `#print axioms` 审计 + 独立 `just lean-check` 门禁（缺工具可读失败，仿 `BITLOOM_SBY_FORCE_MISSING`）。**默认 `just test` 不依赖 Lean。**

---

## 0. 证据分级

本文的断言分三类，阅读时请按标记区分：

| 等级 | 含义 | 来源 |
|---|---|---|
| **R**（仓库实证） | 本仓库文件/代码可直接核对 | 文中给出文件路径与行号 |
| **P**（外部预印本） | 2025–2026 年 arXiv / 会议论文与项目页，方向可信、细节可能变动 | 见附录 B |
| **J**（本文判断） | 基于 R/P 的工程判断，非既成事实 | 文中标注「建议 / 判断」 |

**注意：** 外部条目多为研究原型或预印本，**不能**直接作为 Bitloom 的产品能力宣称依据；任何对外宣称仍须走本仓库的 FR/NFR 合同（`AGENTS.md`：claims only via FR）。

---

## 1. Lean 4 的能力边界

### 1.1 语言与工具链成熟度（P + J）

| 维度 | 现状 | 对 Bitloom 的含义 |
|---|---|---|
| 版本节奏 | 最新 **4.35.0（2026-10-12）**；2026 年内可见 4.27（01-24）→4.28→4.29→4.30（05-26）→4.35 的密集发布，单版本数百项变更 [1][2] | 必须像 `firtool-1.159.0` / Rust 1.97.1 一样**钉死**（`lean-toolchain`），否则证明会随语言演进而失效 |
| 版本承诺 | 仍为 4.x；提供 backward compatibility 选项，但存在破坏性变更；未见到 1.0/LTS 承诺 [1][2] | 不能承诺「长期稳定证明资产」；IP 包须记录 Lean 版本 |
| 构建 | `lake` + `lean-toolchain`；编译到 C（可选 LLVM IR）[3][4] | 可生成可执行参考模型；CI 需要独立工具链缓存 |
| 依赖面 | `BitVec` 在核心 `Init/Prelude`；`bv_decide` 位于 Lean 发行版自带 `Std.Tactic.BVDecide` [5] | **做位向量证明不需要 Mathlib**，这是成本可控的关键；引 Mathlib 才变重 |
| 内核 | 小内核、de Bruijn 判据；`#print axioms` 可审计依赖公理 | 证明可离线复检，适合「证明携带」交付形态 |

### 1.2 证明自动化与可信基础（P）

- **`bv_decide`（Lean 4.12 起）**：目标规约为 SMT-LIB 风格表达式 → **已验证的位爆破** → AIG → CNF → **CaDiCaL** 求 LRAT UNSAT 证明 → **Lean 内带可靠性证明的 LRAT 检查器**。[5][6]
- **可信基础（TCB）**：官方文档明确写道，`bv_decide` 使用反射，「把编译后检查的结果作为公理加入，从而把 Lean 编译器纳入可信基础」。即：**内核 + 编译器 + `Lean.ofReduceBool` 公理**。[5]
- **`bv_check file.lrat`**：不调用 SAT 求解器，直接读入 LRAT 证明做检查，适合离线/无求解器环境复检。[5]
- **`sat.solver` / `sat.timeout`（默认 10s）/ `sat.binaryProofs`**：可调；4.29 版本专门降低了 LRAT 校验的内存。[2][5]
- **`lean-smt`**：把目标交给 **cvc5**，把 cvc5 证明重建为 Lean 原生证明（定理 / tactic / 已验证程序），在 Sledgehammer 基准上与 Sledgehammer 的 SMT 集成相当；**目前只支持 cvc5**，其衍生库 `cvc.lean` 自述「公开但不稳定」。[7][8]
- **其他自动化**：`simp` / `omega`（Presburger）/ `grind` / `decide`；`bv_decide` 对**固定宽度**的 `BitVec`/`Bool` 目标是**完备**的（找不到反例即证），但对「参数化宽度」需要额外的宽度归纳，不是一条 tactic 能解决。[5]

**边界结论（J）：** 固定宽度的组合函数等价是「一行 tactic」级的问题；**深时序、大状态空间、参数化结构**不是。后者的成本落在「不变量/抽象函数」的设计上，而不是 tactic 上。

### 1.3 硬件语义与验证生态现状（P）

| 项目/库 | 形态 | 能力 | 成熟度信号 |
|---|---|---|---|
| **Lean HDL** | Lean 4 嵌入式 HDL；`Signal dom α ≜ ℕ → α` 指称语义；`Signal.register` / `Signal.loop` / `mux` / 同步与组合读存储；`#synthesizeVerilog` 提取 SystemVerilog | 同一语言内既可 `#eval` 做周期精确仿真，又可对信号函数写定理；依赖类型把位宽错误、组合环、case 不完备变成**编译错误** | 论文配套原型 [9]；作为 LLM 的编译目标被使用，非工业标准库 |
| **LeanRTL / LeanHardware** | Verilog → LeanRTL 的**确定性翻译器**（字级 + 必要位级语义，覆盖复位与内存） | 对 329 个设计：VerilogEval/RTLLM/CVDP/ChipBench 功能正确率 98/98/94/91%；**79.0%** 设计获得相对周期级规格的**无界精化证明**，事务级规格 **92.1%** | 2026-12 预印本，LLM 生成 + 证明闭环 [10] |
| **Rtl2lean** | SystemVerilog → 可执行 Lean 4 纯状态转移函数；四层定理框架（组合语义 / 时序更新 / 单周期 / 可达性与不变量）；LLM 引理提议循环 | 6 个 SV 设计生成 **403** 条定理，全部通过 Lean 内核；基础引理自动复用率 **80.2%** | 2026-07 预印本，作者自述为框架原型 [11] |
| **Graphiti** | Lean 形式化的**数据流电路图重写** | 证明乱序执行等变换保持程序语义 | ASPLOS'26，开源（Lean）[12] |
| **LNSym** | Arm AArch64 指令语义 + 密码例程验证 | Lean 既作规格语言又作证明器；规格可执行，靠一致性测试建立信任；用 SAT/自定义 tactic 承担重活 | AWS/Arm Research 项目，公开博客与代码 [13] |
| **ARCH HDL** | Lean 内可综合浮点数据类型 | 无乘法器算子用 SMT 对 IEEE-754 理论穷举；含乘法器算子在 Lean 中做结构证明，避免 24×24 位爆破 | 2026 预印本 [14] |
| **CircuitProver / TheoremV / CktFormalizer** | Agentic Lean 4 证明（可复用电路证明库 / 推测中间表示 / 依赖类型 HDL 目标） | 面向处理器算术模块（香山、Rocket 的乘除法器）与端到端 RTL≡高层模型等价 | 2026 预印本，均为研究原型 [15][16][9] |
| 对照：Coq 阵营 | Kami / Silver Oak（Coq）、ACL2 | 「按构造正确」的老牌路线 | 被上述论文作为对照引用 [9] |

**关键结论（J）：** 截至 2026 年，**不存在「生产级 Verilog 语义标准库」**。所有可用的硬件语义要么绑定某个 HDL（Lean HDL），要么绑定某个翻译器（LeanRTL / Rtl2lean），覆盖率都在 79%–98% 区间而非 100%。因此 Bitloom 若走 Lean，**自己生成 Lean 模型比自己翻译 Verilog 更可控**——因为 HIR 的子集是封闭且已文档化的。

### 1.4 与 SMT / SymbiYosys 的关系（P + R + J）

本仓库现有形式化路径的事实基础：

| 路径 | 事实 | 证明产物 |
|---|---|---|
| FR100 F1-(i) | 树内有界穷举 `FormalEquivProduct`：布尔字母表（≤12 端口）× 深度，逐序列比较 generated FL 与 `tick`；`docs/fr100-formal-equiv.md` 明确「**Not** full-chip unbounded SMT proof」 | 无证明对象，只有穷举通过 |
| FR119 | `just formal-sby-check`；夹具 `[engines]` 使用 `smtbmc z3`；实测 SBY yosys-0.47 / Yosys 0.33 / Z3 4.8.12 | **UNSAT 结果，无可导入 Lean 的证书** |
| FR85 / FR39 | `emit_sva` + 外部 Verilator `--lint-only --assert`（可选 sby 钩子）；`check_sva_text` 明确是玩具 | 无 |
| FR137 / FR164 | 外部 firtool-1.159.0 编译门禁 + 独立夹具的执行谓词 | 无 |

- 源码位置：`crates/bitloom-sim/src/formal_equiv.rs`（`FormalEquivProduct` 定义 L27–36，字母表上限 L65–85，有界穷举 L124–135）。
- `sby` 的 `smtbmc` 由 Yosys 侧驱动 SMT 求解器，**不产出可在 Lean 内核复检的证书**；因此「把 sby 的 UNSAT 搬进 Lean」目前没有低成本通路（J）。

**三种可行结合方式（J）：**

| 方式 | 机制 | 信任基础 | 适用 |
|---|---|---|---|
| A. Lean 自证 | `bv_decide` / `bv_check` | 内核 + 编译器 + `Lean.ofReduceBool`（+ CaDiCaL 的 LRAT 被复检） | 组合等价、有界展开、归纳步 |
| B. Lean 调 SMT | `lean-smt` → cvc5，证明重建 | 内核 + cvc5 证明重建规则 | 含算术/数组的目标；cvc5 单点依赖 |
| C. sby 找、Lean 证 | sby/BMC 找反例与候选不变量；归纳步在 Lean 用 `bv_decide` 关闭 | 不变量由工具/人提出（**假设**），归纳步内核检查 | 无界安全性质（推荐主线） |

> **不要把 C 说成「sby 证明了」或「Lean 证明了 sby 的结论」。** 正确表述是：*性质在给定不变量下由 Lean 内核检查；不变量由 sby/人工提出，其充分性未被独立证明。*

### 1.5 甜点区与盲区（J，汇总结论）

**甜点区**
- 固定宽度**组合等价**：每个输出一条 `∀ inputs, out_hir = out_lean`，`bv_decide` 直接关闭。
- **小状态机**的（有界或归纳）安全性质：计数器回绕、FIFO 占用上下界、W1C 的「set 优先于 clear」、握手「不重复响应」。
- **类型级宽度安全**：把位宽错误从运行期诊断变成 Lean 编译错误（与 HIR freeze 的 `E0271` 宽度校验互补）。
- **规格即代码**：Lean 定义可 `#eval`，天然可作参考模型做差分仿真。

**盲区**
- 大状态空间**无界**证明（需不变量/抽象，成本在建模不在 tactic）。
- **Verilog/VHDL 全语义**：无标准库；自建即新的可信基础。
- **CDC / 亚稳态**：Lean 能建模「同步器输出在窗口内不确定」，但「MTBF / 电气余量」不可证；与 `docs/fr79-doubleflop-cdc.md`、`docs/ip/uart-csr.md` 的「不建立板级 MTBF」口径一致。
- **参数化宽度/结构的通用定理**：需要宽度归纳，超出 `bv_decide` 一键能力。
- **时序/面积/功耗**：Lean 证明与 PPA 签核无关（`docs/ip/uart-csr.md` 已把 formal/synthesis 列为独立证据类）。
- **工具链成本**：4.x 快速演进、无 LTS、CI 需独立缓存。

---

## 2. 与 Bitloom 的整合路径

### 2.1 为什么起点必须是 `FrozenHir`

`crates/bitloom-hir/src/lib.rs` 的冻结 IR 是一个**封闭、窄、带位宽**的结构：

| 元素 | 位置 | 对 Lean 建模的意义 |
|---|---|---|
| `GroundType { UInt{width}, SInt{width}, Clock, Reset, Bool, Analog }` | L54–67 | 可 1:1 映射为 `BitVec w` / `Bool`；`Analog` 仅在顶层（L428–445 校验）→ 明确排除在证明范围外 |
| `Stmt::{WireDecl, RegDecl, Process, Instance, MemDecl}` | L216–250 | 状态 = Reg + Mem；组合 = `ProcessKind::Combinational`；层次 = `Instance`（当前 sim 路径不支持，见 2.2） |
| `AssignExpr`（20 个变体） | L116–182 | 表达式语言封闭 → 可枚举映射，**无需**通用 Verilog 语义 |
| `AssignTarget::{Net, RegD, MemWrite}` | L100–113 | 三类赋值语义清晰（组合网 / 次态 / 带使能写） |
| `freeze()` 归一化「最后赋值优先」 | L368–384 | Lean 模型必须按**冻结后**顺序建模，否则与任何后端不一致 |
| `validate_signal_widths` 拒绝 `width == 0` | L400–426 | 宽度恒正 → `BitVec w` 的 `w > 0` 前提天然成立 |
| `validate_clock_reset` 单时钟单复位 | L447–525 | 单时钟域；多时钟路径（`Instance`/CDC）不在首版范围 |
| `FrozenHir` 只暴露 `circuit()` + `abi_name` | L286–296 | 生成器无需接触内部可变状态，符合 AD-7 |

对比：`crates/bitloom-sim/src/lib.rs` 的取值是 `u64` 并按位宽掩码（`mask_width` L886–893），**宽度 > 64 时只保留低位**；`generate.rs` 头部明确说明这一点（L1–30）。这意味着：

> **「Lean 模型 ≡ Rust `tick`」在 `width > 64` 时是假的**（Lean 用 `BitVec w` 是精确的，Rust 用 `u64` 是截断的）。即使 `width ≤ 64`，要证也需要把 Rust 解释器形式化，TCB 包含 rustc，**不建议**。

### 2.2 HIR → Lean 语义映射（建议）

采用**逐设计代码生成**（与 FR47 生成 Rust crate、FR101 生成 SystemC 的做法一致），而不是做一个通用 HIR 解释器：

```lean
-- 示意：由 FrozenHir 机械生成（非本仓库现有产物，未编译）
structure St where
  count : BitVec 8          -- 每个 Reg/Mem 一个字段；Mem 用 Array (BitVec w) depth
  deriving Repr, DecidableEq

structure In where
  rst : Bool
  en  : Bool

structure Out where
  q : BitVec 8

def reset : St := { count := 0 }

def step (i : In) (s : St) : St × Out :=
  if i.rst then (reset, { q := 0 })
  else
    let count' := if i.en then s.count + 1 else s.count
    ({ count := count' }, { q := count' })
```

映射表（对照 `AssignExpr` L116–182 与 `tick` 语义）：

| HIR 构造 | Lean 表示 | 需要注意的语义点 |
|---|---|---|
| `UInt/SInt{width}` | `BitVec width` | Lean 运算天然按 2^w 取模；`SInt` 需用 `BitVec` + 显式 `signed` 视图，不要用 `Int` |
| `Inc/Add/Sub` | `+ 1` / `+` / `-`（`BitVec`） | Rust 侧是 `wrapping_add`（`generate.rs` L194–199），与 `BitVec` 取模一致 |
| `And/Or/Xor` | `&&&` / `\|\|\|` / `^^^` | 同宽 |
| `Shl/Shr` | 显式 `BitVec.shiftLeft` / `ushiftRight`，并先 `setWidth` 到目标宽 | **不要**依赖 `>>` 的默认实例；HIR 语义是「大移位出 0」（L134–137），需一条桥接引理 |
| `Sar` | `sshiftRight`（按 `width` 的符号） | Rust 侧 `arithmetic_right_shift`（lib.rs L895+）；`width ≥ 64` 分支要单独处理 |
| `Ult/Slt` | `BitVec.ult` / `BitVec.slt` | Rust 侧先 `mask_width` 再比较（lib.rs L398–414、L497–515）；`Slt` 另有 `signed_less`（generate.rs L283–300） |
| `Slice/Concat/ZeroExtend/SignExtend` | `extractLsb` / `append` / `setWidth` / `signExtend` | HIR 已把 `lo`/`width`/`from_width`/`to_width` 全部显式写出 → 生成器无需推断 |
| `Eq` | `==`（`Bool`） | Rust 侧比较未掩码 `u64`；由于每个赋值都掩码，通常等价，但需差分验证 |
| `Mux` | `if sel != 0 then t else f` | 注意 `sel` 的宽度与「非零即真」 |
| `MemRead { mem, addr }` | 状态里加 `pending : Option (BitVec w)`（`sync_read` 时） | **latency-1 同步读**必须显式建模：`generate.rs` 用 `pending_mem_reads`（L17–27、L180–190）；`Mem` 异步读则直接索引 |
| `MemWrite { mem, addr, we }` | `Array.set!`（含 `we` 门控） | 同拍读写顺序、复位清 mem 需按 `tick_sequential` 语义钉死 |
| `RegDecl { has_enable, async_reset }` | `step` 前置条件分支 | 异步复位（AD-23）需要「复位有效即清」与「无时钟沿」两个条件；Rust 侧 `async_reset_regs` / `reset_active`（lib.rs L305–330、L605–613） |
| `ProcessKind::Combinational` | `step` 内的 `let` 链或独立 `comb` 函数 | 组合网必须在同一拍内按依赖顺序求值；freeze 已消除重复驱动（L527–559） |
| `Instance` | **首版不建模** | 与 `docs/backend-boundary-evidence-2026-09-20.md`、`docs/fr47-dual-sim-generation.md` 的「single module without instances」边界一致 |

**边界建议（J）：** Lean 路径**沿用**现有 sim/生成路径的单模块文档边界，不借 Lean 之名扩大能力面（`AGENTS.md`：不擅自扩大能力宣称）。层次化留待既有 FR 先解决。

### 2.3 七条候选路径对比

工作量以 **S / M / L**（相对规模，非日历时间）表示；风险指「结果不可用/被推翻」的概率。

| # | 路径 | 入口与产物 | 工作量 | 风险 | 关键依赖 | 可宣称 |
|---|---|---|---|---|---|---|
| **P1** | **FrozenHir → Lean 状态转移模型**（语义视图） | 新 toolchain crate（如 `bitloom-lean`）或 `bitloom-sim` 子模块；产物 `<abi>.lean` + `lakefile` + `lean-toolchain` | M | 低–中 | 仅需 Rust 侧 codegen；验证需 `lean` | 「Lean 模型由 FrozenHir 机械生成」 |
| **P2** | **差分仿真**（Lean 模型 vs `tick`） | 同一 stimulus 下比 `PortValues`；产物 `lean-sim-diff.json` | S–M | 低 | `lean` 可执行（C 后端）；`u64` 截断需在 `width > 64` 时跳过并记录 | 「测试级一致（N 拍）」——**不是**证明 |
| **P3** | **组合等价证明** | 每条输出 `theorem out_eq (i s) : out (step i s) = spec i s`；`bv_decide` | M | 中 | SAT 规模；宽度大时需分块 | 「组合函数等价，内核检查」 |
| **P4** | **有界时序等价** | k 步展开的 `theorem equiv_k` | S–M | 低 | 无 | 「**有界 k 拍**等价」——必须写 bounded |
| **P5** | **不变量归纳（无界性质）** | `Inv` + `base` + `step`；归纳步 `bv_decide`；不变量由 sby/BMC/人提出 | M–L | 中–高 | 不变量质量；状态编码 | 「给定 `Inv` 下性质成立，内核检查」 |
| **P6** | **证明携带 IP 包** | IP 目录内 `lean/`（`Proofs.lean` + `lakefile` + `lean-toolchain`）+ `axioms.txt` + `evidence.json` + 复检脚本 | S（打包）/ M（内容） | 低–中 | P1–P5 任一 | 「可离线复检的证明包」 |
| **P7** | **Lean 可执行参考模型**（替代/补充 `GeneratedFunctional`） | Lean 模型编译为可执行；经 C ABI/进程 供差分 | M | 中 | Lean C 后端；FFI 边界；性能 | 「参考模型与 RTL 差分一致」（测试） |
| **P8** | **结构等价 / 翻译验证**（HIR↔Verilog↔Lean） | 需要 Verilog（子集）语义或复用 LeanRTL 类翻译 | L | 高 | 自建/引入 Verilog 语义 = 新 TCB | 「该子集内结构等价」；**首版不做** |
| **P9** | **证明 HIR ≡ Rust `tick` / 生成 RTL 已验证** | 需形式化 Rust 解释器 / firtool / yosys | XL | 极高 | rustc、firtool、Yosys 全进 TCB；且 `width > 64` 时命题为假 | **不做，也不宣称** |

**取舍建议（J）：** P1 + P2 + P3/P5 + P6 是唯一「投入产出比合理」的组合；P8 属于研究项目；P9 应写入 non-goals。

### 2.4 建议的架构落点（J）

- **新 crate `bitloom-lean`**（toolchain 侧，不进设计依赖方向）：`FrozenHir -> String`（纯文本发射，可在无 Lean 主机上单测），符合 AD-6（设计 crate 只依赖 `bitloom-prelude`）。
- **CLI**：`cargo bitloom gen-lean --package <pkg> --out-dir ...`（与 `gen-func` / `gen-cycle` / `gen-tlm` 并列），只发射文件，**不自动调用 Lean**（保持工具可缺省）。
- **门禁**：`just lean-check` → `scripts/lean-check.sh`，缺工具时**非零 + 可读错误**，并提供 `BITLOOM_LEAN_FORCE_MISSING=1` 强制缺省路径（完全对齐 `scripts/formal-sby-check.sh` L46–49 与 `docs/fr119-symbiyosys-smt.md` 的「never silent success」纪律）。
- **`just test` 不引入 Lean**：与 FR119「Default `just test` does **not** require `sby`」同构。
- **API 登记**：任何新增公开符号须按 FR142 / FR183 / FR190 做 minor 登记（`docs/public-api-1-0-surface.md`），并同步 SemVer 说明。

---

## 3. 「生成 IP 的同时产出 Lean 4 证明」可行性判断

### 3.1 先分清「证明什么」

| 性质类型 | 命题形状 | Lean 可达性 | 需额外信任 | 结论 |
|---|---|---|---|---|
| **组合功能等价** | `∀ i s, out_lean (step i s) = out_spec i s` | 高（`bv_decide` 完备） | TCB（内核+编译器+`ofReduceBool`） | **首推** |
| **有界时序等价** | 展开 k 拍后逐拍相等 | 高 | 同上 | 可做，但只能标 bounded |
| **无界安全性质** | `Inv s → Inv (step i s)` + 初值 | 中（取决于不变量） | TCB + **不变量充分性未证** | 主线，须写清假设 |
| **功能正确性 vs 独立规格** | 规格是独立编写的参考模型 | 中–高 | 规格本身的正确性（人） | 价值最高，成本最高 |
| **结构等价**（HIR vs 生成 RTL 文本） | 需要 RTL 语义 | 低（研究级） | 自建 Verilog 语义 | 首版不做 |
| **协议级/系统级正确性** | 多模块、多时钟、外部环境 | 低 | 层次化语义 + 环境假设 | 明确 out of scope |
| **CDC / 时序 / 功耗** | 物理与统计属性 | 无 | — | 不可证，禁止暗示 |

### 3.2 证明由谁产生

| 生产者 | 能力 | 风险 | 建议定位 |
|---|---|---|---|
| **机械生成 + `bv_decide`** | 组合等价、有界展开、归纳步 | SAT 爆炸；宽度/乘法器结构差时不可行 | **默认主力** |
| **人工** | 不变量、抽象函数、独立规格 | 成本随 IP 数线性增长；易写成「同义反复」 | **必需**，至少每个 IP 一份规格 |
| **LLM 辅助** | 引理提议、证明修复（Rtl2lean 80.2% 复用；LeanHardware 79%/92.1% 覆盖率；TheoremV 端到端等价） | 不可复现、可能引入 `sorry`/强公理、覆盖率非 100% | **仅作引理提议器**；kernel 是唯一信任锚；须有 `sorry`/公理门禁与人工复核 |

**信任链（必须写进 IP 文档）：**

```
FrozenHir ──(codegen，可审阅)──> Lean 模型
                                   │
规格（人工，独立于 HIR）──────────> theorem ──(Lean 内核 + bv_decide TCB)──> 证明
```

任何一环被省略，宣称强度都要相应下调。

### 3.3 最大的陷阱：同义反复（J）

- 若 `spec` 也由 `FrozenHir` 生成，则 `theorem out_lean = out_spec` **恒真且无信息**——它只证明了「同一个生成器的两次输出一致」。
- 因此 **`spec` 必须来自独立来源**：CSR 合同文档（如 `docs/ip/uart-csr.md` 的寄存器语义表）、协议规范（8N1 帧时序）、或人工写的抽象模型。
- 同理，P2 差分仿真若两边都源于 HIR，只能发现「codegen 的编码错误」，不能发现「HIR 语义本身不符合意图」。这一点必须在文档中写明。

### 3.4 可宣称 / 必须限定 / 禁止

| 可以说（附证据） | 必须加限定 | 禁止说 |
|---|---|---|
| 「该 IP 的 Lean 模型由 FrozenHir 机械生成，生成器可审阅」 | 单模块子集；宽度语义以 Lean 为准（`>64` 位与 `u64` 仿真不同） | 「Lean 模型就是 RTL」 |
| 「性质 P 由 Lean 4 内核检查通过，无 `sorry`」 | 依赖 `Lean.ofReduceBool`（`bv_decide`）与所列公理；版本 4.35.0 | 「已证明无任何公理依赖」 |
| 「在给定不变量 `Inv` 下，P 无界成立」 | `Inv` 的充分性由 sby/人工提出，未独立证明 | 「sby 证明了 P」/「Lean 验证了 sby 的结果」 |
| 「组合函数在全部输入上等价」 | 固定宽度；不含时序/复位序列 | 「全设计等价」 |
| 「k 拍内有界等价」 | 明确 k；不可外推 | 「无界等价」 |
| 「模型与生成 RTL 在 N 拍差分仿真一致」 | 测试级证据；stimulus 覆盖有限 | 「等价性已证明」 |
| 「证明包可离线复检（`bv_check` / `#print axioms`）」 | 需同版本 Lean 工具链 | 「永久有效」 |
| 「IP 的 CSR 语义表与 Lean 规格一致」 | 规格由人工转录，转录正确性由 review 保证 | 「软件文档已被形式化验证」 |

**IP 交付的「声明卡」建议格式**（可直接放进 `docs/ip/<ip>.md`）：

| 字段 | 示例 |
|---|---|
| 定理 | `UartCsr.tx_frame_is_8n1` |
| 模型来源 | FrozenHir @ `<commit>`，`abi_name = UartCsr` |
| 证明者 | Lean 4.35.0 内核；`bv_decide`（CaDiCaL + LRAT 复检） |
| 公理 | `propext`, `Lean.ofReduceBool`；无 `sorry` |
| 假设 | 单模块；DIV ≥ 3；无奇偶校验；外部 `aresetn` 已同步 |
| 不覆盖 | 物理层、MTBF、波特率偏差、PPA |
| 证据 | `lean/Proofs.lean`、`lean-build.log`、`axioms.txt`、`evidence.json` |

这与 `docs/ip/uart-csr.md` 现有的「Formal safety/cover and original synthesis are separate evidence classes, not a complete UART protocol proof or PPA signoff」口径完全一致——**应沿用同一套诚实措辞**。

### 3.5 与既有 FR 的隔离（不得互相冒充）

| 既有面 | 关系 |
|---|---|
| FR100 F1-(i) 有界穷举 | Lean 有界证明**不**关闭/替代 FR100；反之亦然 |
| FR119 SymbiYosys | Lean 归纳步**不**是 FR119 的产品路径；sby 结果也**不**是 Lean 证明 |
| FR85/FR39 SVA + Verilator | 无关，不得混用 |
| FR112 MemRead≡tick | Lean 的 latency-1 建模是**再实现**，不构成 FR112 的新证据 |
| FR164 / FR137 firtool 门禁 | 无关 |
| FR103 IP 双模型 | Lean 证明是**第三类**证据（模型级），不改写 FR103 的 dual-model 完成面 |
| FR142 公开 API | 新增 `gen-lean` / `bitloom-lean` 属于 in-surface 扩张，须显式登记（FR183/FR190 先例） |

**结论（J）：** 必须新开 FR（当前编号已用到 **FR201 / NFR99**，Phase24 已结项）并写 NFR14 风险记录（AD-28），否则任何「Lean 证明」宣称都没有合同依据。

---

## 4. 建议的落地顺序

### M0 — 最小可行验证（先证明「管线能跑通」）

1. `FrozenHir -> Lean` 文本发射（仅 `examples/counter_ports` 级设计）：`St/In/Out/reset/step`。
2. `lake build` 通过；`#eval` 跑 3 拍，与 `Sim::tick` 输出对比（差分脚本）。
3. 写 **1 条**独立规格性质（如「`en` 为假时状态不变」），用 `simp`/`bv_decide` 关闭。
4. `#print axioms` 输出归档；`sorry` grep 门禁。
5. `just lean-check` + `BITLOOM_LEAN_FORCE_MISSING=1` 非零路径。
   **验收：** 生成物可复现、门禁可红可绿、文档写清「模型级，不是 RTL 证明」。

### M1 — 组合层规模化（覆盖 HIR 表达式全集）

6. 把 `AssignExpr` 20 个变体逐一映射，并为每个变体补一条「Lean 表达式 ≡ 生成 Verilog 表达式」的**组合等价**定理（限定在文档子集）。
7. 覆盖 3–4 个 IP 的组合部分：`GpioCsr`（W1C set-wins）、`Timer32`（回绕）、`ParamSyncFifo`（满/空判定）、`UartCsr`（WSTRB 字节使能）。

### M2 — 时序性质（有界 → 归纳）

8. 有界等价（k=2..8），与 FR100 的深度参数对齐，明确标注 bounded。
9. 选 1 个 IP 做归纳：不变量由 `just formal-sby-check` 的 BMC 结果 + 人工提出，归纳步在 Lean 关闭；文档区分「谁提出了什么」。

### M3 — 证明携带 IP 包

10. `lean/` 目录 + `lakefile` + `lean-toolchain` + `Proofs.lean` + `axioms.txt` + `evidence.json`；离线复检脚本（`bv_check`）。
11. 在 1 个 IP 的 `docs/ip/<ip>.md` 增加「声明卡」小节（3.4 格式）。

### M4 — 研究性扩展（需新合同）

12. Verilog 子集语义 / 结构等价（P8）：先做可行性 spike，评估是否复用 LeanRTL 类工作，**不承诺产品化**。
13. 参数化宽度定理（宽度归纳）、数据流/流水变换保持性（Graphiti 风格，与 AD-25 HLS 相关）。
14. LLM 引理提议接入：只允许输出「候选引理 + 证明脚本」，经内核 + `sorry` 门禁 + 人工 review 才入库。

**顺序理由（J）：** M0 用最小成本排除「工具链不可用/生成器写不对」两类失败；M1 把风险转移到 SAT 规模（可测）；M2 才引入不变量（最大不确定性）；M3 把成果变成可交付资产；M4 才谈能力扩张。

---

## 5. 风险与依赖登记

| 风险 | 影响 | 缓解 |
|---|---|---|
| Lean 4.x 破坏性演进、无 LTS | 证明资产失效、CI 漂移 | `lean-toolchain` 钉死；IP 包记录版本；门禁固定版本，不跟 latest |
| `bv_decide` TCB 含编译器 | 「内核检查」不等于「零信任」 | 文档写明公理；关键结论用 `bv_check` + 归档 `.lrat` 离线复检 |
| SAT 规模爆炸（乘法器/宽数据通路） | 大 IP 无法自动关闭 | 分块/结构化引理（ARCH HDL 的「无乘法器走 SMT、乘法器走结构证明」思路）；超时显式失败，不静默跳过 |
| 语义漂移（`u64` vs `BitVec`） | 差分仿真与证明结论不一致 | 生成器按 `width` 精确建模；`width > 64` 在差分中显式标注差异 |
| 同义反复规格 | 证明无信息量 | 规格必须独立来源并在文档标注来源 |
| LLM 证明不可复现 / 引入 `sorry` | 宣称失真 | kernel + `#print axioms` + `sorry`/`axiom` 白名单 + 复检脚本 |
| 单模块边界被误读为层次化支持 | 过度声称 | 与 `docs/backend-boundary-evidence-2026-09-20.md` 同口径；支持矩阵中显式列 unsupported |
| 社区硬件语义库不成熟 | 依赖被上游破坏 | 只依赖 Lean 核心 `BitVec` / `bv_decide`；不依赖研究原型库 |

**依赖清单：** `lean`（钉版本，含 `Std.Tactic.BVDecide` 与 CaDiCaL）、`lake`；可选 `cvc5`（仅当采用 `lean-smt`）。**不需要** Mathlib、`z3`、`yosys`、`sby`（除非做 M2 的不变量发现）。

---

## 6. 若采纳，需要的新合同要素（草案要点，非已批准）

- **新 FR 组**（Phase 25，编号从 **FR202** 起；当前已用至 FR201 / NFR99），至少 4 条：模型生成、组合等价、归纳性质、证明携带 IP 包。
- **NFR14 风险记录**（AD-28）钉死：Lean 版本、`bv_decide` 使用边界、TCB 声明、`sorry`/公理策略、缺工具行为。
- **AD 修订**：明确「Lean 证明是模型级证据，不改变 AD-5 双模型与 AD-16 Artifact 的既有口径」；如新增 crate，需在 ARCHITECTURE-SPINE 的 Stack / Capability Map 增行。
- **FR142 登记**：新 CLI 动词与 crate 逐符号登记（minor）。
- **诚实门禁**：沿用 `docs/fr100-formal-equiv.md` / `docs/fr119-symbiyosys-smt.md` / `docs/ip/uart-csr.md` 的「禁止静默降级」写法；`ignored` 测试不计 PASS。

---

## 附录 A：本仓库关键事实索引

| 事实 | 位置 |
|---|---|
| 冻结 IR 结构、freeze 校验、最后赋值归一化 | `crates/bitloom-hir/src/lib.rs` L100–182、L216–296、L346–398 |
| 单时钟单复位、宽度 > 0、唯一驱动 | 同文件 L400–559 |
| `u64` 值域与按宽度掩码 | `crates/bitloom-sim/src/lib.rs` L886–893 |
| `tick` = 组合收敛 → 时序边沿 → 再收敛；同步高有效复位 | 同文件 L605–623、L661–664 |
| generated FL 的单模块边界与 MemRead latency-1 | `crates/bitloom-sim/src/generate.rs` L1–30、L17–27、L180–190 |
| FR100 有界穷举（字母表 ≤12，指数级） | `crates/bitloom-sim/src/formal_equiv.rs` L27–36、L65–85、L124–135 |
| FR119 `sby` + `smtbmc z3`；缺工具非零 | `scripts/formal-sby-check.sh` L46–49、`docs/fr119-symbiyosys-smt.md` |
| FR85 外部 SVA checker ≠ 形式证明 | `docs/fr39-formal-sva.md` |
| FR47 / 边界证据：单模块、非任意精度 | `docs/fr47-dual-sim-generation.md`、`docs/backend-boundary-evidence-2026-09-20.md` |
| Verilog / FIRRTL 发射入口 | `crates/bitloom-vlog/src/lib.rs` L9、L337；`crates/rhdl-firrtl/src/lib.rs` L20 |
| IP 的诚实措辞范本 | `docs/ip/uart-csr.md`（末段）、`docs/ip/phase24-contract.md` |
| 公开 API 表面与 SemVer 规则 | `docs/public-api-1-0-surface.md`、FR142 / FR183 / FR190 |

## 附录 B：外部资料

> 均为 2025–2026 年公开资料；[10][11][14][15][16] 为预印本，细节可能变动，引用时请核对版本。

1. Lean 4.35.0 发行说明（2026-10-12）— https://lean-lang.org/doc/reference/latest/releases/v4.35.0/
2. Lean 4.29.0 发行说明（`bv_decide` LRAT 校验内存优化）— https://www.leanprover.cn/reference-manual/latest/releases/v4.29.0/
3. Lean 社区讨论：当前编译器产出 C 代码，LLVM 后端在研 — https://leanprover-community.github.io/archive/stream/270676-lean4/topic/Regarding.20optimizing.20compilers.20for.20Lean.html
4. Lean 4 概览（编译到 C，可选 LLVM IR）— https://www.hivebook.wiki/wiki/lean-4-functional-language-theorem-prover-with-dependent-types
5. `Lean.Elab.Tactic.BVDecide` 文档（步骤、`bv_check`、公理与 TCB）— https://leanprover-community.github.io/mathlib4_docs/Lean/Elab/Tactic/BVDecide.html
6. Lean 4.12.0 发行说明（`bv_decide` 引入）— https://lean-lang.org/doc/reference/latest/releases/v4.12.0/
7. lean-smt：Lean 的 SMT tactic（cvc5、证明重建）— https://arxiv.org/html/2505.15796v1
8. cvc.lean：Lean 4 中的 SMT 约束求解（自述「公开但不稳定」）— https://www.anzenlang.io/assets/pdf/2025_02_cvc_lean.pdf
9. CktFormalizer（Lean HDL 语义、类型安全、Verilog 提取）— https://arxiv.org/html/2605.07782v3
10. LeanHardware / LeanRTL（Verilog→Lean、精化证明覆盖率）— https://arxiv.org/abs/2612.05355
11. Rtl2lean（RTL→Lean、四层定理库、LLM 引理复用）— https://arxiv.org/abs/2607.16855
12. Graphiti（Lean 验证的数据流电路重写，ASPLOS'26）— https://vca-epfl.github.io/projects/
13. LNSym（Arm AArch64 语义 + Lean 证明）— https://www.amazon.science/blog/how-the-lean-language-brings-math-to-coding-and-coding-to-math
14. ARCH HDL（Lean 内可综合且经验证的浮点数据类型）— https://arxiv.org/html/2607.23715
15. CircuitProver（Agentic Lean 4 电路证明库）— https://arxiv.org/html/2607.27259
16. TheoremV（Agentic Lean 4 端到端 RTL 等价）— https://arxiv.org/html/2611.36857v1
17. LRAT-Catcher（SAT 证书导入 Lean 4；LRAT 检查器现状）— https://arxiv.org/pdf/2607.00815
