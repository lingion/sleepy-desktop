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

use targets::{capture_target_to_png, compose_target_frame, golden_targets};
use targets::{GoldenFamily, GoldenTarget, ThemeVariant, GOLDEN_SEED};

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
                || path.starts_with("tests/golden/baselines/nav/")
                || path.starts_with("tests/golden/baselines/dropdown/")
                || path.starts_with("tests/golden/baselines/picker/")
                || path.starts_with("tests/golden/baselines/component/"),
            "{}: 基线槽位必须在 shell/widget/nav/dropdown/picker/component 目录族下",
            target.id
        );
    }
}

#[test]
fn capture_empty_frame_error_path_does_not_panic_on_unapplied_deltas() {
    // CI 首跑红复现 (纯 CPU, 无 wgpu/GPU): 极窄小窗 (24x16 WeekGrid)
    // 无可见图元 → primitives 为空, capture 走 Err 早退; 修复前该路径把带
    // 字形纹理增量的 TexturesDelta 直接 drop, epaint debug_assert panic
    // (epaint-0.38.0 textures.rs:337 "Deltas need to be handled")。
    // 修复后 capture 全返回路径显式 clear, 本用例只应拿到 Err 不 panic。
    // 前置目标换成宽 0 的 0x16 WeekGrid: 紧凑网格按安卓 WeekGridWidgetProvider.kt:228、
    // :305-308 每帧先画整幅容器底, 24x16 已不是空帧(primitives=1); 宽 0 的窗口没有可见
    // 面积, 实测 primitives 为 0、未应用的字形增量 set 为 1 条, 下面两条前置都成立。
    let target = GoldenTarget {
        id: "widget/regression_empty.png",
        family: GoldenFamily::Widget,
        theme: ThemeVariant::ClassicLight,
        widget_form: Some(targets::WidgetForm::WeekGrid),
        width: 0,
        height: 16,
        seed: GOLDEN_SEED,
        tab: None,
        nav_dock: false,
        long_names: false,
        header_variant: "default",
        dropdown_component: None,
        picker_component: None,
        component_family: None,
        component_form: None,
        settings_route: None,
        period_route: None,
    };
    // 前置事实锁: 该目标确实组装出非空 delta (否则用例测不到 drop 路径)。
    let mut probe = compose_target_frame(&target);
    assert!(
        probe.primitives.is_empty(),
        "极窄小窗目标应产出空帧 (primitives={})",
        probe.primitives.len()
    );
    assert!(
        !probe.textures_delta.set.is_empty(),
        "空帧目标应带未应用字形纹理增量 (delta drop 复现前提)"
    );
    probe.textures_delta.clear();
    drop(probe);
    let out = std::env::temp_dir().join("sleepy-golden-regression-empty-should-not-exist.png");
    let err = capture_target_to_png(&target, &out).expect_err("空帧必须拒绝写 PNG 返回 Err");
    assert!(err.contains("empty frame"), "错误语义不变: {err}");
    assert!(!out.exists(), "空帧不得落盘");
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
