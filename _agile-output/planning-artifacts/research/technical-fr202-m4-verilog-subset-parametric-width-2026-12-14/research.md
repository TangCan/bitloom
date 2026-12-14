# FR202 M4 — Verilog 子集语义与参数化宽度研究

**状态：** 研究（research），2026-12-14。**不**关闭任何 FR，**不**构成 Phase 25 立项，**不**改写 AD-5 / AD-16 / AD-27，**不**宣称 RTL 等价或参数化生成。
**上游：** [`docs/fr202-lean4-model-proof.md`](../../../docs/fr202-lean4-model-proof.md)（M1 §1–§7 / M2 §12 / M3 §13）
**下游：** M5（有限宽度族 + 共享规格库，见 FR202 §15）；本报告的结论表是 M5 的输入。
**实验：** [`_agile-output/test-artifacts/fr202-m4/experiment/`](../../test-artifacts/fr202-m4/experiment/)（独立 Lake 包，9 条宽度定理，**不是**产品门禁）

---

## 1. 问题与结论摘要

FR202 到目前为止只证明**Lean 模型**的性质。要把一句「生成的 RTL 与模型一致」说出口，缺的不是更多定理，而是**语义**：需要一个明确的 Verilog 子集、该子集的 Lean 语义、以及「发射器输出落在子集内」的可检查事实。本报告评估这条路的代价，并回答一个更窄的问题：**宽度参数化能不能先做，值不值得做。**

**结论：**

1. **RTL 语义层本轮不做**（研究结论）。它是「语义 + 翻译器 + 细化关系 + 往返校验」的复合工程，且外部生态已把它做成独立研究产物（§5）。在 Bitloom 内部重造一套会同时违反 AD-5（双模型）的隔离约定与 NFR14 的成本纪律。
2. **参数化宽度选方案 C**：生成器**不动**，在规格/证明层建立**有限宽度族 + 共享规格库**（§7、§8）。理由：每个宽度仍有独立生成模型与端到端证据，通用算术只在库里证一次，代价可控且不改变任何既有交付语义。
3. 实验已交付 **9 条宽度定理**，其中 **7 条任意宽度**（含闭式与周期）、**2 条具体宽度**（`BitVec 8` / `BitVec 4` 的内核求值）；公理面只有 `propext` / `Quot.sound`，无 `sorry`、无 `decide` 之外的可信捷径（§8.2）。
4. **不宣称**：本报告不证明发射器正确、不证明 Verilog 语义、不证明 `width > 64` 与仿真等价、不覆盖多时钟。

---

## 2. 为什么「换模型」不等于「证 RTL」

现有链条是 `设计 (Rust) → FrozenHir → {Verilog, FIRRTL, Chisel, SystemC} `，而 FR202 只走 `FrozenHir → Lean 模型`。两条边共享**同一个冻结点**，但导出到 Lean 的是**另一份解释器**（`bitloom-lean` 的 `Design::expr` / `walk`），与 `bitloom-vlog` 的 `emit_expr` / `emit` 是两份独立代码。因此：

| 命题 | 现有证据 | 缺口 |
| --- | --- | --- |
| 「Lean 模型满足规格 P」 | M1 / M2 / M3 门禁 | 无（已交付） |
| 「Verilog 与 Lean 模型同语义」 | 无 | 需要 Verilog 子集语义 + 发射器一致性 |
| 「Verilog 通过外部工具等价于 X」 | FR137 / FR164（firtool 只做 CIRCT 编译/仿真门禁） | 与本命题不同轴 |

一句话：**模型级定理不能向上冒充 RTL 定理**，这不是证明工作量的问题，而是 TCB（可信基）里少了一块语义定义。

---

## 3. 本仓实际发射的 Verilog 子集（事实清单）

子集**不是**从 IEEE 1364 里挑，而是从 `crates/bitloom-vlog/src/lib.rs` 的发射点**反向**列出（2026-12-14 读数）：

