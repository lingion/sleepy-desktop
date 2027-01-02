//! render-1 义务4: screens-5 导入预览/入口/草稿箱绘制接线纯逻辑锁。
//! 真源: screens/import/{preview_ui,entry,draft_box} 已锁模型 +
//! ImportSheet.kt 视觉常量(模型注释携带行号)。
//! 只锁 token 到色板的折算与分区前景配对, 绘制面 cargo check 编译验证。
//! B2 修复轮1 波B(P2-4/P3-1): 进度卡组件单点与 Activity 级错误弹窗走
//! egui 内存 run_ui 帧探针(纯 CPU), 逐值锁 JwImportActivity.kt:1476-1557。

use egui::epaint::{CornerRadius, RectShape};
use egui::{Color32, Context, FontId, Pos2, RawInput, Rect, Shape};
use sleepy_app::render::import::{
    paint_diag_progress_card, preview_container_color, section_foreground, show_import_entry,
    show_jw_error_dialog, JwErrorDialogAction,
};
use sleepy_app::screens::import::diag_progress::{DiagDumpProgress, DumpStage};
use sleepy_app::screens::import::preview_ui::{PreviewSection, PreviewSectionKind};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_app::theme::type_scale::{text_format, TypeToken};

fn flatten(shape: &Shape, out: &mut Vec<Shape>) {
    match shape {
        Shape::Vec(children) => children.iter().for_each(|c| flatten(c, out)),
        other => out.push(other.clone()),
    }
}

/// 帧探针: 首帧暖字体, 取末帧扁平化形状(Frame 阴影+底色为 Shape::Vec)。
/// 每帧 time 前进 1s, 让 Area 淡入动画走完(否则弹窗底色被不透明度相乘)。
fn probe(width: f32, mut paint: impl FnMut(&mut egui::Ui)) -> Vec<Shape> {
    let ctx = Context::default();
    install_fonts(&ctx);
    let input = |t: f64| RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(width, 1400.0),
        )),
        time: Some(t),
        ..Default::default()
    };
    for t in 0..2 {
        let mut warm = ctx.run_ui(input(t as f64), &mut paint);
        warm.textures_delta.clear();
    }
    let mut out = ctx.run_ui(input(2.0), paint);
    out.textures_delta.clear();
    let mut flat = Vec::new();
    for clipped in &out.shapes {
        flatten(&clipped.shape, &mut flat);
    }
    flat
}

/// egui 0.38 wheel_state.rs 会平滑普通滚轮, ScrollArea 又在绘完正文后更新
/// offset。推进模拟时间并耗尽滚轮余量, 返回下一帧已经应用 offset 的图形。
fn wheel_scroll(
    ctx: &Context,
    input: RawInput,
    delta_y: f32,
    mut paint: impl FnMut(&mut egui::Ui),
) -> egui::FullOutput {
    let mut wheel_input = input.clone();
    wheel_input.predicted_dt = 0.1;
    wheel_input.events.push(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, delta_y),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: Default::default(),
    });
    let mut out = ctx.run_ui(wheel_input, &mut paint);
    out.textures_delta.clear();
    // 每 0.1s 消耗 90% 余量; 连 20000 点滚动也在第六帧清空,
    // 再留两帧给正文坐标和交互矩形同步。这里不等待真实时间。
    for _ in 0..8 {
        let mut settle = input.clone();
        settle.predicted_dt = 0.1;
        settle.events.clear();
        out = ctx.run_ui(settle, &mut paint);
        out.textures_delta.clear();
    }
    out
}

/// (文本, 字色, 字号族, 左上角)。
fn painted_texts(shapes: &[Shape]) -> Vec<(String, Color32, FontId, Pos2)> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text(t) => {
                let format = &t.galley.job.sections[0].format;
                Some((
                    t.galley.job.text.clone(),
                    format.color,
                    format.font_id.clone(),
                    t.pos,
                ))
            }
            _ => None,
        })
        .collect()
}

fn painted_rects(shapes: &[Shape]) -> Vec<RectShape> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect(r) => Some(r.clone()),
            _ => None,
        })
        .collect()
}

/// 同 painted_texts, 但额外带文字矩形(galley 尺寸), 供越界/重叠断言用。
fn painted_text_rects(shapes: &[Shape]) -> Vec<(String, Rect)> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text(t) => Some((
                t.galley.job.text.clone(),
                Rect::from_min_size(t.pos, t.galley.size()),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn container_tokens_map_to_palette_roles() {
    // ImportSheet.kt L1443-1461 徽章底色 token 与色板角色一一对应。
    let scheme = light_scheme();
    assert_eq!(
        preview_container_color(&scheme, "primaryContainer"),
        scheme.primary_container
    );
    assert_eq!(
        preview_container_color(&scheme, "errorContainer"),
        scheme.error_container
    );
    assert_eq!(
        preview_container_color(&scheme, "secondaryContainer"),
        scheme.secondary_container
    );
    assert_eq!(
        preview_container_color(&scheme, "tertiaryContainer"),
        scheme.tertiary_container
    );
    assert_eq!(
        preview_container_color(&scheme, "surfaceContainer"),
        scheme.surface_container
    );
}

#[test]
fn explicit_fg_wins_and_otherwise_pairs_on_container() {
    // 模型注释: 基线仅红条显式给字色, 其余分区由 container 配对推导。
    let scheme = light_scheme();
    let mut warning = PreviewSection {
        kind: PreviewSectionKind::ParserWarning,
        container: "errorContainer",
        fg: Some("onErrorContainer"),
        title: None,
        hint: None,
        items: Vec::new(),
        overflow: None,
        monospace: false,
    };
    assert_eq!(
        section_foreground(&scheme, &warning),
        scheme.on_error_container
    );
    warning.fg = None;
    assert_eq!(
        section_foreground(&scheme, &warning),
        scheme.on_error_container
    );
    let info = PreviewSection {
        kind: PreviewSectionKind::Info,
        container: "surfaceContainer",
        fg: None,
        title: None,
        hint: None,
        items: Vec::new(),
        overflow: None,
        monospace: false,
    };
    assert_eq!(section_foreground(&scheme, &info), scheme.on_surface);
}

// P3-1 / 控制器裁决(a): 进度卡 = 错误弹窗卡规格(JwImportActivity.kt:1508-1551)。
// Card(fillMaxWidth, surfaceContainerHigh, elevation 6dp, 形状 medium 12) +
// padding 16; 步骤 labelLarge onSurfaceVariant → 4dp → 阶段 titleSmall
// onSurface → 8dp → LinearProgressIndicator(4dp 轨道 surfaceContainer, 主色
// primary) → 4dp → jw_diag_progress_percent labelMedium onSurfaceVariant。
#[test]
fn diag_progress_card_matches_error_dialog_card_spec() {
    let scheme = light_scheme();
    let progress = DiagDumpProgress {
        stage: DumpStage::ZipAssembly,
        steps_done: 4,
    };
    let shapes = probe(400.0, |ui| {
        paint_diag_progress_card(ui, &scheme, progress, "zh-CN");
    });
    let texts = painted_texts(&shapes);
    let labels: Vec<&str> = texts.iter().map(|t| t.0.as_str()).collect();
    assert_eq!(labels, ["步骤 5 / 9", "打包排查全量包…", "44%"]);
    let (step, stage, percent) = (&texts[0], &texts[1], &texts[2]);
    assert_eq!(step.2, text_format(TypeToken::LabelLarge).font_id);
    assert_eq!(step.1, scheme.on_surface_variant);
    assert_eq!(stage.2, text_format(TypeToken::TitleSmall).font_id);
    assert_eq!(stage.1, scheme.on_surface);
    assert_eq!(percent.2, text_format(TypeToken::LabelMedium).font_id);
    assert_eq!(percent.1, scheme.on_surface_variant);

    let rects = painted_rects(&shapes);
    let card = rects
        .iter()
        .find(|r| r.fill == scheme.surface_container_high && r.blur_width == 0.0)
        .expect("Card 容器 surfaceContainerHigh(:1514)");
    assert_eq!(
        card.corner_radius,
        CornerRadius::same(12),
        "CardDefaults 形状 medium(Theme.kt:343)"
    );
    assert!(
        rects
            .iter()
            .any(|r| r.blur_width == 6.0 && r.fill == Color32::from_black_alpha(77)),
        "elevation 6dp(:1516) 按 float_host 折算先例: blur=6, 黑 0.30",
    );
    let track = rects
        .iter()
        .find(|r| r.fill == scheme.surface_container)
        .expect("轨道 trackColor = surfaceContainer(:1539)");
    assert_eq!(track.rect.height(), 4.0, "M3 线性进度 4dp 轨道");
    assert!(
        (track.rect.width() - (card.rect.width() - 32.0)).abs() < 0.5,
        "fillMaxWidth"
    );
    let bar = rects
        .iter()
        .find(|r| r.fill == scheme.primary)
        .expect("指示条 color = primary(:1538)");
    assert_eq!(bar.rect.height(), 4.0);
    assert!(
        (bar.rect.width() - track.rect.width() * 0.44).abs() < 0.5,
        "progress = percent/100"
    );
    assert!(
        (track.rect.left() - card.rect.left() - 16.0).abs() < 0.5,
        "padding 16(:1518)"
    );
    assert!(
        (step.3.y - card.rect.top() - 16.0).abs() < 0.5,
        "padding 16(:1518)"
    );
    // 竖向节奏: 步骤 → 阶段 → 轨道 → 百分比(Spacer 4/8/4)。
    assert!(step.3.y < stage.3.y && stage.3.y < track.rect.top());
    assert!(track.rect.bottom() < percent.3.y);
}

// percent 0 时只画轨道不画指示条(progress = 0/100)。
#[test]
fn diag_progress_card_zero_percent_draws_track_only() {
    let scheme = light_scheme();
    let progress = DiagDumpProgress {
        stage: DumpStage::ZipAssembly,
        steps_done: 0,
    };
    let shapes = probe(400.0, |ui| {
        paint_diag_progress_card(ui, &scheme, progress, "en");
    });
    let labels: Vec<String> = painted_texts(&shapes).into_iter().map(|t| t.0).collect();
    assert_eq!(
        labels,
        ["Step 1 / 9", "Packaging diagnostic archive…", "0%"]
    );
    let rects = painted_rects(&shapes);
    assert!(rects.iter().any(|r| r.fill == scheme.surface_container));
    assert!(
        !rects.iter().any(|r| r.fill == scheme.primary),
        "0% 无指示条"
    );
}

// P2-4 (a): Activity 级错误 AlertDialog(JwImportActivity.kt:1476-1557)。
// 经典动作路(nativeActions=false, 与桌面导入弹窗同款折算, 玻璃分支归 CI):
// 标题 → 正文(:1494-1501) → Spacer 20 + DialogActionButtons(:1502-1505;
// Row 序 dismiss → third → confirm, 第三键 secondaryContainer 在左, 确认
// primary 在右) → Spacer 12 + 进度卡(:1508-1551)。
#[test]
fn jw_error_dialog_paints_title_message_actions_then_progress_card() {
    let scheme = light_scheme();
    let progress = DiagDumpProgress {
        stage: DumpStage::ZipAssembly,
        steps_done: 0,
    };
    let shapes = probe(900.0, |ui| {
        show_jw_error_dialog(
            ui.ctx(),
            &scheme,
            "解析失败：未找到课表",
            Some(progress),
            "zh-CN",
        );
    });
    let texts = painted_texts(&shapes);
    let find = |s: &str| {
        texts
            .iter()
            .find(|t| t.0 == s)
            .unwrap_or_else(|| panic!("缺 {s}: {texts:?}"))
            .clone()
    };
    let title = find("导入遇到问题");
    let message = find("解析失败：未找到课表");
    let export = find("导出排查全量包");
    let dismiss = find("知道了");
    let step = find("步骤 1 / 9");
    find("打包排查全量包…");
    find("0%");
    // M3 AlertDialog 默认槽位样式: 标题 headlineSmall onSurface; 正文
    // bodyMedium, 字色 onSurfaceVariant(:1500 显式)。
    assert_eq!(title.2, text_format(TypeToken::HeadlineSmall).font_id);
    assert_eq!(title.1, scheme.on_surface);
    assert_eq!(message.2, text_format(TypeToken::BodyMedium).font_id);
    assert_eq!(message.1, scheme.on_surface_variant);
    // BlockButton: labelLarge; 第三键 onSecondaryContainer, 确认 onPrimary。
    assert_eq!(export.2, text_format(TypeToken::LabelLarge).font_id);
    assert_eq!(export.1, scheme.on_secondary_container);
    assert_eq!(dismiss.2, text_format(TypeToken::LabelLarge).font_id);
    assert_eq!(dismiss.1, scheme.on_primary);
    // 竖序: 标题 < 正文 < 动作行 < 进度卡(经典路先动作后卡)。
    assert!(title.3.y < message.3.y);
    assert!(message.3.y < export.3.y);
    assert!(export.3.y < step.3.y);
    // 横排: 第三键在确认左。
    assert!((export.3.y - dismiss.3.y).abs() < 0.5);
    assert!(export.3.x < dismiss.3.x);

    let rects = painted_rects(&shapes);
    let surface = rects
        .iter()
        .find(|r| {
            r.fill == scheme.surface_container_high && r.corner_radius == CornerRadius::same(28)
        })
        .expect("弹窗容器 surfaceContainerHigh + extraLarge 28(Theme.kt:338-345)");
    assert_eq!(surface.rect.width(), 560.0, "sizeIn(280..560) 宽窗取上限");
    assert!(
        (title.3.x - surface.rect.left() - 24.0).abs() < 0.5,
        "DialogPadding 24"
    );
    assert!(
        (title.3.y - surface.rect.top() - 24.0).abs() < 0.5,
        "DialogPadding 24"
    );
    let export_btn = rects
        .iter()
        .find(|r| r.fill == scheme.secondary_container && r.rect.contains(export.3))
        .expect("第三键色块 secondaryContainer");
    let dismiss_btn = rects
        .iter()
        .find(|r| r.fill == scheme.primary && r.rect.contains(dismiss.3))
        .expect("确认键色块 primary");
    assert_eq!(export_btn.rect.height(), 48.0, "Buttons.regularHeight");
    assert_eq!(dismiss_btn.rect.height(), 48.0);
    assert_eq!(
        export_btn.corner_radius,
        CornerRadius::same(16),
        "Buttons.shape = large"
    );
    // 横排权重 = 必需宽比(normalizedWeights, 14dp/字 + 32): 7 字 : 3 字 = 130 : 74,
    // 行宽 = 560 - 48, 键间 8。
    let row = 560.0 - 48.0 - 8.0;
    assert!((export_btn.rect.width() - row * 130.0 / 204.0).abs() < 1.0);
    assert!((dismiss_btn.rect.width() - row * 74.0 / 204.0).abs() < 1.0);
    assert!(
        (dismiss_btn.rect.left() - export_btn.rect.right() - 8.0).abs() < 0.5,
        "ROW_GAP_DP 8"
    );
}

// dumpProgress?.let(:1508): 无进度不画卡。
#[test]
fn jw_error_dialog_without_progress_has_no_card() {
    let scheme = light_scheme();
    let shapes = probe(900.0, |ui| {
        show_jw_error_dialog(ui.ctx(), &scheme, "坏数据", None, "zh-CN");
    });
    let texts = painted_texts(&shapes);
    assert!(texts.iter().any(|t| t.0 == "导入遇到问题"));
    assert!(texts.iter().any(|t| t.0 == "坏数据"));
    assert!(
        !texts.iter().any(|t| t.0.starts_with("步骤")),
        "无进度不画卡: {texts:?}"
    );
}

// DialogActionsLayoutPolicyBridge.fit: en 标签(25+7 字 × 14 + 2 × 32 + 8 = 520)
// 超行宽 512 → 整组竖排全宽, 序 third → confirm(:152-191)。
#[test]
fn jw_error_dialog_en_labels_fall_back_to_vertical_stack() {
    let scheme = light_scheme();
    let shapes = probe(900.0, |ui| {
        show_jw_error_dialog(ui.ctx(), &scheme, "Bad data", None, "en");
    });
    let texts = painted_texts(&shapes);
    assert!(texts.iter().any(|t| t.0 == "Import Problem"));
    let export = texts
        .iter()
        .find(|t| t.0 == "Export Diagnostic Package")
        .expect("en 第三键");
    let dismiss = texts.iter().find(|t| t.0 == "Dismiss").expect("en 确认");
    assert!(export.3.y < dismiss.3.y, "竖排第三键在上");
    let rects = painted_rects(&shapes);
    let export_btn = rects
        .iter()
        .find(|r| r.fill == scheme.secondary_container && r.rect.contains(export.3))
        .expect("第三键色块");
    let dismiss_btn = rects
        .iter()
        .find(|r| r.fill == scheme.primary && r.rect.contains(dismiss.3))
        .expect("确认键色块");
    assert_eq!(export_btn.rect.width(), 512.0, "竖排 fillMaxWidth");
    assert_eq!(dismiss_btn.rect.width(), 512.0);
    assert!(
        (dismiss_btn.rect.top() - export_btn.rect.bottom() - 8.0).abs() < 0.5,
        "竖排 spacedBy 8"
    );
}

// 动作回传: 「知道了」→ Dismiss(:1483 errorMsg = null), 「导出排查全量包」→
// ExportDiagnostics(:1485 exportDiagnosticDump)。指针按下/抬起两帧模拟点击。
#[test]
fn jw_error_dialog_buttons_map_to_actions() {
    let scheme = light_scheme();
    for (label, expected) in [
        ("知道了", JwErrorDialogAction::Dismiss),
        ("导出排查全量包", JwErrorDialogAction::ExportDiagnostics),
    ] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let base = || RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(900.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut target = None;
        for _ in 0..2 {
            let mut out = ctx.run_ui(base(), |ui| {
                show_jw_error_dialog(ui.ctx(), &scheme, "x", None, "zh-CN");
            });
            out.textures_delta.clear();
            let mut flat = Vec::new();
            for clipped in &out.shapes {
                flatten(&clipped.shape, &mut flat);
            }
            target = painted_texts(&flat)
                .into_iter()
                .find(|t| t.0 == label)
                .map(|t| t.3 + egui::vec2(4.0, 4.0));
        }
        let pos = target.expect("按钮上屏");
        let mut press = base();
        press.events = vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
        ];
        let mut out = ctx.run_ui(press, |ui| {
            show_jw_error_dialog(ui.ctx(), &scheme, "x", None, "zh-CN");
        });
        out.textures_delta.clear();
        let mut release = base();
        release.events = vec![egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        }];
        let mut got = None;
        let mut out = ctx.run_ui(release, |ui| {
            if let Some(action) = show_jw_error_dialog(ui.ctx(), &scheme, "x", None, "zh-CN") {
                got = Some(action);
            }
        });
        out.textures_delta.clear();
        assert_eq!(got, Some(expected), "{label}");
    }
}

