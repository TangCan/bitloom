# FR202（草稿）— FrozenHir → Lean 4 模型与内核检查证明（M1 + M2）

> **状态：草稿 / 未经 Correct Course 批准。** 本文**不**关闭任何既有 FR，**不**构成 Phase 25 立项，**不**改写 AD-5（双模型）、AD-16（Artifact）、AD-27（Chisel）口径。
> **范围：** M0 + M1（全部 20 个 `AssignExpr`、全部 5 类 `Stmt`、层次化扁平化、存储、4 个 IP 夹具）+ M2（3 个夹具、16 条**无界归纳**定理，见 §12）+ M3（2 个证明携带包，见 §13）+ M4（Verilog 子集与参数化宽度研究，9 条宽度定理，见 §14）。整个 Phase24（FR192–FR201）已结项，与本 FR 无依赖关系。
> **编号：** FR201 / NFR99 已被 Phase24 占用；本 FR 草稿建议在 Phase 25 正式登记时使用 **FR202**，并配 NFR14 风险记录（见 [`nfr14-risk-fr202-lean4-model-proof-m0.md`](../_agile-output/implementation-artifacts/nfr14-risk-fr202-lean4-model-proof-m0.md)，M1 / M2 / M3 / M4 增补在同文件末节）。
> **能力边界与宣称纪律**以本文为准；任何对外表述必须落在「可说」列，并附证据路径。

## 1. 能力（M1，已实现于本仓）

| 能力 | 入口 | 产物 |
| --- | --- | --- |
| FrozenHir → Lean 4 状态转移模型 | `cargo bitloom gen-lean --package <pkg> --out-dir <dir>`；库 API `bitloom_lean::{emit, emit_source, emit_project}` | `<Abi>.lean`：`St` / `In` / `Out` / `Nets` / `reset` / `nets` / `out` / `step`（含存储时另生成 `memGet` / `memSet`） |
| 表达式覆盖 | 生成器 `Design::expr` 的**穷举 match**（无通配符） | 20/20 `AssignExpr`；新增变体即编译错误 |
| 语句覆盖 | `walk()` 分派 | 5/5 `Stmt`：`WireDecl` / `RegDecl` / `Process`（组合 + 时序）/ `Instance`（扁平化）/ `MemDecl` |
| 层次化 | `Stmt::Instance` → 前缀扁平化（`u0_` 风格） | 单状态机；子模块端口变父作用域网，子模块寄存器进同一 `St` |
| 存储 | `MemDecl` / `MemWrite` / `MemRead` | `St` 中的 `Array (BitVec w)`；`Mem` 异步读、`SyncReadMem` 一个隐藏读级（读延迟 1 沿）；`init` 变 `reset` 的数组字面量 |
| Lean 工具链钉死 | 四个夹具的 `lean-toolchain` | `leanprover/lean4:v4.35.0` |
| 独立规格（手写，非同源） | `fixtures/*/{CounterSpec,FifoSpec,TimerSpec,CrcSpec}.lean` | 4 个夹具各一套闭式规格 |
| 内核检查性质 | `fixtures/*/Proofs.lean` | 18 条定理（§4） |
| 公理审计 | `fixtures/*/Axioms.lean`（M1）、`fixtures/*/InductionAxioms.lean`（M2） | `#print axioms` 输出 |
| 独立门禁 | `just lean-check`（`scripts/lean-check.sh`） | 逐夹具：生成物漂移 diff、`lake build`、公理审计；缺工具非零 |
| 无界归纳性质（M2） | `fixtures/*/Induction.lean`；门禁 `just lean-induction-check` | 16 条定理（§12）：`induction` 关闭无界量化，归纳步用 `simp` / `decide` 的有限闭式穷举 |

**M1 子集与边界（生成器强制，越界即报错，不猜测语义）：**

| 覆盖 | 说明 |
| --- | --- |
| 全部 20 个 `AssignExpr` | `Ref` `Lit` `Inc` `Add` `Sub` `And` `Or` `Xor` `Shl` `Shr` `Ult` `Slt` `Sar` `Slice` `Concat` `ZeroExtend` `SignExtend` `Eq` `Mux` `MemRead` |
| 全部 5 类 `Stmt` | `WireDecl` / `RegDecl`（含 `has_enable`）/ `Process` / `Instance` / `MemDecl` |
| 层次化 | 扁平化为单状态机；实例路径前缀确定性命名；命名冲突报 `E0015` |
| 存储 | `Mem`（异步读）/ `SyncReadMem`（读延迟 1 沿，隐藏读级）；`init`（≤ 65536 词）；写使能、越界写丢弃、越界读 0 |

**仍不支持（明确拒绝或明确不建模）：**

- 多时钟 / CDC：仅一个根时钟 + 一个同步高有效复位；实例连接链上第二个时钟/复位 `E0014`（freeze 侧已先以 `rhdl::E0120` 拒绝单模块双时钟）；
- `async_reset` 寄存器 `E0005`；`InOut` / `Analog` `E0003`；
- 组合环 `E0012`（拒绝生成不可收敛的模型）；
- `width > 64` 的「模型 ≡ `bitloom-sim`」等价性**不作声明**（见 §2 第 3 条）；
- 层次化**没有 `tick` 预言机**：`bitloom-sim` 的 `Sim::new` 明确拒绝层次化（`hierarchical simulation is unsupported`），因此实例扁平化后的模型只有 Lean 侧证据，没有 Rust 仿真对照；
- 存储初值的「面积/时序」含义、双端口/多写口存储。

