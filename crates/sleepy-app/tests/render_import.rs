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
        let mut warm = ctx.run_ui(input(t as f64), |ui| paint(ui));
        warm.textures_delta.clear();
    }
    let mut out = ctx.run_ui(input(2.0), |ui| paint(ui));
    out.textures_delta.clear();
    let mut flat = Vec::new();
    for clipped in &out.shapes {
        flatten(&clipped.shape, &mut flat);
    }
    flat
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
            show_import_entry(ui, &scheme, &mut state, &mut text, false, inline);
        });
        let painted = painted_texts(&shapes)
            .iter()
            .any(|t| t.0 == "坏数据" && t.1 == scheme.error);
        assert_eq!(painted, inline, "inline_error={inline}");
    }
}
