//! 节次头纯决策层(screens-1) — 冻结基线 b356e2349:
//! PeriodHeaderFormatter.kt(五样式文案) + PeriodHeaderLayoutModel.kt(悬挂排布/
//! 列统一/自适应字号/legacy dash 轴/union 垂直) + PeriodHeaderCellContent.kt
//! (宽度公式/三行守卫/hideTime 单行/ink union 居中/axis 偏移)。
//!
//! 移植边界(报告记录): TextMeasurer 实测宽/高由调用方注入(metrics/row ink 字段),
//! 本层只做几何决策; Compose 字号 style/offset/clip 渲染不移植。
//! 基线怪癖保留: range 的 separator 两分支同为 "-"(实码 :20 三元恒等), 按实码直译。

// ---- PeriodHeaderFormatter.kt ----

const CHINESE: [&str; 16] = [
    "一", "二", "三", "四", "五", "六", "七", "八", "九", "十", "十一", "十二", "十三", "十四",
    "十五", "十六",
];
const FINANCIAL: [&str; 16] = [
    "壹", "贰", "叁", "肆", "伍", "陆", "柒", "捌", "玖", "拾", "拾壹", "拾贰", "拾叁", "拾肆",
    "拾伍", "拾陆",
];
const CIRCLED: [&str; 16] = [
    "①", "②", "③", "④", "⑤", "⑥", "⑦", "⑧", "⑨", "⑩", "⑪", "⑫", "⑬", "⑭", "⑮", "⑯",
];

/// label(:11-17): 表外节次回落阿拉伯数字。
pub fn period_label(node: i32, style: &str) -> String {
    let table: Option<&[&str; 16]> = match style {
        "chinese" => Some(&CHINESE),
        "financial" => Some(&FINANCIAL),
        "circled" => Some(&CIRCLED),
        _ => None,
    };
    if let Some(t) = table {
        if (1..=16).contains(&node) {
            return t[(node - 1) as usize].to_string();
        }
        return node.to_string();
    }
    match style {
        "roman" => roman(node),
        _ => node.to_string(),
    }
}

/// range(:19-24): 单节不写区间; arabic 加 "节" 后缀。
/// separator: 基线 PeriodHeaderFormatter.kt:19 是两分支同为 "-" 的恒等三元,
/// 这里直接取 "-", 结果与基线相同。
pub fn period_range(start: i32, end: i32, style: &str) -> String {
    if start == end {
        return period_label(start, style);
    }
    let separator = "-";
    let suffix = if style == "arabic" { "节" } else { "" };
    format!(
        "{}{}{}{}",
        period_label(start, style),
        separator,
        period_label(end, style),
        suffix
    )
}

/// fullLabel(:26)。
pub fn period_full_label(node: i32, style: &str) -> String {
    format!("第{}节", period_label(node, style))
}

/// CellContent 标签选择(:241-245): showX 且单节 → fullLabel, 否则 range。
pub fn header_label_text(start: i32, end: i32, style: &str, show_x: bool) -> String {
    if show_x && start == end {
        period_full_label(start, style)
    } else {
        period_range(start, end, style)
    }
}

/// roman(:28-39): 1..12 紧凑字形; 13..39 减法组合; 其余数字回落。
fn roman(number: i32) -> String {
    const COMPACT: [&str; 13] = [
        "", "Ⅰ", "Ⅱ", "Ⅲ", "Ⅳ", "Ⅴ", "Ⅵ", "Ⅶ", "Ⅷ", "Ⅸ", "Ⅹ", "Ⅺ", "Ⅻ",
    ];
    if (1..=12).contains(&number) {
        return COMPACT[number as usize].to_string();
    }
    if !(1..=39).contains(&number) {
        return number.to_string();
    }
    let values: [(i32, &str); 5] = [(10, "Ⅹ"), (9, "Ⅸ"), (5, "Ⅴ"), (4, "Ⅳ"), (1, "Ⅰ")];
    let mut remaining = number;
    let mut out = String::new();
    for (value, glyph) in values {
        while remaining >= value {
            out.push_str(glyph);
            remaining -= value;
        }
    }
    out
}