## 2. 语义约定（与 `bitloom-sim` 的 `tick` 对齐）

1. `step i s` = 一个上升沿：先按 `s` 求组合网（`nets i s`），再算次态 `s'`（同步高有效复位优先），最后以 **`s'`** 求输出（组合收敛）。与 `tick` 的「组合收敛 → 时序边沿 → 再收敛」一致（`crates/bitloom-sim/src/lib.rs` 的 `tick` / `tick_sequential`）。
2. `has_enable` 寄存器按根模块 `en` 输入门控；`reset` 为同步高有效清零。
3. 位宽用 `BitVec w`（**精确**）；Rust `tick` 用 `u64` 并掩码，`w <= 64` 时二者数值一致，`width > 64` 时**不等价**。因此本 FR **不**提供「Lean 模型 ≡ Rust 仿真」的定理。
4. **存储读语义**：`MemRead` 读**边沿前**的数组（读先于写）；写在该沿末提交；`SyncReadMem` 的目标寄存器取**上一沿**采样值（隐含读级），`Mem` 为同沿组合读；越界读返回 0、越界写丢弃（`memGet` / `memSet`）。
5. **复位与存储**：复位沿**不清除**存储内容（与 `bitloom-sim` 一致），只清寄存器；`reset` 常量里的存储字段表示**初值内容**，因此 `step` 的复位分支写 `s.«mem»` 而不是 `reset` 的存储字段。
6. **实例扁平化**：子模块输入端口变父作用域别名网（`u0_port := parent_net`），输出端口变父网驱动源；同一层次内的组合依赖按拓扑序求值，跨实例组合环会被 `E0012` 拒绝。
7. 生成文件顶部固定 `set_option maxRecDepth 10000`（数十网的结构体派生 `Repr` 需要更深展开）；结构体只 `deriving Repr`，不派生 `DecidableEq`（大结构派生会显著拖慢 `lake build`，且证明不需要）。

## 3. 非能力（明确不做，也不宣称）

- 不证明生成的 Verilog / FIRRTL / Chisel / SystemC 与 Lean 模型等价（需要 RTL 语义，属研究级；FR137/FR164 的 firtool 门禁与之无关）。
- 不证明 Rust `tick` 解释器或 rustc 语义（TCB 不可接受，且 `width > 64` 时命题为假）。
- 不覆盖多时钟 / CDC / 亚稳态 / 时序 / PPA。
- 不覆盖异步复位、HLS 调度、参数化宽度定理、双端口存储语义。
- 不承诺「每个 IP 都有证明」；M1 只有 4 个夹具、18 条定理，且定理以**复位契约 / 独立闭式规格**为主，不是 IP 功能完整正确性。

## 4. 夹具与已交付性质

4 个夹具，每个都有手写独立规格与至少一条核心定理；全部 `lake build` 通过、`#print axioms` 无 `sorryAx`、无白名单外公理。

| 夹具 | 设计（来源） | 覆盖点 | 定理数 | 代表定理 |
| --- | --- | --- | --- | --- |
| `fr202_counter` | `examples/lean_counter` | 基础时序 + 组合；M0 回归 | 4 | `run_matches_spec`（`n` 个使能周期后 `count = n mod 256`） |
| `fr202_sync_fifo` | `bitloom_prelude::ip::SyncFifo` | `MemDecl`（异步读）+ 写 + 计数/指针算术 + `Mux`/`Eq` | 5 | `empty_iff_occupancy_zero`（`empty` ⇔ 占用为 0）、`idle_keeps_occupancy` |
| `fr202_timer` | `bitloom_prelude::ip::Timer` | **层次化**（`Timer` + CSR 叶）、`Slice`、32 位算术 | 4 | `reset_is_zero_state`（复位沿 ≡ 手写零状态）、`reset_cancels_match_event` |
| `fr202_crc8_lut` | `bitloom_prelude::ip::Crc8Lut` | `SyncReadMem` + `init` + **读延迟 1 沿** | 5 | `read_latency_one`（复位后下一边沿 `q = lut[1] = 0x07`）、`lut_zero_address` / `lut_one_address` |

> 计数器夹具的 `ovf` 在输出阶段采样（post-edge），规格写作「`ovf` 有效 ⇒ **下一次**自增回绕」，不是「当前状态等于 255」。该差异是建模时被 `bv_decide` 反例发现并修正的，记录在此避免后来者误当等价。
>
> FIFO / Timer / CRC 的规格是**手写闭式**（容量、位段、LUT 项值），不复用生成的 `nets`；`read_latency_one` 之所以成立，正是因为模型显式带了读级字段——规格先写「一拍延迟」，再由模型证明，而不是反过来从模型抄语义。

