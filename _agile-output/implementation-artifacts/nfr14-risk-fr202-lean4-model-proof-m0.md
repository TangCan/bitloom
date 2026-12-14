# NFR14 风险记录 — FR202（草稿）FrozenHir → Lean 4 模型与内核检查证明（M0）

> **权威：** PRD NFR14；AD-28；ADR 桥接：`docs/fr202-lean4-model-proof.md`（草稿）。  
> **前置：** 无（M0 不依赖 Phase 12–24 任一 FR 的关闭状态；与 FR100 / FR119 / FR85 / FR112 / FR103 / FR137 / FR164 **互不替代**）。  
> **门禁：** 无本有效记录 ⇒ **不得**将 FR202 的 M1 及以后标 `ready`；M0 已按本记录实现，但**不**等于 FR202 立项获批。  
> **隔离：** ≠ FR100 F1-(i)；≠ FR119 SymbiYosys；≠ FR85 SVA；≠ FR112 / FR159；≠ FR103 双模型；≠ FR137 / FR164 CIRCT·firtool 门禁。

---

### 元数据

| 项 | 填写 |
| --- | --- |
| 覆盖 FR / Epic | FR202（草稿）/ 未立项；NFR14；对照 FR100、FR119、FR85、FR112、FR103、FR142 |
| 记录日期 | 2026-12-14（M0）；2026-12-14 追加 M1 |
| 状态 | **M1 implemented（未 commit、未 publish）**；FR202 本身仍为 **draft** |
| 选定绑定 | **(B) Lean 4 模型级证明绑定**（模型由 FrozenHir 机械生成；证明为手写规格 + 内核检查） |

### (a) 上游约束

- **不关闭任何既有 FR：** FR100 F1-(i) 有界穷举、FR119 `sby`、FR85 SVA、FR112/FR159 MemRead≡tick 均保持原状；Lean 路径**不是**它们的替代或升级。
- **不扩大产品能力面：** 单模块 / 无存储 / 无异步复位 / 无层次化的边界沿用 `docs/backend-boundary-evidence-2026-09-20.md` 与 `docs/fr47-dual-sim-generation.md`。
- **AD-6：** 设计 crate 只依赖 `bitloom-prelude`；`bitloom-lean` 是 toolchain 侧 crate，**不得**被设计 crate 依赖。
- **AD-5 / AD-16：** Lean 模型是 Artifact 的一种，不改变双模型口径，不替换 generated FL 或 cycle 路径。
- **AD-28：** 本记录即 NFR14 风险门禁；未登记不得继续 M1+。
- **FR142：** 新增 crate 与 CLI 动词已作为 additive / minor 登记于 `docs/public-api-1-0-surface.md`；扩表面**不**等于 FR202 交付。
- **品牌：** Bitloom / `bitloom-*`；`bitloom-lean` 在 M0 **未发布**到 crates.io（并保持 FR149 的 `cargo publish --workspace --dry-run` 闭包可过）。
- **工具钉：** Lean `leanprover/lean4:v4.35.0`（`lean-toolchain`）；Rust 1.97.1（`rust-toolchain.toml`）；**不**引入 Mathlib；`sby` / `z3` / `yosys` / `firtool` 与本路径无关。

### (b) 工作量与范围带（S/M/L，不承诺日历）

- **M0（本次）：S–M。** 生成器（`crates/bitloom-lean`，约 800 行含诊断）、1 个设计夹具（`examples/lean_counter`）、1 个 Lean fixture（模型 + 手写规格 + 4 定理 + 公理审计）、1 个独立门禁脚本。
- **M1：M。** 补齐剩余 10 个表达式（`Ult`/`Slt`/移位/切片/拼接/扩展）与 3–4 个 IP 的组合层性质；每个表达式需一条「Lean 表达式 ↔ 生成 RTL 表达式」的组合等价定理。
- **M2：M–L。** 不变量归纳（`sby`/BMC 找不变量，Lean 证归纳步）；成本主要在规格与不变量设计，而非 tactic。
- **M3：S（打包）/ M（内容）。** 证明携带 IP 包与 `docs/ip/*` 声明卡。
- **M4：L（研究）。** Verilog 子集语义 / 结构等价；**不承诺产品化**。
- **假设：** 默认 `just test` / `just check` **不**依赖 Lean；`lean-check` 为独立门禁，缺工具即可读失败。

