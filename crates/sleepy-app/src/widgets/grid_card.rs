//! WeekGridWidgetProvider 整卡编排纯逻辑(b356e2349)直译。
//! companion 几何函数(weekGridBodyGeomPx/mealBreakBandPx/weekGridRowTopPx/
//! weekGridColorBand/weekGridRoomLabelLayout) + renderBitmap 内联的
//! tokenizer/单位高/统一字号预算/v22 贪心截断/教室角标截断/透明度矩阵。
//! Paint.measureText 以闭包注入(单位字号比值与绝对字号无关);
//! Canvas 绘制归 widgets-2 渲染接线。

use std::collections::HashSet;

/// Kotlin Float.roundToInt() = Math.round = floor(x + 0.5f)。
fn kotlin_round_to_int(x: f32) -> i32 {
    (x + 0.5).floor() as i32
}

/// weekGridBodyGeomPx(:168-177): outerPad 6dp x2 + headH 56dp;
/// bodyH 地板 20dp; 节间隙 1.5dp x (n+1); 餐段带厚先扣; slotH 地板 3dp。
/// 整除口径保持 Int / Int。
pub fn week_grid_body_geom_px(
    h_px: i32,
    density: f32,
    max_node: i32,
    meal_break_count: i32,
    font_scale: f32,
) -> (i32, f32) {
    let dp = |v: f32| kotlin_round_to_int(v * density);
    let body_h = (h_px - dp(6.0) * 2 - dp(56.0)).max(dp(20.0));
    let total_gap_h = dp(1.5) * (max_node + 1);
    let bands = meal_break_band_px(density, font_scale) * meal_break_count as f32;
    let slot_h = ((body_h - total_gap_h) as f32 - bands) / max_node.max(1) as f32;
    (body_h, slot_h.max(dp(3.0) as f32))
}

/// mealBreakBandPx(:179-180): 24dp x density x fontScale。
pub fn meal_break_band_px(density: f32, font_scale: f32) -> f32 {
    24.0 * density * font_scale
}

/// weekGridRowTopPx(:183-190): 行高刚性恒 slotH; 餐段薄带按已越过的带数额外累计。
pub fn week_grid_row_top_px(
    body_top: f32,
    gap_h: f32,
    slot_h_px: f32,
    row_index: i32,
    break_after_rows: &HashSet<i32>,
    band_px: f32,
) -> f32 {
    let crossed = break_after_rows.iter().filter(|r| *r + 1 <= row_index).count();
    body_top + gap_h + row_index as f32 * (slot_h_px + gap_h) + crossed as f32 * band_px
}

/// weekGridColorBand(:192-193): slotH < round(9dp) → 色带档(无文字非空白)。
pub fn week_grid_color_band(slot_h_px: f32, density: f32) -> bool {
    slot_h_px < kotlin_round_to_int(9.0 * density) as f32
}

/// weekGridRoomLabelLayout(:201-210): size <= max(reserve/1.1, 0);
/// baseline = cardBottom - pad - size*0.3。返回 (clampedSize, baseline)。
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

/// spanHeightPx(renderBitmap :402-405): rows 截到 maxNode;
/// slotH*rows + gapH*(rows-1), 地板 1。
pub fn span_height_px(slot_h: f32, gap_h: f32, start_idx: i32, step: i32, max_node: i32) -> f32 {
    let rows = (start_idx + step).min(max_node) - start_idx;
    (slot_h * rows as f32 + gap_h * (rows - 1) as f32).max(1.0)
}

/// 卡片底色 alpha 矩阵(renderBitmap :475-477/:736-738):
/// colorless → grey?153:255; 否则 grey?120:200。
pub fn card_alpha(colorless: bool, is_grey: bool) -> i32 {
    if colorless {
        if is_grey { 153 } else { 255 }
    } else if is_grey {
        120
    } else {
        200
    }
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
    if is_dark_on(base_color) { 0xFFFF_FFFF } else { 0xFF1D_1B20 }
}

