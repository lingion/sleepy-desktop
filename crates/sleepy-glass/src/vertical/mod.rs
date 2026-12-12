//! WeekGrid 竖排(直书)课名渲染契约,逐行移植安卓 v1.1.0 基线 b356e2349
//! `app/src/main/java/com/lingion/sleepy/widget/WeekGridWidgetProvider.kt`。
//!
//! 契约七条(行号为基线 blob):
//! 1. 真实可用高两期口径:预算期 availCardHPre 夹 0(:700),绘制期
//!    availCardH 不夹(:772),nameAvailH 两期终夹 0(:702/:775);
//! 2. 统一字号 = 全表最小 ideal 夹 [11dp, min(headH×0.24, 13dp)](:682-710);
//! 3. tokenize: CJK/标点逐字,Latin ≥2 整组旋转不拆(:789, :807-810, :968-1001);
//! 4. 截断: CJK/标点逐字贪心,Latin 整组放不下即断,省略号占 1 字高、
//!    尾部逐字回退(:797-831);
//! 5. 极矮卡兜底: 首字缩到 nameAvailH 夹 [1px, charSize](:834-841);
//! 6. 卡圆角 10dp/描边 0.5dp(:745-753),slotH<9dp 切色带(:192-193);
//! 7. vert_punct_replace 方案B开关(:673, :934-955),默认 false。
//!
//! 度量分离裁决(控制器): 本 crate 契约测试锁算法行为,度量函数经
//! [`fit::Measure`] 注入(mock measure);黄金值用「Noto Sans SC 子集 +
//! 固定度量表」(见 tests/vertical_fit_contract.rs);真实 egui 度量下的
//! 像素级对照归金像轨(CI)。
//!
//! 基线怪癖照搬清单(1:1 语义移植含缺陷保留):
//! - 去空白只删 '\n' 与 ' '(:969),制表符/全角空格保留且按 CJK 直立;
//! - Latin 仅 ASCII 字母数字(:957-958),全角拉丁落 CJK else 分支(:990);
//! - CJK 判定不含假名/扩展 B(:960-961 三段),其余字符一律 else→CJK;
//! - 绘制期 availCardH 不夹 0(:772),预算期夹 0(:700)——两期口径不同;
//! - 预算期 room 判定用原始 room.isNotBlank()(:698),绘制期用过滤后
//!   roomChars(:773)——纯空格 room 两期预留不一致,照搬;
//! - 极矮卡首字无论原 token 类型一律按 CJK 直立绘制(:838);
//! - 方案B 省略号用 '︙'(U+FE19) 但按水平基线 0.82 绘制、不旋转(:795,:880)。

pub mod fit;
pub mod layout;
pub mod tokenize;

pub use fit::{
    day_avail_width, fit_vertical_name, measure_unit_height, name_avail_height, name_budget,
    room_reserve, unified_char_size, CardBudget, DrawnToken, Measure, NameBudget, VerticalFit,
};
pub use layout::{
    color_band, color_band_radius, layout_name, meal_break_band_px, name_block_top,
    span_height_px, week_grid_body_geom_px, week_grid_color_band, week_grid_room_label_layout,
    week_grid_row_top_px, NameLayout, PlacedEllipsis, PlacedToken, CARD_CORNER_RADIUS_DP,
    CARD_STROKE_WIDTH_DP,
};
pub use tokenize::{is_cjk, is_latin, is_punct, tokenize_name, NameToken, TokenType};