### (c) 禁止的静默降级清单

- 不得在缺本记录时把 M1+ 标 `ready`。
- **不得**以 Lean 证明冒充 RTL 正确性、全芯片/协议级正确性、或「已流片签核」。
- **不得**以 FR202 关闭 / 代替 FR100、FR119、FR85、FR112、FR159、FR103、FR137、FR164。
- **不得**把「`sby` 找到不变量」表述为「`sby` 证明了性质」；归纳步必须由 Lean 复核，且不变量充分性须标注为**假设**。
- **不得**生成与 HIR 同源的「规格」并宣称功能正确（同义反复）。
- **不得**让 Lean 模型与 Rust `tick` 的 `u64` 截断差异被隐去：`width > 64` 时二者不等价，文档与证据必须写明。
- **不得**在缺 `lean`/`lake`/`cargo`、版本不符、或 `BITLOOM_LEAN_FORCE_MISSING=1` 时**静默成功**。
- **不得**允许 `sorry` / `admit` / 新 `axiom` 声明进入 fixture 证明；公理超出白名单（`propext`、`Quot.sound`、`Classical.choice`、`Lean.ofReduceBool`、`Lean.trustCompiler`、`Lean.trustLevel`）即失败。
- **不得**把生成物漂移（fixture 与 `gen-lean` 输出不一致）当作通过。
- **不得**声称「每个 IP 都有证明」；M0 只有 1 夹具 / 4 定理。
- **不得**把本记录当作 FR202 立项批准或 Phase 25 已开。

### (d) 负责人

- Richard（Dev）— NFR14 责任人；FR202 草稿作者。
- 备份 / 升级路径：需要改写 AD-5 / AD-16、需要发布 `bitloom-lean`、需要扩大能力面（层次化/存储/异步复位）、或需要把 Lean 引入默认 CI 时，升级至架构（AD-28）维护者 / Correct Course 批准人。

---

### 绑定路径（本记录钉死）

| 分支 | 内容 | 本记录 |
| --- | --- | --- |
| **(B) Lean 4 模型级证明** | FrozenHir → Lean 模型（机械生成）；手写独立规格；`bv_decide`/`simp`/归纳关闭；`#print axioms` 审计；独立 `just lean-check` | **选定 = M0 完成面** |
| (A) SMT / `sby` 证书导入 Lean | 把 `smtbmc` 的 UNSAT 变成 Lean 可复检证书 | **未选**（`sby` 不产出可导入证书；成本/收益不成立） |
| (C) Verilog→Lean 语义（结构等价） | 自建或引入 LeanRTL 类 Verilog 语义 | **未选**（研究级；新 TCB） |
| (D) 证明 Rust `tick` | 形式化 Rust 解释器 | **禁止**（TCB 不可接受；`width > 64` 命题为假） |

### 选定 (B) — 版本 / 义务 / 夹具 / 可复现

