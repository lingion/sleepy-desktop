//! render-1 义务3: 竖排整卡编排(基线 b356e2349 WeekGridWidgetProvider.kt
//! :690-905)。本层只做消费与像素折算:
//! - 编号/跨行钳制(:695-696 预算期与 :724-726 绘制期顺序不同, 各自照搬);
//! - 预算输入卡高 = span_height_px(:697), room 判定预算期 isNotBlank 原文
//!   (:698) / 绘制期过滤后非空(:769/:773), 两期差异照搬;
//! - 配色 alpha 矩阵与文字色走 widgets/grid_card 已锁函数, 色值由
//!   theme/course_color 取色层供给(本层只收 base_color u32);
//! - 截断/堆叠走 glass-4 fit_vertical_name + layout_name;
//! - 教室角标字号档位(:887)与预留带钳制(:201-210), 截断走 room_label_text。
//!   禁重写任何决策/几何/文案逻辑; Paint.measureText 经 Measure trait 注入。

use egui::{Color32, FontFamily, FontId, Painter, Rect, Stroke};
use sleepy_glass::vertical::layout::{
    layout_name, week_grid_room_label_layout, NameLayout, CARD_CORNER_RADIUS_DP,
    CARD_STROKE_WIDTH_DP, NAME_TEXT_ALPHA_GREY, NAME_TEXT_ALPHA_NORMAL, ROOM_LABEL_ALPHA,
};

use crate::glass_host::vertical_paint::{paint_card, paint_upright, paint_vertical_name};

use crate::theme::course_color::kotlin_is_blank;
use crate::widgets::grid_card::{
    card_alpha, fit_vertical_name, room_label_text, room_reserve, span_height_px, text_color_on,
    CardBudget, Measure,
};
use crate::widgets::text::display_name;
use sleepy_core::model::Course;

/// 卡起点编号钳制(:695/:724): startNode-1 地板 0(边缘槽 0/-1 → 0)。
pub fn card_start_index(start_node: i32) -> i32 {
    (start_node - 1).max(0)
}

/// 预算期跨行钳制(:696): coerceIn(1, maxNode-startIdx).coerceAtLeast(1)。
/// min>max 时 Kotlin coerceIn 抛异常; 该态由调用方保证不进入
/// (startIdx 来自同一 maxNode 域), 此处 clamp 保持同 panic 语义。
pub fn budget_step(step: i32, start_idx: i32, max_node: i32) -> i32 {
    step.clamp(1, max_node - start_idx).max(1)
}

/// 绘制期跨行钳制(:725-726): coerceAtLeast(1).coerceAtMost(maxNode-startIdx)。
/// 顺序与预算期相反, 越界时允许返回非正余量(span_height_px 内 rows 地板)。
pub fn draw_step(step: i32, start_idx: i32, max_node: i32) -> i32 {
    step.max(1).min(max_node - start_idx)
}

/// 教室角标请求字号(:887): (charSize×0.62) cap dp(8) floor dp(5)。
pub fn room_requested_size(char_size: f32, dp8: f32, dp5: f32) -> f32 {
    (char_size * 0.62).min(dp8).max(dp5)
}

/// 课名文字 alpha(:761): 灰日 153, 正常 255。
pub fn name_text_alpha(is_grey: bool) -> i32 {
    if is_grey {
        NAME_TEXT_ALPHA_GREY as i32
    } else {
        NAME_TEXT_ALPHA_NORMAL as i32
    }
}

/// 灰日删除线(:762-764): isGrey 且 holidayStyle=="strikethrough"。
pub fn strike_thru(is_grey: bool, holiday_style: &str) -> bool {
    is_grey && holiday_style == "strikethrough"
}

/// 预算期卡清单(:692-708): 每课 (startIdx, step, cardH, hasRoom, name)。
/// 显示名与绘制期同源(issue#26), room 判定用原文 isNotBlank。
pub fn card_budgets(
    courses: &[Course],
    max_node: i32,
    slot_h: f32,
    gap_h: f32,
    use_alias: bool,
) -> Vec<CardBudget> {
    courses
        .iter()
        .map(|course| {
            let start_idx = card_start_index(course.start_node);
            let step = budget_step(course.step, start_idx, max_node);
            CardBudget {
                name: display_name(course, use_alias),
                card_height: span_height_px(slot_h, gap_h, start_idx, step, max_node),
                has_room: !kotlin_is_blank(&course.room),
            }
        })
        .collect()
}

/// 绘制期环境(全部已折算 px, 开关由宿主从 AppPrefs 快照读入)。
#[derive(Clone, Copy, Debug)]
pub struct CardBitmapEnv<'a> {
    /// unifiedPad = dp(4)(:682)。
    pub unified_pad: f32,
    /// nameMinDp = dp(11)(:683)。
    pub name_min: f32,
    /// 全表统一字号 unifiedCharSize(:710)。
    pub char_size: f32,
    /// 统一底色开关(:241)。
    pub colorless: bool,
    /// widget 别名开关(:675)。
    pub use_alias: bool,
    /// 方案B竖排标点开关(:673)。
    pub use_vert_forms: bool,
    /// 灰日样式(:762): "strikethrough" 触发删除线。
    pub holiday_style: &'a str,
    pub dp5: f32,
    pub dp8: f32,
}

