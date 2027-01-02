//! render-1 义务5: widgets 五形态绘制接线。
//! 决策唯一真源 = widgets/{forms,geometry,fixed_window,models,text,lanes,
//! wide_layout} 与 render/{grid_card_paint,wide_shell} 已锁面; 本文件只做
//! 像素折算与绘制, 禁第二份决策/几何/文案。
//! 基线视觉证据(冻结 b356e2349):
//! - widgets/forms.rs: scroll_decision 滚动归属不变量; 网格族恒静止,
//!   其余族仅显式开滚动 && 内容超窗 && 固定窗排不下才滚 -> 本层直接转发。
//! - widgets/geometry.rs: compute_today_window / compute_two_day_windows /
//!   compute_week_list_windows / compute_week_view_windows 给出固定窗切分;
//!   行高/内边距全部走 geometry 与 fixed_window 单点。
//! - 页脚文案: ALL_DONE 不画任何长状态行(安卓只留底部条「+0」胶囊);
//!   溢出 -> widget_footer_more_short(+%1$d)。今日族胶囊计数同源(+N)。
//! - WeekGrid 紧凑档列宽/表头公式 = WeekGridWidgetProvider.kt:277-295
//!   (outerPad 6 / headH 56 / timeW 40 或 36 / gapH 1.5 / gapW 2.5 /
//!   dayW 地板 20), 逐行照换算; 槽位几何走 sleepy_glass week_grid_* 单点。
//! - WeekGrid 宽档壳走 render::wide_shell::paint_wide_shell 已有绘制面,
//!   几何走 widgets::wide_layout::layout_with 单点。
//! - 本机禁 GUI/GPU: 本文件仅 cargo check 编译验证, 像素正确性归 CI 金像轨。

use chrono::{Datelike, NaiveDate, NaiveDateTime};
use egui::{Color32, FontFamily, Painter};

use sleepy_core::model::Course;
use sleepy_core::prefs::keys::{
    KEY_DISPLAY_MODE, KEY_HOLIDAY_STYLE, KEY_PERIOD_HEADER_HANGING, KEY_PERIOD_HEADER_LAYOUT,
    KEY_PERIOD_HEADER_SHOW_X, KEY_PERIOD_HEADER_STYLE, KEY_PERIOD_HEADER_TIME_ALIGNMENT,
    KEY_SHOW_DATE, KEY_VERT_PUNCT_REPLACE, KEY_WIDGET_COLORLESS, KEY_WIDGET_SEPARATOR,
};
use sleepy_glass::vertical::fit::{
    day_avail_width, unified_char_size, CardBudget, Measure, NameBudget,
};
use sleepy_glass::vertical::layout::{
    color_band_radius, meal_break_band_px, span_height_px, week_grid_body_geom_px,
    week_grid_color_band, week_grid_row_top_px,
};

use crate::glass_host::vertical_paint::EguiMeasure;
use crate::render::grid_card_paint::{
    card_budgets, card_frame_px, card_start_index, draw_step, paint_plan_card, plan_card,
    CardBitmapEnv,
};
use crate::render::units::rounded_dp;
use crate::render::wide_shell::{paint_wide_shell, WideCardPaint, WideShellEnv};
use crate::screens::today::model::{current_day_name, short_node_string};
use crate::theme::course_color::text_color_on_color;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{font_size, text_format, TypeToken};
use crate::widgets::fixed_window::{Status, WindowResult};
use crate::widgets::forms::{
    family_scroll_allowed, scroll_decision, WidgetFamily, WidgetScrollPolicy,
};
use crate::widgets::geometry::{
    compact_shown_days, compute_today_window, compute_two_day_windows, compute_week_list_windows,
    compute_week_view_windows, today_content_height_dp, two_day_content_height_dp,
    week_list_content_height_dp, WeekGridWideSettings, HEADER_ADVANCE_DP,
};
use crate::widgets::lanes::grid_day_lanes;
use crate::widgets::models::{DayData, TwoDayData, WeekData, WidgetData};
use crate::widgets::text::{
    course_meta_lines, display_name, ellipsize_by, today_header_parts, wrap_max_2_lines,
    TodayHeaderParts,
};
use crate::widgets::wide_layout::{layout_with, WideLayoutSettings};

/// 绘制体滚动归属: 网格族恒 Clipped, 其余族按 scroll_decision 单点。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyMode {
    Clipped,
    Scrolled,
}

/// 滚动闸透传(唯一判定入口, 内部零第二份条件)。
pub fn form_scrolls(
    family: WidgetFamily,
    policy: WidgetScrollPolicy,
    content_h_dp: f32,
    window_h_dp: f32,
    fixed_window_fits: bool,
) -> bool {
    scroll_decision(family, policy, content_h_dp, window_h_dp, fixed_window_fits)
}

pub fn form_body_mode(
    family: WidgetFamily,
    policy: WidgetScrollPolicy,
    content_h_dp: f32,
    window_h_dp: f32,
    fixed_window_fits: bool,
) -> BodyMode {
    if form_scrolls(family, policy, content_h_dp, window_h_dp, fixed_window_fits) {
        BodyMode::Scrolled
    } else {
        BodyMode::Clipped
    }
}

/// 滚动开启时用来排下全部课程的窗高。
const FULL_WINDOW_H: f32 = 1.0e6;

/// 滚动开启且该族允许滚动: 不算固定窗口, 画全部课程(TodayWidget.kt:330-335 forceScroll)。
fn shows_all_courses(family: WidgetFamily, policy: WidgetScrollPolicy) -> bool {
    policy == WidgetScrollPolicy::Scroll && family_scroll_allowed(family)
}

/// 固定窗是否排得下全部内容: 无隐藏课且无页脚(统一口径, 两小档同源)。
pub fn window_fits(result: &WindowResult) -> bool {
    result.hidden_ahead_courses == 0 && !result.footer
}

/// 溢出页脚文案「+N」; ALL_DONE 与无溢出都没有页脚(安卓不画长状态行)。
pub fn footer_label(result: &WindowResult) -> Option<String> {
    match result.status {
        Status::None if result.footer => Some(format!("+{}", result.hidden_ahead_courses)),
        Status::None | Status::AllDone => None,
    }
}

/// 两天列标题(WidgetBitmapRenderers.kt:1378-1382): 今天「今天」, 明天「明天」, 其余取星期名。
pub fn two_day_column_title(date: NaiveDate, day_of_week: i32, today: NaiveDate) -> String {
    if date == today {
        crate::render::strings::resolve_string("today_today")
    } else if today.succ_opt() == Some(date) {
        crate::render::strings::resolve_string("tomorrow")
    } else {
        current_day_name(day_of_week)
    }
}

/// 两天列标题旁的日期(MM-dd, 带前导零); 显示日期开关关闭时不画(WidgetBitmapRenderers.kt:1388-1393)。
pub fn two_day_column_date(date: NaiveDate, show_date: bool) -> Option<String> {
    show_date.then(|| format!("{:02}-{:02}", date.month(), date.day()))
}

/// 今日底部条胶囊文案: 有隐藏课取「+N」, 否则「+0」(TodayWidget.configureTodayBar)。
pub fn today_capsule_label(result: &WindowResult) -> String {
    format!("+{}", result.hidden_ahead_courses)
}

/// 今日底部条: 高 28dp 贴卡底, 左内边距 10dp; 胶囊位图高 20dp、宽 max(30, 文本宽 + 16)dp,
/// 视图按 16dp 高等比缩放并在条内垂直居中(widget_today_nav_static.xml)。
const TODAY_BAR_H: f32 = 28.0;
const TODAY_BAR_PAD_LEFT: f32 = 10.0;
const NAV_CAPSULE_VIEW_H: f32 = 16.0;
const NAV_CAPSULE_BITMAP_H: f32 = 20.0;
const NAV_CAPSULE_MIN_W: f32 = 30.0;
const PILL_H: f32 = 18.0;

pub fn today_capsule_rect(card: egui::Rect, text_w: f32) -> egui::Rect {
    let scale = NAV_CAPSULE_VIEW_H / NAV_CAPSULE_BITMAP_H;
    let w = NAV_CAPSULE_MIN_W.max(text_w + 16.0) * scale;
    let bar_top = card.bottom() - TODAY_BAR_H;
    let top = bar_top + (TODAY_BAR_H - NAV_CAPSULE_VIEW_H) / 2.0;
    egui::Rect::from_min_size(
        egui::pos2(card.left() + TODAY_BAR_PAD_LEFT, top),
        egui::vec2(w, NAV_CAPSULE_VIEW_H),
    )
}

/// 两天形态每列「+N」药丸: 宽 min(文本宽 + 16, 列宽), 高 18dp, 贴 h - pad - 18,
/// 水平居中于列并夹在 [pad, w - pad - 宽](WidgetBitmapRenderers.kt:1463-1478)。
pub fn two_day_pill_rect(
    card: egui::Rect,
    pad: f32,
    col_center_x: f32,
    col_w: f32,
    text_w: f32,
) -> egui::Rect {
    let w = (text_w + 16.0).min(col_w);
    let max_left = (card.width() - pad - w).max(pad);
    let left = (col_center_x - w / 2.0).clamp(pad, max_left);
    let top = card.bottom() - pad - PILL_H;
    egui::Rect::from_min_size(egui::pos2(card.left() + left, top), egui::vec2(w, PILL_H))
}

/// 全圆角底 + 居中 11dp 粗体字的「+N」胶囊(与三角按钮同配色: surfaceVariant 底、onSurfaceVariant 字)。
fn paint_count_pill(painter: &Painter, rect: egui::Rect, text: &str, ink: &WidgetInk) {
    painter.rect_filled(rect, rect.height() / 2.0, ink.surface_variant);
    let galley = painter.layout_no_wrap(
        text.to_string(),
        egui::FontId::new(11.0, crate::theme::fonts::bold_family()),
        ink.on_surface_variant,
    );
    let pos = rect.center() - galley.size() / 2.0;
    painter.galley(pos, galley, ink.on_surface_variant);
}

/// 「+N」文本在 11dp 粗体下的宽度(药丸/胶囊宽度的输入)。
fn count_pill_text_w(painter: &Painter, text: &str) -> f32 {
    painter
        .layout_no_wrap(
            text.to_string(),
            egui::FontId::new(11.0, crate::theme::fonts::bold_family()),
            Color32::PLACEHOLDER,
        )
        .size()
        .x
}

/// 资源键解析(widgets 文案族): 与 strings.xml zh-rCN 逐字一致。
pub fn resolve_widget_string(key: &str) -> String {
    // P2-4: 委托文案单点(基线 zh 真源逐字), 本函数保留为 widgets 族入口。
    crate::render::strings::resolve_string(key)
}

/// 基线位居中文本(对位 Canvas.drawText(text, cx, baselineY, p)):
/// galley 首字 ascent 把 top-left 换算回基线, 与 wide_shell 同口径。
fn paint_widget_baseline_text(
    painter: &Painter,
    text: &str,
    center_x: f32,
    baseline_y: f32,
    size: f32,
    family: FontFamily,
    color: Color32,
) {
    let (galley, ascent) = widget_text_galley(painter, text, size, family, color);
    painter.galley(
        egui::pos2(center_x - galley.size().x / 2.0, baseline_y - ascent),
        galley,
        color,
    );
}

/// 单行不换行的 galley 与首字 ascent(基线换算用)。
fn widget_text_galley(
    painter: &Painter,
    text: &str,
    size: f32,
    family: FontFamily,
    color: Color32,
) -> (std::sync::Arc<egui::Galley>, f32) {
    let mut format = egui::TextFormat {
        font_id: egui::FontId::new(size, family),
        color,
        ..Default::default()
    };
    format.line_height = Some(size * 1.2);
    let mut job = egui::text::LayoutJob::single_section(text.to_string(), format);
    job.wrap.max_width = f32::INFINITY;
    let galley = painter.layout_job(job);
    let ascent = galley
        .rows
        .first()
        .and_then(|r| r.row.glyphs.first())
        .map(|g| g.pos.y)
        .unwrap_or(0.0);
    (galley, ascent)
}

/// legacy 节次表头的 dash 对齐三段时间(WeekGridWidgetProvider.kt:657-664): 开始时间右缘贴短横左缘,
/// 短横居中于 center_x, 结束时间从短横右缘起, 三段同一基线、同一常规字体。
fn paint_widget_dash_time_text(
    painter: &Painter,
    start: &str,
    end: &str,
    center_x: f32,
    baseline_y: f32,
    size: f32,
    color: Color32,
) {
    let (dash, dash_ascent) =
        widget_text_galley(painter, "-", size, FontFamily::Proportional, color);
    let (start_galley, start_ascent) =
        widget_text_galley(painter, start, size, FontFamily::Proportional, color);
    let (end_galley, end_ascent) =
        widget_text_galley(painter, end, size, FontFamily::Proportional, color);
    let dash_half = dash.size().x / 2.0;
    painter.galley(
        egui::pos2(
            center_x - dash_half - start_galley.size().x,
            baseline_y - start_ascent,
        ),
        start_galley,
        color,
    );
    painter.galley(
        egui::pos2(center_x - dash_half, baseline_y - dash_ascent),
        dash,
        color,
    );
    painter.galley(
        egui::pos2(center_x + dash_half, baseline_y - end_ascent),
        end_galley,
        color,
    );
}