// ── v21 竖排 token 化(:962-1010) ──

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameTokenType {
    Cjk,
    Latin,
    Punct,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NameToken {
    pub token_type: NameTokenType,
    pub text: String,
}

/// PUNCT_CHARS(:972-976)。
const PUNCT_CHARS: &[char] = &[
    '(', ')', '（', '）', '〔', '〕', '【', '】', '《', '》', '〈', '〉',
    '「', '」', '『', '』', '[', ']', '{', '}', '〈', '〉',
    '—', '–', '～', '~', '…', '·', '・', '、', '，', '。', '：', '；',
    '！', '？', '”', '“', '’', '‘', '"', '\'', '/', '／', '｜', '|',
];

/// VERT_FORM_MAP(:979-1000): 方案B 横排符号 → Vertical Forms。
fn vert_form(ch: char) -> Option<char> {
    Some(match ch {
        '(' | '（' => '\u{FE35}',
        ')' | '）' => '\u{FE36}',
        '〔' => '\u{FE39}',
        '〕' => '\u{FE3A}',
        '【' | '[' => '\u{FE3B}',
        '】' | ']' => '\u{FE3C}',
        '《' => '\u{FE3D}',
        '》' => '\u{FE3E}',
        '〈' => '\u{FE3F}',
        '〉' => '\u{FE40}',
        '「' => '\u{FE41}',
        '」' => '\u{FE42}',
        '『' => '\u{FE43}',
        '』' => '\u{FE44}',
        '{' => '\u{FE37}',
        '}' => '\u{FE38}',
        '—' => '\u{FE31}',
        '…' => '\u{FE19}',
        _ => return None,
    })
}

fn is_latin(ch: char) -> bool {
    ch.is_ascii_uppercase() || ch.is_ascii_lowercase() || ch.is_ascii_digit()
}

fn is_cjk(ch: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&ch)
        || ('\u{3400}'..='\u{4DBF}').contains(&ch)
        || ('\u{F900}'..='\u{FAFF}').contains(&ch)
}

/// tokenizeName(:968-1010): 去换行/空格 → 连续 run; 方案B 先替换标点;
/// 分类 CJK > PUNCT > LATIN > 其余按 CJK; LATIN run 长度 1 改判 CJK 直立。
pub fn tokenize_name(name: &str, use_vert_forms: bool) -> Vec<NameToken> {
    let s: Vec<char> = name.chars().filter(|c| *c != '\n' && *c != ' ').collect();
    if s.is_empty() {
        return Vec::new();
    }
    let mut tokens: Vec<NameToken> = Vec::new();
    let mut sb = String::new();
    let mut run_type: Option<NameTokenType> = None;
    let flush = |sb: &mut String, run_type: &mut Option<NameTokenType>, tokens: &mut Vec<NameToken>| {
        if !sb.is_empty() {
            if let Some(t) = *run_type {
                tokens.push(NameToken { token_type: t, text: std::mem::take(sb) });
            }
        }
        *run_type = None;
    };
    for ch in s {
        let c = if use_vert_forms { vert_form(ch).unwrap_or(ch) } else { ch };
        let t = if is_cjk(c) {
            NameTokenType::Cjk
        } else if PUNCT_CHARS.contains(&c) {
            NameTokenType::Punct
        } else if is_latin(c) {
            NameTokenType::Latin
        } else {
            NameTokenType::Cjk
        };
        if Some(t) != run_type {
            flush(&mut sb, &mut run_type, &mut tokens);
            run_type = Some(t);
        }
        sb.push(c);
    }
    flush(&mut sb, &mut run_type, &mut tokens);
    tokens
        .into_iter()
        .map(|tok| {
            if tok.token_type == NameTokenType::Latin && tok.text.chars().count() == 1 {
                NameToken { token_type: NameTokenType::Cjk, text: tok.text }
            } else {
                tok
            }
        })
        .collect()
}

/// measureUnitHeight(:1011-1027): CJK 每字 1.0; LATIN 组宽(单位字号测宽);
/// PUNCT 逐字测宽。measure_unit 以字号 1 测宽。
pub fn measure_unit_height(tokens: &[NameToken], measure_unit: impl Fn(&str) -> f32) -> f32 {
    let mut h = 0.0f32;
    for tok in tokens {
        match tok.token_type {
            NameTokenType::Cjk => h += tok.text.chars().count() as f32,
            NameTokenType::Latin => h += measure_unit(&tok.text),
            NameTokenType::Punct => {
                for ch in tok.text.chars() {
                    h += measure_unit(&ch.to_string());
                }
            }
        }
    }
    h
}

// ── v20b/v22 统一字号预算(renderBitmap :683-711) ──

/// nameCeil = min(headH*0.24 capped dp13, dayAvailW*0.92);
/// dayAvailW = max(dayW - pad*2, dp8)。
pub fn name_ceiling(head_h: f32, day_w: f32, unified_pad: f32, density: f32) -> f32 {
    let dp = |v: f32| kotlin_round_to_int(v * density) as f32;
    let name_max_dp = (head_h * 0.24).min(dp(13.0));
    let day_avail_w = (day_w - unified_pad * 2.0).max(dp(8.0));
    name_max_dp.min(day_avail_w * 0.92)
}

