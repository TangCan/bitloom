# FR202 M2 运行证据（2026-12-14）

环境：Lean `4.35.0`（各夹具 `lean-toolchain`）、Rust `1.97.1`、Linux x86_64。
复现入口：`just lean-induction-check`（`scripts/lean-induction-check.sh`）；**不属于** `just test` / `just check`。

| 文件 | 内容 | 关键结论 |
| --- | --- | --- |
| `just-lean-induction-check.txt` | 门禁全量输出 | `OK fixtures=3 theorems=15`，`exit 0`；开头三行 `sby=MISSING` / `yosys=MISSING` / `z3=MISSING` |
| `fr202_counter/{lake-build,axioms}.txt` | `lake build` + `#print axioms` | 5 条无界定理；公理 `propext` / `Quot.sound`（`ovf_at_every_wrap` 另含 `Classical.choice`） |
| `fr202_counter/{sorry-scan,axiom-scan}.txt` | 源码卫生扫描 | 空（0 字节）= 未命中 |
| `fr202_sync_fifo/{lake-build,axioms}.txt` | 同上 | 5 条：容量 + 指针/占用一致性；公理 `[propext, Quot.sound]` |
| `fr202_timer/{lake-build,axioms}.txt` | 同上 | 5 条：无配置不触发 + 复位支配；公理 `[propext, Quot.sound]`（3 条另含 `Classical.choice`） |
| `forced-missing.txt` | `BITLOOM_LEAN_FORCE_MISSING=1 just lean-induction-check` | `exit 1` + `error: Lean toolchain unavailable …` |
| `no-toolchain.txt` | `env -i PATH=/usr/bin:/bin bash scripts/lean-induction-check.sh` | `exit 1` + `error: lake not found on PATH …` |
| `workspace-test-summary.txt` | `cargo test --workspace --no-fail-fast` 汇总 | 502 结果块 / 1845 passed / 90 failed / 56 ignored；失败全部为缺 iverilog/verilator/systemc 等外部工具；`cargo test -p bitloom-lean` 11 passed |
| `bv-decide-axiom-probe.txt` | 临时探针：用 `bv_decide` 关闭 FIFO 归纳步 | `#print axioms` 出现 5 条 `probe_capInv_step._native.bv_decide.ax_1_*` —— 这就是 M2 改用 `decide` 的原因；探针文件已删除，不在门禁内 |

M1 门禁（`just lean-check`）在 M2 改动后重跑仍为 `OK fixtures=4 theorems=18`（日志刷新在 `_agile-output/test-artifacts/fr202-m1/`）。

## M2 定理（16 条，按夹具）

- **counter（6）**：`specCount_add_256`、`run_periodic`、`run_254`、`ovf_at_every_wrap`、`ovf_not_at_cycle_multiple`、`wrap_predicts_zero`。
- **sync_fifo（5）**：`fifoInv_reset`、`fifoInv_step`、`fifoInv_all`、`occupancy_bounded`、`pointers_track_occupancy`。
- **timer（5）**：`idleRun_stays_zero`、`idle_never_fires`、`idle_never_responds`、`resetRun_stays_zero`、`reset_never_fires`。

## 公理纪律（本轮修正）

初版 FIFO 归纳步用 `bv_decide`，`#print axioms` 立即出现 5 条
`Fr202SyncFifo.capInv_step._native.bv_decide.ax_1_*`。原因：Lean 4.35.0 的
`bv_decide` 经 `Lean.Meta.nativeEqTrue`（`Lean/Meta/Native.lean`）把「编译执行
证书 = true」作为新公理加入环境。修正做法：归纳步改为**有限闭式**目标
（`fifoInv_canon`，1024 种控制组合）+ `decide`（内核检查，无新公理）。
门禁显式拒绝 `_native.bv_decide.ax_*`，防止回归。

## 工具缺口（不伪造）

`sby`、`yosys`、`z3` 在本沙箱均**不存在**；所有不变量（周期性、`capInv`、
`ptrInv`、空闲零状态）均为**手工构造**。本目录**没有**任何 `sby` 日志、`.sby`
文件或 UNSAT 证书。

## 边界提醒

- 上述证据只覆盖 **Lean 模型级** 无界性质，不覆盖生成的 Verilog、Rust `tick`、firtool、Yosys、`sby`，也不构成 RTL 等价。
- timer 只证到期语义的**负面一半**；FIFO 未证**数据完整性**；CRC 夹具无 M2 定理。
- 不构成 FR202 立项获批；不关闭 FR100 / FR119 / FR85 / FR112 / FR159 / FR103 / FR137 / FR164。
- 详见 [`docs/fr202-lean4-model-proof.md`](../../../docs/fr202-lean4-model-proof.md) §12 与
  [`nfr14-risk-fr202-lean4-model-proof-m0.md`](../../implementation-artifacts/nfr14-risk-fr202-lean4-model-proof-m0.md) M2 节。