/// 三行式节次表头卡(WeekGridWidgetProvider.kt:596-647 对应 three_line 分支): 固定时间列宽
/// time_w 内, 用自适应字号(LayoutModel.kt:172-211 adaptive_font_compute)与悬挂排布
/// (LayoutModel.kt:53-62 solve_placement)画「开始时间/节次标签/结束时间」三行, 卡底
/// surfaceContainerLow 圆角 8dp(:600-602), 卡宽贴合元素矩形、轨道内居中(:596-597)。
/// 行高取各自 galley 渲染高度(对位安卓 Paint.FontMetrics descent-ascent 的等效量, 本文件
/// 统一走 galley 几何, 不借 FontMetrics)。
#[allow(clippy::too_many_arguments)]
fn paint_widget_period_header_three_line(
    painter: &Painter,
    slot: &sleepy_core::time_table::TimeSlot,
    center_x: f32,
    row_y: f32,
    slot_h: f32,
    time_w: f32,
    header_style: &str,
    header_hanging: f32,
    header_show_x: bool,
    label_color: Color32,
    time_color: Color32,
    card_bg: Color32,
    dp: impl Fn(f32) -> f32,
) {
    use crate::render::measure::{PainterMeasurer, TextMeasurer};
    use crate::screens::schedule::header::{
        adaptive_font_compute, header_label_text, solve_placement, PeriodHeaderMetrics,
        BASE_LABEL_SP, BASE_TIME_SP, PERIOD_HEADER_CARD_PAD_DP,
    };
    let is_single_node = slot.node_start == slot.node_end;
    let show_x = header_show_x && is_single_node;
    let label = header_label_text(slot.node_start, slot.node_end, header_style, header_show_x);
    let time_m = PainterMeasurer::new(painter, FontFamily::Proportional);
    let label_m = PainterMeasurer::new(painter, crate::theme::fonts::bold_family());
    let card_pad = dp(PERIOD_HEADER_CARD_PAD_DP);
    let card_inner_w = (time_w - 2.0 * card_pad).max(1.0);
    let card_inner_h = (slot_h - 2.0 * card_pad).max(1.0);
    // 第一遍: 基础字号(11/12sp 对位, 本文件以 dp 为同一单位域直译)实测墨迹宽, 喂自适应算法
    // (WeekGridWidgetProvider.kt:619-630 baseTimeSize/baseLabelSize 同一流程)。
    let base_start_w = time_m.text_width(&slot.display_start, BASE_TIME_SP);
    let base_end_w = time_m.text_width(&slot.display_end, BASE_TIME_SP);
    let base_label_w = label_m.text_width(&label, BASE_LABEL_SP);
    let base_metrics = PeriodHeaderMetrics {
        start_width: base_start_w,
        end_width: base_end_w,
        label_width: base_label_w,
        show_x,
    };
    let adaptive = adaptive_font_compute(
        card_inner_w,
        card_inner_h,
        base_metrics.ink_width(header_hanging),
        base_metrics.time_max(),
        base_label_w,
    );
    // 第二遍: 按自适应字号二次实测, 得到绘制阶段真正使用的宽度/行高
    // (WeekGridWidgetProvider.kt:639-656 同一注释: 测量与绘制须用同一组字号)。
    let start_w = time_m.text_width(&slot.display_start, adaptive.time_size);
    let end_w = time_m.text_width(&slot.display_end, adaptive.time_size);
    let label_w = label_m.text_width(&label, adaptive.label_size);
    let metrics = PeriodHeaderMetrics {
        start_width: start_w,
        end_width: end_w,
        label_width: label_w,
        show_x,
    };
    let placement = solve_placement(&metrics, header_hanging);
    let card_w = (placement.content_width + 2.0 * card_pad).max(1.0);
    let card_h = slot_h.max(1.0);
    let card_left = center_x - card_w / 2.0;
    let card_rect =
        egui::Rect::from_min_size(egui::pos2(card_left, row_y), egui::vec2(card_w, card_h));
    painter.rect_filled(card_rect, dp(8.0), card_bg);
    let base_x = card_left + card_pad;
    let (start_galley, _) = widget_text_galley(
        painter,
        &slot.display_start,
        adaptive.time_size,
        FontFamily::Proportional,
        time_color,
    );
    let (label_galley, _) = widget_text_galley(
        painter,
        &label,
        adaptive.label_size,
        crate::theme::fonts::bold_family(),
        label_color,
    );
    let (end_galley, _) = widget_text_galley(
        painter,
        &slot.display_end,
        adaptive.time_size,
        FontFamily::Proportional,
        time_color,
    );
    let time_row_h = start_galley.size().y;
    let label_row_h = label_galley.size().y;
    let content_h = time_row_h + label_row_h + end_galley.size().y;
    let content_top = card_rect.top() + (card_h - content_h).max(0.0) / 2.0;
    painter.galley(
        egui::pos2(base_x + placement.time_base_left, content_top),
        start_galley,
        time_color,
    );
    painter.galley(
        egui::pos2(base_x + placement.label_left, content_top + time_row_h),
        label_galley,
        label_color,
    );
    painter.galley(
        egui::pos2(
            base_x + placement.time_base_left,
            content_top + time_row_h + label_row_h,
        ),
        end_galley,
        time_color,
    );
}

/// 今日、两天、周列表、周视图共用的整卡外壳(WidgetBitmapRenderers.kt:411-414、:1422-1425、
/// :922-925、:1246-1249): 先在调用方给的整幅可用矩形上画圆角 20dp 底, 再把内容放进按安卓
/// pad 内缩的子区。底与窗口同大, 不随内容收缩。
pub fn widget_card(ui: &mut egui::Ui, bg: Color32, pad: f32, add: impl FnOnce(&mut egui::Ui)) {
    let rect = ui.available_rect_before_wrap();
    ui.painter().rect_filled(rect, 20.0, bg);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(pad)), add);
    ui.advance_cursor_after_rect(rect);
}

/// 课块时间文字(drawCourse: displayMode): "time" 且有作息时取这门课的起止时间, 算不出或其余取值显示节次。
fn course_block_time_text(course: &Course, time_json: &str, display_mode: &str) -> String {
    if display_mode == "time" && !time_json.trim().is_empty() {
        if let Some(text) = sleepy_core::time_table::course_time_string(
            course.start_node,
            course.step,
            time_json,
            course.own_time,
            &course.start_time,
            &course.end_time,
        ) {
            return text;
        }
    }
    short_node_string(course)
}

/// 课块底色与文字色(drawCourse: 底 = 课程色, 字 = textColorOn(底, isDark, onSurface),
/// 灰日底与字统一 alpha 0x99)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CourseBlockInk {
    pub fill: Color32,
    pub text: Color32,
}

pub fn course_block_ink(
    bg_argb: u32,
    is_dark: bool,
    on_surface: Color32,
    is_grey: bool,
) -> CourseBlockInk {
    let alpha = if is_grey { 0x99 } else { 0xFF };
    let text = text_color_on_color(argb_with_alpha(bg_argb, 0xFF), is_dark, on_surface);
    CourseBlockInk {
        fill: argb_with_alpha(bg_argb, alpha),
        text: Color32::from_rgba_unmultiplied(text.r(), text.g(), text.b(), alpha),
    }
}

/// 统一底色仍经课程取色单点保留自定义色。colorless 分支不使用组序或 hue，
/// 因而只需当前行；关闭时保留宿主已按完整组序和持久 hue 算出的颜色。
fn widget_course_color(
    course: &Course,
    colorless: bool,
    is_dark: bool,
    neutral: u32,
    fallback: u32,
) -> u32 {
    if !colorless {
        return fallback;
    }
    crate::theme::course_color::pick_course_color_int_with_group_rows(
        course,
        std::slice::from_ref(course),
        is_dark,
        neutral,
        true,
        None,
        &mut crate::theme::course_color::CourseColorCache::new(),
    )
}

/// 灰日且节假日样式为删除线时, 课名与时间地点都画删除线(drawCourse 的 STRIKE_THRU_TEXT_FLAG)。
pub fn course_block_strikes(is_grey: bool, holiday_style: &str) -> bool {
    is_grey && holiday_style == "strikethrough"
}

/// 窗行课块的取色与灰日参数。
struct CourseBlockCtx<'a> {
    color_of: &'a dyn Fn(&Course) -> u32,
    is_grey: bool,
    strike: bool,
    /// 课块所属日的作息 JSON。
    time_json: &'a str,
    /// 显示方式偏好(KEY_DISPLAY_MODE): "time" 显示时间段, 其余显示节次。
    display_mode: &'a str,
}

/// 今日与两天课块的底色与文字色(drawCourse): 色标或极简档文字取小组件 onSurface, 其余按底色亮度自适应;
/// 底色不透明度 = (fillAlpha * greyAlpha + 127) / 255。
/// 安卓半透明时用 SRC 覆盖卡片底, egui 只能叠加, 半透明档的课块会比安卓略实。
fn window_block_ink(bg_argb: u32, ink: &WidgetInk, is_grey: bool) -> CourseBlockInk {
    let grey: i32 = if is_grey { 0x99 } else { 0xFF };
    let fill_alpha = match ink.course_fill_alpha {
        Some(alpha) if !ink.course_color_marker => (alpha * grey + 127) / 255,
        _ => grey,
    };
    let text = if ink.course_color_marker || ink.minimal {
        ink.on_surface
    } else {
        text_color_on_color(argb_with_alpha(bg_argb, 0xFF), ink.is_dark, ink.on_surface)
    };
    CourseBlockInk {
        fill: argb_with_alpha(bg_argb, fill_alpha.clamp(0, 255) as u8),
        text: Color32::from_rgba_unmultiplied(text.r(), text.g(), text.b(), grey as u8),
    }
}

/// 课块单行文字: 行高取字体自然高(安卓 descent - ascent 约为字号的 1.172 倍), 超宽截断。
fn window_block_text(
    painter: &Painter,
    text: String,
    size: f32,
    family: FontFamily,
    color: Color32,
    strike: bool,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut format = egui::TextFormat {
        font_id: egui::FontId::new(size, family),
        color,
        ..Default::default()
    };
    format.line_height = Some(size * 1.172);
    if strike {
        format.strikethrough = egui::Stroke::new(1.0, color);
    }
    let mut job = egui::text::LayoutJob::single_section(text, format);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width);
    painter.layout_job(job)
}

/// 窗行课块几何风格(TodayRowGeometry.kt 与 renderTwoDay 的行常量, 单位 dp)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowBlockStyle {
    /// 单个课块高。
    pub row_h: f32,
    /// 同栏堆叠课块间距。
    pub stack_gap: f32,
    /// 冲突行栏间距(栏间细线画在间距正中)。
    pub lane_gap: f32,
    /// 无冲突行课名字号。
    pub single_font: f32,
    /// 冲突行(分栏)课名字号。
    pub lane_font: f32,
    /// 无冲突行是否把行内全部课堆叠绘制(Today = 是, 双日 = 只画首课)。
    pub stack_single_lane: bool,
    /// 相邻两行的行间距。
    pub row_gap: f32,
}

/// Today 行: 30dp 块, 堆叠 3dp, 栏间 5dp, 单栏 13sp / 分栏 10sp。
pub const TODAY_ROW_STYLE: RowBlockStyle = RowBlockStyle {
    row_h: 30.0,
    stack_gap: 3.0,
    lane_gap: 5.0,
    single_font: 13.0,
    lane_font: font_size(TypeToken::SmallMeta),
    stack_single_lane: true,
    row_gap: 4.0,
};

/// 双日行: 36dp 块, 堆叠 3dp, 栏间 5dp, 单栏 10sp / 分栏 9sp, 单栏行只画首课。
pub const TWO_DAY_ROW_STYLE: RowBlockStyle = RowBlockStyle {
    row_h: 36.0,
    stack_gap: 3.0,
    lane_gap: 5.0,
    single_font: font_size(TypeToken::SmallMeta),
    lane_font: font_size(TypeToken::Micro),
    stack_single_lane: false,
    row_gap: 6.0,
};

/// 行内一个课块: `course_index` 指向 `WeekLaneRow.courses`, `rect` 以行左上角为原点。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowBlock {
    pub course_index: usize,
    pub rect: egui::Rect,
    pub font: f32,
}