| 项 | 钉死 |
| --- | --- |
| **工具** | `lake` + `lean`（随 `lean-toolchain` 解析）；`bv_decide` 使用 Lean 随附 CaDiCaL；**不**要求 `sby`/`z3`/Mathlib。 |
| **版本义务** | 脚本先 `lake env lean --version` 校验含 `4.35.0`；不符即 **exit ≠ 0**。升级 Lean 必须重跑公理审计并更新 `docs/fr202-*`。 |
| **证明义务** | ≥1 条**独立规格**（非同源）性质；实测公理必须记录；`sorry`/`admit`/新 `axiom` 一律失败；生成物与检出物 `diff` 必须为空。 |
| **夹具范围** | `crates/bitloom-lean/fixtures/fr202_counter/`：`LeanCounter.lean`（生成）、`CounterSpec.lean`（手写规格）、`Proofs.lean`（4 定理）、`Axioms.lean`（公理审计）、`lakefile.toml`、`lean-toolchain`。 |
| **产品入口** | `just lean-check` / `scripts/lean-check.sh`。**不**并入 `just test` / `just check`；与 FR119 的 `formal-sby-check` 并列而非嵌套。 |
| **CI / 本地可复现** | 本地：安装 Lean 4.35.0 后跑通；`BITLOOM_LEAN_FORCE_MISSING=1` 强制缺失路径。CI：默认工作区测试**不**依赖 Lean。 |
| **失败语义** | 缺工具 / 版本不符 / 漂移 / `sorry` / 未知公理 → 可读错误 + 非零退出；**禁止 silent 成功**。 |

### M0 关闭条件（勾选）

- [x] `FrozenHir → Lean` 生成器（单模块子集，越界有诊断码）
- [x] 钉死工具链下 `lake build` 通过
- [x] ≥1 条独立规格性质 + `#print axioms`（4 定理；公理实测 `propext` / `Classical.choice` / `Quot.sound`）
- [x] 独立 `just lean-check`；缺工具非零；未接入默认 `just test`
- [x] FR142 登记（additive / minor）
- [x] 本 NFR14 记录

---

### M1 范围与关闭条件（2026-12-14 追加）

**M1 范围：** 20 个 `AssignExpr` 全覆盖（穷举 match + 逐变体发射测试）；5 类 `Stmt` 全覆盖（`Instance` 扁平化、`MemDecl`/`MemWrite`/`SyncReadMem` 读级、`init`）；4 个 IP 夹具（`fr202_counter`、`fr202_sync_fifo`、`fr202_timer`、`fr202_crc8_lut`）各带手写独立规格与 ≥1 条核心定理，共 18 条定理。

**M1 新增失败语义：**

- `E0014` 多时钟/多复位（实例连接链上出现第二个时钟域）→ 非零、不生成模型；freeze 侧对单模块双时钟先以 `rhdl::E0120` 拒绝。
- `E0015` 扁平化命名冲突 / 存储规模超限（init > 65536 词、地址 > 32 位）→ 非零、不生成。
- `E0012` 组合环（含跨实例）→ 非零、不生成不可收敛模型。
- 门禁脚本改为**数据驱动多夹具**：`fixtures/*/fixture.env` 决定包名、模型文件、定理清单与前缀；新增夹具不改脚本。

**M1 边界（不得越界宣称）：**

- 层次化是**模型层扁平化**，`bitloom-sim` 的 `Sim::new` 明确拒绝层次化，因此**没有** `tick` 预言机；不得表述为「层次化仿真与 RTL 等价」。
- 存储：`Mem` 异步读、`SyncReadMem` 读延迟 1 沿、单写口、复位不清存储；越界读 0 / 越界写丢弃。双端口存储、实例参数（`params`）未建模。
- `width > 64` 时 `BitVec` 与 `u64` 仿真不等价，**不**声明等价性；TCM 仍只来自 Lean 内核。
- 生成文件固定 `set_option maxRecDepth 10000`、结构体仅 `deriving Repr`；这是生成约定，不构成语义。

**M1 关闭条件（勾选）：**

- [x] 20 个 `AssignExpr` 逐一有生成覆盖 + 穷举 match（编译期不漏类型）
- [x] 5 类 `Stmt` 覆盖（含实例扁平化与存储）
- [x] 4 个夹具 `lake build` 通过；规格手写、非同源；`#print axioms` 仅标准公理、无 `sorry`
- [x] 逐夹具 `gen-diff` 为 0；sorry/axiom 扫描干净；缺工具仍非零；默认 `just test` 不依赖 Lean
- [x] FR202 写明 M1 覆盖范围、仍不支持项与宣称口径；FR142 注明无新增符号
- [x] M1 证据归档 `_agile-output/test-artifacts/fr202-m1/`

