//! 统一字号选择(:682-710) / 字符级贪心截断(:787-831) /
//! 极矮卡首字缩放(:832-841)。度量函数注入,契约测试锁算法行为。
//!
//! 行号一律指基线 b356e2349 WeekGridWidgetProvider.kt blob。
//! dp→px 换算(roundToInt,:273)由调用方完成,本模块只收 px。

use crate::vertical::tokenize::{tokenize_name, NameToken, TokenType};

pub use crate::vertical::tokenize::TokenType as FitTokenKind;

// 注: FitTokenKind 是 re-export,便于测试在不引入 tokenize 时对齐类型。

/// 文本度量注入点:对位安卓 `Paint.measureText`(线性 advance 累加口径)。
///
/// 基线双 Paint 同源不同档:
/// - 预算期单位高(:688 `measurePaint`,无 typeface=NORMAL)在 textSize=1 测比值;
/// - 绘制期截断(:142/:782 BOLD)在 charSize 测绝对宽。
///   调用方负责注入对应字重的实现;egui 实现见 sleepy-app `vertical_paint.rs`。
pub trait Measure {
    /// 返回 `text` 在 `text_size` 字号下的水平 advance 宽度。
    fn measure_text(&self, text: &str, text_size: f32) -> f32;
}

/// 统一字号预算参数(:682-687)。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NameBudget {
    /// 课名块内边距 unifiedPad = dp(4)(:682)。
    pub unified_pad: f32,
    /// 可读下限 nameMinDp = dp(11)(:683)。
    pub name_min: f32,
    /// 上限 nameCeil = min(min(headH*0.24, dp(13)), dayAvailW*0.92)(:684-687)。
    pub name_ceil: f32,
}

/// 单卡预算输入(:693-705)。
#[derive(Clone, Debug, PartialEq)]
pub struct CardBudget {
    /// 显示名,必须与绘制期同源(issue#26,:674-675)。
    pub name: String,
    /// 跨行卡高(px),由 `crate::vertical::layout::span_height_px` 供给。
    pub card_height: f32,
    /// 预算期 room 判定(:698 `course.room.isNotBlank()`,过滤前口径;
    /// 绘制期用过滤后 roomChars(:773),纯空格 room 两期不一致,照搬)。
    pub has_room: bool,
}

/// dayAvailW = (dayW - unifiedPad*2).coerceAtLeast(dp(8))(:685)。
/// `dp8` 为调用方换算好的 dp(8) px 值。
pub fn day_avail_width(day_w: f32, unified_pad: f32, dp8: f32) -> f32 {
    (day_w - unified_pad * 2.0).max(dp8)
}

/// 字号上限推导(:684-687)。全部入参为 px:
/// `head_h`=dp(56),`day_avail_w`=[`day_avail_width`] 结果,
/// `name_max_dp13`=dp(13),`unified_pad`=dp(4),`name_min`=dp(11)。
pub fn name_budget(
    head_h: f32,
    day_avail_w: f32,
    name_max_dp13: f32,
    unified_pad: f32,
    name_min: f32,
) -> NameBudget {
    // :684 上限对齐表头"周一"字号 headH*0.24 capped dp(13)。
    let name_max_dp = (head_h * 0.24).min(name_max_dp13);
    // :686-687 宽度上限 dayAvailW*0.92,取两者最小。
    let name_max_px_by_w = day_avail_w * 0.92;
    NameBudget {
        unified_pad,
        name_min,
        name_ceil: name_max_dp.min(name_max_px_by_w),
    }
}

/// room 预留 = (nameMin*0.7).coerceAtMost(availCardH*0.35),无 room 为 0
/// (:701 预算期 / :774 绘制期,同式)。
pub fn room_reserve(name_min: f32, avail_card_h: f32, has_room: bool) -> f32 {
    if has_room {
        (name_min * 0.7).min(avail_card_h * 0.35)
    } else {
        0.0
    }
}

