# Sleepy Desktop 构建规范（BUILD_POLICY）

状态：生效中。适用范围：`sleepy-desktop` 仓库的全部 Rust 构建与测试验证。

## 核心规则

1. **本机禁止创建或保留任何 Rust 构建缓存**，包括但不限于：完整的 `cargo build` / `cargo build --release` 产物目录、`cargo test --workspace` 的构建产物、sccache、cargo-chef 等第三方构建缓存工具的缓存目录，以及人为预热并长期保留的 `target/`。
2. **所有构建与测试验证必须通过 CI 完成**（`.github/workflows/ci.yml`），不得以本机构建/测试结果作为改动是否可以合入的依据。
3. 需要验证改动时，推送分支或开 PR 触发 CI，以 CI 的 `commit-lint` / `fmt-clippy-test` / `build-release` / `gui-smoke` / `golden` 这几个 job 的结果为准。
4. `.cargo/config.toml` 配置的 `rsproxy-sparse` 镜像**只服务本机开发时的索引查询便利**（例如 `cargo check`、rust-analyzer 后台解析、`cargo metadata`），不用于本机跑完整构建；CI 在 checkout 后会显式 `rm -f .cargo/config.toml`，直连 crates.io。
5. 推送前本机会跑一道 `pre-push` 钩子（见下文），对本机残留的构建缓存做体检提醒；它是提醒，不是构建门禁——唯一的构建门禁是 CI。

## 为什么要这样做

2026-12-18 CI 首次跑四条 job 全部失败的复盘（sleepy-desktop-ci-first-run-diagnosis-20261218）发现：`fmt-clippy-test` 在 ubuntu 容器与 windows 上都死在 `cargo test --workspace` 的链接阶段（ubuntu "No space left on device" + collect2 Bus error；windows `link.exe` exit 1140 `ERROR_NOT_ENOUGH_SERVER_MEMORY`）。根因是本机 `target/` 全量 debug 产物已达 16G，远超 runner 可用磁盘/链接内存余量，而不是代码逻辑问题——`wgpu` / `boa_engine` / `egui` / `wry` 全量依赖树在默认 dev profile（`debug=true`，全量调试符号）下体量本就很大，一旦本机持续积累完整构建缓存，就会与 CI 环境的构建假设脱节。

统一规则是：本机不做"完整构建"这件事本身，自然也就不会再产生需要清理、同步或迁移的本机构建缓存；所有人看到的构建结果都来自同一组可复现的 CI runner 镜像与依赖解析路径，不存在"本机过、CI 不过"的漂移。

## 本机允许 / 禁止对照

| 操作 | 是否允许 | 说明 |
| --- | --- | --- |
| 代码编辑、阅读、`grep`/`rg` 搜索 | ✅ 允许 | 不涉及构建 |
| `cargo check`（单次、不刻意保留产物） | ✅ 允许 | 编辑期语法/类型检查，供 IDE/rust-analyzer 使用，不等同于构建缓存 |
| rust-analyzer 后台索引解析 | ✅ 允许 | 依赖 `.cargo/config.toml` 镜像做索引查询，不做完整 link |
| `cargo fmt --check` / `cargo clippy` 的一次性本机检查 | ⚠️ 可用但不作为唯一依据 | 仍以 CI 的 `fmt-clippy-test` job 结果为准 |
| `cargo build` / `cargo build --release` | ❌ 禁止 | 完整构建产物即构建缓存，一律走 CI `build-release` |
| `cargo test` / `cargo test --workspace` | ❌ 禁止 | 一律走 CI `fmt-clippy-test` / `gui-smoke` / `golden` |
| sccache、cargo-chef 等持久化构建缓存工具 | ❌ 禁止 | 本机不得安装或启用 |
| 人为保留/预热 `target/` 作为常驻缓存 | ❌ 禁止 | `target/` 已在 `.gitignore`，不应被当作需要维护的资产 |

## CI 是唯一真源

构建/测试是否通过，以 `.github/workflows/ci.yml` 当前的五个 job 为准：`commit-lint`、`fmt-clippy-test`、`build-release`、`gui-smoke`、`golden`。CI 失败时在 CI 环境复现并修复，不得以"本机编译/测试通过"为由质疑或跳过 CI 结果。CI 自身使用 `Swatinem/rust-cache@v2` 托管的依赖缓存，这是 CI 侧、由 Actions 管理的缓存，与本条规则限制的"用户本机缓存"是两回事，不受本规范约束。

## pre-push 钩子

为了在推送前给出一道提醒（而不是阻断用户已经完成的工作），仓库提供了 `scripts/hooks/pre-push`：

```bash
#!/usr/bin/env bash
# scripts/hooks/pre-push — sleepy-desktop
# 对齐 docs/BUILD_POLICY.md: 本机禁止持久化 Rust 构建缓存, 所有构建验证走 CI。
# 本钩子只做本机残留构建缓存的体检提醒, 不是构建门禁, 不会阻断本次 push。
set -euo pipefail

repo_root="$(git rev-parse --show-toplevel)"
cd "$repo_root"

warned=0

# 1. target/ 体积体检: 超过阈值视为本机执行了完整 cargo build/test 并残留了缓存。
if [ -d target ]; then
  size_kb="$(du -sk target 2>/dev/null | cut -f1)"
  threshold_kb=$((1024 * 1024)) # 1 GiB
  if [ "${size_kb:-0}" -gt "$threshold_kb" ]; then
    warned=1
    echo "[pre-push] 警告: target/ 已达 $(( size_kb / 1024 )) MiB, 疑似本机执行了完整构建。" >&2
    echo "[pre-push] 按 docs/BUILD_POLICY.md: 构建验证一律走 CI, 本机不应保留完整构建产物作缓存。" >&2
  fi
fi

# 2. 已知的本机构建缓存工具残留检测 (sccache / cargo-chef 等)。
for cache_path in "$HOME/.cache/sccache" "target/cargo-chef"; do
  if [ -e "$cache_path" ]; then
    warned=1
    echo "[pre-push] 警告: 检测到本机构建缓存 $cache_path, 违反 docs/BUILD_POLICY.md 的禁本机缓存规则。" >&2
  fi
done

if [ "$warned" -eq 1 ]; then
  echo "[pre-push] 以上仅为提醒, 本次 push 不会被阻断; 请尽快清理本机缓存, 并以 CI 结果作为构建验证的唯一依据。" >&2
fi

exit 0
```

> 已创建 `scripts/hooks/pre-push` 并添加可执行权限（`chmod +x`）。本机启用方式（每台机器执行一次）：
> ```bash
> git config core.hooksPath scripts/hooks
> ```

## 例外情况

极少数场景（例如网络完全不可用、需要离线调试某个 crate 的编译错误）允许临时本机构建，但：

- 构建产物不得保留，排查完立刻 `cargo clean` 或删除 `target/`；
- 该次本机构建结果不能作为改动是否可以合入的依据，仍必须等 CI 跑绿；
- 如果这种例外变得频繁，说明规范或 CI 本身需要调整，而不是本机构建缓存变得"可以接受"。