---

### M2 范围与关闭条件（2026-12-14 追加）

**M2 范围：** 把 M1 的有界性质提升为**无界归纳**性质。3 个夹具（`fr202_counter` / `fr202_sync_fifo` / `fr202_timer`）各新增 `Induction.lean` + `InductionAxioms.lean` + `induction.env`，共 16 条定理；无界量化由 `induction` 关闭，归纳步在**有限闭式**目标上用 `simp` / `decide` 关闭。

**M2 新增失败语义（门禁 `scripts/lean-induction-check.sh`）：**

- `sorry` / `admit` / `axiom` 声明出现在归纳模块 → 非零。
- `#print axioms` 出现 `sorryAx` → 非零。
- `#print axioms` 出现 `_native.bv_decide.ax_*` → 非零（Lean 4.35.0 的 `bv_decide` 经 `Lean.Meta.nativeEqTrue` 追加「编译执行证书 = true」公理；归纳证明不得借此关闭）。
- 白名单外公理 → 非零；`lake`/`lean` 缺失或 `BITLOOM_LEAN_FORCE_MISSING=1` 或版本与 `lean-toolchain` 不符 → 非零。
- 缺 `induction.env` 对应文件（`Induction.lean` / `InductionAxioms.lean`）→ 非零。

**M2 边界（不得越界宣称）：**

- **不变量发现存在工具缺口**：本沙箱 `sby` / `yosys` / `z3` 均缺失，不变量全部手工构造；**没有** `sby` 证据，也不得表述为「sby 证明」。门禁每次运行打印该缺口。
- 归纳步只对**有限闭式字母表**穷举（FIFO 1024 组合）；存储内容、32 位数据通路等巨大状态空间的 k-归纳**未交付**。
- timer 只证到期语义的**负面一半**（无配置不触发）与复位支配；**正面到期**（到 `COMPARE` 触发一次并自停）需要 CSR 驱动模型，未覆盖。
- FIFO 只证容量与指针/占用一致性；**数据完整性**未证。
- `fr202_crc8_lut` 无 M2 定理（M1 的读延迟契约仍在）。
- 全部定理仍只关于 Lean 模型，不是 RTL 等价；M2 不改 Rust 与公开 API，不触发 FR142 登记。

**M2 关闭条件（勾选）：**

- [x] 3 个夹具给出无界归纳陈述，前置条件写明（从 `reset` 起 / 输入类固定）
- [x] 归纳步由 `induction` + `simp`/`decide` 关闭；未用 `sorry`、未新增 `axiom`
- [x] `#print axioms` 只剩 `propext` / `Quot.sound` / `Classical.choice`；无 `_native.bv_decide.ax_*`
- [x] 独立入口 `just lean-induction-check`；缺工具仍非零；默认 `just test` 不受影响
- [x] FR202 §12 写明已证无界性质、前置条件、未覆盖部分；FR142 无新增符号
- [x] M2 证据归档 `_agile-output/test-artifacts/fr202-m2/`

---

### M3 范围与关闭条件（2026-12-14 追加）

**M3 范围：** 把 M1/M2 的模型级证明变成**证明携带包**。2 个夹具（`fr202_counter` / `fr202_sync_fifo`）各新增 `pack.env`，由 `scripts/lean-pack.sh` 产出 `_agile-output/proof-packs/<pack>/`（`src/` 逐字节副本 + `axioms.txt` + `CLAIMS.md` + `MANIFEST.json` + `MANIFEST.sha256` + `recheck.sh` + `evidence/`），并各配一份 `docs/ip/` 声明卡（可说 / 须限定 / 禁止说）。入口 `just lean-pack`（重建）与 `just lean-pack-check`（校验）。

