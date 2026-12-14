# FR202 M0 运行证据（2026-12-14）

环境：Lean `4.35.0`（`lean-toolchain`）、Rust `1.97.1`、Linux x86_64。
复现入口：`just lean-check`（`scripts/lean-check.sh`）；**不属于** `just test` / `just check`。

| 文件 | 内容 | 关键结论 |
| --- | --- | --- |
| `lake-build.txt` | `lake build`（清空 `.lake` 后） | 6 个 job 全部成功；`Axioms.lean` 打印 4 条 `#print axioms` |
| `axioms.txt` | `lake env lean Axioms.lean` 的 `#print axioms` | 4 条定理；`propext` / `Classical.choice` / `Quot.sound`，**无 `sorryAx`**、无 `Lean.ofReduceBool` |
| `gen.txt` | `cargo bitloom gen-lean --package lean_counter` | 写出 `generated/LeanCounter.lean` |
| `gen-diff.txt` | 生成物 vs 检出 fixture 的 `diff` | 空（0 字节）= 无漂移 |
| `generated/LeanCounter.lean` | 本次生成的模型 | 与 `crates/bitloom-lean/fixtures/fr202_counter/LeanCounter.lean` 逐字节一致 |
| `sorry-scan.txt` / `axiom-scan.txt` | `sorry`/`admit`/`axiom` 扫描 | 空（0 字节）= 未命中 |
| `forced-missing.txt` | `BITLOOM_LEAN_FORCE_MISSING=1` | `exit 1` + `error: Lean toolchain unavailable …` |
| `no-toolchain.txt` | `env -i PATH=/usr/bin:/bin`（无 lean/lake/cargo） | `exit 1` + `error: lake not found on PATH …` |
| `just-lean-check.txt` | `just lean-check` 全量输出 | `lean-check: OK model=LeanCounter theorems=4 expected-lean=4.35.0`，`exit 0` |

## 边界提醒

- 上述证据只覆盖 **Lean 模型级** 性质，不覆盖生成的 Verilog、Rust `tick`、firtool、Yosys、`sby`。
- 不构成 FR202 立项获批；不关闭 FR100 / FR119 / FR85 / FR112 / FR159。
- 详见 [`docs/fr202-lean4-model-proof.md`](../../../docs/fr202-lean4-model-proof.md) 与
  [`nfr14-risk-fr202-lean4-model-proof-m0.md`](../../implementation-artifacts/nfr14-risk-fr202-lean4-model-proof-m0.md)。
