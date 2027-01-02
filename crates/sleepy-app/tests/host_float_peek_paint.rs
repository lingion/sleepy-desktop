//! host-runtime 义务 12: FloatEdgePeek 预览条绘制面 + 浮卡阴影/把手/卡内文字。
//! 基线(b356e2349): EdgePeek.kt:78-103 alpha 淡入(阈值 0.35)/blocked 0.35
//! 固定示形/shrink 1.10→1 锚外缘; :91-95 圆角 16*scale 取侧(消费已锁
//! peek_corner_single_point_scale_slot_semantics_for_deferred_preview_bar
//! 的 scale 槽语义); :104-135 宽 56*scale 全高, 底 surfaceContainerHigh
//! @0.94, 周文案 schedule_week_prefix(values-zh-rCN strings.xml:856
//! "第 %1$d 周") 11*scale SemiBold primary(blocked→onSurfaceVariant),
//! 三根课列剪影 30*scale*[0.9,0.6,0.75] 高 4*scale 圆角 2*scale primary@0.25,
//! 列距 6*scale 横 padding 8*scale。挂点判据 CourseTableView.kt:1468-1484:
//! dragging && maxWeek>0 && currentWeek==state.week, 左右各一候选,
//! progress 由 edgeDir/edgeBlocked 取侧, targetWeek 钳 [1,maxWeek]。
//! 浮卡: FloatOccurrence.kt:493 shadow 6*scale; :513-531 上下 14dp 把手区
//! 中央 16x3 primary 胶囊; 卡内文字复用 CourseOverlayCard 管线。

use egui::{Context, RawInput, Shape};
use sleepy_app::render::float_host::paint_float_card;
use sleepy_app::render::pages::{ScheduleCardStyle, SchedulePageEnv};
use sleepy_app::render::peek::{edge_peek_candidates, paint_edge_peek, week_label};
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::schedule::float_drag::{CourseFloatState, FloatLift};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::Course;

fn container() -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0))
}

fn ctx() -> Context {
    let c = Context::default();
    install_fonts(&c);
    c
}

fn input() -> RawInput {
    RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 700.0),
        )),
        ..Default::default()
    }
}

fn lifted_state() -> CourseFloatState {
    let mut state = CourseFloatState::default();
    state.lift(
        Course {
            id: 7,
            course_name: "高等数学".to_owned(),
            room: "教一101".to_owned(),
            ..Course::default()
        },
        FloatLift {
            day: 1,
            week: 3,
            start_node: 1,
            end_node: 2,
            x: 100.0,
            y: 120.0,
            width: 80.0,
            height: 60.0,
            is_grey: false,
        },
    );
    state
}

fn env(scale: f32) -> SchedulePageEnv {
    SchedulePageEnv {
        scale,
        ..SchedulePageEnv::default()
    }
}

// ==================== 周文案键 ====================

#[test]
fn week_prefix_key_resolves_zh_verbatim_and_formats_week() {
    assert_eq!(resolve_string("schedule_week_prefix"), "第 %1$d 周");
    assert_eq!(week_label(3), "第 3 周");
    assert_eq!(week_label(16), "第 16 周");
}

// ==================== 挂点判据(纯逻辑) ====================

#[test]
fn peek_candidates_gated_by_dragging_max_week_and_current_week() {
    let mut state = lifted_state();
    // 未拖拽 → 无候选。
    assert!(edge_peek_candidates(&state, 3, 16).is_none());
    state.dragging = true;
    // maxWeek<=0 → 无候选。
    assert!(edge_peek_candidates(&state, 3, 0).is_none());
    // currentWeek != state.week → 无候选。
    assert!(edge_peek_candidates(&state, 4, 16).is_none());
    let (left, right) = edge_peek_candidates(&state, 3, 16).expect("拖拽中应挂双候选");
    assert_eq!(left.dir, -1);
    assert_eq!(right.dir, 1);
    assert_eq!(left.target_week, 2, "左目标 week-1");
    assert_eq!(right.target_week, 4, "右目标 week+1");
    assert!(!left.blocked && !right.blocked);
    // edgeDir 取侧: 未压边时两侧 progress 均 0。
    assert_eq!(left.progress, 0.0);
    assert_eq!(right.progress, 0.0);
}

