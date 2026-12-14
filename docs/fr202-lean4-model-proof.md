# FR202（草稿）— FrozenHir → Lean 4 模型与内核检查证明（M1）

> **状态：草稿 / 未经 Correct Course 批准。** 本文**不**关闭任何既有 FR，**不**构成 Phase 25 立项，**不**改写 AD-5（双模型）、AD-16（Artifact）、AD-27（Chisel）口径。
> **范围：** M0 + M1（全部 20 个 `AssignExpr`、全部 5 类 `Stmt`、层次化扁平化、存储、4 个 IP 夹具）。整个 Phase24（FR192–FR201）已结项，与本 FR 无依赖关系。
> **编号：** FR201 / NFR99 已被 Phase24 占用；本 FR 草稿建议在 Phase 25 正式登记时使用 **FR202**，并配 NFR14 风险记录（见 [`nfr14-risk-fr202-lean4-model-proof-m0.md`](../_agile-output/implementation-artifacts/nfr14-risk-fr202-lean4-model-proof-m0.md)，M1 增补在同文件末节）。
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
| 公理审计 | `fixtures/*/Axioms.lean` | `#print axioms` 输出 |
| 独立门禁 | `just lean-check`（`scripts/lean-check.sh`） | 逐夹具：生成物漂移 diff、`lake build`、公理审计；缺工具非零 |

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
| 「证明包可离线复检（`#print axioms`）」 | 同版本工具链 | 「经过形式化验证的 IP 可直接流片」 |

## 7. 证据与门禁

- 门禁：`just lean-check` → `scripts/lean-check.sh`（数据驱动：`fixtures/*/fixture.env`）。**不在** `just test` / `just check` 内（与 FR119 的 `sby` 同构）。
- 缺工具行为：`lake`/`lean`/`cargo` 任一缺失 → **非零**；`BITLOOM_LEAN_FORCE_MISSING=1` → 非零；版本与 `lean-toolchain` 不符 → 非零。**不存在静默跳过**。
- 生成物漂移：逐夹具重新生成并与检出物 `diff`，不一致即失败。
- 源码卫生：拒绝 `sorry` / `admit` / `axiom` 声明；拒绝白名单外公理。
- 证据归档：`_agile-output/test-artifacts/fr202-m1/`（`fr202_*/lake-build.txt`、`axioms.txt`、`gen-diff.txt`、`lean-version.txt`，以及 `forced-missing.txt` / `no-toolchain.txt` 失败模式日志）。M0 证据仍在 `_agile-output/test-artifacts/fr202-m0/`。

## 8. 与既有 FR 的隔离

| 既有面 | 关系 |
| --- | --- |
| FR100 F1-(i) 有界穷举 | 不替代、不关闭；命题与工具链都不同 |
| FR119 SymbiYosys | 不替代；`sby` 的 UNSAT 不可导入 Lean；Lean 也不产生 `.sby` 证据 |
| FR85 / FR39 SVA + Verilator | 无关 |
| FR112 / FR159 MemRead≡tick | 不替代；FR202 只给模型级读延迟契约，且明确 `width > 64` 不声明等价 |
| FR103 IP 双模型 | Lean 证明是第三类证据（模型级），不改变 dual-model 面 |
| FR137 / FR164 firtool 门禁 | 无关 |
| FR142 公开 API | M1 **无新增公开符号**；仅 `MODEL_SUBSET` / `SUPPORTED_EXPRS` 取值与行为扩展，已在 `docs/public-api-1-0-surface.md` 注明 |

## 9. 版本钉与依赖

| 依赖 | 版本 | 说明 |
| --- | --- | --- |
| Lean | `leanprover/lean4:v4.35.0` | 四个夹具的 `lean-toolchain`；含 `Std.Tactic.BVDecide` 与随附 CaDiCaL |
| Rust | 1.97.1（`rust-toolchain.toml`） | 生成器与 CLI |
| Mathlib | **不需要** | 只用核心 `BitVec` 与 `bv_decide` |
| `sby` / `z3` / `yosys` / `firtool` | 不需要 | 与本路径无关 |

**发布：** M0/M1 **未发布** `bitloom-lean`，也未改任何包版本；该 crate 保持 `cargo publish --workspace --dry-run` 闭包可过（FR149），发布动作不在 FR202 授权内。

## 10. M1 验收（本仓已满足）

1. 20 个 `AssignExpr` 逐一有生成覆盖，并由穷举 match + 20 条发射测试证明不漏类型；5 类 `Stmt` 亦有穷举 match 与夹具覆盖。✅
2. 4 个 IP 组合层夹具全部 `lake build` 通过；规格手写、与模型非同源；`#print axioms` 仅标准公理、无 `sorry`。✅
3. 生成确定性：逐夹具 `gen-diff` 为 0；sorry/axiom 扫描干净；`just lean-check` 通过；缺工具非零；默认 `just test` 未接入 Lean。✅
4. FR202 已写明 M1 覆盖范围、仍不支持项（多时钟/CDC、异步复位、`width > 64` 等价性、层次化无 `tick` 预言机）与宣称口径；FR142 已注明无新增符号。✅
5. 相关测试与数字见 `_agile-output/test-artifacts/fr202-m1/`。✅

## 11. 未决与下一步（不属 M1）

- M2：不变量归纳（`sby` 找候选不变量，Lean 证归纳步）；不得表述为「sby 证明了」。
- M3：证明携带 IP 包（`lean/` + `axioms.txt` + `evidence.json` + 复检脚本）并接入 `docs/ip/*` 声明卡。
- M4（研究）：Verilog 子集语义 / 结构等价；需新合同与 NFR14 记录，不承诺产品化。
- 已知建模缺口（需新合同）：实例参数（`params`）未进入模型、双端口存储、多时钟。
