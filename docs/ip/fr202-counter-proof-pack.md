# FR202 M3 声明卡 — counter 证明携带包

**包目录：** [`_agile-output/proof-packs/fr202-counter-proof-pack/`](../../_agile-output/proof-packs/fr202-counter-proof-pack/)
**门禁：** `just lean-pack-check`（`scripts/lean-pack.sh --check`）
**夹具：** [`crates/bitloom-lean/fixtures/fr202_counter/`](../../crates/bitloom-lean/fixtures/fr202_counter/)
**FR / 里程碑：** FR202 M3（草稿，未经 Correct Course 批准）；能力口径以 [`docs/fr202-lean4-model-proof.md`](../fr202-lean4-model-proof.md) §13 为准

**范围一句话：** 生成的 8 位计数器 Lean 模型在任意使能周期数后等于手写闭式规格，回绕标志恰在回绕边界有效，且全部定理不依赖内核白名单外公理。

## 包内容

| 文件 | 含义 |
| --- | --- |
| `src/LeanCounter.lean` | 由 `cargo bitloom gen-lean --package lean_counter` 生成的状态转移模型 |
| `src/CounterSpec.lean` | 手写闭式规格（`wrapSpec` / `specCount` / `run`），不复用生成表达式 |
| `src/Proofs.lean` | M1 内核检查定理（4 条） |
| `src/Induction.lean` | M2 无界归纳定理（6 条） |
| `src/Axioms.lean` / `src/InductionAxioms.lean` | `#print axioms` 证据面 |
| `src/lakefile.toml` / `src/lean-toolchain` / `src/fixture.env` / `src/induction.env` / `src/pack.env` | 构建与门禁数据 |
| `axioms.txt` | 捕获的 `#print axioms` 输出；门禁重建后逐字节比对 |
| `CLAIMS.md` | 由门禁生成的定理清单与边界声明 |
| `MANIFEST.json` / `MANIFEST.sha256` | 包身份、定理清单与逐文件 sha256 |
| `recheck.sh` | 离线复检：哈希 → `lake build` → 公理捕获 diff |

## 可说

1. 「counter 的 Lean 模型在任意 `n` 个使能周期后 `count = n mod 256`，该命题已由 Lean 4.35.0 内核检查。」（`run_matches_spec`）
2. 「`ovf` 有效意味着**下一次**自增回绕到 0；在任意个 256 周期回绕点都成立，在周期倍数处不成立。」（`ovf_predicts_wrap` / `ovf_at_every_wrap` / `ovf_not_at_cycle_multiple`）
3. 「这些定理的公理面只有 `propext` / `Quot.sound` / `Classical.choice`，没有 `sorryAx`，也没有 `_native.bv_decide.ax_*`。」
4. 「证明包可离线复检：`recheck.sh` 先校验哈希，再用钉死工具链重建并逐字节比对公理捕获。」

## 须限定

1. 「已证明」指**Lean 模型**；**不是**生成的 Verilog/FIRRTL/Chisel，也**不是** Rust `tick` 仿真器。
2. 「任意 `n`」指任意自然数周期，前置条件固定为「从 `reset` 起、每沿 `rst = false`」；输入类只有这一种。
3. 8 位宽度是夹具实例，不是参数化定理（参数化宽度见 FR202 §14 的研究结论，M5 才给出宽度族实例）。
4. 定理集合固定为 `CLAIMS.md` 列出的 10 条；`MANIFEST.json` 的 `theorems` 与门禁读取的 `fixture.env` / `induction.env` 必须一致。
5. 复检要求 Lean `v4.35.0` 与 `lake` 可用；工具缺失即失败，不构成通过。

## 禁止说

1. 禁止说「counter RTL 已被形式化验证 / 可流片」——本包不涉及 RTL 语义。
2. 禁止说「Lean 模型与 Rust `tick` 等价」——`width > 64` 时命题为假，本 FR 不作该声明。
3. 禁止说「已证明全部计数器性质」——只覆盖 `CLAIMS.md` 的 10 条；未覆盖复位期间的行为扩展、参数化宽度、多时钟。
4. 禁止把 `recheck.sh` 的哈希通过说成「证明重新被检查过」——哈希只保证内容未变；证明复检由 `lake build` 与公理 diff 承担。
5. 禁止用本包替代 FR100 / FR119 / FR85 / FR112 / FR159 / FR103 / FR137 / FR164 的任何结论。

## 证据

- 包本体：`_agile-output/proof-packs/fr202-counter-proof-pack/`
- 构建与门禁日志：`_agile-output/test-artifacts/fr202-m3/fr202_counter/`
- 汇总：`_agile-output/test-artifacts/fr202-m3/just-lean-pack.txt`、`just-lean-pack-check.txt`

M3 **不改** Rust 生成器与公开 API（FR142 无新增符号），也不改任何包版本；不构成 Phase 25 立项。