## 5. 可信基础（TCB）

证明的可信度**只**来自 Lean 内核检查，边界如下：

| 层 | 内容 | 由谁保证 |
| --- | --- | --- |
| 命题与规格 | 4 份 `*Spec.lean` 手写规格 | **人工**（review；机器只检查定理，不检查规格是否符合意图） |
| 模型 | `<Abi>.lean` 由 FrozenHir 机械生成（含扁平化、读级） | 生成器代码 + `gen-diff` 漂移门禁 |
| 证明项 | `Proofs.lean` | Lean 4.35.0 内核 |
| 公理 | 实测：`propext`；部分定理另含 `Classical.choice`、`Quot.sound` | `#print axioms`（`Axioms.lean`） |
| 求解器 | `bv_decide` → 位爆破 → CaDiCaL → LRAT → Lean 内 LRAT 检查 | 内核 + LRAT 证书（若信任编译检查结果则引入 `Lean.ofReduceBool`；本夹具实测输出**未**出现该公理，版本升级后须重新审计） |
| 求解器（M2） | **不使用** `bv_decide` 关闭归纳步 | 4.35.0 的 `bv_decide` 通过 `Lean.Meta.nativeEqTrue` 把「编译执行证书 = true」作为**新公理**（`*_native.bv_decide.ax_*`）加进环境（见 `Lean/Meta/Native.lean`）。M2 归纳步因此改用 `decide` 的有限闭式穷举 + `simp`，公理面只剩 `propext` / `Quot.sound` / `Classical.choice`；门禁显式拒绝 `_native.bv_decide.ax_*` |
| **不在 TCB** | 生成的 RTL、firtool、Yosys、`sby`、Rust `tick` | — |

**HIR 侧前提**（`crates/bitloom-hir/src/lib.rs`）：`freeze()` 已消除重复驱动、归一化「最后赋值优先」、校验宽度非零、单时钟单复位、实例连接与层次合法性。生成器信任这些前提，遇到越界构造直接报错（`E0002`–`E0015`）。

## 6. 宣称口径

| 可以说（附证据） | 必须加限定 | 禁止说 |
| --- | --- | --- |
| 「该 IP 的 Lean 模型由 FrozenHir 机械生成，覆盖全部 20 个表达式与 5 类语句」 | 单时钟 + 同步复位；层次化是**扁平化建模**；存储为单写口 | 「Lean 模型就是 RTL」 |
| 「性质 P 由 Lean 4.35.0 内核检查通过，无 `sorry`」 | 依赖所列公理；版本钉死 | 「零公理」「永久有效」 |
| 「复位契约 / `empty` ⇔ 占用 0 / 读延迟 1 沿 已在模型级证明」 | 仅对 Lean 模型；不含复位序列以外的假设 | 「IP 功能已被形式化验证」 |
| 「`SyncReadMem` 的读延迟与 `tick` 一致（模型层）」 | `width <= 64`；`Mem` 异步读另论 | 「时序/频率已签核」 |
| 「层次化设计可生成单状态机模型并做模型级证明」 | 无 `tick` 预言机（`bitloom-sim` 拒绝层次化）；实例参数未建模 | 「层次化仿真已证明与 RTL 等价」 |
| 「`just lean-check` 可复现 4 个夹具的生成、编译与公理审计」 | 需要 Lean 4.35.0；缺工具即失败 | 「已接入 CI 默认门禁」 |
| 「计数器的 `ovf`、FIFO 的容量/指针不变量、timer 的无配置不触发，已在 Lean 模型上**对任意周期数**成立」（M2，16 条定理） | 前置条件是「从 `reset` 起」；每条定理的输入类写在该文件头部；**不**含 RTL 等价 | 「sby 已证明」「IP 功能已无界验证」 |
| 「`just lean-induction-check` 可复现 M2 归纳证明与公理审计」 | 需要 Lean 4.35.0；`sby`/`yosys`/`z3` 缺失时只打印缺口，不伪造求解器证据 | 「不变量由 sby 发现并证明」 |
| 「counter / sync_fifo 的证明携带包内容可由 `just lean-pack-check` 与包内 `recheck.sh` 离线复检」 | 同版本工具链；只覆盖 `CLAIMS.md` 列出的定理；哈希通过 ≠ 证明重新检查（复检靠 `lake build` + 公理 diff） | 「经过形式化验证的 IP 可直接流片」「包已签名」 |

## 7. 证据与门禁