**M3 新增失败语义（`scripts/lean-pack.sh`，build 与 check 两种模式）：**

- `lake` / `lean` / `sha256sum` / `python3` 缺失，或 `BITLOOM_LEAN_FORCE_MISSING=1`，或版本与 `lean-toolchain` 不符 → 非零。
- 定理在 `#print axioms` 捕获里缺行；`sorryAx`；`_native.bv_decide.ax_*`；白名单外公理 → 非零。
- 包内文件哈希与 `MANIFEST.json` 不符；`MANIFEST.json` 与 `MANIFEST.sha256` 不符；manifest 列出缺失文件或包内有多余未登记文件 → 非零。
- 包内 `src/` 与夹具同名文件**不逐字节相同**（陈旧副本，即便哈希自洽）→ 非零。
- `axioms.txt` 与重新 `#print axioms` 的捕获**不逐字节相同**（即便哈希自洽）→ 非零。
- `CARD` 指向的声明卡不存在 → 非零；`pack.env` 缺键 / 指向不存在的夹具文件 → 非零。
- `--check` 模式下包目录缺失 → 非零（不静默重建）。

**M3 边界（不得越界宣称）：**

- 包证明的仍是 **Lean 模型**；不涉及生成的 Verilog/FIRRTL/Chisel/SystemC，也不涉及 Rust `tick`。
- 包是内容可复检的证据，**不是签名制品**；`recheck.sh` 需要同版本 Lean 4.35.0 + `lake` 才算真复检，缺工具即失败。
- 只有 counter / sync_fifo 两个包；timer（无 CSR 驱动模型）与 crc8_lut（无 M2 定理）**没有**包，不得表述为「全部 IP 都有证明包」。
- 定理清单**继承** `fixture.env` / `induction.env`，包不能自增定理；`pack.env` 只描述打包元数据。
- 包内不含任何 `sby` / Yosys / z3 证据；不变量仍手工构造。
- M3 不改 Rust 生成器与公开 API（FR142 无新增符号）、不改包版本、不发布。

**M3 关闭条件（勾选）：**

- [x] 2 个夹具各有 `pack.env`；包自包含且与夹具逐字节同步
- [x] `just lean-pack` 确定性可重建（连续两次 `MANIFEST.sha256` 不变）
- [x] `just lean-pack-check` 全绿；篡改、自洽哈希下的公理漂移、陈旧副本、缺工具、`FORCE_MISSING` 全部实测非零
- [x] 定理清单从 M1/M2 env 继承；公理策略与既有门禁一致
- [x] 两份声明卡写明「可说 / 须限定 / 禁止说」；FR202 §13 与 §11 / §7 同步
- [x] M3 证据归档 `_agile-output/test-artifacts/fr202-m3/`

---

### M4 范围与关闭条件（2026-12-14 追加，研究里程碑）

**M4 范围：** 研究 Verilog 子集语义与参数化宽度的可行路径，不交付产品能力。产出：研究报告（子集清单反推自 `bitloom-vlog` 发射面、语义清单 9 条、生态对照 LeanRTL/LeanHardware · Rtl2lean · QiMeng-TheoremV · ARCH HDL、代价分级、参数化宽度三方案）、独立 Lake 宽度实验（9 条定理）、FR202 §14 与本记录。

**M4 结论（对后续里程碑有约束力）：**

- **RTL 语义层不并入 FR202**：需要 Verilog 子集语义、翻译器与往返校验，属独立合同；不得以 M1–M3 的模型级定理冒充 RTL 定理。
- **参数化宽度选方案 C**（有限宽度族 + 共享规格库，生成器不动）；方案 A（生成器参数化）与方案 B（固定 64 位 + `setWidth` 桥接）被否，理由记录在报告 §7，后续不得在未改合同的情况下悄悄改选。
- 共享库必须是**唯一真源**，夹具副本逐字节一致；宽度族定理必须由库引理**直接实例化**，不得逐宽度重写证明。
- 只有 `w = 8` 的实例可桥接真实生成模型；其他宽度的结论只在库/规格层成立。