// ---- prefs 归一(AppPrefs.kt:941-996) ----

/// getPeriodHeaderLayout(:941-946): "vertical" 别名归 three_line, 其余 legacy。
pub fn normalize_header_layout(v: &str) -> &'static str {
    match v {
        "three_line" | "vertical" => "three_line",
        _ => "legacy",
    }
}

/// getPeriodHeaderTimeAlignment(:988-993): 非 "center" 一律 "dash"。
pub fn normalize_time_alignment(v: &str) -> &'static str {
    if v == "center" {
        "center"
    } else {
        "dash"
    }
}

/// getPeriodHeaderHanging(:963-964): clamp -1..1。
pub fn clamp_hanging(v: f32) -> f32 {
    v.clamp(-1.0, 1.0)
}

// ---- PeriodHeaderMetrics / 悬挂排布(LayoutModel.kt:17-83) ----

#[derive(Debug, Clone, Copy)]
pub struct PeriodHeaderMetrics {
    pub start_width: f32,
    pub end_width: f32,
    pub label_width: f32,
    pub show_x: bool,
}

impl PeriodHeaderMetrics {
    pub fn time_max(&self) -> f32 {
        self.start_width.max(self.end_width)
    }

    /// trackWidth(:27): 3×startWidth 只是滑杆行程, 与卡片尺寸无关。
    pub fn track_width(&self) -> f32 {
        3.0 * self.start_width
    }

    /// rawLabelLeft(:30-31): u=-1 → -labelWidth, u=+1 → timeMax, 线性。
    fn raw_label_left(&self, u: f32) -> f32 {
        -self.label_width + (u + 1.0) / 2.0 * (self.time_max() + self.label_width)
    }

    /// inkWidth(:34-39): 当前 u 的元素矩形(实际墨迹)宽。
    pub fn ink_width(&self, u: f32) -> f32 {
        let label_left = self.raw_label_left(u);
        let left = 0.0f32.min(label_left);
        let right = self.time_max().max(label_left + self.label_width);
        right - left
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeriodHeaderPlacement {
    pub time_base_left: f32,
    pub label_left: f32,
    pub content_width: f32,
}

/// solvePlacement(:53-62): 元素矩形左缘归零 — 谁在最左谁贴 0, 卡片宽=矩形宽。
pub fn solve_placement(m: &PeriodHeaderMetrics, u: f32) -> PeriodHeaderPlacement {
    let raw_label_left = m.raw_label_left(u);
    let ink_left = 0.0f32.min(raw_label_left);
    let ink_right = m.time_max().max(raw_label_left + m.label_width);
    PeriodHeaderPlacement {
        time_base_left: -ink_left,
        label_left: raw_label_left - ink_left,
        content_width: ink_right - ink_left,
    }
}

/// solveColumnPlacement(:76-107): 卡片宽=最宽行包络; 每行时间中点/标签中点
/// 各自对齐基准行对应元素中点, 行间固有错开保留。
pub fn solve_column_placement(rows: &[PeriodHeaderMetrics], u: f32) -> Vec<PeriodHeaderPlacement> {
    if rows.is_empty() {
        return Vec::new();
    }
    let per_row: Vec<PeriodHeaderPlacement> = rows.iter().map(|m| solve_placement(m, u)).collect();
    let mut base_idx = 0usize;
    for i in 0..per_row.len() {
        if per_row[i].content_width > per_row[base_idx].content_width {
            base_idx = i;
        }
    }
    let base = per_row[base_idx];
    let base_metrics = &rows[base_idx];
    let base_time_mid = base.time_base_left + base_metrics.time_max() / 2.0;
    let base_label_mid = base.label_left + base_metrics.label_width / 2.0;
    per_row
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let m = &rows[i];
            let time_mid = p.time_base_left + m.time_max() / 2.0;
            let shift = base_time_mid - time_mid;
            PeriodHeaderPlacement {
                time_base_left: p.time_base_left + shift,
                label_left: base_label_mid - m.label_width / 2.0,
                content_width: base.content_width,
            }
        })
        .collect()
}

