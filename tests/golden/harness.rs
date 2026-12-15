//! desktop-2 金像截图 harness (brief 控制器增补 3; 渲染入口已收口)。
//! 集成测试 target: cargo test -p sleepy-app --test golden_harness
//! (crate 入口 = crates/sleepy-app/tests/golden_harness.rs 的 #[path] 引入)。
//! 结构性契约本机可跑 (纯文件/表检查, 零渲染);
//! 截屏用例 #[ignore] 只在 CI xvfb+llvmpipe 执行
//! (cargo test -p sleepy-app --test golden_harness -- --ignored),
//! 本机 Hackintosh 禁跑任何 GUI/GPU/软件渲染路径。
//!
//! host-runtime 义务 11 (u11t) 渲染入口已收口 (targets.rs):
//! 1. compose_target_frame 纯 CPU 帧组装 + capture_target_to_png 离屏渲染
//!    (egui 帧 → wgpu 离屏 RT → readback → 手写 PNG);
//! 2. RT gamma Rgba8Unorm 且 mip_level_count=1 (glass-3 坑位 3 硬约束);
//! 3. 截屏 DPI 钉 1.0 (pixels_per_point=1), 物理 px = 逻辑 dp;
//! 4. PNG 写 tests/golden/actual/<id>, compare.py 对 baselines 比对。

// 路径相对本文件真实位置 (tests/golden/), #[path] 嵌套引入不随外层重定位。
#[path = "targets.rs"]
mod targets;

use targets::{capture_target_to_png, golden_targets};

fn repo_root() -> std::path::PathBuf {
    // CARGO_MANIFEST_DIR = crates/sleepy-app
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

#[test]
fn baselines_directory_structure_exists() {
    let root = repo_root();
    assert!(root.join("tests/golden/baselines").is_dir());
    assert!(root.join("tests/golden/compare.py").is_file());
    assert!(root.join("tests/golden/tolerance_policy.json").is_file());
}

#[test]
fn every_target_has_baseline_slot_documented() {
    // 基线 PNG 由 CI 首跑标定后入库 (渲染入口收口前基线目录只有 README)。
    // 本测试锁目标表与基线目录约定一致, 不要求 PNG 已存在。
    for target in golden_targets() {
        let path = target.baseline_path();
        assert!(
            path.starts_with("tests/golden/baselines/shell/")
                || path.starts_with("tests/golden/baselines/widget/")
                || path.starts_with("tests/golden/baselines/nav/"),
            "{}: 基线槽位必须在 shell/widget/nav 目录族下",
            target.id
        );
    }
}

#[test]
#[ignore = "CI only: xvfb+llvmpipe 离屏截屏; 本机 Hackintosh 禁跑渲染路径"]
fn capture_all_targets_to_png() {
    let actual_dir = repo_root().join("tests/golden/actual");
    let mut failed = Vec::new();
    for target in golden_targets() {
        let out = actual_dir.join(target.id);
        if let Err(e) = capture_target_to_png(&target, &out) {
            failed.push(format!("{}: {e}", target.id));
        }
    }
    if !failed.is_empty() {
        panic!(
            "golden capture failed: {} targets\n{}",
            failed.len(),
            failed.join("\n")
        );
    }
}