// P2-4 (a): 入口页内联红字只属 ImportSheet 路(inline_error=true);
// JwImportActivity 路(false)错误归 Activity 级弹窗, 入口页不画。
#[test]
fn import_entry_inline_error_follows_route_flag() {
    use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
    let scheme = light_scheme();
    for inline in [true, false] {
        let shapes = probe(600.0, |ui| {
            let mut state = ImportEntryState::new(EntryContext {
                adding_courses: false,
                target_table_id: 1,
                has_target_table: true,
            });
            state.report_raw_error("坏数据");
            let mut text = String::new();
            show_import_entry(
                ui,
                &scheme,
                &mut state,
                &mut text,
                false,
                inline,
                sleepy_core::prefs::store::UiStyle::Classic,
            );
        });
        let painted = painted_texts(&shapes)
            .iter()
            .any(|t| t.0 == "坏数据" && t.1 == scheme.error);
        assert_eq!(painted, inline, "inline_error={inline}");
    }
}

// render-1 修复轮(入口页重绘): 六行图标 + 文字全量上屏(ImportMethodRow/
// ImportMethodIcon, ImportSheet.kt:1003-1083)。
#[test]
fn import_entry_rows_paint_all_icons_and_labels() {
    use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
    let scheme = light_scheme();
    let shapes = probe(900.0, |ui| {
        let mut state = ImportEntryState::new(EntryContext {
            adding_courses: true,
            target_table_id: 1,
            has_target_table: true,
        });
        let mut text = String::new();
        sleepy_app::render::import::show_import_entry(
            ui,
            &scheme,
            &mut state,
            &mut text,
            true,
            true,
            sleepy_core::prefs::store::UiStyle::Classic,
        );
    });
    let texts = painted_texts(&shapes);
    let labels: Vec<&str> = texts.iter().map(|t| t.0.as_str()).collect();
    for want in [
        "从现有课表",
        "教务直连",
        "粘贴课表文本",
        "AI 截图转换",
        "手动添加课程",
        "从文件导入",
    ] {
        assert!(labels.contains(&want), "缺行文字 {want}: {labels:?}");
    }
    let rects = painted_rects(&shapes);
    let icon_boxes = rects
        .iter()
        .filter(|r| r.fill == scheme.primary_container && (r.rect.width() - 40.0).abs() < 0.5)
        .count();
    assert_eq!(icon_boxes, 6, "经典主题六行图标底全量上屏");
}

// 整行可点(:1030-1041 clickable 覆盖整行): 点行尾空白(标签右侧、图标左侧
// 的留白区)也应命中同一行, 回传该行动作。
#[test]
fn import_entry_row_trailing_whitespace_click_triggers_action() {
    use sleepy_app::render::import::EntryPaintAction;
    use sleepy_app::screens::import::entry::{EntryContext, EntryKind, ImportEntryState};
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let base = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 1200.0),
        )),
        ..Default::default()
    };
    let mut state = ImportEntryState::new(EntryContext {
        adding_courses: false,
        target_table_id: 0,
        has_target_table: false,
    });
    let mut text = String::new();
    // 两帧空画预热(字体/布局稳定, 对位 jw_error_dialog_buttons_map_to_actions 先例)。
    let mut jw_pos = None;
    for _ in 0..2 {
        let mut out = ctx.run_ui(base(), |ui| {
            sleepy_app::render::import::show_import_entry(
                ui,
                &scheme,
                &mut state,
                &mut text,
                false,
                true,
                sleepy_core::prefs::store::UiStyle::Classic,
            );
        });
        out.textures_delta.clear();
        let mut flat = Vec::new();
        for clipped in &out.shapes {
            flatten(&clipped.shape, &mut flat);
        }
        jw_pos = painted_texts(&flat)
            .into_iter()
            .find(|t| t.0 == "教务直连")
            .map(|t| t.3);
    }
    let label_pos = jw_pos.expect("教务直连行已上屏");
    // 行尾空白: 标签右侧远端(非文字字形覆盖区), 仍落在整行命中矩形内。
    let click_pos = egui::pos2(850.0, label_pos.y);
    let mut press = base();
    press.events = vec![
        egui::Event::PointerMoved(click_pos),
        egui::Event::PointerButton {
            pos: click_pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
    ];
    let mut out = ctx.run_ui(press, |ui| {
        sleepy_app::render::import::show_import_entry(
            ui,
            &scheme,
            &mut state,
            &mut text,
            false,
            true,
            sleepy_core::prefs::store::UiStyle::Classic,
        );
    });
    out.textures_delta.clear();
    let mut release = base();
    release.events = vec![egui::Event::PointerButton {
        pos: click_pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    }];
    let mut got = None;
    let mut out = ctx.run_ui(release, |ui| {
        if let Some(action) = sleepy_app::render::import::show_import_entry(
            ui,
            &scheme,
            &mut state,
            &mut text,
            false,
            true,
            sleepy_core::prefs::store::UiStyle::Classic,
        ) {
            got = Some(action);
        }
    });
    out.textures_delta.clear();
    assert_eq!(
        got,
        Some(EntryPaintAction::Row(EntryKind::JwDirect)),
        "行尾空白点击应命中整行"
    );
}