| 构造 | 发射形式 | 语义要点 |
| --- | --- | --- |
| 端口 / 线网 / 寄存器 | `module`、`input`/`output`、`wire`、`reg [w-1:0]` | 无三态、无 `inout`（freeze 侧 `E0003` 拒绝） |
| 组合赋值 | `assign n = expr;` | 纯组合，拓扑序由 freeze 保证无环（`E0012`） |
| 时序块 | `always @(posedge clk)` / `always @(posedge clk or posedge rst)` | 同步或异步复位二选一；单时钟单复位（`E0014`） |
| 位运算 | `&` `\|` `^` `~` | 位宽相同 |
| 算术 | `+` `-`、`n + 1` | 模 `2^w` |
| 移位 | `<<` `>>`、`$signed(x) >>> s` | 逻辑/算术右移显式区分 |
| 比较 | `<`、`$signed(a) < $signed(b)`、`==` | 有/无符号显式区分 |
| 位选 / 拼接 | `src[hi:lo]`、`{high, low}` | 常量下标 |
| 扩展 | `{{N{1'b0}}, src}`、符号位复制 | 零/符号扩展显式展开 |
| 选择 | `(sel ? t : f)` | 无 `case` / `casez` |
| 存储读 | `mem[addr]` | 异步读；`SyncReadMem` 在读级寄存器后取值 |

**子集边界（明确不在内）：** 四态 `X`/`Z`、`initial`、`#delay`、`always @(*)` 的自由顺序块、`case`/`casez` 的优先级语义、多驱动/多时钟、`generate`、参数化模块（`parameter`）、实数/时间类型、SystemVerilog 接口与 `always_ff`/`always_comb` 方言。这些不是「暂未实现」，而是**要么被 freeze 拒绝，要么发射器从不生成**——这一点让子集语义的规模可控，也是方案 C 能成立的前提。

---

## 4. 语义清单：子集语义定义要写什么

若将来要做 RTL 语义层，最小可信定义需要覆盖下列条目（本报告只列清单与风险，不实现）：

1. **两态化**：把 Verilog 的四态收敛为 `BitVec w`（Bitloom 设计里 X/Z 不可达）。这是**假设**，必须写成显式契约而不是默默处理。
2. **非阻塞赋值的沿语义**：`<=` 在沿上采样右值、沿末提交；与 `always` 块内语句顺序无关。等价于「先算次态、再整体提交」。
3. **阻塞赋值**：`assign` 与组合 `always` 内的 `=` 是立即求值，需要依赖序（freeze 已保证无环）。
4. **复位**：同步复位在每个时钟沿优先；异步复位在敏感表里，需要在语义里区分「沿触发」与「电平触发」两种更新。
5. **宽度规则**：Verilog 的表达式位宽推导（上下文决定宽度）是最容易出错的部分；Bitloom 发射器**总是显式展开**扩展与切片，因此语义可以要求「每个表达式位宽自证」，无需实现完整的位宽推导。
6. **有符号性**：只有 `$signed(...)` 包装处进入有符号语义，其余按无符号。
7. **存储**：异步读 `mem[addr]` 在沿内读**旧值**；同步读有 1 沿延迟。越界行为在本仓模型中定义为 0 / 丢弃（属**建模选择**，不是 Verilog 语义）。
8. **层次**：实例是**结构复制**，无参数化、无 `generate`；语义上等价于内联展开。
9. **时间**：无 `#delay`、无 `initial`，因此状态转移是纯函数，不需要时间推进模型。

风险集中在第 2 / 4 / 5 条：它们决定「沿语义」与「表达式语义」是否可信。第 5 条在 Bitloom 里被发射器的显式展开**主动缩小**，这是本仓相对通用 Verilog 前端（如 slang）的结构性优势。

---

## 5. 生态对照

