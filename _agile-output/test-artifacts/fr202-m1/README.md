# FR202 M1 运行证据（2026-12-14）

环境：Lean `4.35.0`（四个夹具的 `lean-toolchain`）、Rust `1.97.1`、Linux x86_64。
复现入口：`just lean-check`（`scripts/lean-check.sh`，数据驱动遍历 `crates/bitloom-lean/fixtures/*/fixture.env`）；**不属于** `just test` / `just check`。

## 1. 夹具清单（4 个，18 条定理）

| 夹具 | 设计来源 | 覆盖点 | 定理数 |
| --- | --- | --- | --- |
| `fr202_counter` | `examples/lean_counter` | 基础时序/组合（M0 回归） | 4 |
| `fr202_sync_fifo` | `bitloom_prelude::ip::SyncFifo` | `MemDecl`（异步读）+ 写 + 计数/指针 + `Mux`/`Eq` | 5 |
| `fr202_timer` | `bitloom_prelude::ip::Timer` | **层次化**（Timer + CSR 叶）、`Slice`、32 位 | 4 |
| `fr202_crc8_lut` | `bitloom_prelude::ip::Crc8Lut` | `SyncReadMem` + `init` + 读延迟 1 沿 | 5 |

## 2. 文件与关键结论

| 文件 | 内容 | 关键结论 |
| --- | --- | --- |
| `just-lean-check.txt` | `just lean-check` 全量输出 | `lean-check: OK fixtures=4 theorems=18`，`exit 0` |
| `fr202_*/lake-build.txt` | 每个夹具 `lake build` | 4/4 成功（含手写规格与证明） |
| `fr202_*/axioms.txt` | 每个夹具 `lake env lean Axioms.lean` | 18 条定理全部打印；无 `sorryAx`；公理仅 `propext` / `Quot.sound` / `Classical.choice` |
| `fr202_*/gen.txt` | `cargo bitloom gen-lean --package <pkg>` | 4/4 写出模型 |
| `fr202_*/gen-diff.txt` | 生成物 vs 检出 fixture 的 `diff` | 4/4 空（0 字节）= 无漂移 |
| `fr202_*/sorry-scan.txt` / `axiom-scan.txt` | `sorry`/`admit`/`axiom` 扫描 | 空（0 字节）= 未命中 |
| `fr202_*/lean-version.txt` | `lake env lean --version` | 全部 `4.35.0` |
| `forced-missing.txt` | `BITLOOM_LEAN_FORCE_MISSING=1` | `exit 1` + `error: Lean toolchain unavailable …` |
| `no-toolchain.txt` | PATH 去掉 lean/lake | `exit 1` + `error: lake not found on PATH …` |
| `workspace-tests.txt` | `cargo test --workspace --no-fail-fast` 汇总 | 1846 passed / 89 failed / 56 ignored（失败全部为环境缺工具） |

公理分布（18 条）：`[propext]` × 9、`[propext, Quot.sound]` × 2、`[propext, Classical.choice, Quot.sound]` × 7。

## 3. 边界提醒

- 证据只覆盖 **Lean 模型级** 性质，不覆盖生成的 Verilog、firtool、Yosys、`sby`、Rust `tick`。
- 层次化是**模型层扁平化**：`bitloom-sim` 的 `Sim::new` 拒绝层次化，因此 FR202 M1 没有 `tick` 预言机。
- `width > 64` 时 `BitVec` 与 `u64` 仿真不等价，不作等价性声明。
- 不构成 FR202 立项获批；不关闭 FR100 / FR119 / FR85 / FR112 / FR159。
- 详见 [`docs/fr202-lean4-model-proof.md`](../../../docs/fr202-lean4-model-proof.md) 与
  [`nfr14-risk-fr202-lean4-model-proof-m0.md`](../../implementation-artifacts/nfr14-risk-fr202-lean4-model-proof-m0.md)（M1 增补在同文件末节）。