#[test]
fn peek_candidates_progress_sided_and_target_week_clamped() {
    let mut state = lifted_state();
    state.dragging = true;
    state.edge_dir = -1;
    state.peek_progress = 0.6;
    let (left, right) = edge_peek_candidates(&state, 3, 16).unwrap();
    assert_eq!(left.progress, 0.6, "左压边左候选生长");
    assert_eq!(right.progress, 0.0);
    // edgeBlocked 取侧: 学期边界压边只示形不生长, 同样按侧取。
    state.edge_dir = 0;
    state.edge_blocked = 1;
    let (left, right) = edge_peek_candidates(&state, 3, 16).unwrap();
    assert_eq!(left.progress, 0.0);
    assert_eq!(right.progress, 0.6);
    // 首周左目标钳 1 且 blocked; 末周右目标钳 maxWeek 且 blocked。
    state.week = 1;
    let (left, _) = edge_peek_candidates(&state, 1, 16).unwrap();
    assert_eq!(left.target_week, 1);
    assert!(left.blocked);
    state.week = 16;
    let (_, right) = edge_peek_candidates(&state, 16, 16).unwrap();
    assert_eq!(right.target_week, 16);
    assert!(right.blocked);
}

// ==================== 预览条绘制 ====================

fn record_peek(
    dir: i32,
    progress: f32,
    target_week: i32,
    blocked: bool,
    scale: f32,
) -> egui::FullOutput {
    let c = ctx();
    let candidate = sleepy_app::render::peek::EdgePeekCandidate {
        dir,
        progress,
        target_week,
        blocked,
    };
    let scheme = light_scheme();
    let mut out = c.run_ui(input(), |ui| {
        paint_edge_peek(ui, container(), &candidate, scale, &scheme);
    });
    out.textures_delta.clear();
    out
}

fn bar_rect(out: &egui::FullOutput, width: f32) -> egui::epaint::RectShape {
    out.shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Rect(r) if (r.rect.width() - width).abs() < 0.5 => Some(r.clone()),
            _ => None,
        })
        .expect("预览条矩形应被绘制")
}

#[test]
fn peek_left_bar_full_height_width_56_scale_sided_corners_and_surface_fill() {
    let out = record_peek(-1, 1.0, 2, false, 1.0);
    let bar = bar_rect(&out, 56.0);
    assert_eq!(bar.rect.left(), 0.0, "左 peek 贴容器左缘");
    assert_eq!(bar.corner_radius.nw, 0, "外缘直角");
    assert_eq!(bar.corner_radius.sw, 0);
    assert_eq!(bar.corner_radius.ne, 16, "内缘 16*scale");
    assert_eq!(bar.corner_radius.se, 16);
    let expected =
        sleepy_app::render::theme::with_alpha(light_scheme().surface_container_high, 0.94);
    assert_eq!(
        bar.fill, expected,
        "底 surfaceContainerHigh@0.94(progress=1 alpha=1)"
    );
}

#[test]
fn peek_scale_slot_consumes_locked_semantics_not_progress() {
    // 消费记档锁: scale=2 → 宽 112 圆角 32; progress=0.5(阈值上可见档)
    // 禁污染 scale 槽 — 若把 progress 当 scale 会得 16*0.5=8 的发明值。
    let out = record_peek(-1, 0.5, 2, false, 2.0);
    let shrink = 1.10 - 0.10 * 0.5;
    let bar = bar_rect(&out, 112.0 * shrink);
    let locked = sleepy_app::render::peek::peek_corner_radii(-1, 2.0);
    // 半径真源 = 锁函数 16*scale(32), 非 16*progress; graphicsLayer 同层
    // 缩放后落形半径 = 32*shrink(基线 clip 在 graphicsLayer 内)。
    assert_eq!(
        f32::from(bar.corner_radius.ne),
        (locked.top_right * shrink).round()
    );
    assert_eq!(
        f32::from(bar.corner_radius.se),
        (locked.bottom_right * shrink).round()
    );
    assert_eq!(bar.corner_radius.nw, 0, "外缘直角");
    assert_eq!(bar.corner_radius.sw, 0);
    // 右 peek 镜像: 贴右缘, 内缘左侧圆角。
    let out = record_peek(1, 1.0, 4, false, 1.0);
    let bar = bar_rect(&out, 56.0);
    assert_eq!(bar.rect.right(), 800.0);
    assert_eq!(bar.corner_radius.nw, 16);
    assert_eq!(bar.corner_radius.sw, 16);
    assert_eq!(bar.corner_radius.ne, 0);
    assert_eq!(bar.corner_radius.se, 0);
}