/// 每卡输入: cardH(spanHeightPx 结果)/是否有教室/token 单位高。
#[derive(Debug, Clone, Copy)]
pub struct CardNameInput {
    pub card_h: f32,
    pub has_room: bool,
    pub unit_h: f32,
}

/// unifiedCharSize(:695-711): 全表最小理想字号;
/// availCardHPre=max(cardH-2pad,0); roomReservePre=min(nameMin*0.7, avail*0.35);
/// ideal=(nameAvailH/unitH) 钳 [nameMin, nameCeil]; 空表 → nameCeil。
pub fn unified_char_size(
    cards: &[CardNameInput],
    unified_pad: f32,
    name_min_dp: f32,
    name_ceil: f32,
) -> f32 {
    let mut min_ideal = name_ceil;
    for card in cards {
        let avail_card_h_pre = (card.card_h - unified_pad * 2.0).max(0.0);
        let room_reserve_pre = if card.has_room {
            (name_min_dp * 0.7).min(avail_card_h_pre * 0.35)
        } else {
            0.0
        };
        let name_avail_h = (avail_card_h_pre - room_reserve_pre).max(0.0);
        let unit_h = card.unit_h.max(1.0);
        let ideal = (name_avail_h / unit_h).clamp(name_min_dp, name_ceil);
        if ideal < min_ideal {
            min_ideal = ideal;
        }
    }
    min_ideal
}

// ── v22 字符级贪心截断(renderBitmap :775-830) ──

#[derive(Debug, Clone, PartialEq)]
pub struct DrawnToken {
    pub token_type: NameTokenType,
    pub text: String,
    pub h: f32,
    pub size: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TruncatedName {
    pub drawn: Vec<DrawnToken>,
    pub cum_h: f32,
    pub show_ellipsis: bool,
}

/// measure_at(text, size) 为绘制字号下的宽度。
/// CJK/PUNCT 逐字贪心; LATIN 组原子; 截断后尾退腾省略号(charSize 高);
/// 一个字都放不下 → 首字缩到 clamp(nameAvailH, 1, charSize), 不画省略号。
pub fn truncate_name_tokens(
    tokens: &[NameToken],
    char_size: f32,
    name_avail_h: f32,
    measure_at: impl Fn(&str, f32) -> f32,
) -> TruncatedName {
    let mut drawn: Vec<DrawnToken> = Vec::new();
    let mut cum_h = 0.0f32;
    let mut truncated = false;
    let ellipsis_h = char_size;
    'outer: for tok in tokens {
        if truncated {
            break;
        }
        match tok.token_type {
            NameTokenType::Cjk => {
                for ch in tok.text.chars() {
                    if cum_h + char_size > name_avail_h {
                        truncated = true;
                        break 'outer;
                    }
                    drawn.push(DrawnToken { token_type: NameTokenType::Cjk, text: ch.to_string(), h: char_size, size: char_size });
                    cum_h += char_size;
                }
            }
            NameTokenType::Latin => {
                let tok_h = measure_at(&tok.text, char_size);
                if cum_h + tok_h > name_avail_h {
                    truncated = true;
                    break;
                }
                drawn.push(DrawnToken { token_type: NameTokenType::Latin, text: tok.text.clone(), h: tok_h, size: char_size });
                cum_h += tok_h;
            }
            NameTokenType::Punct => {
                for ch in tok.text.chars() {
                    let ch_w = measure_at(&ch.to_string(), char_size);
                    if cum_h + ch_w > name_avail_h {
                        truncated = true;
                        break 'outer;
                    }
                    drawn.push(DrawnToken { token_type: NameTokenType::Punct, text: ch.to_string(), h: ch_w, size: char_size });
                    cum_h += ch_w;
                }
            }
        }
    }
    let mut show_ellipsis = truncated;
    if truncated {
        while !drawn.is_empty() && cum_h + ellipsis_h > name_avail_h {
            cum_h -= drawn.pop().unwrap().h;
        }
        if drawn.is_empty() {
            show_ellipsis = false;
        }
    }
    if drawn.is_empty() && !tokens.is_empty() {
        let tiny_size = name_avail_h.clamp(1.0, char_size);
        let first = tokens[0].text.chars().next().unwrap().to_string();
        let tiny_h = measure_at(&first, tiny_size);
        drawn.push(DrawnToken { token_type: NameTokenType::Cjk, text: first, h: tiny_h, size: tiny_size });
        cum_h = tiny_h;
        show_ellipsis = false;
    }
    TruncatedName { drawn, cum_h, show_ellipsis }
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
        let Some(left_node) = configured_row_nodes.get(*after_row_index).copied() else { continue };
        let Some(display_index) = meal_break_display_index(displayed_node_ends, left_node) else { continue };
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