/// 一行的课块排布: 课块、栏间细线(同样以行左上角为原点)与行总高。
#[derive(Debug, Clone, PartialEq)]
pub struct RowLayout {
    pub blocks: Vec<RowBlock>,
    pub separators: Vec<egui::Rect>,
    pub height: f32,
}

/// 课块内边距(WidgetBitmapRenderers.drawCourse 的 pad = 3dp)。
pub const BLOCK_PAD_DP: f32 = 3.0;
/// 课块圆角半径(drawRoundRect 8dp)。
pub const BLOCK_RADIUS_DP: f32 = 8.0;
/// 课名与 meta 行、meta 行之间的行距(lineGap = 2dp)。
pub const BLOCK_LINE_GAP_DP: f32 = 2.0;

/// 课块内文字垂直居中: 返回课名顶与各 meta 行顶(相对课块顶, dp)。
/// 对齐 drawCourse: totalH = nameH + (有 meta ? lineGap + metaBlockH : 0),
/// blockTop = (h - totalH) / 2, metaBlockH = (n - 1) * (metaH + lineGap) + metaH。
pub fn block_text_tops(
    block_h: f32,
    name_h: f32,
    meta_h: f32,
    meta_lines: usize,
) -> (f32, Vec<f32>) {
    let meta_block_h = if meta_lines > 0 {
        (meta_lines as f32 - 1.0) * (meta_h + BLOCK_LINE_GAP_DP) + meta_h
    } else {
        0.0
    };
    let total_h = name_h
        + if meta_lines > 0 {
            BLOCK_LINE_GAP_DP + meta_block_h
        } else {
            0.0
        };
    let name_top = (block_h - total_h) / 2.0;
    let first_meta = name_top + name_h + BLOCK_LINE_GAP_DP;
    let metas = (0..meta_lines)
        .map(|i| first_meta + i as f32 * (meta_h + BLOCK_LINE_GAP_DP))
        .collect();
    (name_top, metas)
}

/// 单行课块排布: 无冲突行整宽(Today 堆叠全部课, 双日只画首课);
/// 冲突行按栏等分(减栏间距), 同栏自上而下堆叠, 栏间画 1dp 细线, 行高取最高栏堆叠高
/// (WidgetBitmapRenderers.renderTodayRegular / renderTwoDay 与 TodayRowGeometry.rowHeightDp 同公式)。
pub fn layout_row_blocks(
    row: &crate::widgets::lanes::WeekLaneRow,
    width: f32,
    style: RowBlockStyle,
) -> RowLayout {
    let stack_h = |n: usize| {
        let n = n.max(1) as f32;
        n * style.row_h + (n - 1.0) * style.stack_gap
    };
    let lane_count = row.lane_count.max(1) as usize;
    if lane_count == 1 {
        let shown = if style.stack_single_lane {
            row.courses.len()
        } else {
            row.courses.len().min(1)
        };
        let blocks = (0..shown)
            .map(|i| {
                let top = i as f32 * (style.row_h + style.stack_gap);
                RowBlock {
                    course_index: i,
                    rect: egui::Rect::from_min_size(
                        egui::pos2(0.0, top),
                        egui::vec2(width, style.row_h),
                    ),
                    font: style.single_font,
                }
            })
            .collect();
        let height = if style.stack_single_lane {
            stack_h(row.courses.len())
        } else {
            style.row_h
        };
        return RowLayout {
            blocks,
            separators: Vec::new(),
            height,
        };
    }
    let lane_of = |i: usize| row.lane_of.get(&row.courses[i].id).copied();
    let max_stack = (0..lane_count)
        .map(|li| {
            (0..row.courses.len())
                .filter(|&i| lane_of(i) == Some(li as i32))
                .count()
        })
        .max()
        .unwrap_or(0);
    let height = stack_h(max_stack);
    let lane_w = (width - style.lane_gap * (lane_count as f32 - 1.0)) / lane_count as f32;
    let mut blocks = Vec::new();
    let mut separators = Vec::new();
    for li in 0..lane_count {
        let lane_x = li as f32 * (lane_w + style.lane_gap);
        if li > 0 {
            let sep_x = lane_x - style.lane_gap / 2.0;
            separators.push(egui::Rect::from_min_max(
                egui::pos2(sep_x - 0.5, 0.0),
                egui::pos2(sep_x + 0.5, height),
            ));
        }
        for (stack, i) in (0..row.courses.len())
            .filter(|&i| lane_of(i) == Some(li as i32))
            .enumerate()
        {
            blocks.push(RowBlock {
                course_index: i,
                rect: egui::Rect::from_min_size(
                    egui::pos2(lane_x, stack as f32 * (style.row_h + style.stack_gap)),
                    egui::vec2(lane_w, style.row_h),
                ),
                font: style.lane_font,
            });
        }
    }
    RowLayout {
        blocks,
        separators,
        height,
    }
}

/// 固定窗行体: 按 `layout_row_blocks` 的课块矩形逐块绘制(单栏整宽/堆叠, 冲突行分栏 + 栏间细线),
/// 块内文字按 `block_text_tops` 垂直居中, 对齐 WidgetBitmapRenderers.drawCourse。
/// 相邻两行之间留 style.row_gap; 窗口切分给的行高不含行间距, 比排布高多出的部分补成空白。
fn paint_window_rows(
    ui: &mut egui::Ui,
    ink: &WidgetInk,
    result: &WindowResult,
    max_width: f32,
    use_alias: bool,
    block: &CourseBlockCtx,
    style: RowBlockStyle,
) {
    // 栏间细线: 小组件 onSurface, 极简档 0x26, 其余 0x4D。
    let [sr, sg, sb, _] = ink.on_surface.to_array();
    let sep_alpha = if ink.minimal { 0x26 } else { 0x4D };
    let sep_color = Color32::from_rgba_unmultiplied(sr, sg, sb, sep_alpha);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (index, entry) in result.visible.iter().enumerate() {
            if index > 0 {
                ui.add_space(style.row_gap);
            }
            let layout = layout_row_blocks(&entry.row, max_width, style);
            let (row_rect, _) =
                ui.allocate_exact_size(egui::vec2(max_width, layout.height), egui::Sense::hover());
            let painter = ui.painter().clone();
            let origin = row_rect.min.to_vec2();
            for sep in &layout.separators {
                painter.rect_filled(sep.translate(origin), 0.0, sep_color);
            }
            for rb in &layout.blocks {
                let Some(course) = entry.row.courses.get(rb.course_index) else {
                    continue;
                };
                let time = course_block_time_text(course, block.time_json, block.display_mode);
                let rect = rb.rect.translate(origin);
                let colors = window_block_ink((block.color_of)(course), ink, block.is_grey);
                let pad = if ink.course_color_marker {
                    // 色标: 宽 3、高不超过 20 的圆角竖条, 垂直居中(drawCourse :163-169)。
                    let marker_h = (rect.height() * 0.65).min(20.0);
                    let marker = egui::Rect::from_min_size(
                        egui::pos2(rect.left(), rect.center().y - marker_h / 2.0),
                        egui::vec2(3.0, marker_h),
                    );
                    painter.rect_filled(marker, 1.0, colors.fill);
                    8.0
                } else {
                    if colors.fill.a() > 0 {
                        painter.rect_filled(rect, BLOCK_RADIUS_DP, colors.fill);
                    }
                    BLOCK_PAD_DP
                };
                let inner_w = (rect.width() - pad * 2.0).max(1.0);
                let name = window_block_text(
                    &painter,
                    display_name(course, use_alias),
                    rb.font,
                    crate::theme::fonts::bold_family(),
                    colors.text,
                    block.strike,
                    inner_w,
                );
                // meta 字号 = 课名字号 - 2sp(drawCourse: metaSize = fontSizeSp - 2), 按实际字号量宽。
                let meta_size = (rb.font - 2.0).max(1.0);
                let measure = |text: &str| -> f32 {
                    painter
                        .layout_no_wrap(
                            text.to_owned(),
                            egui::FontId::new(meta_size, FontFamily::Proportional),
                            colors.text,
                        )
                        .size()
                        .x
                };
                let metas: Vec<_> = course_meta_lines(measure, inner_w, &time, &course.room)
                    .into_iter()
                    .map(|line| {
                        window_block_text(
                            &painter,
                            line,
                            meta_size,
                            FontFamily::Proportional,
                            colors.text,
                            block.strike,
                            inner_w,
                        )
                    })
                    .collect();
                let meta_h = metas.first().map(|g| g.size().y).unwrap_or(0.0);
                let (name_top, meta_tops) =
                    block_text_tops(rect.height(), name.size().y, meta_h, metas.len());
                painter.galley(
                    egui::pos2(rect.left() + pad, rect.top() + name_top),
                    name,
                    colors.text,
                );
                for (galley, top) in metas.into_iter().zip(meta_tops) {
                    painter.galley(
                        egui::pos2(rect.left() + pad, rect.top() + top),
                        galley,
                        colors.text,
                    );
                }
            }
            let gap = entry.height_dp - layout.height;
            if gap > 0.0 {
                ui.add_space(gap);
            }
        }
    });
}

/// 今日族帧动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TodayPaintAction {
    BackToToday,
}

/// 今日表头标题: 15 加粗, 右侧有文字时让出其宽度, 放不下按省略号截断。
fn today_header_title_galley(
    ui: &egui::Ui,
    title: &str,
    right_width: f32,
    color: Color32,
) -> std::sync::Arc<egui::Galley> {
    let available_width = (ui.available_width() - 4.0 - right_width).max(40.0);
    let format = egui::TextFormat {
        font_id: egui::FontId::new(15.0, crate::theme::fonts::bold_family()),
        color,
        ..Default::default()
    };
    let mut job = egui::text::LayoutJob::single_section(title.to_owned(), format);
    job.wrap = egui::text::TextWrapping::truncate_at_width(available_width);
    ui.painter().layout_job(job)
}

/// 今日表头(WidgetBitmapRenderers.kt:425-462): 固定占 HEADER_ADVANCE_DP 高, 标题与右侧文字同一基线,
/// 右侧文字贴右缘。返回「回到今天」是否被点击。
fn paint_today_header(ui: &mut egui::Ui, parts: &TodayHeaderParts, ink: &WidgetInk) -> bool {
    let right = parts.right_text.as_deref().map(|text| {
        let (size, family, color) = if parts.right_is_action {
            (11.0, crate::theme::fonts::bold_family(), ink.primary)
        } else {
            (12.0, FontFamily::Proportional, ink.on_surface_variant)
        };
        let (galley, ascent) = widget_text_galley(ui.painter(), text, size, family, color);
        (text, galley, ascent, color)
    });
    let right_width = right
        .as_ref()
        .map_or(0.0, |(_, galley, _, _)| galley.size().x);
    let title = today_header_title_galley(ui, &parts.title, right_width, ink.primary);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), HEADER_ADVANCE_DP),
        egui::Sense::hover(),
    );
    let baseline = rect.top() + 13.0;
    let title_ascent = title
        .rows
        .first()
        .and_then(|r| r.row.glyphs.first())
        .map_or(0.0, |g| g.pos.y);
    ui.painter().galley(
        egui::pos2(rect.left(), baseline - title_ascent),
        title,
        ink.primary,
    );
    let Some((text, galley, ascent, color)) = right else {
        return false;
    };
    let right_rect = egui::Rect::from_min_size(
        egui::pos2(rect.right() - galley.size().x, baseline - ascent),
        galley.size(),
    );
    ui.painter().galley(right_rect.min, galley, color);
    if !parts.right_is_action {
        return false;
    }
    let response = ui.interact(
        right_rect,
        ui.scope_id().with("today_back_to_today"),
        egui::Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    response.clicked()
}

/// 小组件状态文字(WidgetBitmapRenderers.kt:464-500): 首行基线 = 顶边 + 字号, 次行起点再下移 22。
fn paint_widget_status(
    ui: &mut egui::Ui,
    ink: &WidgetInk,
    title_key: &str,
    title_size: f32,
    title_bold: bool,
    hint: Option<(&str, f32)>,
) {
    let height = if hint.is_some() { 36.0 } else { 20.0 };
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let family = if title_bold {
        crate::theme::fonts::bold_family()
    } else {
        FontFamily::Proportional
    };
    paint_widget_baseline_text_left(
        ui.painter(),
        &resolve_widget_string(title_key),
        rect.left(),
        rect.top() + title_size,
        title_size,
        family,
        ink.on_surface,
    );
    if let Some((key, size)) = hint {
        paint_widget_baseline_text_left(
            ui.painter(),
            &resolve_widget_string(key),
            rect.left(),
            rect.top() + 22.0 + size,
            size,
            FontFamily::Proportional,
            ink.on_surface_variant,
        );
    }
}

