//! desktop-2 金像截图 harness 的 crate 测试入口。
//! 真源在 tests/golden/harness.rs (与目标表/对照脚本同目录),
//! 本文件只做 #[path] 引入, 使 cargo test -p sleepy-app --test golden_harness 可达。
//! 截屏用例 #[ignore] 只在 CI xvfb+llvmpipe 执行, 本机禁跑渲染路径。

#[path = "../../../tests/golden/harness.rs"]
mod golden_harness;
