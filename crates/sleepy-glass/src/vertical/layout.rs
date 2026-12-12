//! 竖排堆叠几何 / 行几何 / 色带切换 / 卡片样式常量。
//!
//! 行号一律指基线 b356e2349 WeekGridWidgetProvider.kt blob。
//! 行几何三函数(:168-193)与教室角标(:201-210)是渲染与契约测试的
//! 单一事实来源(基线注释 :161/:199),此处直译供桌面渲染消费。

use std::collections::BTreeSet;

use crate::vertical::fit::VerticalFit;
use crate::vertical::tokenize::TokenType;

/// 卡圆角 dp(10)(:745/:753 两次 drawRoundRect 同半径)。
pub const CARD_CORNER_RADIUS_DP: f32 = 10.0;
/// 卡描边 dp(0.5)(:750)。
pub const CARD_STROKE_WIDTH_DP: f32 = 0.5;
/// 卡底色 alpha(:742-744):colorless→灰153/正常255;有色→灰120/正常200。
pub const CARD_FILL_ALPHA_COLORLESS_GREY: u8 = 153;
pub const CARD_FILL_ALPHA_COLORLESS_NORMAL: u8 = 255;
pub const CARD_FILL_ALPHA_GREY: u8 = 120;
pub const CARD_FILL_ALPHA_NORMAL: u8 = 200;
/// 卡描边 alpha 80(:752),描边色=底色(:751)。
pub const CARD_STROKE_ALPHA: u8 = 80;
/// 课名文字 alpha(:761):灰153/正常255。
pub const NAME_TEXT_ALPHA_GREY: u8 = 153;
pub const NAME_TEXT_ALPHA_NORMAL: u8 = 255;
/// 教室角标 alpha 160(:896)。
pub const ROOM_LABEL_ALPHA: u8 = 160;
/// CJK 直立基线系数 0.82(:851/:880)。
pub const UPRIGHT_BASELINE_FACTOR: f32 = 0.82;
/// 旋转组局部基线系数 0.35(:861/:872)。
pub const ROTATED_BASELINE_FACTOR: f32 = 0.35;

/// §4.4 降级阶梯几何(:168-177):bodyH/slotH 推导。
///
/// outerPad dp(6)×2 + headH dp(56),bodyH 地板 dp(20);
/// 节间隙 dp(1.5)×(n+1),餐段带先从 body 扣,余高均分等高行,
/// slotH 地板 dp(3)。整除口径保持 Int/Int(:175)。
/// dp(v)=round(v*density)(:171),Kotlin roundToInt=四舍五入(半入上)。
pub fn week_grid_body_geom_px(
    h_px: i32,
    density: f32,
    max_node: i32,
    meal_break_count: i32,
    font_scale: f32,
) -> (i32, f32) {
    fn dp(v: f32, density: f32) -> i32 {
        (v * density).round() as i32
    }
    let body_h = (h_px - dp(6.0, density) * 2 - dp(56.0, density)).max(dp(20.0, density));
    let total_gap_h = dp(1.5, density) * (max_node + 1);
    let bands = meal_break_band_px(density, font_scale) * meal_break_count as f32;
    // :175 (bodyH-totalGapH-bands)/maxNode.coerceAtLeast(1) — f32 整除后
    // Kotlin 表达式为 Float(Int/Int)?源 :175 是 (bodyH - totalGapH - bands) / maxNode,
    // bands 为 Float → Float 除法,再 coerceAtLeast(dp(3).toFloat())。
    let slot_h = ((body_h as f32 - total_gap_h as f32 - bands) / max_node.max(1) as f32)
        .max(dp(3.0, density) as f32);
    (body_h, slot_h)
}

/// 餐段薄带厚(:179-180)= 24dp × density × fontScale。
pub fn meal_break_band_px(density: f32, font_scale: f32) -> f32 {
    24.0 * density * font_scale
}

/// 等高行顶(:183-189):行高刚性恒 slotH,餐段带按已越过的带数累计。
/// break_after_rows 语义为"该行之后有带";rowIndex 之前(含等于 rowIndex
/// 的带锚行+1<=rowIndex)每带加 bandPx。
pub fn week_grid_row_top_px(
    body_top: f32,
    gap_h: f32,
    slot_h_px: f32,
    row_index: i32,
    break_after_rows: &BTreeSet<i32>,
    band_px: f32,
) -> f32 {
    let crossed = break_after_rows.iter().filter(|r| **r + 1 <= row_index).count();
    body_top + gap_h + row_index as f32 * (slot_h_px + gap_h) + crossed as f32 * band_px
}

/// §4.4 降级阶梯末档(:192-193):slotH < round(9dp) → 色带模式(无文字非空白)。
pub fn week_grid_color_band(slot_h_px: f32, density: f32) -> bool {
    slot_h_px < (9.0 * density).round()
}

/// [`week_grid_color_band`] 的别名(契约 6 措辞)。
pub fn color_band(slot_h_px: f32, density: f32) -> bool {
    week_grid_color_band(slot_h_px, density)
}

