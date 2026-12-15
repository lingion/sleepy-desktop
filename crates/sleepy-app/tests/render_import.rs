//! render-1 义务4: screens-5 导入预览/入口/草稿箱绘制接线纯逻辑锁。
//! 真源: screens/import/{preview_ui,entry,draft_box} 已锁模型 +
//! ImportSheet.kt 视觉常量(模型注释携带行号)。
//! 只锁 token 到色板的折算与分区前景配对, 绘制面 cargo check 编译验证。
//! B2 修复轮1 波B(P2-4/P3-1): 进度卡组件单点与 Activity 级错误弹窗走
//! egui 内存 run_ui 帧探针(纯 CPU), 逐值锁 JwImportActivity.kt:1476-1557。

use egui::epaint::{CornerRadius, RectShape};
use egui::{Color32, Context, FontId, Pos2, RawInput, Rect, Shape};
use sleepy_app::render::import::{
    paint_diag_progress_card, preview_container_color, section_foreground,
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

/// 帧探针: 首帧暖字体, 取次帧扁平化形状(Frame 阴影+底色为 Shape::Vec)。
fn probe(width: f32, mut paint: impl FnMut(&mut egui::Ui)) -> Vec<Shape> {
    let ctx = Context::default();
    install_fonts(&ctx);
    let input = || RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(width, 1400.0),
        )),
        ..Default::default()
    };
    let mut warm = ctx.run_ui(input(), |ui| paint(ui));
    warm.textures_delta.clear();
    let mut out = ctx.run_ui(input(), |ui| paint(ui));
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