- 门禁：`just lean-check` → `scripts/lean-check.sh`（数据驱动：`fixtures/*/fixture.env`）。**不在** `just test` / `just check` 内（与 FR119 的 `sby` 同构）。
- M2 门禁：`just lean-induction-check` → `scripts/lean-induction-check.sh`（数据驱动：`fixtures/*/induction.env`）。同样**不在** `just test` / `just check` 内；拒绝 `sorryAx` 与 `_native.bv_decide.ax_*`；`sby`/`yosys`/`z3` 缺失时打印 `MISSING` 缺口，不生成任何求解器证据。
- 缺工具行为：`lake`/`lean`/`cargo` 任一缺失 → **非零**；`BITLOOM_LEAN_FORCE_MISSING=1` → 非零；版本与 `lean-toolchain` 不符 → 非零。**不存在静默跳过**。
- 生成物漂移：逐夹具重新生成并与检出物 `diff`，不一致即失败。
- 源码卫生：拒绝 `sorry` / `admit` / `axiom` 声明；拒绝白名单外公理。
- 证据归档：`_agile-output/test-artifacts/fr202-m1/`（`fr202_*/lake-build.txt`、`axioms.txt`、`gen-diff.txt`、`lean-version.txt`，以及 `forced-missing.txt` / `no-toolchain.txt` 失败模式日志）、`_agile-output/test-artifacts/fr202-m2/`（`fr202_*/lake-build.txt`、`axioms.txt`、`sorry-scan.txt`、`axiom-scan.txt`、`just-lean-induction-check.txt`、`forced-missing.txt`、`no-toolchain.txt`）、`_agile-output/test-artifacts/fr202-m3/`（包构建 / check / 离线复检 / 5 个失败模式日志）、`_agile-output/test-artifacts/fr202-m4/`（独立宽度实验工程 + `width-build.txt` / `width-axioms.txt`）。M0 证据仍在 `_agile-output/test-artifacts/fr202-m0/`。

## 8. 与既有 FR 的隔离

| 既有面 | 关系 |
| --- | --- |
| FR100 F1-(i) 有界穷举 | 不替代、不关闭；命题与工具链都不同 |
| FR119 SymbiYosys | 不替代；`sby` 的 UNSAT 不可导入 Lean；Lean 也不产生 `.sby` 证据 |
| FR85 / FR39 SVA + Verilator | 无关 |
| FR112 / FR159 MemRead≡tick | 不替代；FR202 只给模型级读延迟契约，且明确 `width > 64` 不声明等价 |
| FR103 IP 双模型 | Lean 证明是第三类证据（模型级），不改变 dual-model 面 |
| FR137 / FR164 firtool 门禁 | 无关 |
| FR142 公开 API | M1 **无新增公开符号**；仅 `MODEL_SUBSET` / `SUPPORTED_EXPRS` 取值与行为扩展，已在 `docs/public-api-1-0-surface.md` 注明。M2 只新增夹具内的 Lean 文件与独立门禁脚本，**Rust 代码与公开符号零改动** |

## 9. 版本钉与依赖

| 依赖 | 版本 | 说明 |
| --- | --- | --- |
| Lean | `leanprover/lean4:v4.35.0` | 四个夹具的 `lean-toolchain`；含 `Std.Tactic.BVDecide` 与随附 CaDiCaL |
| Rust | 1.97.1（`rust-toolchain.toml`） | 生成器与 CLI |
| Mathlib | **不需要** | 只用核心 `BitVec`；M2 归纳步用 `decide`（内核求值）而非 `bv_decide` |
| `sby` / `z3` / `yosys` / `firtool` | 不需要 | 与本路径无关。M2 的**不变量发现有工具缺口**：本沙箱实测 `sby` / `yosys` / `z3` 均不存在，因此不变量全部手工构造，**没有**任何 `sby` 证据（门禁每次都重新打印该缺口） |

**发布：** M0/M1 **未发布** `bitloom-lean`，也未改任何包版本；该 crate 保持 `cargo publish --workspace --dry-run` 闭包可过（FR149），发布动作不在 FR202 授权内。

## 10. M1 验收（本仓已满足）

1. 20 个 `AssignExpr` 逐一有生成覆盖，并由穷举 match + 20 条发射测试证明不漏类型；5 类 `Stmt` 亦有穷举 match 与夹具覆盖。✅
2. 4 个 IP 组合层夹具全部 `lake build` 通过；规格手写、与模型非同源；`#print axioms` 仅标准公理、无 `sorry`。✅
3. 生成确定性：逐夹具 `gen-diff` 为 0；sorry/axiom 扫描干净；`just lean-check` 通过；缺工具非零；默认 `just test` 未接入 Lean。✅
4. FR202 已写明 M1 覆盖范围、仍不支持项（多时钟/CDC、异步复位、`width > 64` 等价性、层次化无 `tick` 预言机）与宣称口径；FR142 已注明无新增符号。✅
5. 相关测试与数字见 `_agile-output/test-artifacts/fr202-m1/`。✅

## 11. 未决与下一步（不属 M1 / M2）

- M2 已在 §12 交付（3 个夹具 / 16 条无界定理）；其中**不变量发现**因沙箱缺 `sby`/`yosys`/`z3` 而全部手工完成。
- M3 已在 §13 交付：counter 与 sync_fifo 的证明携带包（`_agile-output/proof-packs/`），入口 `just lean-pack` / `just lean-pack-check`，声明卡 `docs/ip/fr202-{counter,sync-fifo}-proof-pack.md`。
- M4 已在 §14 交付（研究）：Verilog 子集清单、语义清单、生态对照、参数化宽度三方案与结论 C；9 条宽度定理在独立 Lake 工程中实测。
- 已知建模缺口（需新合同）：实例参数（`params`）未进入模型、双端口存储、多时钟。