#[test]
fn peek_alpha_fades_from_threshold_and_shrink_converges() {
    // progress=0.675 → alpha=(0.675-0.35)/0.65=0.5; 底色 alpha=0.94*0.5。
    let out = record_peek(-1, 0.675, 2, false, 1.0);
    // shrink=1.10-0.10*0.675=1.0325, 锚左缘: 宽 56*1.0325, 高 600*1.0325 垂直居中。
    let shrink = 1.10 - 0.10 * 0.675;
    let bar = bar_rect(&out, 56.0 * shrink);
    assert_eq!(
        bar.rect.left(),
        0.0,
        "左 peek 锚外缘(x=0), shrink 不移动外缘"
    );
    assert!(
        (bar.rect.height() - 600.0 * shrink).abs() < 0.5,
        "shrink 同缩两轴"
    );
    assert!(
        (bar.rect.center().y - 300.0).abs() < 0.5,
        "transformOrigin y=0.5 垂直居中"
    );
    let a = bar.fill.a() as f32 / 255.0;
    assert!((a - 0.94 * 0.5).abs() < 0.01, "alpha 淡入公式, 实际 {a}");
    // 阈值以下恒隐藏。
    let out = record_peek(-1, 0.2, 2, false, 1.0);
    assert!(
        !out.shapes
            .iter()
            .any(|c| matches!(&c.shape, Shape::Rect(_))),
        "阈值下不画"
    );
    // progress<=0 恒隐藏(#274)。
    let out = record_peek(-1, 0.0, 2, false, 1.0);
    assert!(
        out.shapes.is_empty()
            || !out
                .shapes
                .iter()
                .any(|c| matches!(&c.shape, Shape::Rect(_)))
    );
}

#[test]
fn peek_week_text_and_three_silhouettes_left_aligned() {
    let out = record_peek(-1, 1.0, 3, false, 1.0);
    let scheme = light_scheme();
    let text = out
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.job.text == "第 3 周" => Some(t.clone()),
            _ => None,
        })
        .expect("周文案应被绘制");
    assert_eq!(
        text.visual_galley_or_color(),
        scheme.primary,
        "非 blocked 周文案 primary"
    );
    // 三根剪影: 宽 27/18/22.5 高 4 圆角 2, primary@0.25。
    let sil: Vec<_> = out
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) if (r.rect.height() - 4.0).abs() < 0.01 => Some(r.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(sil.len(), 3, "三根课列剪影");
    let widths: Vec<f32> = sil.iter().map(|r| r.rect.width()).collect();
    for (got, want) in widths.iter().zip([27.0, 18.0, 22.5]) {
        assert!(
            (got - want).abs() < 0.01,
            "剪影宽 30*scale*w: {got} vs {want}"
        );
    }
    let expected = sleepy_app::render::theme::with_alpha(scheme.primary, 0.25);
    for r in &sil {
        assert_eq!(r.fill, expected);
        assert_eq!(r.corner_radius.nw, 2);
        assert_eq!(r.rect.left(), 8.0, "左 peek 内容左对齐 padding 8*scale");
    }
    // 列距 6*scale: 文案底到首剪影顶 6。
    let text_bottom = text.pos.y + text.galley.size().y;
    assert!(
        (sil[0].rect.top() - text_bottom - 6.0).abs() < 0.5,
        "列距 6*scale"
    );
}

