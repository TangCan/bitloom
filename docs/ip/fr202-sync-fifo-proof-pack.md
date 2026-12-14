# FR202 M3 声明卡 — sync_fifo 证明携带包

**包目录：** [`_agile-output/proof-packs/fr202-sync-fifo-proof-pack/`](../../_agile-output/proof-packs/fr202-sync-fifo-proof-pack/)
**门禁：** `just lean-pack-check`（`scripts/lean-pack.sh --check`）
**夹具：** [`crates/bitloom-lean/fixtures/fr202_sync_fifo/`](../../crates/bitloom-lean/fixtures/fr202_sync_fifo/)
**FR / 里程碑：** FR202 M3（草稿，未经 Correct Course 批准）；能力口径以 [`docs/fr202-lean4-model-proof.md`](../fr202-lean4-model-proof.md) §13 为准

**范围一句话：** 生成的 `SyncFifo` Lean 模型对任意输入序列都不出现 empty/full 自相矛盾、占用不超过容量、环形指针与占用一致，且定理不依赖白名单外公理；**数据通路内容不在证明范围内**。

## 包内容

| 文件 | 含义 |
| --- | --- |
| `src/SyncFifo.lean` | 由 `cargo bitloom gen-lean --package lean_sync_fifo` 生成的状态转移模型（含 `memGet` / `memSet`） |
| `src/FifoSpec.lean` | 手写独立规格（`capacity`、empty/full 闭式定义），不复用生成表达式 |
| `src/Proofs.lean` | M1 内核检查定理（5 条） |
| `src/Induction.lean` | M2 无界归纳定理（5 条）+ 手写不变量 `capInv` / `ptrInv` |
| `src/Axioms.lean` / `src/InductionAxioms.lean` | `#print axioms` 证据面 |
| `src/lakefile.toml` / `src/lean-toolchain` / `src/fixture.env` / `src/induction.env` / `src/pack.env` | 构建与门禁数据 |
| `axioms.txt` | 捕获的 `#print axioms` 输出；门禁重建后逐字节比对 |
| `CLAIMS.md` | 由门禁生成的定理清单与边界声明 |
| `MANIFEST.json` / `MANIFEST.sha256` | 包身份、定理清单与逐文件 sha256 |
| `recheck.sh` | 离线复检：哈希 → `lake build` → 公理捕获 diff |

## 可说

1. 「`SyncFifo` 的 Lean 模型里 `empty` 与占用为 0 等价、`full` 与占用等于容量等价，两条方向都已内核检查。」（`empty_iff_occupancy_zero` / `full_iff_occupancy_capacity`）
2. 「任意输入序列、任意周期数下占用不超过容量 4。」（`occupancy_bounded`）
3. 「环形写指针与读指针之差（取模深度）恒等于占用。」（`pointers_track_occupancy`）
4. 「空闲沿保持占用不变；复位沿清除寄存器并报告 empty。」（`idle_keeps_occupancy` / `reset_clears_registers` / `reset_reports_empty`）
5. 「公理面只有 `propext` / `Quot.sound` / `Classical.choice`；无 `sorryAx`、无 `_native.bv_decide.ax_*`；归纳步由 `induction` + 有限闭式 `decide` 关闭。」

## 须限定

1. 「已证明」指**Lean 模型**；**不是**生成的 Verilog/FIRRTL/Chisel，也**不是** Rust `tick` 仿真器。
2. 归纳步对 `occupancy(8) × rd_en(2) × rst(2) × wr_en(2) × rd_ptr(4) × wr_ptr(4) = 1024` 种**有限闭式**组合穷举；存储内容与写数据不在该字母表内，因此不变量对任意负载成立，但**未对存储内容本身**给出归纳不变量。
3. 深度固定为夹具实例（capacity = 4），不是参数化深度定理。
4. 复位**不清除**存储内容（与 `bitloom-sim` 一致）；`init` 初值语义只由 M1 契约覆盖。
5. 定理集合固定为 `CLAIMS.md` 列出的 10 条；复检要求 Lean `v4.35.0` 与 `lake` 可用，工具缺失即失败。

## 禁止说

1. 禁止说「FIFO 数据完整性已证明」——`data_out` 等于对应入队数据的性质**未证明**（FR202 §12.4 记录在案）。
2. 禁止说「FIFO RTL 已被形式化验证 / 可流片」——本包不涉及 RTL 语义。
3. 禁止说「任意深度 / 任意位宽的 FIFO 已验证」——夹具是 capacity 4、数据位宽由生成器给出，未做参数化。
4. 禁止说「不变量由 sby 发现」——本沙箱 `sby` / `yosys` / `z3` 缺失，不变量全部手工构造，无任何求解器证据。
5. 禁止用本包替代 FR100 / FR119 / FR85 / FR112 / FR159 / FR103 / FR137 / FR164 的任何结论。

## 证据

- 包本体：`_agile-output/proof-packs/fr202-sync-fifo-proof-pack/`
- 构建与门禁日志：`_agile-output/test-artifacts/fr202-m3/fr202_sync_fifo/`
- 汇总：`_agile-output/test-artifacts/fr202-m3/just-lean-pack.txt`、`just-lean-pack-check.txt`

M3 **不改** Rust 生成器与公开 API（FR142 无新增符号），也不改任何包版本；不构成 Phase 25 立项。