// 禁用行不可点(加课且无目标表 → can_import 为 false, 全部行禁用): 点行中心
// 不触发任何动作, 颜色/文案不变(安卓禁用态不变淡, 本层零第二份褪色折算)。
#[test]
fn import_entry_disabled_row_click_is_noop() {
    use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let base = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 1200.0),
        )),
        ..Default::default()
    };
    let mut state = ImportEntryState::new(EntryContext {
        adding_courses: true,
        target_table_id: 0,
        has_target_table: false,
    });
    let mut text = String::new();
    let mut jw_pos = None;
    for _ in 0..2 {
        let mut out = ctx.run_ui(base(), |ui| {
            sleepy_app::render::import::show_import_entry(
                ui,
                &scheme,
                &mut state,
                &mut text,
                true,
                true,
                sleepy_core::prefs::store::UiStyle::Classic,
            );
        });
        out.textures_delta.clear();
        let mut flat = Vec::new();
        for clipped in &out.shapes {
            flatten(&clipped.shape, &mut flat);
        }
        jw_pos = painted_texts(&flat)
            .into_iter()
            .find(|t| t.0 == "教务直连")
            .map(|t| t.3);
    }
    let click_pos = jw_pos.expect("教务直连行已上屏") + egui::vec2(4.0, 4.0);
    let mut press = base();
    press.events = vec![
        egui::Event::PointerMoved(click_pos),
        egui::Event::PointerButton {
            pos: click_pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
    ];
    let mut out = ctx.run_ui(press, |ui| {
        sleepy_app::render::import::show_import_entry(
            ui,
            &scheme,
            &mut state,
            &mut text,
            true,
            true,
            sleepy_core::prefs::store::UiStyle::Classic,
        );
    });
    out.textures_delta.clear();
    let mut release = base();
    release.events = vec![egui::Event::PointerButton {
        pos: click_pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    }];
    let mut got = None;
    let mut out = ctx.run_ui(release, |ui| {
        if let Some(action) = sleepy_app::render::import::show_import_entry(
            ui,
            &scheme,
            &mut state,
            &mut text,
            true,
            true,
            sleepy_core::prefs::store::UiStyle::Classic,
        ) {
            got = Some(action);
        }
    });
    out.textures_delta.clear();
    assert_eq!(got, None, "禁用行点击不应触发动作");
}

// 解析/预览按钮文案随 isLoading 切换(:452-472): 解析中 import_parsing,
// 否则 import_preview(键 import_parse 已不再使用)。
#[test]
fn import_entry_parse_button_label_switches_with_loading() {
    use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
    let scheme = light_scheme();
    for (loading, want) in [(false, "预览导入"), (true, "解析中…")] {
        let shapes = probe(900.0, |ui| {
            let mut state = ImportEntryState::new(EntryContext {
                adding_courses: false,
                target_table_id: 1,
                has_target_table: true,
            });
            state.toggle_paste();
            state.set_input_text("周一 1-2 高等数学".to_owned());
            state.set_loading(loading);
            let mut text = String::from("周一 1-2 高等数学");
            sleepy_app::render::import::show_import_entry(
                ui,
                &scheme,
                &mut state,
                &mut text,
                false,
                true,
                sleepy_core::prefs::store::UiStyle::Classic,
            );
        });
        let texts = painted_texts(&shapes);
        assert!(
            texts.iter().any(|t| t.0 == want),
            "loading={loading} 应画 {want}: {texts:?}"
        );
    }
}

// 多行输入框高 160(:439-449), 整宽, 底 surfaceContainerHighest。
#[test]
fn import_entry_paste_field_height_is_160() {
    use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
    let scheme = light_scheme();
    let shapes = probe(900.0, |ui| {
        let mut state = ImportEntryState::new(EntryContext {
            adding_courses: false,
            target_table_id: 1,
            has_target_table: true,
        });
        state.toggle_paste();
        let mut text = String::new();
        sleepy_app::render::import::show_import_entry(
            ui,
            &scheme,
            &mut state,
            &mut text,
            false,
            true,
            sleepy_core::prefs::store::UiStyle::Classic,
        );
    });
    let rects = painted_rects(&shapes);
    let field = rects
        .iter()
        .find(|r| r.fill == scheme.surface_container_highest)
        .expect("粘贴框底色 surfaceContainerHighest 已上屏");
    assert!(
        (field.rect.height() - 160.0).abs() < 0.5,
        "粘贴框高应为 160: {}",
        field.rect.height()
    );
}

// 折叠头总高 = 内容最小高 48 + 上下 padding 各 8 = 64(ImportSheet.kt:1012-
// 1021 AccordionHeader contentPadding vertical=8)。用相邻两行标签 y 中心的
// 间距反推: 行间无 spacing, 两行中心距 = (h1+h2)/2, h1(教务直连整行) 已知
// 为 ENTRY_ROW_ICON_BOX(40)+ENTRY_ROW_PAD_V(14)*2=68, 可解出折叠头高 h2。
#[test]
fn import_entry_paste_header_height_is_64() {
    use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
    let scheme = light_scheme();
    let shapes = probe(900.0, |ui| {
        let mut state = ImportEntryState::new(EntryContext {
            adding_courses: false,
            target_table_id: 1,
            has_target_table: true,
        });
        let mut text = String::new();
        sleepy_app::render::import::show_import_entry(
            ui,
            &scheme,
            &mut state,
            &mut text,
            false,
            true,
            sleepy_core::prefs::store::UiStyle::Classic,
        );
    });
    let texts = painted_texts(&shapes);
    let jw_y = texts
        .iter()
        .find(|t| t.0 == "教务直连")
        .map(|t| t.3.y)
        .expect("教务直连行已上屏");
    let paste_y = texts
        .iter()
        .find(|t| t.0 == "粘贴课表文本")
        .map(|t| t.3.y)
        .expect("折叠头已上屏");
    const JW_ROW_HEIGHT: f32 = 40.0 + 14.0 * 2.0; // ENTRY_ROW_ICON_BOX + ENTRY_ROW_PAD_V*2
    let header_height = 2.0 * (paste_y - jw_y) - JW_ROW_HEIGHT;
    assert!(
        (header_height - 64.0).abs() < 0.5,
        "折叠头高应为 64(48 内容 + 上下 padding 各 8): {header_height}"
    );
}

// 展开后总高度变大(粘贴框作为展开区内容只在展开时上屏), 且行尾箭头旋转
// 目标为 180 度(EXPAND_MORE_OUTLINED 绕自身中心旋转, :1009-1029)。箭头是
// 本帧唯一 tint = onSurfaceVariant 的网格(经典主题下其余行图标均为
// onPrimaryContainer), 用其不透明顶点相对包围盒几何中心的纵向质心偏移
// 方向翻转来判定旋转确已到位(而非卡在中途)。
#[test]
fn import_entry_paste_header_expands_height_and_rotates_arrow() {
    use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
    let scheme = light_scheme();
    fn chevron_centroid_offset(
        shapes: &[Shape],
        scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
    ) -> f32 {
        // 画面上还有别的同色(on_surface_variant)图标, 把它们全部合在一起算
        // 质心没有意义; 只取折叠头标题同一行、最靠右的那一个网格(箭头在
        // 行尾), 单独算它的质心偏移。
        let title_center_y = painted_text_rects(shapes)
            .into_iter()
            .find(|(t, _)| t == "粘贴课表文本")
            .map(|(_, r)| r.center().y)
            .expect("折叠头标题已上屏");
        let mut best: Option<(egui::Rect, std::sync::Arc<egui::epaint::Mesh>)> = None;
        for s in shapes {
            if let Shape::Mesh(m) = s {
                if !m
                    .vertices
                    .iter()
                    .any(|v| v.color == scheme.on_surface_variant)
                {
                    continue;
                }
                let mut bounds = egui::Rect::NOTHING;
                let mut any = false;
                for v in &m.vertices {
                    if v.color.a() > 0 {
                        bounds.extend_with(v.pos);
                        any = true;
                    }
                }
                if !any || (bounds.center().y - title_center_y).abs() > 24.0 {
                    continue;
                }
                let better = match &best {
                    Some((b, _)) => bounds.right() > b.right(),
                    None => true,
                };
                if better {
                    best = Some((bounds, m.clone()));
                }
            }
        }
        let (bounds, mesh) = best.expect("应找到折叠头同一行、最靠右的箭头网格");
        let mut sum_y = 0.0_f32;
        let mut count = 0.0_f32;
        for v in &mesh.vertices {
            if v.color.a() > 0 {
                sum_y += v.pos.y;
                count += 1.0;
            }
        }
        assert!(count > 0.0, "应找到箭头网格");
        (sum_y / count) - bounds.center().y
    }
    let run = |expanded: bool| {
        probe(900.0, |ui| {
            let mut state = ImportEntryState::new(EntryContext {
                adding_courses: false,
                target_table_id: 1,
                has_target_table: true,
            });
            if expanded {
                state.toggle_paste();
            }
            let mut text = String::new();
            sleepy_app::render::import::show_import_entry(
                ui,
                &scheme,
                &mut state,
                &mut text,
                false,
                true,
                sleepy_core::prefs::store::UiStyle::Classic,
            );
        })
    };
    let collapsed = run(false);
    let expanded = run(true);
    // 粘贴框只在展开时上屏, 证明展开确实追加了内容/高度。
    let has_paste_field = |shapes: &[Shape]| {
        painted_rects(shapes)
            .iter()
            .any(|r| r.fill == scheme.surface_container_highest)
    };
    assert!(!has_paste_field(&collapsed), "收起时不应画粘贴框");
    assert!(has_paste_field(&expanded), "展开时应画粘贴框");
    let collapsed_offset = chevron_centroid_offset(&collapsed, &scheme);
    let expanded_offset = chevron_centroid_offset(&expanded, &scheme);
    assert!(
        collapsed_offset.abs() > 0.3 && expanded_offset.abs() > 0.3,
        "箭头质心偏移应明显偏离包围盒中心(非对称 glyph): 收起={collapsed_offset} 展开={expanded_offset}"
    );
    assert!(
        collapsed_offset * expanded_offset < 0.0,
        "展开后箭头应旋转到 180 度(质心偏移方向应与收起时相反): 收起={collapsed_offset} 展开={expanded_offset}"
    );
}

// 解析/预览按钮禁用态底色与启用态不同(primary 乘 0.12, 同
// jw_update_confirm.rs::DISABLED_CONTAINER_ALPHA 口径); 文字仍 onPrimary。
#[test]
fn import_entry_paste_button_disabled_container_differs_from_enabled() {
    use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
    let scheme = light_scheme();
    let run = |input: &str| {
        probe(900.0, |ui| {
            let mut state = ImportEntryState::new(EntryContext {
                adding_courses: false,
                target_table_id: 1,
                has_target_table: true,
            });
            state.toggle_paste();
            let mut text = input.to_owned();
            sleepy_app::render::import::show_import_entry(
                ui,
                &scheme,
                &mut state,
                &mut text,
                false,
                true,
                sleepy_core::prefs::store::UiStyle::Classic,
            );
        })
    };
    let button_fill = |shapes: &[Shape]| {
        painted_rects(shapes)
            .iter()
            .find(|r| (r.rect.height() - 48.0).abs() < 0.5 && r.corner_radius != CornerRadius::ZERO)
            .map(|r| r.fill)
            .expect("解析/预览按钮已上屏")
    };
    let enabled_fill = button_fill(&run("周一 1-2 高等数学"));
    let disabled_fill = button_fill(&run(""));
    assert_eq!(enabled_fill, scheme.primary, "启用态底色应为 primary");
    assert_ne!(disabled_fill, scheme.primary, "禁用态底色应与启用态不同");
    assert_eq!(
        disabled_fill,
        scheme.on_surface.gamma_multiply(0.12),
        "禁用态底色应为 on_surface 乘 0.12"
    );
}

// u13-draft 支持格式卡: 六行顺序与文案(PLAIN/WAKEUP_SHARE/WAKEUP_JSON/
// ICS/CSV/HTML, 对位 :962-994 展示序, 非 :1181-1183 枚举声明序)。
#[test]
fn format_card_rows_follow_decreed_order_and_text() {
    use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
    let scheme = light_scheme();
    let shapes = probe(900.0, |ui| {
        let mut state = ImportEntryState::new(EntryContext {
            adding_courses: false,
            target_table_id: 0,
            has_target_table: false,
        });
        let mut text = String::new();
        show_import_entry(
            ui,
            &scheme,
            &mut state,
            &mut text,
            false,
            true,
            sleepy_core::prefs::store::UiStyle::Classic,
        );
    });
    let texts = painted_texts(&shapes);
    let want_order = [
        "纯文本",
        "WakeUp 分享文本",
        "WakeUp JSON",
        "ICS 日历",
        "CSV 文件",
        "HTML 表格",
    ];
    let positions: Vec<f32> = want_order
        .iter()
        .map(|name| {
            texts
                .iter()
                .find(|t| t.0 == *name)
                .unwrap_or_else(|| panic!("缺格式名称 {name}"))
                .3
                .y
        })
        .collect();
    for pair in positions.windows(2) {
        assert!(pair[0] < pair[1], "展示序应自上而下: {positions:?}");
    }
    assert!(
        texts.iter().any(|t| t.0 == "支持格式"),
        "卡片标题 import_supported_formats 应上屏"
    );
}