/// 今日状态分支: 无课表 → 学期外 → 当天无课。画了状态返回 true, 课程行不再画。
fn paint_today_status(ui: &mut egui::Ui, ink: &WidgetInk, data: &WidgetData) -> bool {
    use crate::widgets::models::SemesterStatus;
    if !data.has_table {
        paint_widget_status(ui, ink, "widget_create_schedule", 15.0, false, None);
    } else if data.semester_status != SemesterStatus::InRange {
        let key = if data.semester_status == SemesterStatus::BeforeStart {
            "semester_not_started"
        } else {
            "semester_ended"
        };
        let hint = Some(("today_semester_out_hint", 11.0));
        paint_widget_status(ui, ink, key, 15.0, true, hint);
    } else if data.courses.is_empty() {
        let hint = Some(("today_rest", 12.0));
        paint_widget_status(ui, ink, "today_no_course", 16.0, true, hint);
    } else {
        return false;
    }
    true
}

/// Today 族绘制(Today/TodaySmall/TodayWide 共用):
/// 表头 → 固定窗行 → 胶囊/状态页脚。窗口切分与内容高走 geometry 单点。整幅底与表头、右槽、页脚文字取
/// WidgetInk(小组件自身配色); scheme 只供窗行块内的块底与块内文字。
#[allow(clippy::too_many_arguments)]
pub fn show_today_widget(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    prefs: &dyn sleepy_core::prefs::store::PrefsStore,
    data: &WidgetData,
    family: WidgetFamily,
    height_dp: f32,
    now_min: Option<i32>,
    show_date: bool,
    show_back_to_today: bool,
    header_space: bool,
    policy: WidgetScrollPolicy,
    use_alias: bool,
    measure: &dyn Fn(&str) -> f32,
    color_of: &dyn Fn(&Course) -> u32,
) -> Option<TodayPaintAction> {
    let _ = scheme;
    let _ = measure;
    let day_name = current_day_name(data.date.weekday().number_from_monday() as i32);
    let parts = today_header_parts(
        data,
        &day_name,
        show_date,
        resolve_widget_string,
        show_back_to_today,
        data.week_display_status,
    );
    let all = shows_all_courses(family, policy);
    let window = if all {
        compute_today_window(data, FULL_WINDOW_H, None)
    } else {
        compute_today_window(data, height_dp, now_min)
    };
    let content_h = today_content_height_dp(data, header_space);
    let mode = form_body_mode(
        family,
        policy,
        content_h,
        height_dp,
        !all && window_fits(&window),
    );
    let mut action = None;
    let ink = WidgetInk::new(
        prefs,
        &data.theme_key,
        data.is_dark,
        data.appearance.as_ref(),
    );
    let colorless = prefs.get_bool(KEY_WIDGET_COLORLESS, false);
    let color_of = |course: &Course| {
        widget_course_color(
            course,
            colorless,
            data.is_dark,
            ink.secondary_container,
            color_of(course),
        )
    };
    let display_mode = prefs.get_string(KEY_DISPLAY_MODE, "time");
    let block = CourseBlockCtx {
        color_of: &color_of,
        is_grey: data.is_grey,
        strike: course_block_strikes(data.is_grey, &prefs.get_string(KEY_HOLIDAY_STYLE, "grey")),
        time_json: &data.time_json,
        display_mode: &display_mode,
    };
    // 今日 pad 10dp(WidgetBitmapRenderers.kt:418)。
    let card_rect = ui.available_rect_before_wrap();
    widget_card(ui, ink.bg, 10.0, |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if paint_today_header(ui, &parts, &ink) {
                action = Some(TodayPaintAction::BackToToday);
            }
            if paint_today_status(ui, &ink, data) {
                return;
            }
            let width = ui.available_width();
            match mode {
                BodyMode::Clipped => {
                    paint_window_rows(ui, &ink, &window, width, use_alias, &block, TODAY_ROW_STYLE)
                }
                BodyMode::Scrolled => {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        paint_window_rows(
                            ui,
                            &ink,
                            &window,
                            ui.available_width(),
                            use_alias,
                            &block,
                            TODAY_ROW_STYLE,
                        )
                    });
                }
            }
        });
    });
    // 底部条胶囊恒画: 有隐藏课「+N」, 否则「+0」; 长状态行安卓已移除。开关关掉时不画(TodayWidget.kt:209)。滚动时安卓换成没有底部条的布局, 不画胶囊。
    let show_capsule = data
        .appearance
        .as_ref()
        .is_none_or(|a| a.show_remaining_course_capsule);
    if show_capsule && mode == BodyMode::Clipped {
        let capsule = today_capsule_label(&window);
        let capsule_w = count_pill_text_w(ui.painter(), &capsule);
        paint_count_pill(
            ui.painter(),
            today_capsule_rect(card_rect, capsule_w),
            &capsule,
            &ink,
        );
    }
    action
}

/// 两天卡片内边距与列距(WidgetBitmapRenderers.kt:1430、:1467)。
const TWO_DAY_PAD: f32 = 12.0;
const TWO_DAY_COL_GAP: f32 = 10.0;

/// 两天状态分支: 无课表 → 学期外。画了状态返回 true, 两栏不再画。
fn paint_two_day_status(ui: &mut egui::Ui, ink: &WidgetInk, data: &TwoDayData) -> bool {
    use crate::widgets::models::SemesterStatus;
    if !data.has_table || data.days.is_empty() {
        paint_widget_status(ui, ink, "widget_create_schedule", 15.0, false, None);
        return true;
    }
    if data.semester_status == SemesterStatus::InRange {
        return false;
    }
    let key = if data.semester_status == SemesterStatus::BeforeStart {
        "semester_not_started"
    } else {
        "semester_ended"
    };
    let hint = Some(("today_semester_out_hint", 11.0));
    paint_widget_status(ui, ink, key, 15.0, true, hint);
    true
}

/// 两天列标题: 占高 20, 标题 12 加粗, 日期 10 常规隔 6, 同一基线(顶边下 12)。
fn paint_two_day_header(
    ui: &mut egui::Ui,
    ink: &WidgetInk,
    day: &DayData,
    today: NaiveDate,
    show_date: bool,
) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 20.0), egui::Sense::hover());
    let painter = ui.painter();
    let title = two_day_column_title(day.date, day.day_of_week, today);
    let bold = crate::theme::fonts::bold_family();
    let (galley, _) = widget_text_galley(painter, &title, 12.0, bold.clone(), ink.primary);
    let baseline = rect.top() + 12.0;
    paint_widget_baseline_text_left(
        painter,
        &title,
        rect.left(),
        baseline,
        12.0,
        bold,
        ink.primary,
    );
    if let Some(date_text) = two_day_column_date(day.date, show_date) {
        paint_widget_baseline_text_left(
            painter,
            &date_text,
            rect.left() + galley.size().x + 6.0,
            baseline,
            10.0,
            FontFamily::Proportional,
            ink.on_surface_variant,
        );
    }
}

/// 列间竖线: 宽 1, 上下各留卡片内边距; 极简配色稍深(WidgetBitmapRenderers.kt 列间竖直分隔线)。
fn paint_two_day_divider(painter: &Painter, ink: &WidgetInk, card: egui::Rect, center_x: f32) {
    let [r, g, b, _] = ink.on_surface_variant.to_srgba_unmultiplied();
    let alpha = if ink.minimal { 0x26 } else { 0x20 };
    let rect = egui::Rect::from_min_max(
        egui::pos2(center_x - 0.5, card.top() + TWO_DAY_PAD),
        egui::pos2(center_x + 0.5, card.bottom() - TWO_DAY_PAD),
    );
    painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(r, g, b, alpha));
}

/// TwoDay 族绘制: 注入日期决定今日列 TIME_WINDOW, 明天列 HEAD。整幅底与列标题、页脚文字取
/// WidgetInk(小组件自身配色); scheme 只供窗行块内的块底与块内文字。
#[allow(clippy::too_many_arguments)]
pub fn show_two_day_widget(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    prefs: &dyn sleepy_core::prefs::store::PrefsStore,
    data: &TwoDayData,
    family: WidgetFamily,
    height_dp: f32,
    now_min: Option<i32>,
    today: NaiveDate,
    footer_h: f32,
    policy: WidgetScrollPolicy,
    use_alias: bool,
    measure: &dyn Fn(&str) -> f32,
    color_of: &dyn Fn(&Course) -> u32,
) {
    let holiday_style = prefs.get_string(KEY_HOLIDAY_STYLE, "grey");
    let show_date = prefs.get_bool(KEY_SHOW_DATE, true);
    let _ = scheme;
    let _ = measure;
    let display_mode = prefs.get_string(KEY_DISPLAY_MODE, "time");
    // 胶囊开关(TwoDayWidget.kt:50-54): 关掉时不画胶囊, 也不给它留高度。
    let show_capsule = data
        .appearance
        .as_ref()
        .is_none_or(|a| a.show_remaining_course_capsule);
    let footer_h = if show_capsule { footer_h } else { 0.0 };
    let all = shows_all_courses(family, policy);
    let windows = if all {
        compute_two_day_windows(data, FULL_WINDOW_H, None, 0.0, today)
    } else {
        compute_two_day_windows(data, height_dp, now_min, footer_h, today)
    };
    let content_h = two_day_content_height_dp(data);
    let fits = !all && windows.iter().all(window_fits);
    let mode = form_body_mode(family, policy, content_h, height_dp, fits);
    let ink = WidgetInk::new(
        prefs,
        &data.theme_key,
        data.is_dark,
        data.appearance.as_ref(),
    );
    // 两天 pad 12dp(WidgetBitmapRenderers.kt:1430)。
    let colorless = prefs.get_bool(KEY_WIDGET_COLORLESS, false);
    let color_of = |course: &Course| {
        widget_course_color(
            course,
            colorless,
            data.is_dark,
            ink.secondary_container,
            color_of(course),
        )
    };
    let card_rect = ui.available_rect_before_wrap();
    widget_card(ui, ink.bg, TWO_DAY_PAD, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if paint_two_day_status(ui, &ink, data) {
            return;
        }
        // 滚动展示全部课程时没有隐藏课, 安卓不画胶囊(TwoDayWidget.kt:158-180)。
        let draw_capsule = show_capsule
            && mode == BodyMode::Clipped
            && data.days.iter().any(|day| !day.courses.is_empty());
        let body = |ui: &mut egui::Ui| {
            let area = ui.available_rect_before_wrap();
            let count = data.days.len() as f32;
            let col_w = (area.width() - TWO_DAY_COL_GAP * (count - 1.0)) / count;
            let mut bottom = area.top();
            for (index, (day, result)) in data.days.iter().zip(windows.iter()).enumerate() {
                let left = area.left() + index as f32 * (col_w + TWO_DAY_COL_GAP);
                let col = egui::Rect::from_min_size(
                    egui::pos2(left, area.top()),
                    egui::vec2(col_w, area.height()),
                );
                let mut child = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(col)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                paint_two_day_header(&mut child, &ink, day, today, show_date);
                if day.courses.is_empty() {
                    let (rect, _) =
                        child.allocate_exact_size(egui::vec2(col_w, 16.0), egui::Sense::hover());
                    paint_widget_baseline_text_left(
                        child.painter(),
                        &resolve_widget_string("no_course"),
                        rect.left(),
                        rect.top() + 11.0,
                        11.0,
                        FontFamily::Proportional,
                        ink.on_surface_variant,
                    );
                } else {
                    let block = CourseBlockCtx {
                        color_of: &color_of,
                        is_grey: day.is_grey,
                        strike: course_block_strikes(day.is_grey, &holiday_style),
                        time_json: &day.time_json,
                        display_mode: &display_mode,
                    };
                    paint_window_rows(
                        &mut child,
                        &ink,
                        result,
                        col_w,
                        use_alias,
                        &block,
                        TWO_DAY_ROW_STYLE,
                    );
                }
                bottom = bottom.max(child.min_rect().bottom());
                if index + 1 < data.days.len() {
                    paint_two_day_divider(
                        ui.painter(),
                        &ink,
                        card_rect,
                        col.right() + TWO_DAY_COL_GAP / 2.0,
                    );
                }
                if draw_capsule {
                    // 每列独立「+N」药丸贴卡底, 不占列内文字流; 没有隐藏课时为「+0」。
                    let label = today_capsule_label(result);
                    let text_w = count_pill_text_w(ui.painter(), &label);
                    let rect = two_day_pill_rect(
                        card_rect,
                        TWO_DAY_PAD,
                        col.center().x - card_rect.left(),
                        col_w,
                        text_w,
                    );
                    paint_count_pill(ui.painter(), rect, &label, &ink);
                }
            }
            ui.advance_cursor_after_rect(egui::Rect::from_min_max(
                area.min,
                egui::pos2(area.right(), bottom),
            ));
        };
        match mode {
            BodyMode::Clipped => body(ui),
            BodyMode::Scrolled => {
                egui::ScrollArea::vertical().show(ui, body);
            }
        }
    });
}