## 12. M2 — 无界（归纳）性质（本仓已满足）

**做法：** 每个夹具写一条手写**不变量**，用 `induction` 关闭无界量化（`n` / `k` 取遍 `Nat`，**没有**周期上界），归纳步在一个**有限闭式**目标上关闭（`simp` 展开模型 + `decide` 对有限字母表穷举，或直接 `simp`/`rw`）。前置条件一律写在文件头部与定理名旁：**从 `reset` 起**、输入类固定。

**为什么不用 `bv_decide` 关闭归纳步：** Lean 4.35.0 的 `bv_decide` 走 `Lean.Meta.nativeEqTrue`（`Lean/Meta/Native.lean`），把「编译执行证书 = true」作为**新公理** `*_native.bv_decide.ax_*` 放进环境。M2 初版对 FIFO 归纳步调用 `bv_decide` 后，`#print axioms` 立即出现 5 条此类公理；复现探针与原始输出保留在 `_agile-output/test-artifacts/fr202-m2/bv-decide-axiom-probe.txt`。因此归纳步改为「有限闭式 + `decide`」：`decide` 走 `of_decide_eq_true`，是内核检查的证明，不新增公理。门禁 `just lean-induction-check` 显式拒绝 `_native.bv_decide.ax_*`。

### 12.1 已证明的无界性质（3 夹具 / 16 条）

| 夹具 | 定理 | 无界陈述 | 前置条件 | 关闭方式 |
| --- | --- | --- | --- | --- |
| counter | `specCount_add_256` | `specCount (n + 256) = specCount n` | 无（纯算术不变量） | `induction` + `specCount_succ`（`rfl` 定义方程） |
| counter | `run_periodic` | `run (n + 256) = run n` | 每沿 `rst = false`，从 `reset` 起 | `run_matches_spec` + 上一条 |
| counter | `run_254` | `run 254 = ⟨254⟩` | 同上 | `decide`（闭式，254 步展开） |
| counter | `ovf_at_every_wrap` | `∀ k, (step ⟨false⟩ (run (254 + 256k))).2.«ovf» = true` | 同上；`k` 任意 | `induction k` + `run_periodic` + `simp` |
| counter | `ovf_not_at_cycle_multiple` | `∀ k, (step ⟨false⟩ (run (256k))).2.«ovf» = false` | 同上 | `induction k` + `run_periodic` + `simp` |
| counter | `wrap_predicts_zero` | `∀ k, wrapSpec (step ⟨false⟩ (run (254 + 256k))).1.«count»` | 同上 | 同上 |
| sync_fifo | `fifoInv_reset` | `fifoInv reset` | 复位基例 | `simp` |
| sync_fifo | `fifoInv_step` | 任一 `i`、任一满足 `fifoInv` 的 `s`：`fifoInv (step i s).1` | 状态满足不变量 | 投影引理 + 有限闭式 `decide` |
| sync_fifo | `fifoInv_all` | 任一输入序列 `f`、任一 `n`：`fifoInv (runWith f n)` | 从 `reset` 起 | `induction n`（归纳步用上一条） |
| sync_fifo | `occupancy_bounded` | `∀ f n, (runWith f n).«count».toNat ≤ capacity`（=4） | 从 `reset` 起 | `fifoInv_all` + 5 路析取 |
| sync_fifo | `pointers_track_occupancy` | `∀ f n, (wr_ptr - rd_ptr).setWidth 3 = count % 4` | 从 `reset` 起 | `fifoInv_all`（指针不变量分量） |
| timer | `idleRun_stays_zero` | 无 CSR 请求且 `rst = false` 时 `idleRun n = zeroState` | 从零状态起 | `induction n` + `simp`（整张 `nets` 闭式求值） |
| timer | `idle_never_fires` | `∀ n, (step idleCycle (idleRun n)).2.«match_event» = 0` | 同上 | 上一条 + 单沿引理 |
| timer | `idle_never_responds` | `∀ n, (step idleCycle (idleRun n)).2.«rsp_valid» = 0` | 同上 | 同上 |
| timer | `resetRun_stays_zero` | 一直复位时 `resetRun n = zeroState` | 从零状态起 | `induction n` + M1 `reset_is_zero_state` |
| timer | `reset_never_fires` | `∀ n, (step resetCycle (resetRun n)).2.«match_event» = 0` | 同上 | 上一条 + M1 `reset_cancels_match_event` |

**两条不变量（手写、未从 `nets` 抄）**

- `capInv c := c = 0 ∨ c = 1 ∨ c = 2 ∨ c = 3 ∨ c = 4`：占用不超过容量。
- `ptrInv c rp wp := (wp - rp).setWidth 3 = c % 4`：环形指针距离（模深度）等于占用。这是**指针/占用一致性**，强于「指针落在 0..3」这种由位宽自动成立的平凡命题。
- 归纳步的有限闭式目标 `fifoInv_canon` 对 `occupancy(8) × rd_en(2) × rst(2) × wr_en(2) × rd_ptr(4) × wr_ptr(4) = 1024` 种组合做 `decide` 穷举；`nets_proj_canon` 证明占用与两个指针的次态只依赖 `count`/`rd_ptr`/`wr_ptr` 与控制输入（存储内容、`dout`、写数据不可见），因此闭式穷举覆盖了**任意**存储与数据负载。