// ---- PeriodHeaderAdaptiveFont(LayoutModel.kt:131-259) ----

pub const MAX_LABEL_SP: f32 = 16.0;
pub const MAX_TIME_SP: f32 = 14.0;
pub const MIN_LABEL_SP: f32 = 11.0;
pub const MIN_TIME_SP: f32 = 10.0;
pub const BASE_LABEL_SP: f32 = 12.0;
pub const BASE_TIME_SP: f32 = 11.0;

/// 三行总占高↔label 字号精确反比(:157): 2.5×time+1.25×label, time=label-1。
const HEIGHT_TO_LABEL_RATIO: f32 = 3.75;

/// labelSpForHeight(PeriodHeaderLayoutModel.kt:176): 三行行盒总高恰好等于卡高时的标签字号。
pub fn label_sp_for_height(card_height_sp: f32) -> f32 {
    (card_height_sp.max(1.0) + 2.5) / HEIGHT_TO_LABEL_RATIO
}

/// 卡片内边距单一真源(PeriodHeaderCellContent.kt:60), 预览/网格/widget 同源。
pub const PERIOD_HEADER_CARD_PAD_DP: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaptiveFont {
    pub time_size: f32,
    pub label_size: f32,
}

impl AdaptiveFont {
    /// lineHeightSp(:133): max(time×1.25, time+1)。
    pub fn line_height_sp(&self) -> f32 {
        (self.time_size * 1.25).max(self.time_size + 1.0)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RowConstraint {
    pub ink_width_sp: f32,
    pub time_max_width_sp: f32,
    pub label_width_sp: f32,
}

/// compute(:172-211): 高度上限唯一驱动 (cardH+2.5)/3.75; 装不下 MIN 按比例缩
/// 不硬钳(0.1 兜底); time=label-1 同规; 墨迹按字号比投影后超卡宽才等比回缩。
pub fn adaptive_font_compute(
    card_width_sp: f32,
    card_height_sp: f32,
    ink_width_sp: f32,
    _time_max_width_sp: f32,
    _label_width_sp: f32,
) -> AdaptiveFont {
    let height_cap = label_sp_for_height(card_height_sp);
    let label_size = if height_cap >= MIN_LABEL_SP {
        height_cap.min(MAX_LABEL_SP)
    } else {
        height_cap.max(0.1)
    };
    let raw_time = label_size - 1.0;
    let time_size = if raw_time >= MIN_TIME_SP {
        raw_time.min(MAX_TIME_SP)
    } else {
        raw_time.max(0.1)
    };
    let projected_ink = if ink_width_sp > 0.0 && label_size > 0.0 {
        ink_width_sp * (label_size / BASE_LABEL_SP)
    } else {
        ink_width_sp
    };
    let scale = if projected_ink > card_width_sp && card_width_sp > 0.0 && projected_ink > 0.0 {
        card_width_sp / projected_ink
    } else {
        1.0
    };
    AdaptiveFont {
        time_size: (time_size * scale).max(0.1),
        label_size: (label_size * scale).max(0.1),
    }
}

/// forColumn(:214-228): 整列取最紧(最宽)行约束统一字号。
pub fn adaptive_font_for_column(
    card_width_sp: f32,
    card_height_sp: f32,
    rows: &[RowConstraint],
) -> AdaptiveFont {
    if rows.is_empty() {
        return adaptive_font_compute(card_width_sp, card_height_sp, 0.0, 0.0, 0.0);
    }
    let ink = rows
        .iter()
        .map(|r| r.ink_width_sp)
        .fold(f32::NEG_INFINITY, f32::max);
    let time_max = rows
        .iter()
        .map(|r| r.time_max_width_sp)
        .fold(f32::NEG_INFINITY, f32::max);
    let label = rows
        .iter()
        .map(|r| r.label_width_sp)
        .fold(f32::NEG_INFINITY, f32::max);
    adaptive_font_compute(card_width_sp, card_height_sp, ink, time_max, label)
}

/// forPreview(:231-238): 同算法, 跳过墨迹闸。
pub fn adaptive_font_for_preview(card_width_sp: f32, card_height_sp: f32) -> AdaptiveFont {
    adaptive_font_compute(card_width_sp, card_height_sp, 0.0, 0.0, 0.0)
}

/// legacyColumnWidthDp(:241)。
pub fn legacy_column_width_dp(row_widths: &[f32]) -> f32 {
    row_widths.iter().copied().fold(0.0f32, f32::max)
}

/// adaptiveCardHeightPx(:392-393): 三行均分, 18px 下限。
pub fn adaptive_card_height_px(row_height_px: f32) -> f32 {
    (row_height_px * 3.0).max(18.0)
}

// ---- legacy dash 轴几何(LayoutModel.kt:262-306 + CellContent:180-196) ----

#[derive(Debug, Clone, Copy)]
pub struct LegacyDashRowInk {
    pub label_px: f32,
    pub time_left_px: f32,
    pub dash_px: f32,
    pub time_right_px: f32,
    pub label_height_px: f32,
    pub time_height_px: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LegacyDashPlacement {
    pub label_left: f32,
    pub time_left: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LegacyDashColumn {
    pub column_width_px: f32,
    pub dash_center_x: f32,
    pub placements: Vec<LegacyDashPlacement>,
}

/// legacyDashColumnPx(:283-306): 轴=dash 字形中心(盒左缘+dashPx/2);
/// 列宽=左右最大延伸+2pad, 最宽行两侧同流出 pad 余量。
pub fn legacy_dash_column_px(rows: &[LegacyDashRowInk], pad_px: f32) -> LegacyDashColumn {
    if rows.is_empty() {
        return LegacyDashColumn {
            column_width_px: 0.0,
            dash_center_x: 0.0,
            placements: Vec::new(),
        };
    }
    let left_extent = rows
        .iter()
        .map(|r| (r.label_px / 2.0).max(r.time_left_px + r.dash_px / 2.0))
        .fold(f32::NEG_INFINITY, f32::max);
    let right_extent = rows
        .iter()
        .map(|r| (r.label_px / 2.0).max(r.dash_px / 2.0 + r.time_right_px))
        .fold(f32::NEG_INFINITY, f32::max);
    let dash_center = pad_px + left_extent;
    let width = left_extent + right_extent + 2.0 * pad_px;
    let placements = rows
        .iter()
        .map(|r| LegacyDashPlacement {
            label_left: dash_center - r.label_px / 2.0,
            time_left: dash_center - r.time_left_px - r.dash_px / 2.0,
        })
        .collect();
    LegacyDashColumn {
        column_width_px: width,
        dash_center_x: dash_center,
        placements,
    }
}

/// legacyCenteredColumnPx(CellContent:180-196): 完整时间串居中(非 dash 对齐)。
pub fn legacy_centered_column_px(rows: &[LegacyDashRowInk], pad_px: f32) -> LegacyDashColumn {
    if rows.is_empty() {
        return LegacyDashColumn {
            column_width_px: 0.0,
            dash_center_x: 0.0,
            placements: Vec::new(),
        };
    }
    let half_extent = rows
        .iter()
        .map(|r| (r.label_px / 2.0).max((r.time_left_px + r.dash_px + r.time_right_px) / 2.0))
        .fold(f32::NEG_INFINITY, f32::max);
    let center = pad_px + half_extent;
    let width = 2.0 * half_extent + 2.0 * pad_px;
    let placements = rows
        .iter()
        .map(|r| LegacyDashPlacement {
            label_left: center - r.label_px / 2.0,
            time_left: center - (r.time_left_px + r.dash_px + r.time_right_px) / 2.0,
        })
        .collect();
    LegacyDashColumn {
        column_width_px: width,
        dash_center_x: center,
        placements,
    }
}

// ---- legacy union 垂直(LayoutModel.kt:325-386) ----

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LegacyDashVerticalFit {
    pub label_top_px: f32,
    pub time_top_px: f32,
    pub font_scale: f32,
}

fn effective_label_height(r: &LegacyDashRowInk) -> f32 {
    if r.label_height_px > 0.0 {
        r.label_height_px
    } else {
        r.label_px
    }
}

fn effective_time_height(r: &LegacyDashRowInk) -> f32 {
    if r.time_height_px > 0.0 {
        r.time_height_px
    } else {
        r.time_left_px + r.dash_px + r.time_right_px
    }
}

/// legacyVerticalFit(:325-347): 高度 0 按宽度退化估值; 卡高够 → union 整体居中;
/// 不够 → 同比例缩字钳 [minScale,1], union 顶贴卡顶。
pub fn legacy_vertical_fit(
    row: &LegacyDashRowInk,
    card_content_height_px: f32,
    min_scale: f32,
) -> LegacyDashVerticalFit {
    let label_h = effective_label_height(row);
    let time_h = effective_time_height(row);
    let union = label_h + time_h;
    if union <= 0.0 || card_content_height_px <= 0.0 {
        return LegacyDashVerticalFit {
            label_top_px: 0.0,
            time_top_px: 0.0,
            font_scale: 1.0,
        };
    }
    if card_content_height_px >= union {
        let top = (card_content_height_px - union) / 2.0;
        LegacyDashVerticalFit {
            label_top_px: top,
            time_top_px: top + label_h,
            font_scale: 1.0,
        }
    } else {
        let scale = (card_content_height_px / union).clamp(min_scale, 1.0);
        LegacyDashVerticalFit {
            label_top_px: 0.0,
            time_top_px: label_h * scale,
            font_scale: scale,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LegacyDashColumnVertical {
    pub font_scale: f32,
    pub label_top_px: f32,
    pub time_top_px: f32,
}

/// legacyColumnVerticalFit(:356-386): 列级 union=max(labelH)+max(timeH)+gap;
/// gap 优先被吞(负余量小于 gap 只吃 gap 不缩字), 吞完才按 (labelH+timeH) 缩字。
pub fn legacy_column_vertical_fit(
    rows: &[LegacyDashRowInk],
    card_content_height_px: f32,
    min_scale: f32,
    row_gap_px: f32,
) -> LegacyDashColumnVertical {
    if rows.is_empty() || card_content_height_px <= 0.0 {
        return LegacyDashColumnVertical {
            font_scale: 1.0,
            label_top_px: 0.0,
            time_top_px: 0.0,
        };
    }
    let label_h = rows
        .iter()
        .map(effective_label_height)
        .fold(f32::NEG_INFINITY, f32::max);
    let time_h = rows
        .iter()
        .map(effective_time_height)
        .fold(f32::NEG_INFINITY, f32::max);
    let gap = row_gap_px.max(0.0);
    let union = label_h + time_h + gap;
    let slack = card_content_height_px - union;
    let (scale, effective_gap) = if slack >= 0.0 {
        (1.0, gap)
    } else if slack > -gap {
        (1.0, gap + slack)
    } else {
        let rest = card_content_height_px / (label_h + time_h);
        (rest.clamp(min_scale, 1.0), 0.0)
    };
    let scaled_label = label_h * scale;
    let top =
        ((card_content_height_px - (label_h + time_h) * scale - effective_gap) / 2.0).max(0.0);
    LegacyDashColumnVertical {
        font_scale: scale,
        label_top_px: top,
        time_top_px: top + scaled_label + effective_gap,
    }
}

// ---- 宽度公式(CellContent:68-176, 测量值注入; px→dp 除 density) ----

/// threeLineWidthDp(:68-101): 各行 inkWidth(u)×(targetLabelSp/12) 取最大,
/// /density + 2×pad×scale。
pub fn three_line_width_dp(
    rows: &[PeriodHeaderMetrics],
    hanging_units: f32,
    target_label_sp: f32,
    scale: f32,
    density: f32,
) -> f32 {
    let projection = target_label_sp / BASE_LABEL_SP;
    let mut max_group = 0.0f32;
    for m in rows {
        max_group = max_group.max(m.ink_width(hanging_units) * projection);
    }
    max_group / density + 2.0 * PERIOD_HEADER_CARD_PAD_DP * scale
}

/// legacyLineWidthDp(:110-135): dash 列几何(pad 0)/density + 2×pad×scale。
pub fn legacy_line_width_dp(rows: &[LegacyDashRowInk], scale: f32, density: f32) -> f32 {
    let geometry = legacy_dash_column_px(rows, 0.0);
    geometry.column_width_px / density + 2.0 * PERIOD_HEADER_CARD_PAD_DP * scale
}

/// legacyTimeWidthDp(:143-176): hideTime=false → dash/center 列宽;
/// hideTime=true → 最长标签+2pad, 下限 36×scale。
pub fn legacy_time_width_dp(
    label_widths_px: &[f32],
    rows: &[LegacyDashRowInk],
    scale: f32,
    density: f32,
    hide_time: bool,
    center_time: bool,
) -> f32 {
    if !hide_time {
        return if center_time {
            legacy_centered_column_px(rows, 0.0).column_width_px / density
                + 2.0 * PERIOD_HEADER_CARD_PAD_DP * scale
        } else {
            legacy_line_width_dp(rows, scale, density)
        };
    }
    let max_label = label_widths_px.iter().copied().fold(0.0f32, f32::max);
    let content = max_label / density + 2.0 * PERIOD_HEADER_CARD_PAD_DP * scale;
    content.max(36.0 * scale)
}

// ---- CellContent 决策面 ----

/// 三行守卫(:296-303): requiredH>availH 且两者>0 → availH/requiredH, 否则 1。
/// 字号×guard 后钳 0.1 由调用方(渲染层)执行。
pub fn three_line_guard_scale(avail_h_px: f32, required_h_px: f32) -> f32 {
    if required_h_px > avail_h_px && required_h_px > 0.0 && avail_h_px > 0.0 {
        avail_h_px / required_h_px
    } else {
        1.0
    }
}

/// hideTime 单行缩字(:411-413): cardH ∈ [1, labelH) 才缩, 钳底 0.6; 否则 1。
pub fn hide_time_font_scale(card_h_px: f32, label_h_px: f32) -> f32 {
    if label_h_px > 0.0 && card_h_px >= 1.0 && card_h_px < label_h_px {
        (card_h_px / label_h_px).max(0.6)
    } else {
        1.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InkUnionPlacement {
    pub time_left: f32,
    pub label_left: f32,
    pub width: f32,
}

/// ink union 居中(:322-334): 并集左缘归零, 盒宽=并集宽(钳 0), 外层双居中。
pub fn ink_union_placement(
    placement: &PeriodHeaderPlacement,
    time_max_w: f32,
    label_width: f32,
) -> InkUnionPlacement {
    let ink_left = placement.time_base_left.min(placement.label_left);
    let ink_right = (placement.time_base_left + time_max_w).max(placement.label_left + label_width);
    InkUnionPlacement {
        time_left: placement.time_base_left - ink_left,
        label_left: placement.label_left - ink_left,
        width: (ink_right - ink_left).max(0.0),
    }
}

/// legacy 单卡轴(:390-395): center → 卡宽一半; dash → max(label/2, timeLeft+dash/2)。
pub fn legacy_axis_x(row: &LegacyDashRowInk, center_time: bool, card_width_px: f32) -> f32 {
    if center_time {
        card_width_px / 2.0
    } else {
        (row.label_px / 2.0).max(row.time_left_px + row.dash_px / 2.0)
    }
}

/// legacy 行偏移(:441-449): 标签以轴居中; 时间串 dash 字形中心(或整串中心)坐轴。
pub fn legacy_row_offsets(row: &LegacyDashRowInk, axis_x: f32, center_time: bool) -> (f32, f32) {
    let label_left = axis_x - row.label_px / 2.0;
    let offset = if center_time {
        (row.time_left_px + row.dash_px + row.time_right_px) / 2.0
    } else {
        row.time_left_px + row.dash_px / 2.0
    };
    (label_left, axis_x - offset)
}