/// 课名真实可用高(:700-702 预算期 / :772-775 绘制期)。
///
/// 基线两期口径差异照搬:预算期 availCardHPre 夹 0(:700),绘制期
/// availCardH 不夹(:772);nameAvailH 两期都夹 0(:702/:775)。
/// `budget_period=true` 走预算期口径,false 走绘制期口径。
pub fn name_avail_height(
    card_h: f32,
    unified_pad: f32,
    name_min: f32,
    has_room: bool,
    budget_period: bool,
) -> f32 {
    let raw = card_h - unified_pad * 2.0;
    let avail_card_h = if budget_period { raw.max(0.0) } else { raw };
    let reserve = room_reserve(name_min, avail_card_h, has_room);
    (avail_card_h - reserve).max(0.0)
}

/// token 单位高度(与 charSize 无关的比值)(:1011-1027):
/// - CJK/单字Latin: 每字 1.0(源用 Kotlin String.length=UTF-16 码元数,:1015);
/// - LATIN run≥2(旋转): measureText(text) at textSize=1(旋转后占高=组宽);
/// - PUNCT(方案A' 旋转): 逐字 measureText at textSize=1。
pub fn measure_unit_height(tokens: &[NameToken], measure: &dyn Measure) -> f32 {
    let mut h = 0.0f32;
    for tok in tokens {
        match tok.kind {
            TokenType::Cjk => h += tok.text.encode_utf16().count() as f32,
            TokenType::Latin => h += measure.measure_text(&tok.text, 1.0),
            TokenType::Punct => {
                for ch in tok.text.chars() {
                    h += measure.measure_text(&ch.to_string(), 1.0);
                }
            }
        }
    }
    h
}

/// 全表统一字号 = 最小 ideal(:690-710)。
///
/// 每卡 ideal = (nameAvailH / unitH).coerceIn(nameMin, nameCeil),
/// 全表取最小;无课程时保持上限(:691)。unitH 夹 1(:705)。
///
/// 基线怪癖照搬:Kotlin `coerceIn(min,max)` 在 min>max 时抛
/// IllegalArgumentException;Rust `clamp` 同样 panic(极窄列
/// nameCeil<dp(11) 时两端口径一致地失败)。
pub fn unified_char_size(
    budget: &NameBudget,
    cards: &[CardBudget],
    use_vert_forms: bool,
    measure: &dyn Measure,
) -> f32 {
    let mut min_ideal = budget.name_ceil; // :691 初始=上限
    for card in cards {
        let avail = name_avail_height(
            card.card_height,
            budget.unified_pad,
            budget.name_min,
            card.has_room,
            true,
        );
        let tokens = tokenize_name(&card.name, use_vert_forms);
        let unit_h = measure_unit_height(&tokens, measure).max(1.0); // :705
        let ideal = (avail / unit_h).clamp(budget.name_min, budget.name_ceil); // :706
        if ideal < min_ideal {
            min_ideal = ideal;
        }
    }
    min_ideal
}

/// 已确定绘制的单 token(:791 DrawnToken):类型/文本/占高/字号。
#[derive(Clone, Debug, PartialEq)]
pub struct DrawnToken {
    pub kind: TokenType,
    pub text: String,
    /// 竖排占高(px)。
    pub height: f32,
    /// 绘制字号(px);极矮卡兜底时小于统一字号。
    pub size: f32,
}

/// 单卡截断结果(:791-843)。
#[derive(Clone, Debug, PartialEq)]
pub struct VerticalFit {
    pub drawn: Vec<DrawnToken>,
    /// 已绘制 token 累计高(不含省略号)。
    pub cum_height: f32,
    /// 贪心是否发生截断(:794)。
    pub truncated: bool,
    /// 是否绘制省略号(:825-830)。
    pub show_ellipsis: bool,
    /// '︙'(方案B)或 '…'(方案A')(:795)。
    pub ellipsis_char: char,
    /// 省略号占高 = charSize(:796)。
    pub ellipsis_height: f32,
    /// 课名块总高 = cumH + 省略号(:842)。
    pub block_height: f32,
}