/// 色带圆角(:478)= min(dp(4), barH/2)。
pub fn color_band_radius(bar_h: f32, dp4: f32) -> f32 {
    dp4.min(bar_h / 2.0)
}

/// 跨行卡高(:402-405):rows=(start+step).min(maxNode)-start,
/// slotH×rows + gap×(rows-1),地板 1px。
pub fn span_height_px(slot_h: f32, gap_h: f32, start_idx: i32, step: i32, max_node: i32) -> f32 {
    let rows = (start_idx + step).min(max_node) - start_idx;
    (slot_h * rows as f32 + gap_h * (rows - 1) as f32).max(1.0)
}

/// 教室角标几何钳制(:201-210):字号≤预留带/1.1,基线锚卡底-pad-size×0.3。
/// 纯函数,渲染与单测单一事实来源。返回 (size, baseline)。
pub fn week_grid_room_label_layout(
    card_bottom: f32,
    unified_pad: f32,
    room_reserve_h: f32,
    requested_size: f32,
) -> (f32, f32) {
    let size = requested_size.min((room_reserve_h / 1.1).max(0.0));
    let baseline = card_bottom - unified_pad - size * 0.3;
    (size, baseline)
}

/// 课名块顶(:843)= cardTop + pad + (availCardH - roomReserveH - nameBlockH)/2。
/// 注意用未夹 0 的 availCardH(:772)与 roomReserveH(:774),不是 nameAvailH。
pub fn name_block_top(
    card_top: f32,
    unified_pad: f32,
    avail_card_h: f32,
    room_reserve_h: f32,
    name_block_h: f32,
) -> f32 {
    card_top + unified_pad + (avail_card_h - room_reserve_h - name_block_h) / 2.0
}

/// 单个已绘制 token 的堆叠几何(:846-877)。
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedToken {
    pub kind: TokenType,
    pub text: String,
    /// 绘制字号(极矮卡兜底时 < 统一字号)。
    pub size: f32,
    /// 竖排占高。
    pub height: f32,
    /// token 顶(绝对 y)。
    pub top: f32,
    /// 基线:CJK 为绝对 baseline y=cy+size×0.82(:851);
    /// Latin/PUNCT 为旋转局部 baseline=size×0.35(:861/:872),
    /// 相对 rotation_center。
    pub baseline: f32,
    /// 旋转中心(x,y):CJK 为 None;Latin/PUNCT 为
    /// (nameCenterX, cy+h/2)(:856-857/:867-868),顺时针 90°。
    pub rotation_center: Option<(f32, f32)>,
}

/// 省略号几何(:878-881):不旋转,水平基线 cy+charSize×0.82。
/// 方案B 换字符 '︙' 不换绘制方式(基线怪癖照搬)。
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedEllipsis {
    pub character: char,
    pub size: f32,
    pub top: f32,
    pub baseline: f32,
}

/// 课名块堆叠结果。
#[derive(Clone, Debug, PartialEq)]
pub struct NameLayout {
    pub block_top: f32,
    pub tokens: Vec<PlacedToken>,
    pub ellipsis: Option<PlacedEllipsis>,
}

/// 逐 token 堆叠(:842-881)。cy 从 blockTop 起,每 token 进 h;
/// CJK 直立,拉丁组/标点顺时针 90° 整组不拆。
pub fn layout_name(
    fit: &VerticalFit,
    card_top: f32,
    avail_card_h: f32,
    unified_pad: f32,
    room_reserve_h: f32,
    name_center_x: f32,
) -> NameLayout {
    let block_top = name_block_top(
        card_top,
        unified_pad,
        avail_card_h,
        room_reserve_h,
        fit.block_height,
    );
    let mut cy = block_top; // :846
    let mut tokens = Vec::with_capacity(fit.drawn.len());
    for tok in &fit.drawn {
        let (baseline, rotation_center) = match tok.kind {
            TokenType::Cjk => (cy + tok.size * UPRIGHT_BASELINE_FACTOR, None), // :851
            TokenType::Latin | TokenType::Punct => (
                tok.size * ROTATED_BASELINE_FACTOR,
                Some((name_center_x, cy + tok.height / 2.0)), // :856-861/:867-872
            ),
        };
        tokens.push(PlacedToken {
            kind: tok.kind,
            text: tok.text.clone(),
            size: tok.size,
            height: tok.height,
            top: cy,
            baseline,
            rotation_center,
        });
        cy += tok.height; // :852/:863/:874
    }
    let ellipsis = if fit.show_ellipsis {
        Some(PlacedEllipsis {
            character: fit.ellipsis_char,
            size: fit.ellipsis_height, // 省略号字号=charSize(:879)
            top: cy,
            baseline: cy + fit.ellipsis_height * UPRIGHT_BASELINE_FACTOR, // :880
        })
    } else {
        None
    };
    NameLayout {
        block_top,
        tokens,
        ellipsis,
    }
}