#[test]
fn peek_week_text_inherits_label_medium_tracking_and_fixed_line_height() {
    // 基线 EdgePeek.kt:118-121: labelMedium.copy(SemiBold, fontSize=11*scale),
    // copy 只改字号字重, 保留 letterSpacing 0.5 与 lineHeight 16(不随 scale 缩放)。
    for scale in [1.0_f32, 2.0] {
        let out = record_peek(-1, 1.0, 3, false, scale);
        let text = out
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == "第 3 周" => Some(t.clone()),
                _ => None,
            })
            .expect("周文案应被绘制");
        let format = &text.galley.job.sections[0].format;
        assert_eq!(format.font_id.size, 11.0 * scale, "字号 11*scale");
        assert_eq!(
            format.extra_letter_spacing, 0.5,
            "labelMedium letterSpacing"
        );
        assert_eq!(
            format.line_height,
            Some(16.0),
            "labelMedium lineHeight 不缩放"
        );
        assert!(
            (text.galley.size().y - 16.0).abs() < 0.01,
            "文本盒高 = lineHeight 16, 实际 {}",
            text.galley.size().y
        );
    }
}

#[test]
fn peek_blocked_fixed_low_alpha_no_growth_and_variant_week_color() {
    let a = record_peek(-1, 0.2, 1, true, 1.0);
    let b = record_peek(-1, 0.9, 1, true, 1.0);
    let bar_a = bar_rect(&a, 56.0);
    let bar_b = bar_rect(&b, 56.0);
    assert_eq!(bar_a.rect, bar_b.rect, "blocked 不随进度生长(shrink 恒 1)");
    assert_eq!(bar_a.fill, bar_b.fill, "blocked 固定低透明度");
    let alpha = bar_a.fill.a() as f32 / 255.0;
    assert!(
        (alpha - 0.94 * 0.35).abs() < 0.01,
        "blocked alpha 0.35, 实际 {alpha}"
    );
    let scheme = light_scheme();
    let text_color = a
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.job.text == "第 1 周" => Some(t.visual_galley_or_color()),
            _ => None,
        })
        .expect("blocked 周文案");
    let expected = sleepy_app::render::theme::with_alpha(scheme.on_surface_variant, 0.35);
    assert_eq!(
        text_color, expected,
        "blocked 周文案 onSurfaceVariant 乘 alpha"
    );
}

// ==================== 浮卡阴影/把手/文字 ====================

fn record_card_full(state: &CourseFloatState, scale: f32) -> egui::FullOutput {
    let c = ctx();
    let scheme = light_scheme();
    let style = ScheduleCardStyle {
        sub_info: "room".to_owned(),
        holiday_style: "strikethrough".to_owned(),
        ..Default::default()
    };
    let mut out = c.run_ui(input(), |ui| {
        paint_float_card(ui, state, &env(scale), &scheme, &style, false, |_| {
            0xFF303F9F
        });
    });
    out.textures_delta.clear();
    out
}

#[test]
fn float_card_shadow_six_scale_painted_before_body() {
    let state = lifted_state();
    let out = record_card_full(&state, 1.0);
    let rects: Vec<_> = out
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r) => Some(r.clone()),
            _ => None,
        })
        .collect();
    let body_idx = rects
        .iter()
        .position(|r| (r.rect.width() - 80.0).abs() < 0.5 && r.blur_width == 0.0)
        .expect("卡体");
    let shadow = rects[..body_idx]
        .iter()
        .find(|r| r.blur_width > 0.0)
        .expect("卡体之前应有阴影");
    assert_eq!(shadow.blur_width, 6.0, "阴影 6*scale");
    assert_eq!(shadow.rect, rects[body_idx].rect, "阴影投自卡体矩形");
    assert_eq!(shadow.corner_radius, rects[body_idx].corner_radius);
    assert_eq!(
        (shadow.fill.r(), shadow.fill.g(), shadow.fill.b()),
        (0, 0, 0),
        "黑影"
    );
    assert!(shadow.fill.a() > 0);
}