/// WeekList 列内课程胶囊纵向步进(renderWeekListRegular: cy += courseRowH + courseGap,
/// WidgetBitmapRenderers.kt:1038): 第 i 门课的胶囊顶 y, 相对列内 cy0 起算, 与绘制内部循环同式。
pub fn week_list_course_tops(cy0: f32, n: usize, row_h: f32, gap: f32) -> Vec<f32> {
    (0..n).map(|i| cy0 + i as f32 * (row_h + gap)).collect()
}

/// WeekList 课程胶囊矩形(WidgetBitmapRenderers.kt:1013-1015): 列宽方向左右各收 `pad`,
/// 纵向 `[top, top+row_h)`。
pub fn week_list_pill_rect(col: egui::Rect, top: f32, pad: f32, row_h: f32) -> egui::Rect {
    egui::Rect::from_min_max(
        egui::pos2(col.left() + pad, top),
        egui::pos2(col.right() - pad, top + row_h),
    )
}

/// WeekList 课程文字可用宽(WidgetBitmapRenderers.kt:1029 `maxTextWidth = colW - coursePad*2 - 4dp`)。
pub fn week_list_pill_max_text_w(col_width: f32, pad: f32, text_inset: f32) -> f32 {
    (col_width - pad * 2.0 - text_inset).max(1.0)
}

/// WeekList 一帧(renderWeekListRegular, WidgetBitmapRenderers.kt:897-1054): 整幅底(20dp 圆角) →
/// 7 列卡(与 WeekView 共用 paint_week_family_columns: 今天列 primaryContainer、列标题、
/// 「N 门」chip) → 逐课彩色胶囊行(9sp, pad 3dp, 行高 16dp, 行距 3dp, 圆角 4dp, 底 = 课程色,
/// 灰日底与字统一 α153, 文字按 textColorOn 自适应、灰日删除线按 holiday_style, 逐字回退省略号) →
/// 列底「+N」。可见课与「+N」取 compute_week_list_windows 固定窗单点。
#[allow(clippy::too_many_arguments)]
fn paint_week_list_face(
    painter: &Painter,
    rect: egui::Rect,
    s: &crate::widgets::appearance::WidgetScheme,
    data: &WeekData,
    shown: &[DayData],
    windows: &[WindowResult],
    today: NaiveDate,
    use_alias: bool,
    colorless: bool,
    holiday_style: &str,
    color_of: &dyn Fn(&Course) -> u32,
) {
    use crate::widgets::scheme_host::argb_to_color32;
    let density = 1.0;
    let dp = |v: f32| v * density;
    painter.rect_filled(rect, dp(20.0), argb_to_color32(s.bg));
    let Some(columns) =
        paint_week_family_columns(painter, rect, s, data, shown, today, density, dp(6.0))
    else {
        return;
    };
    let measure9 = |t: &str| -> f32 {
        painter
            .layout_no_wrap(
                t.to_string(),
                egui::FontId::new(dp(font_size(TypeToken::Micro)), FontFamily::Proportional),
                Color32::WHITE,
            )
            .size()
            .x
    };
    let course_pad = dp(3.0);
    let row_h = dp(16.0);
    let course_gap = dp(3.0);
    for ((day, result), (col, cy0)) in shown.iter().zip(windows.iter()).zip(columns) {
        if day.courses.is_empty() {
            continue;
        }
        let max_text_w = week_list_pill_max_text_w(col.width(), course_pad, dp(4.0));
        let strike = course_block_strikes(day.is_grey, holiday_style);
        let courses: Vec<&Course> = result
            .visible
            .iter()
            .flat_map(|entry| entry.row.courses.iter())
            .collect();
        let tops = week_list_course_tops(cy0, courses.len(), row_h, course_gap);
        let mut cy = cy0;
        for (course, top) in courses.iter().zip(tops.iter().copied()) {
            let bg_argb = widget_course_color(
                course,
                colorless,
                data.is_dark,
                s.secondary_container,
                color_of(course),
            );
            let ink = course_block_ink(
                bg_argb,
                data.is_dark,
                argb_to_color32(s.on_surface),
                day.is_grey,
            );
            let pill = week_list_pill_rect(col, top, course_pad, row_h);
            painter.rect_filled(pill, dp(4.0), ink.fill);
            let name = display_name(course, use_alias);
            let text = ellipsize_by(measure9, &name, max_text_w);
            let mut f = text_format(TypeToken::Micro);
            f.color = ink.text;
            if strike {
                f.strikethrough = egui::Stroke::new(1.0, ink.text);
            }
            let galley = painter.layout_job(egui::text::LayoutJob::single_section(text, f));
            let text_top = pill.top() + (row_h - galley.size().y) / 2.0;
            painter.galley(
                egui::pos2(pill.left() + dp(2.0), text_top),
                galley,
                ink.text,
            );
            cy = top + row_h + course_gap;
        }
        if let Some(more) = footer_label(result) {
            paint_widget_baseline_text(
                painter,
                &more,
                col.center().x,
                cy + dp(11.0),
                dp(9.0),
                crate::theme::fonts::bold_family(),
                argb_to_color32(s.on_surface_variant),
            );
        }
    }
}

/// WeekList 族绘制: 按安卓 renderWeekListRegular 用 painter 直接画 7 列卡面(与 WeekView 共用列框
/// 与 chip), 可见课与「+N」走 compute_week_list_windows 固定窗单点。各槽配色取
/// widget_bitmap_scheme(安卓 weekScheme), 宿主传入的应用配色不参与, 参数只为与其余三种形态同签名
/// 而保留。灰日课程色不透明度与删除线按 KEY_HOLIDAY_STYLE 偏好; 课程色按 KEY_WIDGET_COLORLESS
/// 偏好决定是否取中性色; 课程色由 color_of 传入, 宿主已按完整组序与持久 hue 算好。
/// today 由调用方注入(WidgetBitmapRenderers.kt:869 LocalDate.now(AppClock) 同义, 零
/// chrono::Local::now, 生产入口传当前日期, 测试/截图夹具传固定日期, 行为不变)。
/// SMALL 变体 + 容器宽度 <150dp → 走紧凑档(renderWeekListCompact :863-872): 用
/// compact_shown_days(单一口径) 换日列、keepDateOrder=true 保真实日期序(规避周日窗口
/// 跨 dayOfWeek 边界重排), 复用本函数其余几何与绘制逐字节不变; REGULAR 或 SMALL 被拖
/// 大 ≥150dp(renderWeekList :881-891) 仍走星序全量排版。
#[allow(clippy::too_many_arguments)]
pub fn show_week_list_widget(
    ui: &mut egui::Ui,
    _scheme: &WakeUpColorScheme,
    prefs: &dyn sleepy_core::prefs::store::PrefsStore,
    data: &WeekData,
    family: WidgetFamily,
    height_dp: f32,
    status_h: f32,
    policy: WidgetScrollPolicy,
    use_alias: bool,
    today: NaiveDate,
    measure: &dyn Fn(&str) -> f32,
    color_of: &dyn Fn(&Course) -> u32,
) {
    let _ = measure;
    let rect = ui.available_rect_before_wrap();
    // renderWeekList(:881-891): SMALL + wDp<150 → compact(今天邻域 ≤3 列, 真实日期序);
    // REGULAR 或 SMALL 被拖大 ≥150dp → 仍走全量排版星序。
    let is_compact = matches!(family, WidgetFamily::WeekListSmall) && rect.width() < 150.0;
    let shown: Vec<DayData> = if is_compact {
        let today_dow = today.weekday().number_from_monday() as i32;
        compact_shown_days(data, &data.visible_days, today_dow)
    } else {
        let mut d = data
            .days
            .iter()
            .filter(|d| data.visible_days.is_empty() || data.visible_days.contains(&d.day_of_week))
            .cloned()
            .collect::<Vec<_>>();
        d.sort_by_key(|d| d.day_of_week);
        d
    };
    let all = shows_all_courses(family, policy);
    let window_h = if all { FULL_WINDOW_H } else { height_dp };
    let windows = compute_week_list_windows(&shown, window_h, status_h);
    // 紧凑档只画邻近几天, 内容高也只按这几天算。
    let content_days: Vec<i32> = if is_compact {
        shown.iter().map(|d| d.day_of_week).collect()
    } else {
        data.visible_days.clone()
    };
    let content_h = week_list_content_height_dp(data, &content_days);
    let fits = !all && windows.iter().all(window_fits);
    let mode = form_body_mode(family, policy, content_h, height_dp, fits);
    let s = widget_bitmap_scheme(
        prefs,
        &data.theme_key,
        data.is_dark,
        data.appearance.as_ref(),
    );
    let colorless = prefs.get_bool(KEY_WIDGET_COLORLESS, false);
    let holiday_style = prefs.get_string(KEY_HOLIDAY_STYLE, "grey");
    match mode {
        BodyMode::Clipped => {
            paint_week_list_face(
                ui.painter(),
                rect,
                &s,
                data,
                &shown,
                &windows,
                today,
                use_alias,
                colorless,
                &holiday_style,
                color_of,
            );
            ui.advance_cursor_after_rect(rect);
        }
        BodyMode::Scrolled => {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let size = egui::vec2(rect.width(), rect.height().max(content_h));
                let (face, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                paint_week_list_face(
                    ui.painter(),
                    face,
                    &s,
                    data,
                    &shown,
                    &windows,
                    today,
                    use_alias,
                    colorless,
                    &holiday_style,
                    color_of,
                );
            });
        }
    }
}

/// breakText 等价: 逐字累计到 max_w 为止的字符数。
fn break_chars(measure: &dyn Fn(&str) -> f32, text: &str, max_w: f32) -> usize {
    let mut acc = 0usize;
    for (i, ch) in text.char_indices() {
        if measure(&text[..i + ch.len_utf8()]) > max_w {
            return acc;
        }
        acc += 1;
    }
    acc
}

/// 周列表与周视图的列卡矩形(WidgetBitmapRenderers.kt:927-929、:940-942、:961-968 与 :1251-1253、
/// :1264-1266、:1285-1292): outerPad 6dp, colGap 4dp, colW = (innerW - colGap × (n - 1)) / n,
/// 第 i 列 x = outerPad + i × (colW + colGap), 列卡从列顶画到 outerPad + innerH; 列顶学期内为
/// outerPad, 学期外为 outerPad + 16dp(:944-956、:1268-1280)。列宽只随窗口宽与列数变化。
pub fn week_family_column_rects(
    rect: egui::Rect,
    n: usize,
    density: f32,
    out_of_range: bool,
) -> Vec<egui::Rect> {
    let outer_pad = 6.0 * density;
    let col_gap = 4.0 * density;
    let inner_w = rect.width() - outer_pad * 2.0;
    let inner_h = rect.height() - outer_pad * 2.0;
    let count = n.max(1) as f32;
    let col_w = (inner_w - col_gap * (count - 1.0)) / count;
    let col_top = rect.top() + outer_pad + if out_of_range { 16.0 * density } else { 0.0 };
    let col_bottom = rect.top() + outer_pad + inner_h;
    (0..n)
        .map(|i| {
            let x = rect.left() + outer_pad + i as f32 * (col_w + col_gap);
            egui::Rect::from_min_max(egui::pos2(x, col_top), egui::pos2(x + col_w, col_bottom))
        })
        .collect()
}

/// 周列表与周视图的列标题(WidgetBitmapRenderers.kt:82 dayLabels, 英文缩写, 下标为星期 1 到 7)。
const WEEK_FAMILY_DAY_LABELS: [&str; 8] = ["", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// 小组件配色槽位换成 Color32 并改透明度(对位安卓 applyAlpha 与 p.alpha)。
fn argb_with_alpha(argb: u32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        ((argb >> 16) & 0xFF) as u8,
        ((argb >> 8) & 0xFF) as u8,
        (argb & 0xFF) as u8,
        alpha,
    )
}

/// 左对齐基线文本(对位 Paint.Align.LEFT 的 drawText(text, x, baselineY))。
fn paint_widget_baseline_text_left(
    painter: &Painter,
    text: &str,
    left_x: f32,
    baseline_y: f32,
    size: f32,
    family: FontFamily,
    color: Color32,
) {
    let (galley, ascent) = widget_text_galley(painter, text, size, family, color);
    painter.galley(egui::pos2(left_x, baseline_y - ascent), galley, color);
}

/// 顶边对齐文本(对位 drawText(text, x, top - fm.ascent), 即行框顶在 top), 返回行高。
fn paint_widget_top_text(
    painter: &Painter,
    text: &str,
    left_x: f32,
    top: f32,
    size: f32,
    family: FontFamily,
    color: Color32,
) -> f32 {
    let (galley, _) = widget_text_galley(painter, text, size, family, color);
    let line_h = galley.size().y;
    painter.galley(egui::pos2(left_x, top), galley, color);
    line_h
}