### 12.2 公理面（实测）

| 定理组 | `#print axioms` |
| --- | --- |
| counter 6 条 | `[propext, Quot.sound]`；`ovf_at_every_wrap` 另含 `Classical.choice` |
| sync_fifo 5 条 | `[propext, Quot.sound]` |
| timer 5 条 | `[propext, Quot.sound]`；`idle_never_fires` / `idle_never_responds` / `reset_never_fires` 另含 `Classical.choice` |

无 `sorryAx`、无 `_native.bv_decide.ax_*`、无自建 `axiom` 声明（门禁逐夹具扫描）。

### 12.3 工具缺口（记录，不伪造证据）

本沙箱实测 `sby`、`yosys`、`z3` 均**不存在**。因此：

- 不变量（`capInv` / `ptrInv` / 周期性 / 空闲零状态）全部**手工构造**；
- **没有**任何 `sby` 运行日志、`.sby` 文件或 UNSAT 证书被引用；
- 门禁每次运行都打印 `invariant tool sby=MISSING` 等三行，避免把「缺工具」读成「已用工具」。

补齐路径（需新合同）：在有 `sby`/`z3` 的环境里用 `sby` 先做 k-归纳找候选不变量，再把不变量手工落到本文的 Lean 文件里——**即便将来有 `sby`，也不得表述为「sby 证明了定理」**。

### 12.4 仍未覆盖（明确不宣称）

- **timer 的正面到期语义**：计数器到达 `COMPARE` 触发一次、随后自停。需要 CSR 驱动模型（经请求通道写 `CTRL`/`COMPARE`）与多周期计数演化，本文只证了负面一半（无配置不触发）+ 复位支配。
- **FIFO 数据完整性**：`data_out` 等于对应入队数据（需要存储内容的归纳不变量与读写指针/存储的联合不变式），本文只证容量与指针/占用一致性。
- **CRC 夹具无 M2 定理**：`SyncReadMem` 读级已由 M1 的 `read_latency_one` 覆盖；其无界性质需先补 LUT 内容的归纳不变量。
- **任意状态空间的 k-归纳**：本仓归纳步只对**有限闭式**字母表穷举；存储内容、32 位数据通路等无限/巨大状态空间的归纳步需要真正的 k-归纳工具（`sby`/`ic3`）或手工不变量，尚未交付。
- **参数化**（任意深度/位宽的 FIFO、任意比较值的 timer）与**多时钟**：未覆盖。
- **RTL 等价**：全部定理只关于 Lean 模型，不是生成的 Verilog/FIRRTL/Chisel/SystemC。

### 12.5 M2 验收（本仓已满足）

1. 3 个夹具（counter / sync_fifo / timer）各给出无界归纳陈述并写明前置条件（从 `reset` 起 / 输入类固定）；归纳步由 `induction` + 有限闭式 `simp`/`decide` 关闭。✅
2. 不变量手工构造；`sby`/`yosys`/`z3` 缺失这一事实被记录并由门禁每次重述，未伪造任何求解器证据。✅
3. 无新增公理、无 `sorry`；`#print axioms` 只剩 `propext` / `Quot.sound` / `Classical.choice`；门禁拒绝 `_native.bv_decide.ax_*`。✅
4. 独立入口 `just lean-induction-check`（`scripts/lean-induction-check.sh`），缺工具 / `BITLOOM_LEAN_FORCE_MISSING=1` / 版本不符 → 非零；未接入 `just test` / `just check`。✅
5. 本文列出 M2 已证无界性质、前置条件与仍未覆盖部分；M2 **无公开 API 变化**（Rust 零改动，无新符号，不触发 FR142 登记）。✅
6. 运行证据归档 `_agile-output/test-artifacts/fr202-m2/`。✅

## 13. M3 — 证明携带 IP 包（本仓已满足）

**做法：** 把每个夹具的模型、手写规格、M1/M2 证明、公理证据面与构建数据打成一个**自包含证据包**，放在 `_agile-output/proof-packs/<pack>/`，随仓库一起提交；另有一份面向人的**声明卡**（可说 / 须限定 / 禁止说）。包不引入新的证明能力，只把既有 M1/M2 结果变成可交付、可离线复检的产物。

**入口：**

| 入口 | 脚本 | 作用 |
| --- | --- | --- |
| `just lean-pack` | `scripts/lean-pack.sh` | 重建包：`lake build` → 捕获 `#print axioms` → 校验定理覆盖与公理策略 → 复制源文件 → 生成 `CLAIMS.md` / `MANIFEST.json` / `MANIFEST.sha256` / `recheck.sh`；证据写 `_agile-output/test-artifacts/fr202-m3/` |
| `just lean-pack-check` | `scripts/lean-pack.sh --check` | 校验已提交的包：`MANIFEST.json` ↔ `MANIFEST.sha256` 一致、逐文件 sha256 一致、包内 `src/` 与夹具**逐字节**同步、重新 `#print axioms` 与 `axioms.txt` **逐字节**一致 |
| 包内 `recheck.sh` | 生成 | 离线复检：哈希 → `lake build`（包内副本）→ 公理捕获 diff |