/// 教室角标绘制参数(绝对基线口径, :888-903)。
#[derive(Clone, Debug, PartialEq)]
pub struct RoomLabelPlan {
    pub text: String,
    pub size: f32,
    pub baseline: f32,
    pub color: Color32,
}

/// 单卡绘制计划: 底/描边/课名块/角标全部落定, Painter 只管画。
#[derive(Clone, Debug, PartialEq)]
pub struct CardPlan {
    pub fill: Color32,
    pub stroke: Color32,
    pub name_color: Color32,
    pub strike: bool,
    pub name: NameLayout,
    pub room: Option<RoomLabelPlan>,
}

fn argb_with_alpha(color: u32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(
        ((color >> 16) & 0xFF) as u8,
        ((color >> 8) & 0xFF) as u8,
        (color & 0xFF) as u8,
        alpha,
    )
}

/// 单卡整卡编排(:722-905)。base_color 为 ARGB u32, 由
/// theme/course_color::pick_course_color_int_with_group_rows 供给。
pub fn plan_card(
    rect: Rect,
    course: &Course,
    is_grey: bool,
    base_color: u32,
    env: &CardBitmapEnv<'_>,
    measure: &dyn Measure,
) -> CardPlan {
    let fill = argb_with_alpha(base_color, card_alpha(env.colorless, is_grey) as u8);
    // :749-752 描边同底色 alpha 80。
    let stroke = argb_with_alpha(base_color, 80);
    let text_rgb = text_color_on(base_color);
    let name_color = argb_with_alpha(text_rgb, name_text_alpha(is_grey) as u8);
    let strike = strike_thru(is_grey, env.holiday_style);

    // :768-775 绘制期 room 判定 = 过滤换行/空格后非空(与预算期口径不同, 照搬)。
    let room_chars: String = course
        .room
        .chars()
        .filter(|c| *c != '\n' && *c != ' ')
        .collect();
    let has_room = !room_chars.is_empty();
    let avail_card_h = rect.height() - env.unified_pad * 2.0; // :772 不夹 0
    let room_reserve_h = room_reserve(env.name_min, avail_card_h, has_room);
    let name_avail_h = sleepy_glass::vertical::fit::name_avail_height(
        rect.height(),
        env.unified_pad,
        env.name_min,
        has_room,
        false,
    );

    let fit = fit_vertical_name(
        &display_name(course, env.use_alias),
        name_avail_h,
        env.char_size,
        env.use_vert_forms,
        measure,
    );
    let name = layout_name(
        &fit,
        rect.top(),
        avail_card_h,
        env.unified_pad,
        room_reserve_h,
        rect.center().x,
    );

    let room = if has_room {
        let requested = room_requested_size(env.char_size, env.dp8, env.dp5);
        let (size, baseline) =
            week_grid_room_label_layout(rect.bottom(), env.unified_pad, room_reserve_h, requested);
        let avail_room_w = rect.width() - env.unified_pad * 2.0;
        Some(RoomLabelPlan {
            text: room_label_text(&course.room, avail_room_w, size),
            size,
            baseline,
            color: argb_with_alpha(text_rgb, ROOM_LABEL_ALPHA),
        })
    } else {
        None
    };

    CardPlan {
        fill,
        stroke,
        name_color,
        strike,
        name,
        room,
    }
}

/// 整卡落 Painter(:745-905)。radius/stroke_width 由调用方按
/// card_frame_px(density) 供给(基线 dp(10f).toFloat() 不取整)。
/// 删除线线宽 = textSize/20(Android Paint 约定), 课名随 token 字号
/// 在 vertical_paint 内折算, 角标按自身字号折算。
pub fn paint_plan_card(
    painter: &Painter,
    rect: Rect,
    plan: &CardPlan,
    radius: f32,
    stroke_width: f32,
) {
    paint_card(painter, rect, radius, stroke_width, plan.fill, plan.stroke);
    paint_vertical_name(
        painter,
        &plan.name,
        rect.center().x,
        true,
        plan.name_color,
        plan.strike,
    );
    if let Some(room) = &plan.room {
        let room_strike = plan
            .strike
            .then(|| Stroke::new(room.size / 20.0, room.color));
        paint_upright(
            painter,
            &room.text,
            rect.center().x,
            room.baseline,
            FontId::new(room.size, FontFamily::Proportional), // :895 NORMAL 字重
            room.color,
            room_strike,
        );
    }
}

/// 整卡常量折算辅助(:745/:750): 圆角 dp(10).toFloat() 不取整,
/// 描边 dp(0.5).toFloat() 不取整(基线 toFloat 而非 dp 函数)。
pub fn card_frame_px(density: f32) -> (f32, f32) {
    (
        CARD_CORNER_RADIUS_DP * density,
        CARD_STROKE_WIDTH_DP * density,
    )
}
