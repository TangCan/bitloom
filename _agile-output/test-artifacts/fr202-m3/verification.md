# FR202 M3 验证记录（2026-12-14）

工具链（`target/env`，已 gitignore）：Rust 1.97.1 / just 1.42.4 / Lean `leanprover/lean4:v4.35.0`（elan 4.1.2）/ zig 21.1.0 提供的 `cc`。`sby` / `yosys` / `z3` 仍缺失，与 M2 记录一致，本里程碑不产生任何求解器证据。

## 1. 基线（重做 M3 前的 M0–M2 门禁）

| 命令 | 结果 |
| --- | --- |
| `just lean-check` | `fixtures=4 theorems=18` |
| `just lean-induction-check` | `fixtures=3 theorems=16` |

## 2. 包构建

| 命令 | 结果 |
| --- | --- |
| `just lean-pack` | `packs=2 (built)`：counter `m1=4 m2=6`、sync_fifo `m1=5 m2=5` |
| 连续两次 `just lean-pack` | `MANIFEST.sha256` 不变（确定性） |

产物：`_agile-output/proof-packs/fr202-counter-proof-pack/`、`_agile-output/proof-packs/fr202-sync-fifo-proof-pack/`。
原始日志：`just-lean-pack.txt`、`fr202_counter/{lake-build.txt,axioms.rebuilt.txt}`、`fr202_sync_fifo/{lake-build.txt,axioms.rebuilt.txt}`。

## 3. 包校验与离线复检

| 命令 | 结果 |
| --- | --- |
| `just lean-pack-check` | `packs=2 (verified)`，两包均 `OK check` |
| `fr202-counter-proof-pack/recheck.sh` | 哈希 14 项 OK → `lake build` → 公理捕获 diff 一致 → `recheck: OK` |
| `fr202-sync-fifo-proof-pack/recheck.sh` | 同上 → `recheck: OK` |

日志：`just-lean-pack-check.txt`、`recheck-counter.txt`、`recheck-sync-fifo.txt`。

## 4. 失败模式（全部实测非零，未静默通过）

| 场景 | 触发方式 | 退出码 | 关键输出 | 日志 |
| --- | --- | --- | --- | --- |
| 工具被声明缺失 | `BITLOOM_LEAN_FORCE_MISSING=1` | 1 | `refusing silent success` | `forced-missing.txt` |
| Lean 不在 PATH | `PATH=/usr/bin:/bin` | 1 | `lake not found on PATH` | `no-toolchain.txt` |
| 包内容被篡改 | 改 `src/Proofs.lean` | 1 | `hash mismatch for src/Proofs.lean` | `tamper-detected.txt` |
| 公理捕获漂移（哈希自洽） | 删 `axioms.txt` 中一行并重算 manifest | 1 | `axiom capture drifted` | `axiom-drift-detected.txt` |
| 副本陈旧（哈希自洽） | 改 `src/FifoSpec.lean` 并重算 manifest | 1 | `pack copy of FifoSpec.lean is stale` | `stale-src-detected.txt` |

## 5. 公理面

`axioms.txt`（两包）中所有定理只依赖 `propext` / `Quot.sound` / `Classical.choice`；无 `sorryAx`、无 `_native.bv_decide.ax_*`、无白名单外公理（门禁逐包校验，重建后逐字节比对）。

## 6. 未覆盖（不得宣称）

- 包只覆盖 counter / sync_fifo 的 `CLAIMS.md` 所列 10 + 10 条定理；timer 与 crc8_lut 无包。
- 不涉及 RTL 语义、Rust `tick`、多时钟/CDC、参数化宽度、FIFO 数据完整性。
- 未修改 Rust 生成器、公开 API（FR142 无新增符号）、包版本；未发布。