/// 今日、两天、周列表、周视图的小组件配色 s(WidgetBitmapRenderers.kt:134-145, todayScheme 与
/// weekScheme 同式): 基底一律按小组件自身 theme_key 与 is_dark 决议(:59-77), 再经
/// resolve_today_scheme; 无外观时原样返回基底(:87-88)。整幅底取 s.bg, 画在整幅底上的文字与强调色
/// 取 s 的 on_surface、on_surface_variant、primary, 都不取宿主传入的应用配色。
fn widget_bitmap_scheme(
    prefs: &dyn sleepy_core::prefs::store::PrefsStore,
    theme_key: &str,
    is_dark: bool,
    appearance: Option<&crate::widgets::appearance::TodayWidgetAppearance>,
) -> crate::widgets::appearance::WidgetScheme {
    let base = crate::widgets::scheme_host::resolve_widget_color_scheme(prefs, theme_key, is_dark);
    crate::widgets::appearance::resolve_today_scheme(
        &crate::widgets::scheme_host::scheme_for_appearance(&base, is_dark),
        appearance,
    )
}

/// 小组件配色 s 里画在整幅底上的四个槽位(整幅底、主文字、次文字、强调色)转成 Color32。
/// 今日、两天、周列表的表头、状态与页脚文字都取这里, 与整幅底同源。
struct WidgetInk {
    bg: Color32,
    secondary_container: u32,
    on_surface: Color32,
    on_surface_variant: Color32,
    surface_variant: Color32,
    primary: Color32,
    minimal: bool,
    /// 小组件自身的深浅(自定义底色按亮度重判)。
    is_dark: bool,
    /// 课程只画左侧小色标, 不画底色。
    course_color_marker: bool,
    /// 课块底色不透明度; None 为不透明。
    course_fill_alpha: Option<i32>,
}

impl WidgetInk {
    fn new(
        prefs: &dyn sleepy_core::prefs::store::PrefsStore,
        theme_key: &str,
        is_dark: bool,
        appearance: Option<&crate::widgets::appearance::TodayWidgetAppearance>,
    ) -> Self {
        use crate::widgets::scheme_host::argb_to_color32;
        let s = widget_bitmap_scheme(prefs, theme_key, is_dark, appearance);
        Self {
            bg: argb_to_color32(s.bg),
            secondary_container: s.secondary_container,
            on_surface: argb_to_color32(s.on_surface),
            on_surface_variant: argb_to_color32(s.on_surface_variant),
            surface_variant: argb_to_color32(s.surface_variant),
            primary: argb_to_color32(s.primary),
            minimal: s.minimal,
            is_dark: s.is_dark,
            course_color_marker: s.course_color_marker,
            course_fill_alpha: s.course_fill_alpha,
        }
    }
}

/// 周列表与周视图共用的列框(WidgetBitmapRenderers.kt:931-997 与 :1255-1321 逐行相同, 只有胶囊之后的
/// 间距不同): 无课表或无显示日时画兜底文案并返回 None; 学期外先画顶部状态行; 逐列画满高列卡、
/// 英文星期标题与「N 门」胶囊。返回每列的列卡矩形与列内下一行的 cy。
#[allow(clippy::too_many_arguments)]
fn paint_week_family_columns(
    painter: &Painter,
    rect: egui::Rect,
    s: &crate::widgets::appearance::WidgetScheme,
    data: &WeekData,
    shown: &[DayData],
    today: NaiveDate,
    density: f32,
    chip_gap: f32,
) -> Option<Vec<(egui::Rect, f32)>> {
    use crate::widgets::models::SemesterStatus;
    use crate::widgets::scheme_host::argb_to_color32;
    let dp = |v: f32| v * density;
    let outer_pad = dp(6.0);
    if !data.has_table || shown.is_empty() {
        paint_widget_baseline_text_left(
            painter,
            &resolve_widget_string("widget_create_schedule"),
            rect.left() + outer_pad,
            rect.top() + outer_pad + dp(font_size(TypeToken::SectionHead)),
            dp(font_size(TypeToken::SectionHead)),
            FontFamily::Proportional,
            argb_to_color32(s.on_surface),
        );
        return None;
    }
    let out_of_range = data.semester_status != SemesterStatus::InRange;
    if out_of_range {
        let key = if data.semester_status == SemesterStatus::BeforeStart {
            "semester_not_started"
        } else {
            "semester_ended"
        };
        paint_widget_baseline_text(
            painter,
            &resolve_widget_string(key),
            rect.center().x,
            rect.top() + outer_pad + dp(font_size(TypeToken::SmallMeta)),
            dp(font_size(TypeToken::SmallMeta)),
            crate::theme::fonts::bold_family(),
            argb_to_color32(s.on_surface_variant),
        );
    }
    let cols = week_family_column_rects(rect, shown.len(), density, out_of_range);
    let mut out = Vec::with_capacity(shown.len());
    for (day, col) in shown.iter().zip(cols) {
        let is_today = day.is_today(today);
        let grey_alpha = if day.is_grey { 153 } else { 255 };
        let card_bg = if is_today {
            s.primary_container
        } else {
            s.surface_container
        };
        painter.rect_filled(col, dp(14.0), argb_to_color32(card_bg));
        let mut cy = col.top() + dp(12.0);
        let title_color = if is_today {
            s.on_primary_container
        } else {
            s.on_surface
        };
        paint_widget_baseline_text(
            painter,
            WEEK_FAMILY_DAY_LABELS
                .get(day.day_of_week as usize)
                .copied()
                .unwrap_or(""),
            col.center().x,
            cy,
            dp(12.0),
            crate::theme::fonts::bold_family(),
            argb_with_alpha(title_color, grey_alpha),
        );
        cy += dp(14.0);
        if !day.courses.is_empty() {
            let chip_text = format!("{} 门", day.courses.len());
            let chip_w = dp(chip_text.chars().count() as f32 * 6.0 + 12.0);
            let chip_h = dp(14.0);
            let chip = egui::Rect::from_min_size(
                egui::pos2(col.center().x - chip_w / 2.0, cy),
                egui::vec2(chip_w, chip_h),
            );
            // 胶囊圆角是 50 像素, 不乘 density(:989-990、:1313-1314)。
            painter.rect_filled(chip, 50.0, argb_with_alpha(s.surface_variant, grey_alpha));
            let chip_color = argb_with_alpha(s.on_surface_variant, grey_alpha);
            let (galley, _) = widget_text_galley(
                painter,
                &chip_text,
                dp(font_size(TypeToken::Micro)),
                crate::theme::fonts::bold_family(),
                chip_color,
            );
            painter.galley(
                egui::pos2(
                    col.center().x - galley.size().x / 2.0,
                    chip.top() + (chip_h - galley.size().y) / 2.0,
                ),
                galley,
                chip_color,
            );
            cy += chip_h + chip_gap;
        }
        out.push((col, cy));
    }
    Some(out)
}

/// 周视图课名字号: 安卓 WeekViewWidget.kt:72-79 估窗与 renderWeekViewRegular 画课名用同一支 9 号画笔。
const WEEK_VIEW_NAME_PT: f32 = font_size(TypeToken::Micro);

/// 周视图课名量宽, 估窗(show_week_view_widget)与绘制(paint_week_view_face)共用这一处。
fn week_view_name_width(painter: &Painter, text: &str) -> f32 {
    painter
        .layout_no_wrap(
            text.to_string(),
            egui::FontId::new(WEEK_VIEW_NAME_PT, FontFamily::Proportional),
            Color32::WHITE,
        )
        .size()
        .x
}

/// 周视图课名一行的行高, 与 paint_widget_top_text 画课名时返回的 galley 高同源。
fn week_view_name_line_h(painter: &Painter) -> f32 {
    widget_text_galley(
        painter,
        "课",
        WEEK_VIEW_NAME_PT,
        FontFamily::Proportional,
        Color32::WHITE,
    )
    .0
    .size()
    .y
}

/// 周视图一帧(renderWeekViewRegular, WidgetBitmapRenderers.kt:1220-1379): 整幅底 → 列框 →
/// 有课列的至多两行课名(9dp, textPad 4dp, 今天 onPrimaryContainer 透明度 0xD1, 否则
/// onSurfaceVariant)、课间分隔线、列底「+N」。可见课与「+N」取固定窗结果(对应 visibleByCol 与
/// footerByCol)。分隔线开关读 AppPrefs.isWidgetSeparator 同款偏好(WidgetBitmapRenderers.kt:1232、
/// WG9B-004), 由调用方(show_week_view_widget)传入。
#[allow(clippy::too_many_arguments)]
fn paint_week_view_face(
    painter: &Painter,
    rect: egui::Rect,
    s: &crate::widgets::appearance::WidgetScheme,
    data: &WeekData,
    shown: &[DayData],
    windows: &[WindowResult],
    today: NaiveDate,
    use_alias: bool,
    show_separator: bool,
) {
    use crate::widgets::scheme_host::argb_to_color32;
    let density = 1.0;
    let dp = |v: f32| v * density;
    painter.rect_filled(rect, dp(20.0), argb_to_color32(s.bg));
    let Some(columns) =
        paint_week_family_columns(painter, rect, s, data, shown, today, density, dp(4.0))
    else {
        return;
    };
    let text_pad = dp(4.0);
    let course_gap = dp(3.0);
    let measure9 = |t: &str| -> f32 { week_view_name_width(painter, t) };
    for ((day, result), (col, mut cy)) in shown.iter().zip(windows.iter()).zip(columns) {
        if day.courses.is_empty() {
            continue;
        }
        let is_today = day.is_today(today);
        let color = if is_today {
            argb_with_alpha(s.on_primary_container, 0xD1)
        } else {
            argb_to_color32(s.on_surface_variant)
        };
        let max_text_w = (col.width() - text_pad * 2.0).max(1.0);
        let courses: Vec<&Course> = result
            .visible
            .iter()
            .flat_map(|entry| entry.row.courses.iter())
            .collect();
        for (idx, course) in courses.iter().enumerate() {
            let lines = wrap_max_2_lines(
                &display_name(course, use_alias),
                |t, w| break_chars(&measure9, t, w),
                measure9,
                max_text_w,
            );
            for line in lines {
                cy += paint_widget_top_text(
                    painter,
                    &line,
                    col.left() + text_pad,
                    cy,
                    dp(WEEK_VIEW_NAME_PT),
                    FontFamily::Proportional,
                    color,
                );
            }
            if idx + 1 < courses.len() && show_separator {
                cy += course_gap / 2.0;
                painter.line_segment(
                    [
                        egui::pos2(col.left() + text_pad, cy),
                        egui::pos2(col.right() - text_pad, cy),
                    ],
                    egui::Stroke::new(dp(1.0), argb_with_alpha(s.on_surface_variant, 0x66)),
                );
                cy += course_gap / 2.0;
            } else {
                cy += course_gap;
            }
        }
        if let Some(more) = footer_label(result) {
            let more_color = argb_to_color32(s.on_surface_variant);
            let (galley, _) = widget_text_galley(
                painter,
                &more,
                dp(font_size(TypeToken::Micro)),
                crate::theme::fonts::bold_family(),
                more_color,
            );
            painter.galley(
                egui::pos2(col.center().x - galley.size().x / 2.0, cy),
                galley,
                more_color,
            );
        }
    }
}