| 工作 | 做法 | 对 Bitloom 的可用点 | 与本 FR 的差异 |
| --- | --- | --- | --- |
| **LeanRTL / LeanHardware**（arXiv 2612.05355） | 用 Lean 4 表示 RTL 语义（LeanRTL），把生成的 Verilog **确定性翻译**进 LeanRTL，再证明 `LeanRTL ⊑ LeanSpec`；翻译器用「Verilog → LeanRTL → Verilog」往返等价做校验 | 提供了「Verilog 子集 → Lean」的现成语义形态与「往返校验」这一验收手段 | 它证的是** refinement**（RTL 细化规格），起点是 LLM 生成的 Verilog；Bitloom 的起点是 FrozenHir，且已有模型级证据链 |
| **Rtl2lean**（arXiv 2607.16855） | 用 PySlang 解析 RTL 为带类型 AST → IR（条件更新归一为选择表达式、按赋值种类保留更新语义）→ Lean 模型 `State/Inputs/Outputs/step`；四层定理库（组合语义 / 时序更新 / 单周期 / 可达性与不变量）；LLM 证明循环，只有内核接受的引理入库 | 四层定理库的分层与 Bitloom M1/M2 的分层几乎同构；「IR 归一为选择表达式」与 Bitloom 冻结 HIR 的思路一致 | 它面向通用 RTL 输入（需要完整 Verilog 前端）；Bitloom 只需覆盖自己的发射子集 |
| **QiMeng-TheoremV**（arXiv 2611.36857） | RTL→Lean 编译器声称较广的 Verilog 语义覆盖，把并行电路映射为依赖序纯函数，保留模块定义以便实例复用 | 印证「依赖序纯函数」是可行方向；模块复用与 Bitloom 的实例扁平化可对照 | 同样以通用 Verilog 为输入；覆盖面越大，TCB 与维护成本越高 |
| **ARCH HDL**（arXiv 2607.23715） | 自建 HDL，运算符在 SMT 层穷举/等价验证（如浮点算子对 IEEE-754 理论做 miter） | 「按算子做 miter」是把等价性拆小的手法 | 它是新语言，不涉及既有 Verilog 子集 |

**共同模式：** 想主张 RTL 级结论，必须有**显式语义表示 + 确定性翻译 + 可复算的校验**三者之一或全部。**共同代价：** 语义定义一旦放宽（四态、位宽推导、`case` 优先级），证明成本非线性上升。

**对 Bitloom 的判断：** 子集已被 freeze 与发射器**结构性压小**（§3），所以将来做语义层的代价远低于通用前端；但仍应作为**独立合同**立项，而不是塞进 FR202 的某个里程碑。

---

## 6. 工作量与风险（S/M/L，不承诺日历）

| 工作项 | 规模 | 主要风险 |
| --- | --- | --- |
| 子集语义（§4 的 1–9 条）写成 Lean 定义 | **L** | 沿语义与非阻塞赋值的等价表述容易「看起来对」；两态化假设必须显式 |
| Verilog → Lean 的确定性翻译（覆盖 §3） | **M** | 需要一个真正的 Verilog 解析器（slang/PySlang 类）或自写受限解析器；后者受发射器稳定性约束 |
| 往返校验（Verilog → Lean → Verilog 或等价性 miter） | **M** | 往返相等不等于语义相等；需要额外论证 |
| 发射器一致性（`emit_expr` ≡ 模型 `expr` 的结构归纳） | **M** | `bitloom-vlog` 与 `bitloom-lean` 是两份 match，需同步维护（可用穷举 match 强制编译期不漏） |
| 参数化宽度（方案 C，已在 M5 落地） | **S** | 只覆盖规格层；生成器仍逐宽度生成 |
| 参数化宽度（方案 A，生成器参数化） | **L** | 破坏「一个 elaborate 一个宽度」的模型/tick 语义；`width > 64` 与 `u64` 仿真不等价 |