两者都**不在** `just test` / `just check` 内（与 FR119 的 `sby` 同构）。

**数据驱动：** 每个夹具一个 `pack.env`（`PACK_NAME` / `PACKAGE` / `MODEL` / `SPEC` / `PROOFS` / `AXIOMS` / `CARD` / `SUMMARY`）；定理清单**不写在 `pack.env`**，而是从 `fixture.env`（M1）与 `induction.env`（M2）继承，因此包无法声张门禁未检查的定理。

**包结构：**

| 文件 | 含义 |
| --- | --- |
| `src/` | 夹具源文件逐字节副本（含生成模型、手写规格、证明、公理模块、`lakefile.toml`、`lean-toolchain`、三个 env 文件） |
| `axioms.txt` | 捕获的 `#print axioms` 输出（按模块分段），check 模式用重建输出逐字节比对 |
| `CLAIMS.md` | 由门禁生成的定理清单、公理面与「未宣称」段 |
| `MANIFEST.json` | 包身份、`theorems.m1/m2`、公理白名单、工具链与 Lean 版本、逐文件 sha256 与源路径（仓库相对） |
| `MANIFEST.sha256` | `MANIFEST.json` 的 sha256（`sha256sum -c` 格式），防止手改 manifest |
| `recheck.sh` | 离线复检脚本 |
| `evidence/gen-diff.txt` | `BITLOOM_PACK_REGEN=1` 时的生成物漂移结果；未设置时写明「由 `lean-check` 负责确定性」 |

**已交付的包（2 个）：**

| 包 | 夹具 | M1 | M2 | 声明卡 |
| --- | --- | --- | --- | --- |
| `fr202-counter-proof-pack` | `fr202_counter` | 4 | 6 | [`docs/ip/fr202-counter-proof-pack.md`](ip/fr202-counter-proof-pack.md) |
| `fr202-sync-fifo-proof-pack` | `fr202_sync_fifo` | 5 | 5 | [`docs/ip/fr202-sync-fifo-proof-pack.md`](ip/fr202-sync-fifo-proof-pack.md) |

**失败语义（实测均非零，日志见 `_agile-output/test-artifacts/fr202-m3/`）：**

| 情形 | 行为 |
| --- | --- |
| `lake` / `lean` / `sha256sum` / `python3` 缺失 | 非零，不生成、不通过 |
| `BITLOOM_LEAN_FORCE_MISSING=1` | 非零 |
| `lean-toolchain` 与实测版本不符 | 非零 |
| 包内文件内容被改（哈希不符） | 非零（`hash mismatch for <file>`） |
| `MANIFEST.json` 与 `MANIFEST.sha256` 不符 | 非零 |
| 包内 `src/` 落后于夹具（即使哈希自洽） | 非零（`pack copy of <file> is stale`） |
| `axioms.txt` 与重建捕获不符（即使哈希自洽） | 非零（`axiom capture drifted`） |
| 定理缺 `#print axioms` 行 / `sorryAx` / `_native.bv_decide.ax_*` / 白名单外公理 | 非零 |
| 声明卡 `CARD` 路径不存在 | 非零 |

**边界（不得越界宣称）：**

- 包证明的仍是**Lean 模型**，不是生成的 Verilog/FIRRTL/Chisel/SystemC，也不是 Rust `tick`。
- 包是**内容可复检**的证据，不是签名产物；`recheck.sh` 通过 ≠ 跨机器可复现（要求同版本 Lean 4.35.0 与 `lake`）。
- 只有 2 个包（counter / sync_fifo）；timer 与 crc8_lut **没有** pack（timer 无 CSR 驱动模型，crc8 无 M2 定理），不得表述为「全部 IP 都有证明包」。
- 包**不含**任何 `sby` / Yosys / z3 证据；不变量仍为手工构造。
- M3 **不改** Rust 生成器与公开 API（FR142 无新增符号）、不改包版本、不发布。

### 13.1 M3 验收（本仓已满足）

1. 2 个夹具各有 `pack.env`，包内容自包含且与夹具逐字节同步。✅
2. `just lean-pack` 可重建且**确定性**：连续两次重建 `MANIFEST.sha256` 不变。✅
3. `just lean-pack-check` 全绿；篡改文件、伪造自洽哈希后的漂移、夹具更新导致的陈旧副本、缺工具、`FORCE_MISSING` 全部非零。✅
4. 定理清单从 `fixture.env` / `induction.env` 继承，包不能自增定理；公理策略与 M1/M2 门禁一致。✅
5. 两份声明卡写明「可说 / 须限定 / 禁止说」；本文 §11 与 §7 同步指向 M3 产物。✅
6. 运行证据归档 `_agile-output/test-artifacts/fr202-m3/`（含包构建、check、离线复检与 5 个失败模式日志）。✅

## 14. M4 — Verilog 子集与参数化宽度（研究，已交付结论）