/// WeekView 族绘制: 按安卓 renderWeekViewRegular 用 painter 直接画, 列宽与列卡高只随
/// 窗口与显示天数变化; 可见课与「+N」走 compute_week_view_windows 固定窗单点。各槽配色一律取
/// widget_bitmap_scheme(安卓 weekScheme, 按小组件自身 theme_key 决议), 宿主传入的应用配色不参与,
/// 参数只为与其余三种形态同签名而保留。
/// 估窗的行高、量宽与 statusH 在本函数内按安卓 WeekViewWidget.kt:67-88 求, 与 paint_week_view_face
/// 画课名同源, 不由调用方传入; 由调用方另传一套行高与量宽时, 估出的窗口会和画出来的对不上。
/// WeekView 族绘制: 按安卓 renderWeekView(:1183-1204) SMALL 变体 + 容器宽度 <150dp 走紧凑档
/// (renderWeekViewCompact :1186-1204), 用 compact_shown_days(单一口径, 与 WeekList 共用)换日列,
/// keepDateOrder=true 保真实日期序(规避周日窗口跨 dayOfWeek 边界重排); REGULAR 或 SMALL 被拖大
/// ≥150dp 仍走星序全量排版(renderWeekViewRegular 函数体逐字节不变, 只换 shown 的来源)。
#[allow(clippy::too_many_arguments)]
pub fn show_week_view_widget(
    ui: &mut egui::Ui,
    _scheme: &WakeUpColorScheme,
    prefs: &dyn sleepy_core::prefs::store::PrefsStore,
    data: &WeekData,
    family: WidgetFamily,
    today: NaiveDate,
    height_dp: f32,
    policy: WidgetScrollPolicy,
    use_alias: bool,
) {
    use crate::widgets::models::{SemesterStatus, WeekDisplayStatus};
    let rect = ui.available_rect_before_wrap();
    let is_compact = matches!(family, WidgetFamily::WeekViewSmall) && rect.width() < 150.0;
    let shown: Vec<DayData> = if is_compact {
        let today_dow = today.weekday().number_from_monday() as i32;
        compact_shown_days(data, &data.visible_days, today_dow)
    } else {
        let mut d = data
            .days
            .iter()
            .filter(|d| data.visible_days.is_empty() || data.visible_days.contains(&d.day_of_week))
            .cloned()
            .collect::<Vec<_>>();
        d.sort_by_key(|d| d.day_of_week);
        d
    };
    let col_w = week_family_column_rects(rect, shown.len(), 1.0, false)
        .first()
        .map_or(rect.width(), |c| c.width());
    // 安卓 WeekViewWidget.kt:67-88: 估窗用画课名的同一支 9 号画笔量宽、取行高;
    // 学期外或周显示不是 NORMAL 时 statusH 取 16, 否则取 0。
    let painter = ui.painter().clone();
    let measure9 = |t: &str| week_view_name_width(&painter, t);
    let line_h = week_view_name_line_h(&painter);
    let status_h = if data.semester_status != SemesterStatus::InRange
        || data.week_display_status != WeekDisplayStatus::Normal
    {
        16.0
    } else {
        0.0
    };
    let all = shows_all_courses(family, policy);
    let window_h = if all { FULL_WINDOW_H } else { height_dp };
    let course_h = |c: &Course| {
        wrap_max_2_lines(
            &display_name(c, use_alias),
            |t, w| break_chars(&measure9, t, w),
            measure9,
            (col_w - 8.0).max(1.0),
        )
        .len() as f32
            * line_h
            + 3.0
    };
    let windows = compute_week_view_windows(&shown, window_h, status_h, line_h, &course_h);
    let fits = !all && windows.iter().all(window_fits);
    // 内容高取最高一列(WidgetBitmapRenderers.kt:807-858): 外边距 6×2, 列头 12+14, 有课再加 14+4。
    let content_total = 12.0
        + shown
            .iter()
            .map(|day| {
                let courses: f32 = day.courses.iter().map(&course_h).sum();
                let gap = if day.courses.is_empty() { 0.0 } else { 18.0 };
                status_h + 26.0 + gap + courses
            })
            .fold(0.0, f32::max);
    let mode = form_body_mode(family, policy, content_total, height_dp, fits);
    let show_separator = prefs.get_bool(KEY_WIDGET_SEPARATOR, true);
    let s = widget_bitmap_scheme(
        prefs,
        &data.theme_key,
        data.is_dark,
        data.appearance.as_ref(),
    );
    match mode {
        BodyMode::Clipped => {
            paint_week_view_face(
                ui.painter(),
                rect,
                &s,
                data,
                &shown,
                &windows,
                today,
                use_alias,
                show_separator,
            );
            ui.advance_cursor_after_rect(rect);
        }
        BodyMode::Scrolled => {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let size = egui::vec2(rect.width(), rect.height().max(content_total));
                let (face, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                paint_week_view_face(
                    ui.painter(),
                    face,
                    &s,
                    data,
                    &shown,
                    &windows,
                    today,
                    use_alias,
                    show_separator,
                );
            });
        }
    }
}

/// 紧凑网格节次总数: 课程最大结束节(start_node + step - 1); 无课时取首日作息表的节次数;
/// 至少为 1。安卓 WeekGridWidgetProvider.kt:250-254。宿主分发与金像夹具都经它取值。
pub fn week_grid_max_node(data: &WeekData) -> i32 {
    data.days
        .iter()
        .flat_map(|d| d.courses.iter())
        .map(|c| c.start_node + c.step - 1)
        .max()
        .unwrap_or_else(|| {
            let time_json = data.days.first().map_or("", |d| d.time_json.as_str());
            sleepy_core::time_table::time_slots_for(time_json).len() as i32
        })
        .max(1)
}

/// 长休间隔行(显示行下标): 偏好关闭时为空。安卓 WeekGridWidgetProvider.kt:238、:254-268。
pub fn week_grid_break_rows(
    prefs: &dyn sleepy_core::prefs::store::PrefsStore,
    data: &WeekData,
    max_node: i32,
) -> std::collections::BTreeSet<i32> {
    use sleepy_core::prefs::keys::{DEFAULT_GRID_LONG_BREAK_SPACING, KEY_GRID_LONG_BREAK_SPACING};
    if !prefs.get_bool(KEY_GRID_LONG_BREAK_SPACING, DEFAULT_GRID_LONG_BREAK_SPACING) {
        return Default::default();
    }
    let time_json = data.days.first().map_or("", |d| d.time_json.as_str());
    let courses: Vec<Course> = data.days.iter().flat_map(|d| d.courses.clone()).collect();
    let node_ends: Vec<i32> = sleepy_core::time_table::time_slots_for(time_json)
        .iter()
        .take(max_node.max(0) as usize)
        .map(|slot| slot.node_end)
        .collect();
    let row_nodes: Vec<i32> = sleepy_core::time_table::parse_time_slot_rows(time_json)
        .iter()
        .map(|row| row.node)
        .collect();
    let detected: Vec<(usize, i64)> =
        crate::screens::schedule::grid::detect_meal_breaks(time_json, &courses)
            .iter()
            .map(|found| (found.after_row_index, found.minutes))
            .collect();
    crate::widgets::grid_card::meal_break_display_map(&node_ends, &detected, &row_nodes)
        .into_iter()
        .map(|(row, _)| row as i32)
        .collect()
}

/// WeekGrid 紧凑档绘制(WeekGrid/WeekGridSmall): 恒静止, 无滚动。
/// 列宽/表头公式 = WeekGridWidgetProvider.kt:277-295 逐行折算;
/// 槽位几何 = sleepy_glass week_grid_* 单点; 整卡 = render/grid_card_paint。
#[allow(clippy::too_many_arguments)]
pub fn show_week_grid_compact_widget(
    ui: &mut egui::Ui,
    data: &WeekData,
    today: NaiveDate,
    w_px: f32,
    h_px: f32,
    density: f32,
    font_scale: f32,
    max_node: i32,
    hide_time: bool,
    use_alias: bool,
    colorless: bool,
    holiday_style: &str,
    break_after_rows: &std::collections::BTreeSet<i32>,
    meal_break_count: i32,
    scheme: &WakeUpColorScheme,
    prefs: &dyn sleepy_core::prefs::store::PrefsStore,
    color_of: impl Fn(&Course) -> u32,
) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w_px, h_px), egui::Sense::hover());
    let painter = ui.painter().clone();
    paint_week_grid_compact(
        &painter,
        rect,
        data,
        today,
        density,
        font_scale,
        max_node,
        hide_time,
        use_alias,
        colorless,
        holiday_style,
        break_after_rows,
        meal_break_count,
        scheme,
        prefs,
        color_of,
    );
}

