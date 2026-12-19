//! WeekGridWidgetProvider 整卡编排纯逻辑(b356e2349)widgets 消费面。
//! 修复轮 W1/W2: 竖排课名域(行几何/色带/token 化/单位高/统一字号预算/
//! v22 贪心截断/卡片 alpha 常量)单一事实来源 = sleepy-glass glass-4
//! (`sleepy_glass::vertical`), 本模块只做 re-export 消费面, 不持第二份实现;
//! CJK 单位高的 UTF-16 码元口径与方案B '︙' 省略号随 glass-4 契约保证。
//! 本模块保留 widgets 自有、glass-4 无同名入口的逻辑:
//! 文字色判定(isDarkOn/textColor)、餐段显示行映射、教室角标截断。
//! Paint.measureText 经 glass `Measure` trait 注入; Canvas 绘制归 widgets-2。

pub use sleepy_glass::vertical::fit::{
    day_avail_width, fit_vertical_name, measure_unit_height, name_avail_height, name_budget,
    room_reserve, unified_char_size, CardBudget, DrawnToken, Measure, NameBudget, VerticalFit,
};
pub use sleepy_glass::vertical::layout::{
    meal_break_band_px, span_height_px, week_grid_body_geom_px, week_grid_color_band,
    week_grid_room_label_layout, week_grid_row_top_px, CARD_FILL_ALPHA_COLORLESS_GREY,
    CARD_FILL_ALPHA_COLORLESS_NORMAL, CARD_FILL_ALPHA_GREY, CARD_FILL_ALPHA_NORMAL,
};
pub use sleepy_glass::vertical::tokenize::{tokenize_name, NameToken, TokenType};

/// 卡片底色 alpha 矩阵(renderBitmap :475-477/:736-738), 消费 glass-4 常量:
/// colorless → grey?153:255; 否则 grey?120:200。
pub fn card_alpha(colorless: bool, is_grey: bool) -> i32 {
    let alpha = if colorless {
        if is_grey {
            CARD_FILL_ALPHA_COLORLESS_GREY
        } else {
            CARD_FILL_ALPHA_COLORLESS_NORMAL
        }
    } else if is_grey {
        CARD_FILL_ALPHA_GREY
    } else {
        CARD_FILL_ALPHA_NORMAL
    };
    alpha as i32
}

/// isDarkOn(:1029-1032): 加权亮度 < 0.55。
pub fn is_dark_on(color: u32) -> bool {
    let r = ((color >> 16) & 0xFF) as f64;
    let g = ((color >> 8) & 0xFF) as f64;
    let b = (color & 0xFF) as f64;
    (0.299 * r + 0.587 * g + 0.114 * b) / 255.0 < 0.55
}

/// textColor(renderBitmap :743): 暗底白字, 亮底 0xFF1D1B20。
pub fn text_color_on(base_color: u32) -> u32 {
    if is_dark_on(base_color) {
        0xFFFF_FFFF
    } else {
        0xFF1D_1B20
    }
}

/// 餐段检测行 → 显示行(renderBitmap :259-267): slots.indexOfLast { nodeEnd == leftNode };
/// displayIndex 必须落在 0 until slots.lastIndex(末行后的空隙不画带), 越界/未命中 → None。
/// displayed_node_ends = allSlots.take(maxNode) 的 nodeEnd 序列(可含合并槽重复值)。
pub fn meal_break_display_index(displayed_node_ends: &[i32], left_node: i32) -> Option<usize> {
    let index = displayed_node_ends.iter().rposition(|n| *n == left_node)?;
    if displayed_node_ends.is_empty() || index >= displayed_node_ends.len() - 1 {
        None
    } else {
        Some(index)
    }
}

/// mealBreakMinutes(:259-267): 检测结果(配置行数组下标 → 分钟)映射为
/// (显示行下标, 分钟); 配置行越界或显示行不可画则丢弃, 其余保序,
/// 同显示行重复时后者覆盖前者(Kotlin toMap 语义)。
pub fn meal_break_display_map(
    displayed_node_ends: &[i32],
    detected: &[(usize, i64)],
    configured_row_nodes: &[i32],
) -> Vec<(usize, i32)> {
    let mut out: Vec<(usize, i32)> = Vec::new();
    for (after_row_index, minutes) in detected {
        let Some(left_node) = configured_row_nodes.get(*after_row_index).copied() else {
            continue;
        };
        let Some(display_index) = meal_break_display_index(displayed_node_ends, left_node) else {
            continue;
        };
        if let Some(entry) = out.iter_mut().find(|(idx, _)| *idx == display_index) {
            entry.1 = *minutes as i32;
        } else {
            out.push((display_index, *minutes as i32));
        }
    }
    out
}

/// 教室角标截断(renderBitmap :860-866): 去换行/空格;
/// maxChars = floor(availRoomW/(roomSize*0.55)) 地板 2; 超长 take(max-1)+"…"。
pub fn room_label_text(room: &str, avail_room_w: f32, room_size: f32) -> String {
    let room_str: String = room.chars().filter(|c| *c != '\n' && *c != ' ').collect();
    let max_room_chars = ((avail_room_w / (room_size * 0.55)) as i32).max(2) as usize;
    if room_str.chars().count() > max_room_chars {
        let head: String = room_str.chars().take(max_room_chars - 1).collect();
        format!("{head}…")
    } else {
        room_str
    }
}