// 每行信息按钮点击返回对应格式(EntryPaintAction::FormatDetail)。
#[test]
fn format_card_info_button_click_returns_matching_format() {
    use sleepy_app::render::import::EntryPaintAction;
    use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
    use sleepy_app::screens::import::format_card::ImportFormat;
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let base = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 1400.0),
        )),
        ..Default::default()
    };
    let mut state = ImportEntryState::new(EntryContext {
        adding_courses: false,
        target_table_id: 0,
        has_target_table: false,
    });
    let mut text = String::new();
    // 两帧空画预热。
    let mut row_y = None;
    for _ in 0..2 {
        let mut out = ctx.run_ui(base(), |ui| {
            show_import_entry(
                ui,
                &scheme,
                &mut state,
                &mut text,
                false,
                true,
                sleepy_core::prefs::store::UiStyle::Classic,
            );
        });
        out.textures_delta.clear();
        let mut flat = Vec::new();
        for clipped in &out.shapes {
            flatten(&clipped.shape, &mut flat);
        }
        row_y = painted_texts(&flat)
            .into_iter()
            .find(|t| t.0 == "ICS 日历")
            .map(|t| t.3.y);
    }
    let y = row_y.expect("ICS 日历行已上屏");
    // 信息按钮在行右端 48 见方占位内, 卡片右内边距 14, 页面右边距 20。
    let click_pos = egui::pos2(900.0 - 20.0 - 14.0 - 24.0, y);
    let mut press = base();
    press.events = vec![
        egui::Event::PointerMoved(click_pos),
        egui::Event::PointerButton {
            pos: click_pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
    ];
    let mut out = ctx.run_ui(press, |ui| {
        show_import_entry(
            ui,
            &scheme,
            &mut state,
            &mut text,
            false,
            true,
            sleepy_core::prefs::store::UiStyle::Classic,
        );
    });
    out.textures_delta.clear();
    let mut release = base();
    release.events = vec![egui::Event::PointerButton {
        pos: click_pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    }];
    let mut got = None;
    let mut out = ctx.run_ui(release, |ui| {
        if let Some(action) = show_import_entry(
            ui,
            &scheme,
            &mut state,
            &mut text,
            false,
            true,
            sleepy_core::prefs::store::UiStyle::Classic,
        ) {
            got = Some(action);
        }
    });
    out.textures_delta.clear();
    assert_eq!(
        got,
        Some(EntryPaintAction::FormatDetail(ImportFormat::Ics)),
        "ICS 行信息按钮应回传 FormatDetail(Ics)"
    );
}

// 窄宽 320 时文字(名称/说明)不与行尾信息按钮矩形重叠。
#[test]
fn format_card_narrow_width_text_does_not_overlap_button() {
    use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
    let scheme = light_scheme();
    let shapes = probe(320.0, |ui| {
        let mut state = ImportEntryState::new(EntryContext {
            adding_courses: false,
            target_table_id: 0,
            has_target_table: false,
        });
        let mut text = String::new();
        show_import_entry(
            ui,
            &scheme,
            &mut state,
            &mut text,
            false,
            true,
            sleepy_core::prefs::store::UiStyle::Classic,
        );
    });
    let texts = painted_texts(&shapes);
    // 信息按钮矩形: 卡片右内边距 14、页面右边距 20, 48 见方。
    let button_left = 320.0 - 20.0 - 14.0 - 48.0;
    for name in [
        "纯文本",
        "WakeUp 分享文本",
        "WakeUp JSON",
        "ICS 日历",
        "CSV 文件",
        "HTML 表格",
    ] {
        for (_, _, _, pos) in texts.iter().filter(|t| t.0 == name) {
            assert!(
                pos.x < button_left,
                "{name} 文字起点不应落入信息按钮占位(窄宽 320): pos={pos:?} button_left={button_left}"
            );
        }
    }
}

// fix(import): 支持格式行补紧凑单行与换行(paint_format_row 三态切换),
// 从宽到窄逐个宽度画格式卡, 断言名称/说明文字矩形都不越过信息按钮左边,
// 且同一行内(y 范围重叠)时两者不重叠。
#[test]
fn format_card_rows_text_never_crosses_button_or_overlaps_across_widths() {
    use sleepy_app::render::strings::resolve_string;
    use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
    use sleepy_app::screens::import::format_card::ImportFormat;

    let scheme = light_scheme();
    let mut width = 900.0_f32;
    while width >= 260.0 {
        let shapes = probe(width, |ui| {
            let mut state = ImportEntryState::new(EntryContext {
                adding_courses: false,
                target_table_id: 0,
                has_target_table: false,
            });
            let mut text = String::new();
            show_import_entry(
                ui,
                &scheme,
                &mut state,
                &mut text,
                false,
                true,
                sleepy_core::prefs::store::UiStyle::Classic,
            );
        });
        let rects = painted_text_rects(&shapes);
        // 信息按钮矩形左边: 卡片右内边距 14、页面右边距 20, 48 见方。
        let button_left = width - 20.0 - 14.0 - 48.0;
        for format in ImportFormat::ALL {
            let name = resolve_string(format.name_key());
            let desc = resolve_string(format.desc_key());
            let name_rect = rects
                .iter()
                .find(|(t, _)| *t == name)
                .unwrap_or_else(|| panic!("宽度 {width} 下缺名称 {name}"))
                .1;
            let desc_rect = rects
                .iter()
                .find(|(t, _)| *t == desc)
                .unwrap_or_else(|| panic!("宽度 {width} 下缺说明 {desc}"))
                .1;
            assert!(
                name_rect.right() <= button_left + 0.5,
                "宽度 {width} 下名称 {name} 越过信息按钮左边: {name_rect:?} button_left={button_left}"
            );
            assert!(
                desc_rect.right() <= button_left + 0.5,
                "宽度 {width} 下说明 {desc} 越过信息按钮左边: {desc_rect:?} button_left={button_left}"
            );
            let same_line =
                name_rect.top() < desc_rect.bottom() && desc_rect.top() < name_rect.bottom();
            if same_line {
                let no_overlap = name_rect.right() <= desc_rect.left() + 0.5
                    || desc_rect.right() <= name_rect.left() + 0.5;
                assert!(
                    no_overlap,
                    "宽度 {width} 下名称/说明同行重叠: name={name_rect:?} desc={desc_rect:?}"
                );
            }
        }
        width -= 20.0;
    }
}

// fix(import) 续: 在测试里按 paint_format_row 的公式(regular_name_w =
// (width-b-48-24)*0.45, compact = width>=b+n+d+48+12)用真实字体度量, 对
// 五语言×六格式各算一次 compact 且不 regular 的宽度窗口([compact_min,
// regular_min)), 取窗口内一个宽度实际渲染校验同行、间距 4; 任何语言/格式
// 都凑不出这种窗口时, 如实panic 报告量出的 b/n/w/d 与两条门槛, 不编造。
#[test]
fn format_card_compact_not_regular_combo_is_same_line_with_gap_4() {
    use sleepy_app::render::strings::{current_ui_locale, resolve_string_locale, set_ui_locale};
    use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
    use sleepy_app::screens::import::format_card::ImportFormat;
    use sleepy_app::theme::fonts::medium_family;

    const FORMAT_ROW_BUTTON: f32 = 48.0;
    const FORMAT_ROW_REGULAR_RESERVE: f32 = 24.0;
    const FORMAT_ROW_COMPACT_RESERVE: f32 = 12.0;

    let ctx = Context::default();
    install_fonts(&ctx);
    let measure_input = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(4000.0, 200.0),
        )),
        ..Default::default()
    };

    let locales = ["zh-CN", "en", "es", "ja", "zh-TW"];
    type CompactWindow<'a> = (f32, f32, f32, ImportFormat, &'a str, f32, f32, f32, f32);
    let mut window: Option<CompactWindow<'_>> = None;
    let mut probed = Vec::new();
    for locale in locales {
        for format in ImportFormat::ALL {
            let name = resolve_string_locale(format.name_key(), locale);
            let desc = resolve_string_locale(format.desc_key(), locale);
            let (mut b, mut n, mut w, mut d) = (0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32);
            let mut out = ctx.run_ui(measure_input(), |ui| {
                let mut name_format = text_format(TypeToken::BodySmall);
                name_format.font_id.family = medium_family();
                let desc_format = text_format(TypeToken::BodySmall);
                let measure = |text: &str, format: &egui::TextFormat| {
                    ui.painter()
                        .layout_job(egui::text::LayoutJob::single_section(
                            text.to_owned(),
                            format.clone(),
                        ))
                        .size()
                        .x
                };
                b = measure("\u{2022}", &desc_format);
                n = measure(&name, &name_format);
                w = name
                    .split(' ')
                    .map(|word| measure(word, &name_format))
                    .fold(0.0_f32, f32::max);
                let desc_no_wrap = measure(&desc, &desc_format);
                let body_small_size = text_format(TypeToken::BodySmall).font_id.size;
                d = desc_no_wrap.min(body_small_size * 4.0);
            });
            out.textures_delta.clear();

            // compact_min: compact 刚好成立的宽度门槛。
            let compact_min = b + n + d + FORMAT_ROW_BUTTON + FORMAT_ROW_COMPACT_RESERVE;
            // regular_min: regular 刚好成立的宽度门槛(w <= regular_name_w(width)
            // 解出 width, 仅在 w > 0 时门槛有限; w == 0 时任意宽度都 regular,
            // 窗口必空, 下面用 f32::INFINITY 占位保证 window 判定为空)。
            let regular_min = if w > 0.0 {
                b + FORMAT_ROW_BUTTON + FORMAT_ROW_REGULAR_RESERVE + w / 0.45
            } else {
                f32::INFINITY
            };
            probed.push((
                locale,
                format.dbg_name(),
                b,
                n,
                w,
                d,
                compact_min,
                regular_min,
            ));
            if window.is_none() && compact_min + 1.0 < regular_min {
                // 取窗口中点, 向上取整避免浮点边界抖动。
                let mid = ((compact_min + regular_min) / 2.0).ceil();
                window = Some((mid, compact_min, regular_min, format, locale, b, n, w, d));
            }
        }
    }

    let Some((width, compact_min, regular_min, format, locale, b, n, w, d)) = window else {
        let report: Vec<String> = probed
            .iter()
            .map(|(l, f, b, n, w, d, cmin, rmin)| {
                format!(
                    "{l}/{f}: b={b:.2} n={n:.2} w={w:.2} d={d:.2} compact_min={cmin:.2} regular_min={rmin:.2}"
                )
            })
            .collect();
        panic!(
            "五语言 {:?} × 六格式 {:?} 都凑不出满足 compact 且不满足 regular 的宽度窗口(即所有组合 compact_min >= regular_min); 逐条量出的门槛如下, 不编造数字:\n{}",
            locales,
            ImportFormat::ALL.map(|f| f.dbg_name()),
            report.join("\n")
        );
    };

    let original_locale = current_ui_locale();
    set_ui_locale(locale);
    let scheme = light_scheme();
    // show_import_entry 页面宽度 = paint_format_row 看到的 width + 页面左右
    // 边距 20*2(PAGE_PAD_H) + 支持格式卡内边距左右 14*2(FORMAT_CARD_PAD)。
    let page_width = width + 20.0 * 2.0 + 14.0 * 2.0;
    let shapes = probe(page_width, |ui| {
        let mut state = ImportEntryState::new(EntryContext {
            adding_courses: false,
            target_table_id: 0,
            has_target_table: false,
        });
        let mut text = String::new();
        show_import_entry(
            ui,
            &scheme,
            &mut state,
            &mut text,
            false,
            true,
            sleepy_core::prefs::store::UiStyle::Classic,
        );
    });
    set_ui_locale(&original_locale);

    let rects = painted_text_rects(&shapes);
    let name = resolve_string_locale(format.name_key(), locale);
    let desc = resolve_string_locale(format.desc_key(), locale);
    let name_rect = rects
        .iter()
        .find(|(t, _)| *t == name)
        .unwrap_or_else(|| {
            panic!(
                "组合 width={width}(compact_min={compact_min:.2} regular_min={regular_min:.2} b={b:.2} n={n:.2} w={w:.2} d={d:.2}) format={:?} locale={locale} 实际渲染里缺名称 {name}",
                format.dbg_name()
            )
        })
        .1;
    let desc_rect = rects
        .iter()
        .find(|(t, _)| *t == desc)
        .unwrap_or_else(|| {
            panic!(
                "组合 width={width} format={:?} locale={locale} 实际渲染里缺说明 {desc}",
                format.dbg_name()
            )
        })
        .1;
    let same_line = name_rect.top() < desc_rect.bottom() && desc_rect.top() < name_rect.bottom();
    let name_rows = text_shapes(&shapes)
        .into_iter()
        .find(|(text, ..)| *text == name)
        .expect("compact 名称应有绘字记录")
        .3;
    assert_eq!(name_rows, 1, "compact 名称列应能放下带字距的完整名称");
    assert!(
        same_line,
        "组合 width={width} format={:?} locale={locale} 应同行, 实际 name={name_rect:?} desc={desc_rect:?}",
        format.dbg_name()
    );
    assert!(
        (desc_rect.left() - name_rect.right() - 4.0).abs() < 0.5,
        "组合 width={width} format={:?} locale={locale} 间距应为 4, 实际 name_right={} desc_left={}",
        format.dbg_name(),
        name_rect.right(),
        desc_rect.left()
    );
}