#[allow(clippy::too_many_arguments)]
fn paint_week_grid_compact(
    painter: &Painter,
    rect: egui::Rect,
    data: &WeekData,
    today: NaiveDate,
    density: f32,
    font_scale: f32,
    max_node: i32,
    hide_time: bool,
    use_alias: bool,
    colorless: bool,
    holiday_style: &str,
    break_after_rows: &std::collections::BTreeSet<i32>,
    meal_break_count: i32,
    scheme: &WakeUpColorScheme,
    prefs: &dyn sleepy_core::prefs::store::PrefsStore,
    color_of: impl Fn(&Course) -> u32,
) {
    // 义务 16: appearanceScheme 覆写决议(WeekGridWidgetProvider.kt:219-236),
    // 基底按小组件自身 theme_key 决议, bgToday 恒取 app scheme。
    let header_colors = crate::widgets::scheme_host::compact_header_colors(prefs, data, scheme);
    // 安卓 :241 / :673：全局统一底色与竖排标点均在绘制时读取。
    let colorless = prefs.get_bool(KEY_WIDGET_COLORLESS, colorless);
    let use_vert_forms = prefs.get_bool(KEY_VERT_PUNCT_REPLACE, false);
    let widget_scheme = crate::widgets::scheme_host::resolve_widget_color_scheme(
        prefs,
        &data.theme_key,
        data.is_dark,
    );
    let color_of = |course: &Course| {
        widget_course_color(
            course,
            colorless,
            data.is_dark,
            crate::theme::palette::to_argb(widget_scheme.secondary_container),
            color_of(course),
        )
    };
    let measure = EguiMeasure::new(painter, FontFamily::Proportional);
    let days = compact_shown_days(
        data,
        &data.visible_days,
        today.weekday().number_from_monday() as i32,
    );
    let day_count = days.len().clamp(1, 7) as f32;
    let dp = |v: f32| rounded_dp(v, density);
    let outer_pad = dp(6.0);
    let head_h = dp(56.0);
    let time_w = if hide_time { dp(36.0) } else { dp(40.0) };
    let gap_h = dp(1.5);
    let gap_w = dp(2.5);
    let body_w = rect.width() - outer_pad * 2.0;
    let (body_h, slot_h) = week_grid_body_geom_px(
        rect.height() as i32,
        density,
        max_node,
        meal_break_count.max(0),
        font_scale,
    );
    let total_gap_w = gap_w * (day_count + 1.0);
    let day_w = ((body_w - time_w - total_gap_w) / day_count).max(dp(20.0));
    // 正文顶 = 外边距 + 表头高(WeekGridWidgetProvider.kt:340-341 x = y = outerPad, :393 bodyTop)。
    let body_top = rect.top() + outer_pad + head_h;
    let band_px = meal_break_band_px(density, font_scale);
    let band_mode = week_grid_color_band(slot_h, density);

    // 修复轮 P2-1: 表头逐行对基线 WeekGridWidgetProvider.kt:364-390:
    // 每格先画 isToday?primaryContainer:surface 圆角 dp14(:371-373);
    // 天名 isToday?primary:onSurface, BOLD, 字号 headH*0.24 cap13 floor9,
    // 基线位 y+headH*0.4(:375-382); 第二行 dateStr ?: count>0?count:"—",
    // NORMAL, 字号 headH*0.18 cap10 floor7, 色 onSurfaceVariant,
    // 基线位 y+headH*0.72(:384-389)。isToday 按日期非星期(:367)。
    let head_size = (head_h * 0.24).min(dp(13.0)).max(dp(9.0));
    let sub_size = (head_h * 0.18).min(dp(10.0)).max(dp(7.0));
    let head_y = body_top - head_h;
    // 整幅容器底(:228、:305-308): 第一个图元, 等于窗口矩形, 圆角 18dp。
    // bgContainer = appearanceScheme?.bg ?: scheme.surfaceContainer; 有外观时与 bgSurface
    // 同为 appearanceScheme.bg, 所以直接复用表头决议出的 bg_surface。
    let bg_container = if data.appearance.is_some() {
        crate::widgets::scheme_host::argb_to_color32(header_colors.bg_surface)
    } else {
        scheme.surface_container
    };
    painter.rect_filled(rect, dp(18.0), bg_container);
    // 时间列角落格(:348-351): 左上角 (outerPad, outerPad), 宽 timeW、高 headH, 圆角 14dp,
    // 取 bgSurface, 画在七个表头格之前。
    painter.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(rect.left() + outer_pad, head_y),
            egui::vec2(time_w, head_h),
        ),
        dp(14.0),
        crate::widgets::scheme_host::argb_to_color32(header_colors.bg_surface),
    );
    for (idx, day) in days.iter().enumerate() {
        let col_x = rect.left() + outer_pad + time_w + gap_w + idx as f32 * (day_w + gap_w);
        let day_data = data.days.iter().find(|d| d.day_of_week == day.day_of_week);
        let is_today = day_data.map(|d| d.is_today(today)).unwrap_or(false);
        let count = day_data.map(|d| d.courses.len()).unwrap_or(0);
        painter.rect_filled(
            egui::Rect::from_min_size(egui::pos2(col_x, head_y), egui::vec2(day_w, head_h)),
            dp(14.0),
            if is_today {
                crate::widgets::scheme_host::argb_to_color32(header_colors.bg_today)
            } else {
                crate::widgets::scheme_host::argb_to_color32(header_colors.bg_surface)
            },
        );
        let cx = col_x + day_w / 2.0;
        paint_widget_baseline_text(
            painter,
            &current_day_name(day.day_of_week),
            cx,
            head_y + head_h * 0.4,
            head_size,
            crate::theme::fonts::bold_family(),
            if is_today {
                crate::widgets::scheme_host::argb_to_color32(header_colors.fg_primary)
            } else {
                crate::widgets::scheme_host::argb_to_color32(header_colors.fg_on_surface)
            },
        );
        let date_str = if data.show_date {
            day_data.map(|d| format!("{:02}-{:02}", d.date.month(), d.date.day()))
        } else {
            None
        };
        let sub = date_str.unwrap_or_else(|| {
            if count > 0 {
                count.to_string()
            } else {
                "—".to_string()
            }
        });
        paint_widget_baseline_text(
            painter,
            &sub,
            cx,
            head_y + head_h * 0.72,
            sub_size,
            FontFamily::Proportional,
            crate::widgets::scheme_host::argb_to_color32(header_colors.fg_on_surface_var),
        );
    }

    // 今天列底色(WeekGridWidgetProvider.kt:409-421): 直角矩形铺满正文高, bgToday 取 alpha 40。
    let body_h = body_h as f32;
    let column_x =
        |idx: usize| rect.left() + outer_pad + time_w + gap_w + idx as f32 * (day_w + gap_w);
    for (idx, day) in days.iter().enumerate() {
        let is_today = data
            .days
            .iter()
            .find(|d| d.day_of_week == day.day_of_week)
            .is_some_and(|d| d.is_today(today));
        if is_today {
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(column_x(idx), body_top),
                    egui::vec2(day_w, body_h),
                ),
                0.0,
                argb_with_alpha(header_colors.bg_today, 40),
            );
        }
    }
    // 网格分隔线(:422-452): 竖线贴每列左右缘并让开长休带, 横线画在行间隙中点, 长休带上下边各一条。
    if prefs.get_bool(
        sleepy_core::prefs::keys::KEY_GRID_SHOW_SEPARATORS,
        sleepy_core::prefs::keys::DEFAULT_GRID_SHOW_SEPARATORS,
    ) {
        use crate::screens::schedule::grid::{vertical_segments, Span};
        let stroke = egui::Stroke::new(
            dp(0.7),
            argb_with_alpha(crate::theme::palette::to_argb(scheme.surface_variant), 90),
        );
        let row_top = |row: i32| {
            week_grid_row_top_px(body_top, gap_h, slot_h, row, break_after_rows, band_px)
        };
        let bands: Vec<Span> = break_after_rows
            .iter()
            .filter(|row| (0..max_node - 1).contains(*row))
            .map(|row| Span {
                start: row_top(*row) + slot_h,
                end: row_top(*row + 1),
            })
            .collect();
        let body_bottom = body_top + body_h - gap_h;
        let segments = vertical_segments(body_top, body_bottom, &bands);
        for idx in 0..days.len() {
            for x in [column_x(idx), column_x(idx) + day_w] {
                for segment in &segments {
                    painter.line_segment(
                        [egui::pos2(x, segment.start), egui::pos2(x, segment.end)],
                        stroke,
                    );
                }
            }
        }
        let line_left = rect.left() + outer_pad + time_w;
        let line_right = line_left + day_count * (day_w + gap_w);
        let boundary_y = |boundary: i32| {
            if boundary <= 0 {
                body_top + gap_h / 2.0
            } else if boundary >= max_node {
                body_bottom + gap_h / 2.0
            } else if break_after_rows.contains(&(boundary - 1)) {
                row_top(boundary)
            } else {
                row_top(boundary) - gap_h / 2.0
            }
        };
        for y in (0..=max_node)
            .map(boundary_y)
            .chain(bands.iter().map(|band| band.start))
        {
            painter.line_segment(
                [egui::pos2(line_left, y), egui::pos2(line_right, y)],
                stroke,
            );
        }
    }

    // 时间列节次标签(WeekGridWidgetProvider.kt:538-542、:642-669): 逐节 1..=maxNode, 中线
    // x + timeW / 2, 行顶与课卡同用 week_grid_row_top_px, 行高 slotH(:400)。六项节次表头偏好
    // 现与安卓同源读取(AppPrefs.kt:941-996 归一, prefs/store.rs:1133-1204 对位);
    // widgetHeaderLayout=="three_line" 走三行卡(:596-647), 否则 legacy 两行(:648-669),
    // legacy 下再按 widgetHeaderTimeAlignment 选 dash(:650-658)或 center(:659-661)。
    let slots = sleepy_core::time_table::time_slots_for(
        data.days.first().map_or("", |d| d.time_json.as_str()),
    );
    let label_x = rect.left() + outer_pad + time_w / 2.0;
    let node_color = crate::widgets::scheme_host::argb_to_color32(header_colors.fg_on_surface);
    let time_color = crate::widgets::scheme_host::argb_to_color32(header_colors.fg_on_surface_var);
    let header_layout = crate::screens::schedule::header::normalize_header_layout(
        &prefs.get_string(KEY_PERIOD_HEADER_LAYOUT, "legacy"),
    );
    let header_style = prefs.get_string(KEY_PERIOD_HEADER_STYLE, "arabic");
    let header_hanging = crate::screens::schedule::header::clamp_hanging(
        prefs.get_float(KEY_PERIOD_HEADER_HANGING, 0.0),
    );
    let header_show_x = prefs.get_bool(KEY_PERIOD_HEADER_SHOW_X, false);
    let header_time_alignment = crate::screens::schedule::header::normalize_time_alignment(
        &prefs.get_string(KEY_PERIOD_HEADER_TIME_ALIGNMENT, "dash"),
    );
    for node in 1..=max_node {
        let row_y =
            week_grid_row_top_px(body_top, gap_h, slot_h, node - 1, break_after_rows, band_px);
        let Some(slot) = slots.get((node - 1) as usize) else {
            continue;
        };
        if header_layout == "three_line" {
            paint_widget_period_header_three_line(
                painter,
                slot,
                label_x,
                row_y,
                slot_h,
                time_w,
                &header_style,
                header_hanging,
                header_show_x,
                node_color,
                time_color,
                scheme.surface_container_low,
                dp,
            );
            continue;
        }
        let node_size = (slot_h * 0.40).min(dp(13.0)).max(dp(8.0));
        let cy = row_y + slot_h / 2.0 + node_size * 0.35;
        paint_widget_baseline_text(
            painter,
            &node.to_string(),
            label_x,
            cy,
            node_size,
            crate::theme::fonts::bold_family(),
            node_color,
        );
        if slot_h > dp(18.0) && !hide_time {
            let time_size = (slot_h * 0.20).min(dp(7.0)).max(dp(4.0));
            if header_time_alignment == "center" {
                paint_widget_baseline_text(
                    painter,
                    &slot.time_string(),
                    label_x,
                    cy + time_size * 1.6,
                    time_size,
                    FontFamily::Proportional,
                    time_color,
                );
            } else {
                paint_widget_dash_time_text(
                    painter,
                    &slot.display_start,
                    &slot.display_end,
                    label_x,
                    cy + time_size * 1.6,
                    time_size,
                    time_color,
                );
            }
        }
    }

    // 统一字号: 全表最小理想字号(:682-710), 输入卡清单走 grid_card 单点。
    let unified_pad = dp(4.0);
    let name_min = dp(11.0);
    let name_max = (head_h * 0.24).min(dp(13.0));
    let day_avail_w = day_avail_width(day_w, unified_pad, dp(8.0));
    let name_ceil = name_max.min(day_avail_w * 0.92);
    let all_courses: Vec<Course> = days.iter().flat_map(|d| d.courses.clone()).collect();
    let cards: Vec<CardBudget> = card_budgets(&all_courses, max_node, slot_h, gap_h, use_alias);
    let char_size = unified_char_size(
        &NameBudget {
            unified_pad,
            name_min,
            name_ceil,
        },
        &cards,
        use_vert_forms,
        &measure,
    );
    let env = CardBitmapEnv {
        unified_pad,
        name_min,
        char_size,
        colorless,
        use_alias,
        use_vert_forms,
        holiday_style,
        dp5: dp(5.0),
        dp8: dp(8.0),
    };
    let (radius, stroke_w) = card_frame_px(density);

    for (idx, day) in days.iter().enumerate() {
        let col_x = rect.left() + outer_pad + time_w + gap_w + idx as f32 * (day_w + gap_w);
        for lane in grid_day_lanes(&day.courses, Some(&day.time_json)) {
            let start_idx = card_start_index(lane.course.start_node);
            let step = draw_step(lane.course.step, start_idx, max_node);
            let top = week_grid_row_top_px(
                body_top,
                gap_h,
                slot_h,
                start_idx,
                break_after_rows,
                band_px,
            );
            let card_h = span_height_px(slot_h, gap_h, start_idx, step, max_node);
            let card = egui::Rect::from_min_size(
                egui::pos2(col_x + day_w * lane.lane_start_fraction, top),
                egui::vec2(day_w * lane.lane_width_fraction, card_h),
            );
            let base = color_of(&lane.course);
            if band_mode {
                // 降级阶梯末档: 色带无文字(:192-193)。
                let bar_h = card_h.min(slot_h * step.max(1) as f32);
                painter.rect_filled(
                    card.with_max_y(card.top() + bar_h),
                    color_band_radius(bar_h, dp(4.0)),
                    Color32::from_rgba_unmultiplied(
                        ((base >> 16) & 0xFF) as u8,
                        ((base >> 8) & 0xFF) as u8,
                        (base & 0xFF) as u8,
                        crate::widgets::grid_card::card_alpha(colorless, day.is_grey) as u8,
                    ),
                );
            } else {
                let plan = plan_card(card, &lane.course, day.is_grey, base, &env, &measure);
                paint_plan_card(painter, card, &plan, radius, stroke_w);
            }
        }
    }
}

/// WeekGrid 宽档(Vertical/Horizontal): 壳走 wide_shell 已锁面, 恒静止。
#[allow(clippy::too_many_arguments)]
pub fn show_week_grid_wide_widget(
    ui: &mut egui::Ui,
    data: &WeekData,
    now: NaiveDateTime,
    settings: WeekGridWideSettings,
    font_scale: f32,
    use_alias: bool,
    env: &WideShellEnv<'_>,
    empty_hint: &str,
    color_of: impl Fn(&Course) -> u32,
) {
    let size = ui.available_size();
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter().clone();
    let measure = EguiMeasure::new(&painter, FontFamily::Proportional);
    let layout_settings = WideLayoutSettings {
        density: env.density,
        font_scale,
        settings,
        use_alias,
    };
    let geometry = layout_with(
        data,
        &layout_settings,
        now,
        rect.width() as i32,
        rect.height() as i32,
        |text, size| measure.measure_text(text, size),
        |size| crate::render::wide_shell::measured_font_metrics(&painter, size),
    );
    let paints: Vec<WideCardPaint> = geometry
        .cards
        .iter()
        .map(|card| {
            let is_grey = data
                .days
                .iter()
                .find(|d| d.date == card.date)
                .map(|d| d.is_grey)
                .unwrap_or(false);
            WideCardPaint::new(
                color_of(&card.course),
                is_grey,
                env.colorless,
                env.holiday_style,
            )
        })
        .collect();
    paint_wide_shell(
        &painter,
        rect.min,
        rect.width(),
        rect.height(),
        &geometry,
        data,
        env,
        &paints,
        |date: NaiveDate| current_day_name(date.weekday().number_from_monday() as i32),
        |minute: Option<i32>| {
            minute
                .map(|m| format!("{:02}:{:02}", m / 60, m % 60))
                .unwrap_or_default()
        },
        |size| crate::render::wide_shell::measured_font_metrics(&painter, size),
        empty_hint,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn today_header_title_ellipsizes_only_when_width_is_limited() {
        let title = "本学期很长的课表名称与今日课程安排".repeat(3);
        for (header_width, expected_elided) in [(160.0, true), (1200.0, false)] {
            for right_width in [0.0, 44.0] {
                let ctx = egui::Context::default();
                crate::theme::fonts::install_fonts(&ctx);
                let mut title_galley = None;
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(header_width, 100.0),
                        )),
                        ..Default::default()
                    },
                    |ui| {
                        ui.horizontal(|ui| {
                            let galley =
                                today_header_title_galley(ui, &title, right_width, Color32::WHITE);
                            title_galley = Some(galley.clone());
                            ui.add(egui::Label::new(galley));
                        });
                    },
                );
                output.textures_delta.clear();
                let galley = title_galley.expect("应排出今日标题");
                assert_eq!(
                    galley.elided, expected_elided,
                    "标题只在宽度不足时省略: 宽度 {header_width}, 右侧宽度 {right_width}"
                );
                assert!(
                    galley.size().x <= galley.job.wrap.max_width,
                    "标题宽度不能超过可用宽度: {} > {}",
                    galley.size().x,
                    galley.job.wrap.max_width
                );
                let painted = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text) if text.galley.job.text == title => {
                            Some(&text.galley)
                        }
                        _ => None,
                    })
                    .expect("Label 应画出预排的标题 galley");
                assert_eq!(painted.elided, expected_elided, "Label 应保留预排省略结果");
                assert!(painted.size().x <= galley.job.wrap.max_width);
            }
        }
    }
}
