# FR202（草稿）— FrozenHir → Lean 4 模型与内核检查证明（M0）

> **状态：草稿 / 未经 Correct Course 批准。** 本文**不**关闭任何既有 FR，**不**构成 Phase 25 立项，**不**改写 AD-5（双模型）、AD-16（Artifact）、AD-27（Chisel）口径。
> **范围：** 仅 M0（单模块、固定宽度、组合 + 简单时序）。整个 Phase24（FR192–FR201）已结项，与本 FR 无依赖关系。
> **编号：** FR201 / NFR99 已被 Phase24 占用；本 FR 草稿建议在 Phase 25 正式登记时使用 **FR202**，并配 NFR14 风险记录（见 [`nfr14-risk-fr202-lean4-model-proof-m0.md`](../_agile-output/implementation-artifacts/nfr14-risk-fr202-lean4-model-proof-m0.md)）。
> **能力边界与宣称纪律**以本文为准；任何对外表述必须落在「可说」列，并附证据路径。

## 1. 能力（M0，已实现于本仓）

| 能力 | 入口 | 产物 |
| --- | --- | --- |
| FrozenHir → Lean 4 状态转移模型 | `cargo bitloom gen-lean --package <pkg> --out-dir <dir>`；库 API `bitloom_lean::{emit, emit_source, emit_project}` | `<Abi>.lean`：`St` / `In` / `Out` / `Nets` / `reset` / `nets` / `out` / `step` |
| Lean 工具链钉死 | `crates/bitloom-lean/fixtures/fr202_counter/lean-toolchain` | `leanprover/lean4:v4.35.0` |
| 独立规格（手写，非同源） | `fixtures/fr202_counter/CounterSpec.lean` | `wrapSpec` / `maxSpec` / `specCount` / `run` |
| 内核检查性质 | `fixtures/fr202_counter/Proofs.lean` | 4 条定理（见 §4） |
| 公理审计 | `fixtures/fr202_counter/Axioms.lean` | `#print axioms` 输出 |
| 独立门禁 | `just lean-check`（`scripts/lean-check.sh`） | 生成物漂移 diff、`lake build`、公理审计；缺工具非零 |

**M0 子集（生成器强制，越界即报错）：**

- 单模块；无 `Instance`（层次化不在子集）；
- 无 `MemDecl`（`Mem` / `SyncReadMem` 不在子集）；
- 无 `async_reset` 寄存器（只建模单一时钟沿）；
- 无 `InOut` / `Analog` 端口；
- 表达式仅 `Ref, Lit, Inc, Add, Sub, And, Or, Xor, Eq, Mux`；其余（`Ult`/`Slt`/移位/切片/拼接/扩展/`MemRead`）返回 `bitloom-lean::E0013`，**不猜测语义**。

**语义约定（与 `bitloom-sim` 的 `tick` 对齐）：**

1. `step i s` = 一个上升沿：先按 `s` 求组合网（`nets i s`），再算次态 `s'`（同步高有效复位优先），最后以 **`s'`** 求输出（组合收敛）。这与 `tick` 的「组合收敛 → 时序边沿 → 再收敛」一致（`crates/bitloom-sim/src/lib.rs` L616–664）。
2. `has_enable` 寄存器按 `en` 输入门控；`reset` 为同步高有效清零。
3. 位宽用 `BitVec w`（**精确**）；Rust `tick` 用 `u64` 并掩码（`mask_width`，`crates/bitloom-sim/src/lib.rs` L886–893），`width > 64` 时二者**不等价**。因此本 FR **不**提供「Lean 模型 ≡ Rust 仿真」的定理。
4. 层次化与存储的既有产品边界（`docs/backend-boundary-evidence-2026-09-20.md`、`docs/fr47-dual-sim-generation.md`）原样沿用，**不借 Lean 扩大**。

## 2. 非能力（明确不做，也不宣称）