**结论：** 语义层（前三行）合计 L，且需要新 AD；宽度参数化用 C 即可获得大部分收益。

---

## 7. 参数化宽度：三个方案

| 方案 | 做法 | 优点 | 代价 / 风险 | 结论 |
| --- | --- | --- | --- | --- |
| **A：生成器参数化** | 生成一次包含 `w : Nat` 参数的 Lean 模型 | 定理真正任意宽度 | 生成器要输出参数化模型；`St`/`In`/`Out` 的字段类型依赖 `w`；与 `bitloom-sim` 的 `u64` 掩码语义在 `w > 64` 时冲突；FR142 公开面变化 | **不选**（本轮） |
| **B：模型内固定为 64 位** | 只在 64 位做定理，用 `setWidth` 桥接到更窄宽度 | 实现最省 | 与生成模型不一致（生成模型是精确 `BitVec w`）；桥接引理本身需要证明，且掩盖宽度差异 | **不选** |
| **C：有限宽度族 + 共享规格库** | 共享库证**任意宽度**的通用引理（计数器算术）；每个宽度实例化两条定理；仍用**各宽度独立生成的模型**做端到端证据 | 生成器不动；每个宽度都有真实模型；通用数学只证一次；可逐步加宽度 | 宽度集合是有限的（1/2/4/8/16/32/64）；库与夹具之间需要逐字节漂移门禁防止走样 | **选 C**（M5 交付） |

**C 的关键约束（写入 M5 门禁）：**

1. 共享库 `crates/bitloom-lean/spec/BitloomWidth.lean` 是**唯一**真源；夹具里的同名文件必须与之**逐字节相同**，否则 `lean-check` 失败。
2. 宽度族定理必须是**由库引理直接实例化**得到的，不允许每个宽度重写一遍证明（否则库就退化成装饰）。
3. 生成器**零改动**：`gen-diff` 仍为 0；宽度族不进入生成模型。
4. 只有 `w = 8` 的实例能桥接到**真实生成模型**（counter 夹具是 8 位）；其余宽度只声明「库在该宽度上成立」，不得表述为「该宽度的 RTL 已生成并验证」。

---

## 8. 宽度实验（9 条定理）

**工程：** `_agile-output/test-artifacts/fr202-m4/experiment/`（自带 `lean-toolchain` = `leanprover/lean4:v4.35.0`、`lakefile.toml`），**不**属于 workspace 构建，也**不是**门禁；它是研究证据。

### 8.1 定义

```lean
def step {w : Nat} (x : BitVec w) : BitVec w := x + 1
def iter {w : Nat} : Nat → BitVec w → BitVec w
  | 0, x => x
  | n + 1, x => step (iter n x)
```

这两条对应生成模型里 `count + 1` 的网与「每沿一步」的 `step`，但**只是数学核心**，不是生成模型本身。

### 8.2 定理与结果

| # | 定理 | 陈述 | 宽度 | 关闭方式 | `#print axioms` |
| --- | --- | --- | --- | --- | --- |
| 1 | `step_def` | `step x = x + 1` | 任意 | `rfl` | 无 |
| 2 | `iter_zero` | `iter 0 x = x` | 任意 | `rfl` | 无 |
| 3 | `iter_succ` | `iter (n+1) x = step (iter n x)` | 任意 | `rfl` | 无 |
| 4 | `iter_add` | `iter (m+n) x = iter m (iter n x)` | 任意 | 闭式 + `BitVec.add_assoc` + `Nat.add_comm` | `propext` |
| 5 | `iter_eq_add` | `iter n x = x + BitVec.ofNat w n` | 任意 | `induction` + `BitVec.ofNat_add_ofNat` 桥接 | `propext` |
| 6 | `step_allOnes` | `step (allOnes w) = 0` | 任意（`w = 0` 单独分支） | `cases w`；`w=0` 用 `decide`，`w+1` 用 `toNat` + `Nat.sub_add_cancel` | `propext`, `Quot.sound` |
| 7 | `iter_period` | `iter (n + k·2^w) x = iter n x` | 任意 | 闭式 + `Nat.add_mul_mod_self_left` | `propext` |
| 8 | `iter_256_bitvec8` | `iter 256 (0 : BitVec 8) = 0` | 8 | `decide` | 无 |
| 9 | `iter_16_bitvec4` | `iter 16 (0 : BitVec 4) = 0` | 4 | `decide` | 无 |