**状态：研究。** 本节**不**给出 RTL 语义，**不**证明发射器与模型一致，**不**宣称参数化生成。完整论证见
[`_agile-output/planning-artifacts/research/technical-fr202-m4-verilog-subset-parametric-width-2026-12-14/research.md`](../_agile-output/planning-artifacts/research/technical-fr202-m4-verilog-subset-parametric-width-2026-12-14/research.md)。

### 14.1 三条结论

1. **RTL 语义层本轮不做。** 「模型级定理 ⇒ RTL 定理」缺的是语义，不是定理数量：需要 Verilog 子集定义、该子集的 Lean 语义、翻译器与往返校验，属独立合同（生态里已有 LeanRTL / Rtl2lean 等专门产物）。
2. **子集比通用 Verilog 小得多。** 只用本仓 `bitloom-vlog` 实际发射面反推：`module`/`wire`/`reg`、`assign`、`always @(posedge clk[, posedge rst])`、位运算/算术/移位/比较（有符号显式 `$signed`）、常量下标切片、拼接、显式展开的零/符号扩展、三元选择、`mem[addr]`。**没有**四态、`#delay`、`initial`、`case`、`generate`、`parameter`、多时钟。
3. **参数化宽度选方案 C**：生成器不动，在规格/证明层建「有限宽度族 + 共享规格库」（M5 交付）。方案 A（生成器参数化）与方案 B（固定 64 位再 `setWidth` 桥接）均被否定，理由见报告的 §7。

### 14.2 宽度实验（9 条定理）

独立 Lake 工程 `_agile-output/test-artifacts/fr202-m4/experiment/`（**不**在 workspace 构建内、**不是**门禁）：

| 定理 | 陈述 | 宽度 | 关闭方式 |
| --- | --- | --- | --- |
| `step_def` | `step x = x + 1` | 任意 | `rfl` |
| `iter_zero` | `iter 0 x = x` | 任意 | `rfl` |
| `iter_succ` | `iter (n+1) x = step (iter n x)` | 任意 | `rfl` |
| `iter_add` | `iter (m+n) x = iter m (iter n x)` | 任意 | 闭式 + `BitVec.add_assoc` + `Nat.add_comm` |
| `iter_eq_add` | `iter n x = x + BitVec.ofNat w n` | 任意 | `induction` + `BitVec.ofNat_add_ofNat` 桥接 |
| `step_allOnes` | `step (allOnes w) = 0` | 任意（`w=0` 独立分支） | `cases w`；`w=0` 用 `decide` |
| `iter_period` | `iter (n + k·2^w) x = iter n x` | 任意 | 闭式 + `Nat.add_mul_mod_self_left` |
| `iter_256_bitvec8` | `iter 256 (0 : BitVec 8) = 0` | 8 | `decide` |
| `iter_16_bitvec4` | `iter 16 (0 : BitVec 4) = 0` | 4 | `decide` |

`#print axioms`：`step_def` / `iter_zero` / `iter_succ` / 两条具体宽度定理**不依赖任何公理**；其余只依赖 `propext`，`step_allOnes` 另含 `Quot.sound`。无 `sorry`、无 `_native.bv_decide.ax_*`（日志 `_agile-output/test-artifacts/fr202-m4/width-axioms.txt`）。

### 14.3 实验得出的三条可用事实

1. 通用算术**只需证一次**：闭式与周期两条对任意 `w` 成立，唯一需要的桥接是 `BitVec.ofNat_add_ofNat`，不需要 mathlib。
2. `w = 0` 是真实边界：`BitVec 0` 单元素，`step_allOnes` 必须分支处理，不能用 `w+1` 的算术证明直接复用。
3. `decide` 足以关闭具体宽度实例（256 步 / 16 步内核求值），代价是 `setOption maxRecDepth 10000`（与生成模型同一约定），**不需要** `bv_decide`。

### 14.4 边界

- 不证明发射器正确、不给 Verilog 语义、不做结构等价。
- 不比 `width > 64` 的 Lean 模型与 `u64` 仿真；不覆盖多时钟 / CDC / 时序 / PPA。
- 外部工作（LeanRTL / LeanHardware、Rtl2lean、QiMeng-TheoremV、ARCH HDL）按公开论文自述用于**定位与对照**，未在本仓复现，也未独立核验其覆盖面。
- M4 **无** Rust 改动、**无**公开符号变化（FR142 不触发）、不改包版本、不发布；证据在 `_agile-output/test-artifacts/fr202-m4/`。

### 14.5 M4 验收

1. 研究报告写明 Verilog 子集清单（反推自发射器）、语义清单（9 条）、生态对照与代价分级。✅
2. 三个宽度方案均有取舍表，结论明确选 C，并给出 C 的 4 条约束。✅
3. 9 条宽度定理在内核检查下通过，公理面记录在案。✅
4. 对 M5 的输入（7 条通用引理、宽度集合、`w = 8` 桥接限制、门禁键）写明。✅
5. 证据归档 `_agile-output/test-artifacts/fr202-m4/`（`experiment/`、`width-build.txt`、`width-axioms.txt`）。✅