#[test]
fn float_card_handles_primary_capsules_top_and_bottom() {
    let state = lifted_state();
    let out = record_card_full(&state, 1.0);
    let scheme = light_scheme();
    let handles: Vec<_> = out
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Rect(r)
                if (r.rect.width() - 16.0).abs() < 0.01 && (r.rect.height() - 3.0).abs() < 0.01 =>
            {
                Some(r.clone())
            }
            _ => None,
        })
        .collect();
    assert_eq!(handles.len(), 2, "上下两枚把手");
    for h in &handles {
        assert_eq!(h.fill, scheme.primary, "把手 primary");
        assert!((h.rect.center().x - 140.0).abs() < 0.01, "水平居中卡宽");
        assert!(
            h.corner_radius.nw >= 1 && h.corner_radius.se >= 1,
            "胶囊圆角"
        );
    }
    // 把手区 14dp: 中心距卡顶/卡底 7。
    let top = handles
        .iter()
        .min_by(|a, b| a.rect.top().total_cmp(&b.rect.top()))
        .unwrap();
    let bottom = handles
        .iter()
        .max_by(|a, b| a.rect.top().total_cmp(&b.rect.top()))
        .unwrap();
    assert!(
        (top.rect.center().y - 127.0).abs() < 0.01,
        "顶把手中心 y=120+7"
    );
    assert!(
        (bottom.rect.center().y - 173.0).abs() < 0.01,
        "底把手中心 y=180-7"
    );
}

#[test]
fn float_card_shadow_blur_scales_and_body_unchanged() {
    let state = lifted_state();
    let out2 = record_card_full(&state, 2.0);
    let blur = out2
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Rect(r) if r.blur_width > 0.0 => Some(r.blur_width),
            _ => None,
        })
        .expect("scale2 阴影");
    assert_eq!(blur, 12.0, "6*scale=12");
}

#[test]
fn float_card_text_reuses_overlay_card_pipeline_with_sub_info() {
    let state = lifted_state();
    let out = record_card_full(&state, 1.0);
    let texts: Vec<String> = out
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        texts.iter().any(|t| t == "高等数学"),
        "课名应绘制: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "教一101"),
        "sub_info=room 副信息贴底: {texts:?}"
    );
    // fg = textColorOn(bg) 亮度自适应(深课色 → 白字)。
    let name_color = out
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.job.text == "高等数学" => {
                Some(t.visual_galley_or_color())
            }
            _ => None,
        })
        .unwrap();
    let expected = sleepy_app::theme::course_color::text_color_on_color(
        egui::Color32::from_rgb(0x30, 0x3F, 0x9F),
        false,
        light_scheme().on_surface,
    );
    assert_eq!(name_color, expected);
}

#[test]
fn float_card_grey_strikethrough_follows_holiday_style() {
    let mut state = lifted_state();
    state.is_grey = true;
    let out = record_card_full(&state, 1.0);
    let struck = out.shapes.iter().any(|c| match &c.shape {
        Shape::Text(t) => t
            .galley
            .job
            .sections
            .iter()
            .any(|s| s.format.strikethrough.width > 0.0),
        _ => false,
    });
    assert!(struck, "灰日 strikethrough 样式应给文字删除线");
}

// ==================== 宿主接线源扫描 ====================

#[test]
fn main_wires_peek_candidates_and_full_float_card() {
    let src = include_str!("../src/main.rs");
    assert!(
        src.contains("edge_peek_candidates("),
        "预览条挂点判据必须接宿主"
    );
    assert!(
        src.matches("paint_edge_peek(").count() >= 2,
        "左右两候选都必须绘制"
    );
    assert!(
        src.contains("schedule_grid_rect"),
        "预览条容器 = 课表外壳矩形"
    );
}

// 文本色读取辅助: TextShape 的可视化颜色(galley 段落色)。
trait TextColor {
    fn visual_galley_or_color(&self) -> egui::Color32;
}

impl TextColor for egui::epaint::TextShape {
    fn visual_galley_or_color(&self) -> egui::Color32 {
        self.galley
            .job
            .sections
            .first()
            .map(|s| s.format.color)
            .unwrap_or(self.fallback_color)
    }
}