// u13-draft 续: 格式详情弹窗(FormatDetailDialog, ImportSheet.kt:1195-1385)。
#[test]
fn format_help_dialog_requirement_count_matches_spec_array() {
    use sleepy_app::render::import::show_format_help_dialog;
    use sleepy_app::render::strings_arrays::resolve_array;
    use sleepy_app::screens::import::format_card::ImportFormat;
    let scheme = light_scheme();
    for format in ImportFormat::ALL {
        let shapes = probe(900.0, |ui| {
            show_format_help_dialog(ui.ctx(), &scheme, format, false, "zh-CN");
        });
        let bullets = painted_texts(&shapes)
            .into_iter()
            .filter(|t| t.0 == "\u{2022}")
            .count();
        let want = resolve_array(format.spec_array_key(), "zh")
            .expect("格式识别要求数组应存在")
            .len();
        assert_eq!(
            bullets,
            want,
            "{:?} 行弹窗要求条数应等于 resolve_array 长度",
            format.dbg_name()
        );
        assert!(
            painted_texts(&shapes)
                .iter()
                .any(|t| t.0 == sleepy_app::render::strings::resolve_string(format.name_key())),
            "{:?} 标题应上屏",
            format.dbg_name()
        );
    }
}

// 示例块画前应把字面反斜杠 n/t 还原成真换行/制表符, 文案里不应再出现
// 字面 "\n"/"\t" 两字符序列。
#[test]
fn format_help_dialog_example_has_no_literal_escape() {
    use sleepy_app::render::import::show_format_help_dialog;
    use sleepy_app::screens::import::format_card::ImportFormat;
    let scheme = light_scheme();
    for format in ImportFormat::ALL {
        let shapes = probe(900.0, |ui| {
            show_format_help_dialog(ui.ctx(), &scheme, format, false, "zh-CN");
        });
        for (text, ..) in painted_texts(&shapes) {
            assert!(
                !text.contains("\\n") && !text.contains("\\t"),
                "{:?} 画面不应出现字面转义: {text:?}",
                format.dbg_name()
            );
        }
    }
}

// PLAIN 专属 AI Prompt 块复制按钮: 点击应把 ai_prompt_text 写入剪贴板,
// 与入口页 AiPrompt 行复制同一个取值函数(ai_prompt_text)。非 PLAIN 格式
// 不应画出复制按钮(copy_prompt 文案)。
#[test]
fn format_help_dialog_copy_button_only_on_plain() {
    use sleepy_app::render::import::{ai_prompt_text, show_format_help_dialog};
    use sleepy_app::render::strings::resolve_string;
    use sleepy_app::screens::import::format_card::ImportFormat;
    let scheme = light_scheme();
    for format in ImportFormat::ALL {
        let shapes = probe(900.0, |ui| {
            show_format_help_dialog(ui.ctx(), &scheme, format, false, "zh-CN");
        });
        let has_copy_label = painted_texts(&shapes)
            .iter()
            .any(|t| t.0 == resolve_string("copy_prompt"));
        assert_eq!(
            has_copy_label,
            format == ImportFormat::Plain,
            "{:?} 复制按钮应仅出现在 PLAIN",
            format.dbg_name()
        );
    }

    // 点击复制按钮: 弹窗正文滚动区限高 FORMAT_HELP_BODY_MAX_HEIGHT(440),
    // 与外层窗口高度无关; PLAIN 格式下 AI 提示块常被挤到这条限高之外。
    // AI 提示词本身就有 86 行, 20 * 40 点不足以翻到底。按实测剩余
    // 距离决定滚动预算, 验证正文确实移动、整颗按钮可见, 最后点击复制。
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let base = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 1400.0),
        )),
        ..Default::default()
    };
    let copy_label = resolve_string("copy_prompt");
    let find_copy_button =
        |shapes: &[egui::epaint::ClippedShape], label: &str| -> Option<(Rect, Rect)> {
            shapes.iter().find_map(|cl| match &cl.shape {
                Shape::Text(t) if t.galley.job.text == label => {
                    let text_rect = Rect::from_min_size(t.pos, t.galley.size());
                    shapes.iter().find_map(|button| match &button.shape {
                        Shape::Rect(r)
                            if r.fill == scheme.primary
                                && (r.rect.height() - 48.0).abs() < 0.5
                                && r.rect.contains_rect(text_rect) =>
                        {
                            Some((r.rect, cl.clip_rect))
                        }
                        _ => None,
                    })
                }
                _ => None,
            })
        };
    let mut found = None;
    for _ in 0..3 {
        let mut out = ctx.run_ui(base(), |ui| {
            show_format_help_dialog(ui.ctx(), &scheme, ImportFormat::Plain, false, "zh-CN");
        });
        out.textures_delta.clear();
        found = find_copy_button(&out.shapes, &copy_label);
    }
    let (mut button, mut clip) = found.expect("应画出复制按钮及完整文案");

    if !clip.contains_rect(button) {
        // 横向 clip 沿用视口, 不等于 ScrollArea 的实际宽度; 用按钮中心
        // 的 x 与滚动正文中心的 y, 确保鼠标落在真实滚动区内。
        let scroll_pointer = egui::pos2(button.center().x, clip.center().y);
        let mut move_input = base();
        move_input.events = vec![egui::Event::PointerMoved(scroll_pointer)];
        let mut moved = ctx.run_ui(move_input, |ui| {
            show_format_help_dialog(ui.ctx(), &scheme, ImportFormat::Plain, false, "zh-CN");
        });
        moved.textures_delta.clear();
        let step_size = clip.height() * 0.75;
        let max_steps = ((button.bottom() - clip.bottom()) / step_size).ceil() as usize + 2;
        let mut step = 0;
        while !clip.contains_rect(button) && step < max_steps {
            let previous_top = button.top();
            let settled = wheel_scroll(&ctx, base(), -step_size, |ui| {
                show_format_help_dialog(ui.ctx(), &scheme, ImportFormat::Plain, false, "zh-CN");
            });
            (button, clip) = find_copy_button(&settled.shapes, &copy_label)
                .expect("滚动后仍应画出复制按钮及文案");
            assert!(
                button.top() < previous_top - 0.5,
                "鼠标在正文内时滚轮应推动内容: before={previous_top} after={button:?} clip={clip:?}"
            );
            step += 1;
        }
        assert!(
            clip.contains_rect(button),
            "滚动 {step}/{max_steps} 次后复制按钮应完整可见: button={button:?} clip={clip:?}"
        );
    }
    let pos = button.center();
    let mut press = base();
    press.events = vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
    ];
    let mut out = ctx.run_ui(press, |ui| {
        show_format_help_dialog(ui.ctx(), &scheme, ImportFormat::Plain, false, "zh-CN");
    });
    out.textures_delta.clear();
    let mut release = base();
    release.events = vec![egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    }];
    let out = ctx.run_ui(release, |ui| {
        show_format_help_dialog(ui.ctx(), &scheme, ImportFormat::Plain, false, "zh-CN");
    });
    let copied = out
        .platform_output
        .commands
        .iter()
        .find_map(|cmd| match cmd {
            egui::OutputCommand::CopyText(text) => Some(text.clone()),
            _ => None,
        });
    assert_eq!(
        copied,
        Some(ai_prompt_text("zh-CN")),
        "点击复制按钮应写入与 AiPrompt 行同口径的 ai_prompt_text"
    );
}

// Esc 只关格式详情弹窗(导入页仍在): 通过点遮罩(clicked_elsewhere)验证
// 同一条关闭路径——Esc 本身走 ShellApp 返回键链(main.rs 集成,
// 本层只锁弹窗自身的「点外关闭」与返回 Close 动作, 对位需求「Esc 后弹窗
// 关闭而导入页还在」的弹窗侧契约)。
#[test]
fn format_help_dialog_closes_on_click_outside() {
    use sleepy_app::render::import::{show_format_help_dialog, FormatHelpDialogAction};
    use sleepy_app::screens::import::format_card::ImportFormat;
    let scheme = light_scheme();
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let base = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 1400.0),
        )),
        ..Default::default()
    };
    for _ in 0..2 {
        let mut out = ctx.run_ui(base(), |ui| {
            show_format_help_dialog(ui.ctx(), &scheme, ImportFormat::Csv, false, "zh-CN");
        });
        out.textures_delta.clear();
    }
    // 弹窗居中, 点左上角空白(点遮罩/点外)。
    let outside = egui::pos2(5.0, 5.0);
    let mut press = base();
    press.events = vec![
        egui::Event::PointerMoved(outside),
        egui::Event::PointerButton {
            pos: outside,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
        egui::Event::PointerButton {
            pos: outside,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        },
    ];
    let mut got = None;
    let mut out = ctx.run_ui(press, |ui| {
        if let Some(action) =
            show_format_help_dialog(ui.ctx(), &scheme, ImportFormat::Csv, false, "zh-CN")
        {
            got = Some(action);
        }
    });
    out.textures_delta.clear();
    assert_eq!(got, Some(FormatHelpDialogAction::Close), "点遮罩应关闭弹窗");
}

// 「知道了」关闭按钮(format_help_close)点击应回传 Close。
#[test]
fn format_help_dialog_close_button_returns_close() {
    use sleepy_app::render::import::{show_format_help_dialog, FormatHelpDialogAction};
    use sleepy_app::render::strings::resolve_string;
    use sleepy_app::screens::import::format_card::ImportFormat;
    let scheme = light_scheme();
    let ctx = Context::default();
    install_fonts(&ctx);
    let base = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 1400.0),
        )),
        ..Default::default()
    };
    let mut pos = None;
    for _ in 0..2 {
        let mut out = ctx.run_ui(base(), |ui| {
            show_format_help_dialog(ui.ctx(), &scheme, ImportFormat::Ics, false, "zh-CN");
        });
        out.textures_delta.clear();
        let mut flat = Vec::new();
        for clipped in &out.shapes {
            flatten(&clipped.shape, &mut flat);
        }
        pos = painted_texts(&flat)
            .into_iter()
            .find(|t| t.0 == resolve_string("format_help_close"))
            .map(|t| t.3 + egui::vec2(2.0, 2.0));
    }
    let pos = pos.expect("「知道了」按钮应上屏");
    let mut press = base();
    press.events = vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
    ];
    let mut out = ctx.run_ui(press, |ui| {
        show_format_help_dialog(ui.ctx(), &scheme, ImportFormat::Ics, false, "zh-CN");
    });
    out.textures_delta.clear();
    let mut release = base();
    release.events = vec![egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    }];
    let mut got = None;
    let mut out = ctx.run_ui(release, |ui| {
        if let Some(action) =
            show_format_help_dialog(ui.ctx(), &scheme, ImportFormat::Ics, false, "zh-CN")
        {
            got = Some(action);
        }
    });
    out.textures_delta.clear();
    assert_eq!(
        got,
        Some(FormatHelpDialogAction::Close),
        "「知道了」应关闭弹窗"
    );
}