/// 字符级贪心截断 + 省略号回退 + 极矮卡兜底(:787-843)。
///
/// - CJK: 逐字累加,占高恒 charSize(不 measureText,:802-804);
/// - LATIN(≥2): 整组不可拆,tokH=measureText(text),放不下即断(:807-812);
/// - PUNCT: 逐字,chW=measureText(ch)(:814-819);
/// - 截断后从尾部逐字回退直到省略号放得下(:827-830);清空则不画…;
/// - drawn 空且有 token: 首字缩到 nameAvailH 夹 [1px, charSize],
///   一律按 CJK 直立(:834-841)。
///
/// 移植边界(文本表示层):基线贪心按 Kotlin Char(UTF-16 码元)迭代,
/// 增补平面字符会被拆成两个代理半字;Rust String 无法表示孤立代理,
/// 本移植按 Unicode 标量迭代。BMP 内(全部现实课名)行为逐位一致;
/// 单位高度仍按 UTF-16 码元计数(:1015)保留基线口径。
pub fn fit_vertical_name(
    name: &str,
    name_avail_h: f32,
    char_size: f32,
    use_vert_forms: bool,
    measure: &dyn Measure,
) -> VerticalFit {
    let tokens = tokenize_name(name, use_vert_forms); // :785
    let mut drawn: Vec<DrawnToken> = Vec::new();
    let mut cum_h = 0.0f32;
    let mut truncated = false;
    let ellipsis_char = if use_vert_forms { '︙' } else { '…' }; // :795
    let ellipsis_h = char_size; // :796 省略号占~1字高

    for tok in &tokens {
        if truncated {
            break; // :798
        }
        match tok.kind {
            TokenType::Cjk => {
                for ch in tok.text.chars() {
                    if cum_h + char_size > name_avail_h {
                        truncated = true;
                        break; // :802
                    }
                    drawn.push(DrawnToken {
                        kind: TokenType::Cjk,
                        text: ch.to_string(),
                        height: char_size,
                        size: char_size,
                    });
                    cum_h += char_size;
                }
            }
            TokenType::Latin => {
                // :807-812 旋转组不可拆:整组放不下即截断。
                let tok_h = measure.measure_text(&tok.text, char_size);
                if cum_h + tok_h > name_avail_h {
                    truncated = true;
                } else {
                    drawn.push(DrawnToken {
                        kind: TokenType::Latin,
                        text: tok.text.clone(),
                        height: tok_h,
                        size: char_size,
                    });
                    cum_h += tok_h;
                }
            }
            TokenType::Punct => {
                for ch in tok.text.chars() {
                    let ch_w = measure.measure_text(&ch.to_string(), char_size);
                    if cum_h + ch_w > name_avail_h {
                        truncated = true;
                        break; // :817
                    }
                    drawn.push(DrawnToken {
                        kind: TokenType::Punct,
                        text: ch.to_string(),
                        height: ch_w,
                        size: char_size,
                    });
                    cum_h += ch_w;
                }
            }
        }
    }

    // :824-830 截断后腾省略号高度:从尾部逐字移除直到放得下。
    let mut show_ellipsis = truncated;
    if truncated {
        while !drawn.is_empty() && cum_h + ellipsis_h > name_avail_h {
            cum_h -= drawn.pop().unwrap().height;
        }
        if drawn.is_empty() {
            show_ellipsis = false; // :830 一个字都放不下 → 不画…
        }
    }

    // :832-841 极端矮卡:缩放首字至刚好填满 nameAvailH,零溢出且保留内容。
    if drawn.is_empty() && !tokens.is_empty() {
        let tiny_size = name_avail_h.clamp(1.0, char_size); // :835
        let first = tokens[0].text.chars().next().unwrap().to_string();
        let tiny_h = measure.measure_text(&first, tiny_size); // :837 在 tinySize 下测
        drawn.push(DrawnToken {
            kind: TokenType::Cjk, // :838 一律按 CJK 直立
            text: first,
            height: tiny_h,
            size: tiny_size,
        });
        cum_h = tiny_h;
        show_ellipsis = false; // :840
    }

    let block_height = cum_h + if show_ellipsis { ellipsis_h } else { 0.0 }; // :842
    VerticalFit {
        drawn,
        cum_height: cum_h,
        truncated,
        show_ellipsis,
        ellipsis_char,
        ellipsis_height: ellipsis_h,
        block_height,
    }
}