- 不证明生成的 Verilog / FIRRTL / Chisel / SystemC 与 Lean 模型等价（需要 RTL 语义，属研究级；FR137/FR164 的 firtool 门禁与之无关）。
- 不证明 Rust `tick` 解释器或 rustc 语义（TCB 不可接受，且 `width > 64` 时命题为假）。
- 不覆盖多时钟 / CDC / 亚稳态 / 时序 / PPA。
- 不覆盖层次化、存储、异步复位、HLS 调度、参数化宽度定理。
- 不承诺「每个 IP 都有证明」；M0 只有 1 个夹具、4 条定理。

## 3. 可信基础（TCB）

证明的可信度**只**来自 Lean 内核检查，边界如下：

| 层 | 内容 | 由谁保证 |
| --- | --- | --- |
| 命题与规格 | `CounterSpec.lean` 的手写规格 | **人工**（review；机器只检查定理，不检查规格是否符合意图） |
| 模型 | `<Abi>.lean` 由 FrozenHir 机械生成 | 生成器代码 + `gen-diff` 漂移门禁 |
| 证明项 | `Proofs.lean` | Lean 4.35.0 内核 |
| 公理 | 实测：`propext`、`Classical.choice`、`Quot.sound` | `#print axioms`（`Axioms.lean`） |
| 求解器 | `bv_decide` → 位爆破 → CaDiCaL → LRAT → Lean 内 LRAT 检查 | 内核 + LRAT 证书（`docs` 注明：若信任编译检查结果则引入 `Lean.ofReduceBool`；本夹具实测输出**未**出现该公理，版本升级后须重新审计） |
| **不在 TCB** | 生成的 RTL、firtool、Yosys、`sby`、Rust `tick` | — |

**HIR 侧前提**（`crates/bitloom-hir/src/lib.rs`）：`freeze()` 已消除重复驱动、归一化「最后赋值优先」（L368–384）、校验宽度非零（L400–426）、单时钟单复位（L447–525）。生成器信任这些前提，遇到越界构造直接报错。

## 4. 已交付性质（`fixtures/fr202_counter`）

| 定理 | 含义 | 关闭方式 | 实测公理 |
| --- | --- | --- | --- |
| `reset_clears` | 复位沿清零 `count` 且 `ovf=false` | `simp` | `propext` |
| `step_increments` | 非复位沿 `count' = count + 1` | `simp` | `propext` |
| `ovf_predicts_wrap` | `ovf` 有效 ⇒ 下一次自增回绕到 0 | `bv_decide` | `propext, Classical.choice, Quot.sound` |
| `run_matches_spec` | `n` 个使能周期后 `count = n mod 256` | 归纳 + `simp` | `propext` |

> `ovf` 在输出阶段采样（post-edge），因此规格写作「`ovf` 有效 ⇒ **下一次**自增回绕」，而不是「当前状态等于 255」。这一处差异是建模时被 `bv_decide` 的反例发现并修正的——记录在此，避免后来者把旧写法当等价。

## 5. 宣称口径

| 可以说（附证据） | 必须加限定 | 禁止说 |
| --- | --- | --- |
| 「该 IP 的 Lean 模型由 FrozenHir 机械生成，生成器可审阅、可复现」 | 单模块子集；`BitVec` 语义（`>64` 位与 `u64` 仿真不同） | 「Lean 模型就是 RTL」 |
| 「性质 P 由 Lean 4.35.0 内核检查通过，无 `sorry`」 | 依赖所列公理；版本钉死 | 「零公理」「永久有效」 |
| 「`ovf` 有效时下一次自增回绕」 | 仅对 Lean 模型；不含复位序列以外的假设 | 「RTL 的回绕已证明」 |
| 「组合/单步语义与 HIR 生成规则一致」 | 仅覆盖子集内 10 个表达式 | 「全部 HIR 语义已形式化」 |
| 「`just lean-check` 可复现生成、编译与公理审计」 | 需要 Lean 4.35.0；缺工具即失败 | 「已接入 CI 默认门禁」 |
| 「证明包可离线复检（`#print axioms` / `bv_check`）」 | 同版本工具链 | 「经过形式化验证的 IP 可直接流片」 |