// u13-draft 续: 格式详情弹窗改走 egui::Modal, 背景遮罩应挡住背后点击;
// 逐条要求超宽时应换行而不撑宽弹窗。弹窗有淡入, 断言前先多画几帧
// (每帧 textures_delta.clear(), 并清零 animation_time 保证淡入立即到位)。
fn modal_probe(width: f32, height: f32, mut paint: impl FnMut(&mut egui::Ui)) -> Vec<Shape> {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let input = |t: f64| RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(width, height),
        )),
        time: Some(t),
        ..Default::default()
    };
    for t in 0..3 {
        let mut warm = ctx.run_ui(input(t as f64), &mut paint);
        warm.textures_delta.clear();
    }
    let mut out = ctx.run_ui(input(3.0), paint);
    out.textures_delta.clear();
    let mut flat = Vec::new();
    for clipped in &out.shapes {
        flatten(&clipped.shape, &mut flat);
    }
    flat
}

fn text_shapes(shapes: &[Shape]) -> Vec<(String, Pos2, egui::Vec2, usize)> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text(t) => Some((
                t.galley.job.text.clone(),
                t.pos,
                t.galley.size(),
                t.galley.rows.len(),
            )),
            _ => None,
        })
        .collect()
}

#[test]
fn format_help_dialog_bullets_wrap_within_content_area() {
    use sleepy_app::render::import::show_format_help_dialog;
    use sleepy_app::screens::import::format_card::ImportFormat;
    let scheme = light_scheme();
    for format in ImportFormat::ALL {
        let shapes = modal_probe(360.0, 700.0, |ui| {
            show_format_help_dialog(ui.ctx(), &scheme, format, false, "en");
        });
        // 弹窗容器(ExtraLarge 圆角 28, surface_container_high 底)右边界
        // 近似弹窗内容区右边(容器内边距 24, 本断言只需要「不超出容器」,
        // 容器矩形即为上限的更严格超集)。
        let container_right = painted_rects(&shapes)
            .iter()
            .find(|r| r.fill == scheme.surface_container_high)
            .map(|r| r.rect.right())
            .unwrap_or_else(|| panic!("{:?} 应画出弹窗容器", format.dbg_name()));
        let texts = text_shapes(&shapes);
        assert!(
            texts
                .iter()
                .all(|(_, pos, size, _)| pos.x + size.x <= container_right + 0.5),
            "{:?} 存在文字越出弹窗容器右边: {:?}",
            format.dbg_name(),
            texts
                .iter()
                .filter(|(_, pos, size, _)| pos.x + size.x > container_right + 0.5)
                .collect::<Vec<_>>()
        );
        assert!(
            texts.iter().any(|(_, _, _, rows)| *rows >= 2),
            "{:?} 应至少有一条要求换成两行以上",
            format.dbg_name()
        );
    }
}

#[test]
fn format_help_dialog_close_button_fits_narrow_viewport() {
    use sleepy_app::render::import::show_format_help_dialog;
    use sleepy_app::render::strings::resolve_string_locale;
    use sleepy_app::screens::import::format_card::ImportFormat;
    let scheme = light_scheme();
    let shapes = modal_probe(900.0, 360.0, |ui| {
        show_format_help_dialog(ui.ctx(), &scheme, ImportFormat::Csv, false, "zh-CN");
    });
    let label = resolve_string_locale("format_help_close", "zh-CN");
    let (_, pos, size, _) = text_shapes(&shapes)
        .into_iter()
        .find(|(text, ..)| *text == label)
        .unwrap_or_else(|| panic!("「知道了」按钮文字应上屏"));
    assert!(
        pos.x >= 0.0 && pos.y >= 0.0,
        "按钮文字左上角应在视口内: {pos:?}"
    );
    assert!(
        pos.x + size.x <= 900.0 && pos.y + size.y <= 360.0,
        "按钮文字应完全落在 900x360 视口内: pos={pos:?} size={size:?}"
    );
}

#[test]
fn format_help_dialog_modal_blocks_background_click() {
    use sleepy_app::render::import::{show_format_help_dialog, FormatHelpDialogAction};
    use sleepy_app::screens::import::format_card::ImportFormat;
    let scheme = light_scheme();
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let base = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 1400.0),
        )),
        ..Default::default()
    };
    let paint = |ui: &mut egui::Ui,
                 bg_clicked: &mut bool,
                 action: &mut Option<FormatHelpDialogAction>| {
        // 弹窗背后铺满一个可点击区域(对位导入页等背景内容)。
        let bg_rect = ui.max_rect();
        let bg_response = ui.interact(bg_rect, egui::Id::unique("bg_probe"), egui::Sense::click());
        if bg_response.clicked() {
            *bg_clicked = true;
        }
        *action = show_format_help_dialog(ui.ctx(), &scheme, ImportFormat::Csv, false, "zh-CN");
    };
    let mut bg_clicked = false;
    let mut action = None;
    for _ in 0..3 {
        let mut out = ctx.run_ui(base(), |ui| paint(ui, &mut bg_clicked, &mut action));
        out.textures_delta.clear();
    }
    // 弹窗居中, 左上角空白处点一次: 应命中 Modal 遮罩, 不下穿到背景。
    let outside = egui::pos2(5.0, 5.0);
    let mut press = base();
    press.events = vec![
        egui::Event::PointerMoved(outside),
        egui::Event::PointerButton {
            pos: outside,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
        egui::Event::PointerButton {
            pos: outside,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        },
    ];
    bg_clicked = false;
    action = None;
    let mut out = ctx.run_ui(press, |ui| paint(ui, &mut bg_clicked, &mut action));
    out.textures_delta.clear();
    assert_eq!(
        action,
        Some(FormatHelpDialogAction::Close),
        "点遮罩应关闭弹窗"
    );
    assert!(!bg_clicked, "点遮罩不应下穿到背后点击区域");
}

// u13-draft 续: 诊断折叠行(L1388-1655)应和各分区同在可滚动正文里, 排在
// 分区之后; 钉住动作区(取消/确认)恒在滚动区外, 始终可见。
#[test]
fn import_preview_diagnostics_row_scrolls_with_sections_pinned_actions_stay_visible() {
    use sleepy_app::screens::import::preview_ui::PreviewDialogState;
    let scheme = light_scheme();
    let parsed = sleepy_core::format::schedule_parser::parse(
        r#"{"name":"T","courses":[{"name":"C","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":2,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"}],"nodesPerDay":1}}"#,
        1,
        "#FF6750A4",
    )
    .unwrap();
    let mut preview =
        sleepy_jw::pipeline::preview::create_import_preview(parsed, 1, "甲", &[], Vec::new(), "");
    // 灌入大量丢行, 保证正文远超视口高度, 诊断行必然需要滚动才可见。
    preview.parse_result.dropped_lines = (0..300).map(|i| format!("丢行示例 {i}")).collect();
    let mut state = PreviewDialogState::new(1);
    state.toggle_diagnostics();

    let ctx = Context::default();
    install_fonts(&ctx);
    let input = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 500.0),
        )),
        ..Default::default()
    };
    let paint = |ui: &mut egui::Ui, state: &mut PreviewDialogState| {
        sleepy_app::render::import::show_import_preview(
            ui, &scheme, &preview, state, "甲", None, true,
        );
    };
    let mut warm = ctx.run_ui(input(), |ui| paint(ui, &mut state));
    warm.textures_delta.clear();
    let mut out = ctx.run_ui(input(), |ui| paint(ui, &mut state));
    out.textures_delta.clear();
    let texts_with_clip: Vec<(String, Pos2, Rect)> = out
        .shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            Shape::Text(t) => Some((t.galley.job.text.clone(), t.pos, cl.clip_rect)),
            _ => None,
        })
        .collect();
    let diag_toggle = texts_with_clip
        .iter()
        .find(|(text, ..)| text == "点击收起")
        .unwrap_or_else(|| panic!("诊断折叠行(展开态)应上屏: {texts_with_clip:?}"));
    assert!(
        diag_toggle.1.y >= diag_toggle.2.bottom() || diag_toggle.1.y < diag_toggle.2.top(),
        "内容很长时诊断行初始不应落在可见裁剪区内: pos={:?} clip={:?}",
        diag_toggle.1,
        diag_toggle.2
    );
    let cancel = texts_with_clip
        .iter()
        .find(|(text, ..)| text == "取消")
        .unwrap_or_else(|| panic!("取消按钮应始终上屏: {texts_with_clip:?}"));
    assert!(
        cancel.1.y >= cancel.2.top() && cancel.1.y < cancel.2.bottom(),
        "取消按钮应始终在可见裁剪区内: pos={:?} clip={:?}",
        cancel.1,
        cancel.2
    );

    // 滚轮推到底: 鼠标先要落在滚动区的裁剪范围内滚轮才会被滚动区消费;
    // 用上一帧诊断行文字自己的裁剪矩形中心作鼠标位置(而非随手写一个坐标),
    // 单独一帧先移动鼠标, 再发送滚轮并耗尽平滑余量。
    let scroll_pointer = diag_toggle.2.center();
    let mut move_input = input();
    move_input.events = vec![egui::Event::PointerMoved(scroll_pointer)];
    let mut moved = ctx.run_ui(move_input, |ui| paint(ui, &mut state));
    moved.textures_delta.clear();
    let settled = wheel_scroll(&ctx, input(), -20000.0, |ui| paint(ui, &mut state));
    let texts_after: Vec<(String, Pos2, Rect)> = settled
        .shapes
        .iter()
        .filter_map(|cl| match &cl.shape {
            Shape::Text(t) => Some((t.galley.job.text.clone(), t.pos, cl.clip_rect)),
            _ => None,
        })
        .collect();
    let diag_after = texts_after
        .iter()
        .find(|(text, ..)| text == "点击收起")
        .unwrap_or_else(|| panic!("滚到底后诊断行文字应仍上屏: {texts_after:?}"));
    assert!(
        diag_after.1.y >= diag_after.2.top() && diag_after.1.y < diag_after.2.bottom(),
        "滚到底后诊断行应落在可见裁剪区内: pos={:?} clip={:?}",
        diag_after.1,
        diag_after.2
    );
    let cancel_after = texts_after
        .iter()
        .find(|(text, ..)| text == "取消")
        .unwrap_or_else(|| panic!("取消按钮滚动后应仍上屏: {texts_after:?}"));
    assert!(
        cancel_after.1.y >= cancel_after.2.top() && cancel_after.1.y < cancel_after.2.bottom(),
        "取消按钮滚动后应仍在可见裁剪区内: pos={:?} clip={:?}",
        cancel_after.1,
        cancel_after.2
    );
}