### 8.3 实验得出的三条事实（M5 采用的依据）

1. **通用算术确实只需证一次。** 第 4、5、7 条对任意 `w` 成立，`BitVec.ofNat_add_ofNat` 是唯一需要的桥接引理；没有引入 mathlib。
2. **`w = 0` 是真实边界，不是伪问题。** `BitVec 0` 是单元素类型，`step_allOnes` 在 `w = 0` 时平凡但**不能**用 `w+1` 分支的算术证明；`cases` 分支加 `decide` 是最短路径。
3. **`decide` 足以关闭具体宽度实例。** 256 步 8 位展开与 16 步 4 位展开都由内核求值完成，**没有** `bv_decide`、没有 `_native.bv_decide.ax_*`；代价是需要 `set_option maxRecDepth 10000`（与生成模型同一约定）。

---

## 9. 对 M5 的输入

- 共享库取第 1、2、3、4、5、6、7 条（7 条任意宽度引理），命名保持 `iter_zero` / `iter_succ` / `iter_add` / `iter_eq_add` / `step_allOnes` / `iter_period` / `step_def`。
- 第 8、9 条（具体宽度 `decide`）**不进库**，它们是实验证据；M5 在每个宽度各写两条实例化（闭式 + `decide`）。
- M5 的宽度集合：`1 / 2 / 4 / 8 / 16 / 32 / 64`；只有 `w = 8` 允许桥接到真实生成模型。
- 门禁：库与夹具副本逐字节漂移检查（`lean-check`）、新增定理纳入 `#print axioms`（`EXTRA_THEOREMS`）、pack 复制新增源文件（`EXTRA_LEAN`）。

---

## 10. 未覆盖与不宣称

- **不**给出 Verilog 子集语义，**不**证明发射器与模型一致，**不**宣称 RTL 等价。
- **不**实现方案 A（生成器参数化）；`width > 64` 与 `u64` 仿真的等价性仍未声明。
- 实验只覆盖「加一计数器」的算术核心；乘加、饱和、浮点、跨时钟域均未涉及。
- 外部工作（§5）为公开论文的自述，用于定位与对照，**未**在本仓复现其工具链，也未对其覆盖面做独立核验。
- 本报告**不**触发 FR142 登记（无论文外的 API 变更），**不**改任何包版本。

---

## 11. 引用

- FR202 能力与宣称纪律：[`docs/fr202-lean4-model-proof.md`](../../../docs/fr202-lean4-model-proof.md)（M1 §1–§7、M2 §12、M3 §13）
- 实验与证据：[`_agile-output/test-artifacts/fr202-m4/`](../../test-artifacts/fr202-m4/)（`experiment/` + `width-build.txt`、`width-axioms.txt`）
- 发射器事实来源：`crates/bitloom-vlog/src/lib.rs`（`emit_expr` / `emit`）、`crates/bitloom-hir/src/lib.rs`（`freeze` 拒绝面 `E0002`–`E0015`）
- 生态：[LeanHardware / LeanRTL, arXiv:2612.05355](https://arxiv.org/abs/2612.05355)；[Rtl2lean, arXiv:2607.16855](https://arxiv.org/abs/2607.16855)；[QiMeng-TheoremV, arXiv:2611.36857](https://arxiv.org/abs/2611.36857)；[ARCH HDL, arXiv:2607.23715](https://arxiv.org/abs/2607.23715)