**M4 新增失败语义：**

- 实验结果必须由 Lean 内核检查；`#print axioms` 只允许 `propext` / `Quot.sound` / `Classical.choice`，无 `sorry`、无 `_native.bv_decide.ax_*`。
- 宽度实验是**独立 Lake 包**，不进入 workspace 构建、不进入默认门禁；把研究实验当作产品门禁属于越界。
- 报告中的外部工作只能按其公开自述引用，未复现即不得声称「已对照实现」或「覆盖面对等」。

**M4 边界（不得越界宣称）：**

- 不提供 Verilog 语义、不证明发射器一致、不做结构等价、不宣称参数化生成。
- `width > 64` 的模型与 `u64` 仿真等价性仍未声明；多时钟 / CDC / 时序 / PPA 未覆盖。
- 实验只覆盖「加一计数器」的算术核心（`step` / `iter` / 周期 / 全一值），不涉及乘加、饱和、浮点、跨时钟域。
- M4 无 Rust 改动、无公开符号变化（不触发 FR142）、不改包版本、不发布。

**M4 关闭条件（勾选）：**

- [x] 研究报告交付（子集清单 + 语义清单 + 生态对照 + 代价分级 + 三方案取舍）
- [x] 9 条宽度定理在独立 Lake 包内通过内核检查；公理面记录
- [x] 方案 C 的约束（唯一真源、直接实例化、`w = 8` 桥接限制、生成器不动）写明并交给 M5
- [x] FR202 §14 与 §11 / §7 同步；本记录追加 M4 节
- [x] M4 证据归档 `_agile-output/test-artifacts/fr202-m4/`

---

## 门禁一句话

**缺本记录 ⇒ 不得把 FR202 M1+ 标 `ready`；M0 的实现也不构成 FR202 立项获批。**  
**FR202 完成面 = (B) Lean 4 模型级证明；不得以 Lean 证明冒充 RTL 正确性；不得以本 FR 关闭 FR100 / FR119 / FR85 / FR112 / FR159 / FR103 / FR137 / FR164；缺工具不得 silent 成功；M2 归纳定理不得依赖 `_native.bv_decide.ax_*` 或 `sorryAx`；M3 证明包不得在哈希自洽的前提下携带与夹具不同步的副本或与重建捕获不同的 `axioms.txt`；M4 的研究结论不得被读成 RTL 语义、发射器一致或参数化生成能力。**

---

### 引用

- AD-28 — 风险门禁（NFR14）；AD-6 — 依赖方向；AD-5 / AD-16 — 双模型与 Artifact
- PRD：FR202（草稿）、NFR14；对照 FR100、FR119、FR85、FR112、FR103、FR142
- 能力与宣称口径：`docs/fr202-lean4-model-proof.md`
- API 表面：`docs/public-api-1-0-surface.md`（`bitloom-lean` / `gen-lean` 小节）
- 边界：`docs/backend-boundary-evidence-2026-09-20.md`；`docs/fr47-dual-sim-generation.md`
- 证据：`_agile-output/test-artifacts/fr202-m0/`（M0）、`_agile-output/test-artifacts/fr202-m1/`（M1）、`_agile-output/test-artifacts/fr202-m2/`（M2 无界归纳）、`_agile-output/test-artifacts/fr202-m3/`（M3 证明包）、`_agile-output/test-artifacts/fr202-m4/`（M4 研究实验）
- 研究：`_agile-output/planning-artifacts/research/technical-fr202-m4-verilog-subset-parametric-width-2026-12-14/research.md`
- 证明包：`_agile-output/proof-packs/fr202-counter-proof-pack/`、`_agile-output/proof-packs/fr202-sync-fifo-proof-pack/`；声明卡 `docs/ip/fr202-counter-proof-pack.md`、`docs/ip/fr202-sync-fifo-proof-pack.md`