// u14-draft: 指标卡行移进滚动区后, 三张卡等宽铺满一行, 标签(LabelSmall)
// 画在数值(TitleLarge 加粗)上方(ImportSheet.kt:1388-1803 新量; L1787 pad
// v12/h10 内 spacedBy 4 标签先、数值后)。
#[test]
fn preview_metric_cards_equal_width_and_label_above_value() {
    use sleepy_app::screens::import::preview_ui::PreviewDialogState;
    let scheme = light_scheme();
    let parsed = sleepy_core::format::schedule_parser::parse(
        r#"{"name":"T","courses":[{"name":"C","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":2,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"}],"nodesPerDay":1}}"#,
        1,
        "#FF6750A4",
    )
    .unwrap();
    let preview =
        sleepy_jw::pipeline::preview::create_import_preview(parsed, 1, "甲", &[], Vec::new(), "");
    let mut state = PreviewDialogState::new(1);
    let shapes = probe(900.0, |ui| {
        sleepy_app::render::import::show_import_preview(
            ui, &scheme, &preview, &mut state, "甲", None, true,
        );
    });
    let card_bgs = [
        scheme.primary_container,
        scheme.secondary_container,
        scheme.tertiary_container,
    ];
    let rects = painted_rects(&shapes);
    let card_rects: Vec<RectShape> = card_bgs
        .iter()
        .map(|bg| {
            rects
                .iter()
                .find(|r| r.fill == *bg)
                .unwrap_or_else(|| panic!("指标卡底色 {bg:?} 应上屏: {rects:?}"))
                .clone()
        })
        .collect();
    let width0 = card_rects[0].rect.width();
    for (idx, r) in card_rects.iter().enumerate() {
        assert!(
            (r.rect.width() - width0).abs() < 0.5,
            "三张指标卡宽度应相等: 卡2={idx} 宽={} 基准={}",
            r.rect.width(),
            width0
        );
    }
    let texts = painted_texts(&shapes);
    let contains_text = |rect: &egui::Rect, text: &str| {
        texts.iter().find(|(t, _, _, pos)| {
            t == text
                && pos.x >= rect.min.x
                && pos.x <= rect.max.x
                && pos.y >= rect.min.y
                && pos.y <= rect.max.y
        })
    };
    let labels = ["导入课程", "冲突课程", "可追加"];
    let values = [
        preview.incoming_count().to_string(),
        preview.conflict_count().to_string(),
        preview.clean_count().to_string(),
    ];
    for (idx, rect) in card_rects.iter().enumerate() {
        let rect = rect.rect;
        let label_pos = contains_text(&rect, labels[idx])
            .unwrap_or_else(|| panic!("标签 {} 应落在卡{idx}内: {texts:?}", labels[idx]))
            .3;
        let value_pos = contains_text(&rect, &values[idx])
            .unwrap_or_else(|| panic!("数值 {} 应落在卡{idx}内: {texts:?}", values[idx]))
            .3;
        assert!(
            label_pos.y < value_pos.y,
            "卡{idx} 标签应在数值上方: 标签={label_pos:?} 数值={value_pos:?}"
        );
    }
}

// fix(import): 分区卡补整宽(paint_preview_section frame.show 首行
// ui.set_width), 否则分区底色矩形只贴着内容收窄。用两个不同宽度画同一个
// Info 分区(container="surfaceContainer"), 宽度差应原样传导到分区底色
// 矩形的宽度差上。
#[test]
fn preview_section_fill_rect_spans_full_available_width() {
    use sleepy_app::screens::import::preview_ui::PreviewDialogState;
    let scheme = light_scheme();
    let parsed = sleepy_core::format::schedule_parser::parse(
        r#"{"name":"T","courses":[{"name":"C","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":2,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"}],"nodesPerDay":1}}"#,
        1,
        "#FF6750A4",
    )
    .unwrap();
    let preview =
        sleepy_jw::pipeline::preview::create_import_preview(parsed, 1, "甲", &[], Vec::new(), "");
    let fill_width_at = |width: f32| {
        let mut state = PreviewDialogState::new(1);
        let shapes = probe(width, |ui| {
            sleepy_app::render::import::show_import_preview(
                ui, &scheme, &preview, &mut state, "甲", None, true,
            );
        });
        painted_rects(&shapes)
            .iter()
            .find(|r| r.fill == scheme.surface_container)
            .unwrap_or_else(|| panic!("Info 分区底色(surfaceContainer)应上屏, 宽度={width}"))
            .rect
            .width()
    };
    let narrow = fill_width_at(700.0);
    let wide = fill_width_at(900.0);
    assert!(
        (wide - narrow - 200.0).abs() < 0.5,
        "分区底色矩形宽度应随弹窗宽度等量增长(整宽): 窄={narrow} 宽={wide}, 差应为 200"
    );
}

// fix(import) 续: 指标卡行改按卡内文字宽换行排版后, 窄宽下长文字换行,
// 卡片应比单行基线更高, 且标签/数值的文字矩形都不越出各自卡片矩形。
#[test]
fn preview_metric_cards_wrap_grows_height_and_text_stays_inside_card() {
    use sleepy_app::screens::import::preview_ui::PreviewDialogState;
    let scheme = light_scheme();
    let parsed = sleepy_core::format::schedule_parser::parse(
        r#"{"name":"T","courses":[{"name":"C","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":2,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"}],"nodesPerDay":1}}"#,
        1,
        "#FF6750A4",
    )
    .unwrap();
    let preview =
        sleepy_jw::pipeline::preview::create_import_preview(parsed, 1, "甲", &[], Vec::new(), "");
    let mut wide_state = PreviewDialogState::new(1);
    let wide_shapes = probe(900.0, |ui| {
        sleepy_app::render::import::show_import_preview(
            ui,
            &scheme,
            &preview,
            &mut wide_state,
            "甲",
            None,
            true,
        );
    });
    let card_bgs = [
        scheme.primary_container,
        scheme.secondary_container,
        scheme.tertiary_container,
    ];
    let wide_height = painted_rects(&wide_shapes)
        .iter()
        .find(|r| r.fill == card_bgs[0])
        .expect("宽弹窗下指标卡应上屏")
        .rect
        .height();

    // 160 宽时卡宽 (160 - 8 * 2) / 3 = 48, 扣掉左右各 10 后文字宽
    // 28; 三个标签都放不下一行。220 宽时文字宽 48, 中文标签仍放得下。
    let mut narrow_state = PreviewDialogState::new(1);
    let narrow_shapes = probe(160.0, |ui| {
        sleepy_app::render::import::show_import_preview(
            ui,
            &scheme,
            &preview,
            &mut narrow_state,
            "甲",
            None,
            true,
        );
    });
    let narrow_rects = painted_rects(&narrow_shapes);
    let narrow_card_rects: Vec<RectShape> = card_bgs
        .iter()
        .map(|bg| {
            narrow_rects
                .iter()
                .find(|r| r.fill == *bg)
                .unwrap_or_else(|| panic!("窄弹窗下指标卡底色 {bg:?} 应上屏"))
                .clone()
        })
        .collect();
    let narrow_height = narrow_card_rects[0].rect.height();
    let narrow_text_shapes = text_shapes(&narrow_shapes);
    for label in ["导入课程", "冲突课程", "可追加"] {
        let rows = narrow_text_shapes
            .iter()
            .find(|(text, ..)| text == label)
            .unwrap_or_else(|| panic!("窄卡应画出标签 {label}"))
            .3;
        assert!(
            rows > 1,
            "窄宽 fixture 必须实际触发标签换行: {label} rows={rows}"
        );
    }
    assert!(
        narrow_height > wide_height + 0.5,
        "窄宽下标签换行应让卡片变高: 窄={narrow_height} 宽={wide_height}"
    );

    let narrow_text_rects = painted_text_rects(&narrow_shapes);
    let labels = ["导入课程", "冲突课程", "可追加"];
    let values = [
        preview.incoming_count().to_string(),
        preview.conflict_count().to_string(),
        preview.clean_count().to_string(),
    ];
    for (idx, card_rect) in narrow_card_rects.iter().enumerate() {
        let card_rect = card_rect.rect;
        for text in [labels[idx], values[idx].as_str()] {
            let (_, text_rect) = narrow_text_rects
                .iter()
                .find(|(t, r)| t == text && card_rect.contains(r.min))
                .unwrap_or_else(|| panic!("卡{idx}内应能找到文字 {text}: {narrow_text_rects:?}"));
            assert!(
                text_rect.right() <= card_rect.right() + 0.5
                    && text_rect.bottom() <= card_rect.bottom() + 0.5,
                "卡{idx} 内文字 {text} 不应越出卡片: text={text_rect:?} card={card_rect:?}"
            );
        }
    }
}

// fix(import) 续: 取消键(container=None)禁用时不应画底色矩形; 确认键
// (container=Some)禁用时底色仍是 on_surface 12%。两态下的半径(全圆角 20)
// 决定: 收集所有圆角 20 的填充矩形, 取消键禁用态不应新增一个。
#[test]
fn preview_decision_cancel_disabled_has_no_fill_but_apply_disabled_does() {
    use sleepy_app::screens::import::preview_ui::PreviewDialogState;
    let scheme = light_scheme();
    let parsed = sleepy_core::format::schedule_parser::parse(
        r#"{"name":"T","courses":[{"name":"C","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":2,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"}],"nodesPerDay":1}}"#,
        1,
        "#FF6750A4",
    )
    .unwrap();
    let preview =
        sleepy_jw::pipeline::preview::create_import_preview(parsed, 1, "甲", &[], Vec::new(), "");
    let mut state = PreviewDialogState::new(1);
    // is_applying 时两键都禁用(preview_ui.rs decision_actions 口径), 但
    // container 分别是 None(取消)/Some(primary, 确认)。
    state.set_applying(true);
    assert!(
        state.is_applying(),
        "set_applying(true) 后应处于 is_applying"
    );
    let shapes = probe(900.0, |ui| {
        sleepy_app::render::import::show_import_preview(
            ui, &scheme, &preview, &mut state, "甲", None, true,
        );
    });
    let disabled_fill = sleepy_app::render::theme::with_alpha(scheme.on_surface, 0.12);
    let fill_count = painted_rects(&shapes)
        .iter()
        .filter(|r| r.fill == disabled_fill && (r.rect.height() - 40.0).abs() < 0.5)
        .count();
    // 两键同禁用态: 若取消键(container=None)也补了一层底色, 这里会数到 2;
    // 只有确认键(container=Some)该有底色, 预期恰好 1。
    assert_eq!(
        fill_count,
        1,
        "禁用态高 40 的 on_surface*0.12 填充矩形应恰好 1 个(只来自确认键), 实际 {fill_count}: {:?}",
        painted_rects(&shapes)
    );
}

// u14-draft 续: 诊断行改整宽整块可点按钮后, 点行尾空白
// 处(文字右侧)也应触发展开; 点击拆移动/按下/抬起三帧,
// 先清零 animation_time。
#[test]
fn preview_diagnostics_row_click_trailing_blank_expands() {
    use sleepy_app::screens::import::preview_ui::PreviewDialogState;
    let scheme = light_scheme();
    let parsed = sleepy_core::format::schedule_parser::parse(
        r#"{"name":"T","courses":[{"name":"C","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":2,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"}],"nodesPerDay":1}}"#,
        1,
        "#FF6750A4",
    )
    .unwrap();
    let preview =
        sleepy_jw::pipeline::preview::create_import_preview(parsed, 0, "甲", &[], Vec::new(), "");
    let mut state = PreviewDialogState::new(0);
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let input = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 500.0),
        )),
        ..Default::default()
    };
    let paint = |ui: &mut egui::Ui, state: &mut PreviewDialogState| {
        sleepy_app::render::import::show_import_preview(
            ui, &scheme, &preview, state, "甲", None, true,
        )
    };
    let mut warm = ctx.run_ui(input(), |ui| {
        paint(ui, &mut state);
    });
    warm.textures_delta.clear();
    let mut out = ctx.run_ui(input(), |ui| {
        paint(ui, &mut state);
    });
    out.textures_delta.clear();
    // 先滚到底(同上一条测试的办法): 用诊断行文字此刻的裁剪矩形中心做鼠标
    // 位置, 单独一帧移动鼠标, 再发送滚轮并耗尽平滑余量,
    // 保证诊断行真的进了可见裁剪区再去点它。
    let diag_clip = out
        .shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            Shape::Text(t) if t.galley.job.text == "导入成功但解析有问题？" => {
                Some(cl.clip_rect)
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("诊断折叠行文字应上屏"));
    let scroll_pointer = diag_clip.center();
    let mut move_input = input();
    move_input.events = vec![egui::Event::PointerMoved(scroll_pointer)];
    let mut moved_scroll = ctx.run_ui(move_input, |ui| {
        paint(ui, &mut state);
    });
    moved_scroll.textures_delta.clear();
    let settled = wheel_scroll(&ctx, input(), -20000.0, |ui| {
        paint(ui, &mut state);
    });
    // 用诊断行文字自身的位置与高度(而非裁剪矩形)算竖直中心; 横坐标仍按
    // 裁剪矩形右边减 4, 保证点的是"行尾空白"而不是文字本身。
    let (toggle_pos, toggle_h, toggle_clip) = settled
        .shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            Shape::Text(t) if t.galley.job.text == "导入成功但解析有问题？" => {
                Some((t.pos, t.galley.size().y, cl.clip_rect))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("滚到底后诊断折叠行文字应上屏"));
    let click_pos = egui::pos2(toggle_clip.max.x - 4.0, toggle_pos.y + toggle_h / 2.0);
    assert!(
        toggle_clip.contains(click_pos),
        "点击点应落在诊断行的可见裁剪区内: click={click_pos:?} clip={toggle_clip:?}"
    );
    let click_input = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 500.0),
        )),
        events: vec![egui::Event::PointerMoved(click_pos)],
        ..Default::default()
    };
    let mut moved = ctx.run_ui(click_input(), |ui| {
        paint(ui, &mut state);
    });
    moved.textures_delta.clear();
    let press_input = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 500.0),
        )),
        events: vec![egui::Event::PointerButton {
            pos: click_pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        }],
        ..Default::default()
    };
    let mut pressed = ctx.run_ui(press_input(), |ui| {
        paint(ui, &mut state);
    });
    pressed.textures_delta.clear();
    let release_input = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 500.0),
        )),
        events: vec![egui::Event::PointerButton {
            pos: click_pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        }],
        ..Default::default()
    };
    let mut released_action = None;
    let mut released = ctx.run_ui(release_input(), |ui| {
        released_action = paint(ui, &mut state);
    });
    released.textures_delta.clear();
    assert_eq!(
        released_action,
        Some(sleepy_app::render::import::PreviewPaintAction::ToggleDiagnostics),
        "点行尾空白处应触发展开"
    );
}

