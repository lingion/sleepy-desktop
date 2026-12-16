//! B2 单元 13: DiagDumpProgress 9 阶段进度卡契约。
//! 基线 DiagDumpProgress.kt(枚举序=采集序=UI 展示序, percent 钳位) +
//! JwImportActivity.kt:1426-1442(8dp 间距/阶段文案/步骤 labelSmall/线性进度条) +
//! 阶段文案三语(values:701-709 / values-en:825-833 / values-zh-rCN:738-746,
//! zh "≤30秒/≤16秒" 与默认 "≤30s/≤16s" 差异入册)。

use sleepy_app::screens::import::diag_progress::{DiagDumpProgress, DumpFramePhase, DumpStage};

#[test]
fn nine_stages_in_baseline_collection_order() {
    // 枚举序即 UI 展示序(DomInventory→Storage→Links→NetworkSnapshot→
    // NetworkReplay→ResourceReplay→Cookies→ZipAssembly→SaveShare)。
    assert_eq!(DumpStage::ALL.len(), 9);
    assert_eq!(DumpStage::ALL[0], DumpStage::DomInventory);
    assert_eq!(DumpStage::ALL[4], DumpStage::NetworkReplay);
    assert_eq!(DumpStage::ALL[7], DumpStage::ZipAssembly);
    assert_eq!(DumpStage::ALL[8], DumpStage::SaveShare);
}

#[test]
fn percent_is_done_over_total_clamped() {
    let p = |done: i32| {
        DiagDumpProgress {
            stage: DumpStage::ZipAssembly,
            steps_done: done,
        }
        .percent()
    };
    assert_eq!(p(0), 0);
    assert_eq!(p(4), 44);
    assert_eq!(p(9), 100);
    assert_eq!(p(99), 100, "超 100 钳位");
    assert_eq!(p(-3), 0, "负数钳 0");
}

#[test]
fn step_text_counts_from_one_of_nine() {
    let prog = DiagDumpProgress {
        stage: DumpStage::ZipAssembly,
        steps_done: 7,
    };
    assert_eq!(prog.step_text("zh-CN"), "步骤 8 / 9");
    assert_eq!(prog.step_text("en"), "Step 8 / 9");
}

#[test]
// non_snake_case: 测试名里的 zh_rCN 照抄基线资源目录 values-zh-rCN 的限定符写法, 便于和基线对照;
// 照 dce7826(tests/screens_today_share.rs)的先例, 只在这个测试上放行。
#[allow(non_snake_case)]
fn stage_labels_match_baseline_zh_rCN_and_en_verbatim() {
    // zh 口径 = values-zh-rCN(738-746): 差异键 network_replay/resource_replay
    // 用 "≤30秒/≤16秒"(默认 values 为 "≤30s/≤16s", 差异入册)。
    assert_eq!(
        DumpStage::NetworkReplay.label("zh-CN"),
        "网络请求重放（≤30秒）…"
    );
    assert_eq!(
        DumpStage::ResourceReplay.label("zh-CN"),
        "同源资源重取（≤16秒）…"
    );
    assert_eq!(DumpStage::ZipAssembly.label("zh-CN"), "打包排查全量包…");
    assert_eq!(
        DumpStage::NetworkReplay.label("en"),
        "Replaying network requests (≤30s)…"
    );
    assert_eq!(
        DumpStage::ResourceReplay.label("en"),
        "Re-fetching same-origin resources (≤16s)…"
    );
    assert_eq!(
        DumpStage::SaveShare.label("en"),
        "Saving to Downloads and opening share sheet…"
    );
    // 其余 6 段 zh/en 也逐字可解(非裸键)。
    for stage in DumpStage::ALL {
        let zh = stage.label("zh-CN");
        let en = stage.label("en");
        assert!(!zh.contains("jw_diag_stage"), "{stage:?} zh 裸键: {zh}");
        assert!(!en.contains("jw_diag_stage"), "{stage:?} en 裸键: {en}");
    }
}

// P3-2 注记补齐: jw_diag_progress_percent = "%1$d%%"(values:700 /
// values-en:824 / values-zh-rCN:737 三表同文), 错误弹窗卡末尾
// getString(:1543-1546, progress.percent): %1$d 填百分比, %% 转字面 %。
#[test]
fn percent_text_formats_template_with_literal_percent() {
    let p = |done: i32| DiagDumpProgress {
        stage: DumpStage::ZipAssembly,
        steps_done: done,
    };
    assert_eq!(p(0).percent_text("zh-CN"), "0%");
    assert_eq!(p(4).percent_text("zh-CN"), "44%");
    assert_eq!(p(9).percent_text("en"), "100%");
    assert_eq!(p(99).percent_text("en"), "100%", "钳位后再格式化");
}

// P2-4 (c): 「同步装配一帧即清」桌面等价折算为跨帧可见 — 宣布帧上屏 →
// 下一帧执行装配 → 终态帧清。帧首推进一步, 返回本帧是否执行装配。
#[test]
fn dump_frame_phase_announce_show_then_execute() {
    let mut phase = DumpFramePhase::default();
    assert_eq!(phase, DumpFramePhase::Idle);
    assert!(!phase.pending());
    assert!(!phase.advance(), "空闲帧不执行");
    phase = DumpFramePhase::Announced;
    assert!(phase.pending());
    assert!(!phase.advance(), "宣布后首个帧首: 卡片上屏, 不执行");
    assert_eq!(phase, DumpFramePhase::OnScreen);
    assert!(phase.pending());
    assert!(phase.advance(), "再下一帧执行装配");
    assert_eq!(phase, DumpFramePhase::Idle);
    assert!(!phase.pending());
    assert!(!phase.advance(), "终态后不重复执行");
}