## 6. 证据与门禁

- 门禁：`just lean-check` → `scripts/lean-check.sh`。**不在** `just test` / `just check` 内（与 FR119 的 `sby` 同构）。
- 缺工具行为：`lake`/`lean`/`cargo` 任一缺失 → **非零**；`BITLOOM_LEAN_FORCE_MISSING=1` → 非零；版本与 `lean-toolchain` 不符 → 非零。**不存在静默跳过**。
- 生成物漂移：重新生成 `LeanCounter.lean` 与检出物 `diff`，不一致即失败。
- 源码卫生：拒绝 `sorry` / `admit` / `axiom` 声明；拒绝白名单外公理。
- 证据归档：`_agile-output/test-artifacts/fr202-m0/`（`lake-build.txt`、`axioms.txt`、`gen-diff.txt`、失败模式日志）。

## 7. 与既有 FR 的隔离

| 既有面 | 关系 |
| --- | --- |
| FR100 F1-(i) 有界穷举 | 不替代、不关闭；命题与工具链都不同 |
| FR119 SymbiYosys | 不替代；`sby` 的 UNSAT 不可导入 Lean；Lean 也不产生 `.sby` 证据 |
| FR85 / FR39 SVA + Verilator | 无关 |
| FR112 `/` FR159 MemRead≡tick | 无关（M0 明确拒绝存储） |
| FR103 IP 双模型 | Lean 证明是第三类证据（模型级），不改变 dual-model 面 |
| FR137 / FR164 firtool 门禁 | 无关 |
| FR142 公开 API | 新增符号已登记为 additive / minor（`docs/public-api-1-0-surface.md`） |

## 8. 版本钉与依赖

| 依赖 | 版本 | 说明 |
| --- | --- | --- |
| Lean | `leanprover/lean4:v4.35.0` | `lean-toolchain`；含 `Std.Tactic.BVDecide` 与随附 CaDiCaL |
| Rust | 1.97.1（`rust-toolchain.toml`） | 生成器与 CLI |
| Mathlib | **不需要** | 只用核心 `BitVec` 与 `bv_decide` |
| `sby` / `z3` / `yosys` / `firtool` | 不需要 | 与本路径无关 |
| 可选 | `cvc5`（若将来接 `lean-smt`） | M0 未使用 |

**发布：** M0 **未发布** `bitloom-lean`，也未改任何包版本；但该 crate 保持 `cargo publish --workspace --dry-run` 闭包可过（FR149），发布动作不在 FR202 授权内。

## 9. M0 验收（本仓已满足）

1. `FrozenHir` → Lean 文本：`crates/bitloom-lean`，夹具 `examples/lean_counter`。✅
2. 钉死工具链下 `lake build` 通过。✅
3. 至少 1 条独立性质 + `#print axioms`：4 条定理，实测公理见 §4。✅
4. 独立 `just lean-check`，缺工具非零，未接入默认 `just test`。✅
5. 新增 crate / CLI 动词已按 FR142 登记。✅
6. NFR14 风险记录已登记。✅

## 10. 未决与下一步（不属 M0）

- M1：覆盖其余 10 个表达式（`Ult`/`Slt`/移位/切片/拼接/扩展）、3–4 个 IP 的组合层性质。
- M2：不变量归纳（`sby` 找不变量，Lean 证归纳步）；不得表述为「sby 证明了」。
- M3：证明携带 IP 包（`lean/` + `axioms.txt` + `evidence.json` + 复检脚本）并接入 `docs/ip/*` 声明卡。
- M4（研究）：Verilog 子集语义 / 结构等价；需新合同与 NFR14 记录，不承诺产品化。