// fix(import): paint_option_switch_row 的 allocate_ui_with_layout 闭包未清零
// 横向 item_spacing(8), 叠加在显式 switch_row_gap_dp(10) 上让整行比弹窗内容宽
// 8。限定可用宽度 500, 画两帧后内容不应超出该宽度(容差 0.5), 两条开关(备份/
// 追加冲突)都存在时也成立。
#[test]
fn preview_option_switch_rows_do_not_exceed_available_width() {
    use sleepy_app::screens::import::preview_ui::PreviewDialogState;
    let scheme = light_scheme();
    let parsed = sleepy_core::format::schedule_parser::parse(
        r#"{"name":"T","courses":[{"name":"C","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":2,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"}],"nodesPerDay":1}}"#,
        1,
        "#FF6750A4",
    )
    .unwrap();
    let preview =
        sleepy_jw::pipeline::preview::create_import_preview(parsed, 1, "甲", &[], Vec::new(), "");
    // target_table_id != 0 => pinned_actions 两条开关都在(backup/append)。
    assert_eq!(
        PreviewDialogState::new(1).pinned_actions(1).switches.len(),
        2,
        "本用例要求备份/追加冲突两条开关都存在"
    );
    let mut state = PreviewDialogState::new(1);

    let ctx = Context::default();
    install_fonts(&ctx);
    let input = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 900.0),
        )),
        ..Default::default()
    };
    let content_width = std::cell::Cell::new(0.0f32);
    let paint = |ui: &mut egui::Ui, state: &mut PreviewDialogState| {
        let max_rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(500.0, 800.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(max_rect), |ui| {
            ui.set_width(500.0);
            sleepy_app::render::import::show_import_preview(
                ui, &scheme, &preview, state, "甲", None, true,
            );
            content_width.set(ui.min_rect().width());
        });
    };
    let mut warm = ctx.run_ui(input(), |ui| paint(ui, &mut state));
    warm.textures_delta.clear();
    let mut out = ctx.run_ui(input(), |ui| paint(ui, &mut state));
    out.textures_delta.clear();

    assert!(
        content_width.get() <= 500.5,
        "开关行清零横向间距前会把内容撑宽到可用宽度之外: {}",
        content_width.get()
    );
}

// 格式说明弹窗逐条要求行文字色: ImportSheet.kt:1253-1269 要求条目正文用
// onSurfaceVariant(圆点仍是 primary)。先清零 animation_time, 避免淡入期间
// 颜色被透明度相乘, 影响颜色比较。
#[test]
fn format_help_dialog_bullet_text_uses_on_surface_variant() {
    use sleepy_app::render::import::show_format_help_dialog;
    use sleepy_app::render::strings_arrays::resolve_array;
    use sleepy_app::screens::import::format_card::ImportFormat;
    let scheme = light_scheme();
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let base = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 1400.0),
        )),
        ..Default::default()
    };
    let specs = resolve_array(ImportFormat::Csv.spec_array_key(), "zh").unwrap_or_default();
    assert!(!specs.is_empty(), "CSV 格式条目数组不应为空");
    let mut flat = Vec::new();
    for _ in 0..2 {
        let mut out = ctx.run_ui(base(), |ui| {
            show_format_help_dialog(ui.ctx(), &scheme, ImportFormat::Csv, false, "zh-CN");
        });
        out.textures_delta.clear();
        flat.clear();
        for clipped in &out.shapes {
            flatten(&clipped.shape, &mut flat);
        }
    }
    let texts = painted_texts(&flat);
    let bullet_text = specs
        .iter()
        .find_map(|item| texts.iter().find(|t| &t.0 == item))
        .unwrap_or_else(|| panic!("条目正文文字未上屏: {specs:?}"));
    assert_eq!(
        bullet_text.1, scheme.on_surface_variant,
        "条目正文颜色应为 on_surface_variant"
    );
    let bullet_glyph = texts
        .iter()
        .find(|t| t.0 == "\u{2022}")
        .expect("圆点文字应上屏");
    assert_eq!(bullet_glyph.1, scheme.primary, "圆点颜色应保持 primary");
}
// 指标卡行(717cc2c 要求各卡按自身内容定高、顶对齐, 实际仍整行拉伸到
// row_height, 本用例锁回正确行为): 窄宽下用超大课程数撑大 incoming 卡的
// 数值位数, 让它换行; 无冲突时 appendable 等于 incoming, 两张都换行,
// conflict_count=0 单行。三张卡顶边应相同, 各按自身内容定高。
#[test]
fn preview_metric_cards_each_sized_to_own_content_top_aligned() {
    use sleepy_app::screens::import::preview_ui::PreviewDialogState;
    let scheme = light_scheme();
    let parsed = sleepy_core::format::schedule_parser::parse(
        r#"{"name":"T","courses":[{"name":"C","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":2,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"}],"nodesPerDay":1}}"#,
        1,
        "#FF6750A4",
    )
    .unwrap();
    let mut preview =
        sleepy_jw::pipeline::preview::create_import_preview(parsed, 1, "甲", &[], Vec::new(), "");
    // 没有既存课程, conflict_count 恒为 0; 把 incoming 课程数灌到六位数,
    // 让 incoming/appendable 卡的数值在窄卡宽下换行, conflict 仍是 "0"。
    let one = preview.parse_result.courses[0].clone();
    preview.parse_result.courses = std::iter::repeat_n(one, 100_000).collect();
    assert_eq!(preview.incoming_count(), 100_000);
    assert_eq!(preview.conflict_count(), 0);
    assert_eq!(preview.clean_count(), 100_000);
    let mut state = PreviewDialogState::new(1);

    let ctx = Context::default();
    install_fonts(&ctx);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let input = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 900.0),
        )),
        ..Default::default()
    };
    // 窄宽(260)下三卡等宽均摊, 每张卡宽远小于 100000 的数字不换行所需宽度。
    let paint = |ui: &mut egui::Ui, state: &mut PreviewDialogState| {
        let max_rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(260.0, 800.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(max_rect), |ui| {
            ui.set_width(260.0);
            sleepy_app::render::import::show_import_preview(
                ui, &scheme, &preview, state, "甲", None, true,
            );
        });
    };
    let mut warm = ctx.run_ui(input(), |ui| paint(ui, &mut state));
    warm.textures_delta.clear();
    let mut out = ctx.run_ui(input(), |ui| paint(ui, &mut state));
    out.textures_delta.clear();
    let mut flat = Vec::new();
    for clipped in &out.shapes {
        flatten(&clipped.shape, &mut flat);
    }
    let card_bgs = [
        scheme.primary_container,
        scheme.secondary_container,
        scheme.tertiary_container,
    ];
    let cards: Vec<RectShape> = painted_rects(&flat)
        .into_iter()
        .filter(|r| r.corner_radius == CornerRadius::same(16) && card_bgs.contains(&r.fill))
        .collect();
    assert_eq!(cards.len(), 3, "应画出三张指标卡底色矩形: {cards:?}");
    let mut by_x = cards;
    by_x.sort_by(|a, b| a.rect.min.x.partial_cmp(&b.rect.min.x).unwrap());
    let incoming = &by_x[0];
    let conflict = &by_x[1];
    let appendable = &by_x[2];
    assert_eq!(incoming.fill, card_bgs[0]);
    assert_eq!(conflict.fill, card_bgs[1]);
    assert_eq!(appendable.fill, card_bgs[2]);
    assert!(
        (incoming.rect.min.y - conflict.rect.min.y).abs() < 0.5
            && (incoming.rect.min.y - appendable.rect.min.y).abs() < 0.5,
        "三张卡顶边应对齐: incoming={:?} conflict={:?} appendable={:?}",
        incoming.rect,
        conflict.rect,
        appendable.rect
    );
    assert!(
        incoming.rect.height() > conflict.rect.height() + 1.0,
        "incoming 卡数值换行后应比未换行的 conflict 卡更高: incoming={} conflict={}",
        incoming.rect.height(),
        conflict.rect.height()
    );
    assert!(
        (incoming.rect.height() - appendable.rect.height()).abs() < 0.5,
        "相同六位数的 incoming/appendable 两卡应同高, 都高于单行 conflict: incoming={} appendable={}",
        incoming.rect.height(),
        appendable.rect.height()
    );
}

// 液态玻璃风格下格式详情弹窗走公共玻璃外壳: 画出玻璃材质回调, 「知道了」
// 文字点击后回传 Close。经典分支的断言不受影响。
#[test]
fn format_help_uses_glass_shell_in_glass_style() {
    use sleepy_app::render::dialog_shell::{with_dialog_theme, DialogTheme};
    use sleepy_app::render::import::{show_format_help_dialog, FormatHelpDialogAction};
    use sleepy_app::render::strings::resolve_string_locale;
    use sleepy_app::screens::import::format_card::ImportFormat;
    let scheme = light_scheme();
    let theme = || DialogTheme {
        style: sleepy_app::shell::nav::UiStyle::LiquidGlass,
        dark: false,
        tier: Some(sleepy_glass::pipeline::decide::PipelineTier::Full),
    };
    let close_label = resolve_string_locale("format_help_close", "zh-CN");
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let base = |time: f64| RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(480.0, 900.0),
        )),
        time: Some(time),
        ..Default::default()
    };
    let run_frame = |input: RawInput| {
        let mut action = None;
        let mut out = ctx.run_ui(input, |ui| {
            let shell = ui.ctx().clone();
            action = with_dialog_theme(&shell, theme(), || {
                show_format_help_dialog(&shell, &scheme, ImportFormat::Csv, true, "zh-CN")
            });
        });
        out.textures_delta.clear();
        (out, action)
    };
    let mut last = None;
    for frame in 0..4_u32 {
        last = Some(run_frame(base(f64::from(frame))));
    }
    let (out, _) = last.expect("四帧后应有输出");
    let mut flat = Vec::new();
    for clipped in &out.shapes {
        flatten(&clipped.shape, &mut flat);
    }
    assert!(
        flat.iter().any(|shape| matches!(shape, Shape::Callback(_))),
        "液态玻璃格式弹窗应画出玻璃材质回调"
    );
    let close_center = flat
        .iter()
        .find_map(|shape| match shape {
            Shape::Text(text) if text.galley.job.text == close_label => {
                Some(Rect::from_min_size(text.pos, text.galley.size()).center())
            }
            _ => None,
        })
        .expect("玻璃格式弹窗应画出「知道了」文字");
    let mut press = base(4.0);
    press.events = vec![
        egui::Event::PointerMoved(close_center),
        egui::Event::PointerButton {
            pos: close_center,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        },
    ];
    let _ = run_frame(press);
    // egui 按下超过 0.8 秒不算单击。
    let mut release = base(4.1);
    release.events = vec![egui::Event::PointerButton {
        pos: close_center,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Default::default(),
    }];
    let (_, action) = run_frame(release);
    assert_eq!(
        action,
        Some(FormatHelpDialogAction::Close),
        "点击「知道了」应回传 Close"
    );
}
