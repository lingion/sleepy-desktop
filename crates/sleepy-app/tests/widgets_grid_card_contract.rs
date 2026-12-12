//! WeekGridWidgetProvider 整卡编排纯逻辑(b356e2349)契约测试。
//! 基线 WidgetDegradationLadderTest 网格几何 6 用例逐值(roomLabel 2 + 40/80/600
//! 三档 + 餐段等高行); tokenizer/单位高/贪心截断/统一字号为自建契约锁
//! (基线在 renderBitmap 内联, 无专属 JVM 单测), 测量以闭包注入。

use std::collections::HashSet;
use sleepy_app::widgets::grid_card::{
    card_alpha, is_dark_on, meal_break_band_px, measure_unit_height, name_ceiling,
    room_label_text, span_height_px, text_color_on, tokenize_name, truncate_name_tokens,
    unified_char_size, week_grid_body_geom_px, week_grid_color_band, week_grid_room_label_layout,
    week_grid_row_top_px, CardNameInput, NameTokenType,
};

fn bits_eq(a: f32, b: f32) -> bool {
    a.to_bits() == b.to_bits()
}

// ---- 基线 WidgetDegradationLadderTest 网格几何 ----

#[test]
fn weekgrid_room_label_stays_inside_reserve_band_on_short_cards() {
    let (size, baseline) = week_grid_room_label_layout(30.0, 4.0, 2.0, 5.0);
    assert!(size <= 2.0 / 1.1);
    assert!(baseline >= 30.0 - 4.0 - size);
}

#[test]
fn weekgrid_room_label_keeps_requested_size_when_reserve_sufficient() {
    let (size, baseline) = week_grid_room_label_layout(100.0, 4.0, 12.0, 6.0);
    assert!(bits_eq(size, 6.0));
    assert!((baseline - (100.0 - 4.0 - 6.0 * 0.3)).abs() < 0.001);
}

#[test]
fn weekgrid_40dp_height_falls_to_color_band_tier() {
    for density in [2.0f32, 3.0] {
        for max_node in [8, 12] {
            let (body_h, slot_h) =
                week_grid_body_geom_px((40.0 * density) as i32, density, max_node, 0, 1.0);
            assert!(body_h >= (20.0 * density) as i32, "bodyH 地板 20dp");
            assert!(slot_h >= 3.0 * density, "slotH 地板 3dp");
            assert!(week_grid_color_band(slot_h, density), "40dp 高必色带 d={density} n={max_node}");
        }
    }
}

#[test]
fn weekgrid_80dp_height_still_color_band_tier() {
    for density in [2.0f32, 3.0] {
        let (_, slot_h) = week_grid_body_geom_px((80.0 * density) as i32, density, 12, 0, 1.0);
        assert!(week_grid_color_band(slot_h, density), "70x80 中档仍色带");
    }
}

#[test]
fn weekgrid_600dp_height_is_normal_tier_with_time_labels() {
    for density in [2.0f32, 3.0] {
        let (_, slot_h) = week_grid_body_geom_px((600.0 * density) as i32, density, 12, 0, 1.0);
        assert!(!week_grid_color_band(slot_h, density), "600dp 大档必常规");
        assert!(slot_h > 18.0 * density, "时间列阈值 slotH>18dp");
    }
}

#[test]
fn weekgrid_meal_break_keeps_rigid_equal_height_rows_and_adds_fixed_band() {
    let (normal_body, normal_slot) = week_grid_body_geom_px(1200, 2.0, 12, 0, 1.0);
    let (break_body, break_slot) = week_grid_body_geom_px(1200, 2.0, 12, 1, 1.0);
    assert_eq!(normal_body, break_body, "body 边界不受开关影响");
    assert!(break_slot < normal_slot, "带厚由全体行均摊");
    assert!(normal_slot - break_slot < 0.05 * normal_slot, "均摊幅度有限");
    assert!(bits_eq(meal_break_band_px(2.0, 1.0), 48.0), "24x2x1=48px");
    let gap = 3.0f32; // (1.5*2).roundToInt()
    let band = meal_break_band_px(2.0, 1.0);
    let body_top = 100.0f32;
    let breaks: HashSet<i32> = [3].into_iter().collect();
    let top = |i: i32| week_grid_row_top_px(body_top, gap, break_slot, i, &breaks, band);
    let h0 = top(1) - top(0) - gap;
    let h3 = top(4) - top(3) - gap - band;
    assert!((h0 - h3).abs() < 0.001, "所有行等高(含跨带行)");
    assert!((break_slot + band + gap - (top(4) - top(3))).abs() < 0.001, "带厚只落在行间空隙");
    assert!((body_top + gap + 2.0 * (break_slot + gap) - top(2)).abs() < 0.001, "无带行距旧语义");
}

// ---- 色带阈值边界(自建) ----

#[test]
fn color_band_threshold_is_strictly_below_9dp_rounded() {
    assert!(week_grid_color_band(17.9, 2.0));
    assert!(!week_grid_color_band(18.0, 2.0), "恰 9dp 不切色带");
}

#[test]
fn span_height_clamps_to_max_node_and_floor_one() {
    // slotH=80 gap=3, startIdx=0 step=4 maxNode=12 → 4*80+3*3=329。
    assert!(bits_eq(span_height_px(80.0, 3.0, 0, 4, 12), 329.0));
    // 越界 step 截到 maxNode: startIdx=10 step=5 maxNode=12 → rows=2 → 163。
    assert!(bits_eq(span_height_px(80.0, 3.0, 10, 5, 12), 163.0));
    // rows=0 → 地板 1。
    assert!(bits_eq(span_height_px(80.0, 3.0, 12, 1, 12), 1.0));
}

// ---- 卡片透明度/文字色(自建, 基线 renderBitmap 内联) ----

#[test]
fn card_alpha_follows_colorless_and_grey_matrix() {
    assert_eq!(card_alpha(true, true), 153);
    assert_eq!(card_alpha(true, false), 255);
    assert_eq!(card_alpha(false, true), 120);
    assert_eq!(card_alpha(false, false), 200);
}

#[test]
fn text_color_switches_on_055_luma_threshold() {
    assert!(is_dark_on(0xFF6750A4), "紫底暗 → 白字");
    assert!(!is_dark_on(0xFFFFFFFF));
    assert_eq!(text_color_on(0xFF6750A4), 0xFFFFFFFF);
    assert_eq!(text_color_on(0xFFFFFFFF), 0xFF1D1B20);
}

// ---- 课名 tokenizer(自建, 基线 v21 内联) ----

#[test]
fn tokenize_groups_cjk_runs_and_rotates_latin_runs_of_two_plus() {
    let tokens = tokenize_name("高数AB", false);
    assert_eq!(tokens.len(), 2);
    assert_eq!(tokens[0].token_type, NameTokenType::Cjk);
    assert_eq!(tokens[0].text, "高数");
    assert_eq!(tokens[1].token_type, NameTokenType::Latin);
    assert_eq!(tokens[1].text, "AB");
}

#[test]
fn tokenize_single_latin_stays_upright_as_cjk() {
    let tokens = tokenize_name("A", false);
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].token_type, NameTokenType::Cjk);
    assert_eq!(tokens[0].text, "A");
}

#[test]
fn tokenize_strips_newline_and_space_before_scan() {
    let tokens = tokenize_name("高 数\nAB", false);
    assert_eq!(tokens.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), vec!["高数", "AB"]);
    assert!(tokenize_name(" \n", false).is_empty());
}

#[test]
fn tokenize_punct_rotates_in_plan_a_and_maps_to_vertical_forms_in_plan_b() {
    // 方案A': 括号保持原样归 PUNCT; 单字拉丁 A 改判 CJK 直立。
    let a = tokenize_name("高数(A)", false);
    assert_eq!(
        a.iter().map(|t| (t.token_type, t.text.as_str())).collect::<Vec<_>>(),
        vec![
            (NameTokenType::Cjk, "高数"),
            (NameTokenType::Punct, "("),
            (NameTokenType::Cjk, "A"),
            (NameTokenType::Punct, ")"),
        ]
    );
    // 方案B: 括号替换为 Vertical Forms(U+FE35/FE36) → 归 CJK 直立并入相邻 run。
    let b = tokenize_name("高数(A)", true);
    assert_eq!(
        b.iter().map(|t| (t.token_type, t.text.as_str())).collect::<Vec<_>>(),
        vec![
            (NameTokenType::Cjk, "高数\u{FE35}"),
            (NameTokenType::Cjk, "A"),
            (NameTokenType::Cjk, "\u{FE36}"),
        ]
    );
}

#[test]
fn measure_unit_height_counts_cjk_as_one_and_latin_as_group_width() {
    // 单位字号测宽: 每字符 0.6。CJK 2 字 = 2.0; LATIN "AB" 组宽 1.2。
    let tokens = tokenize_name("高数AB", false);
    let h = measure_unit_height(&tokens, |s| 0.6 * s.chars().count() as f32);
    assert!((h - 3.2).abs() < 1e-5);
    // PUNCT 逐字测宽。
    let tokens = tokenize_name("、、", false);
    let h = measure_unit_height(&tokens, |s| 0.6 * s.chars().count() as f32);
    assert!((h - 1.2).abs() < 1e-5);
}

// ---- 统一字号预算(自建, 基线 v20b/v22 内联) ----

#[test]
fn name_ceiling_caps_at_day_header_font_and_width_budget() {
    // headH=112(d56x2), dp13=26 → nameMaxDp=min(112*0.24=26.88, 26)=26;
    // dayW=60 pad=4 → dayAvailW=52 → 52*0.92=47.84 → ceil=min(26,47.84)=26。
    assert!(bits_eq(name_ceiling(112.0, 60.0, 4.0, 2.0), 26.0));
    // 极窄列: dayW=20 → avail=max(12, dp8=16)=16 → 16*0.92=14.72 < 26。
    assert!(bits_eq(name_ceiling(112.0, 20.0, 4.0, 2.0), 14.72));
}

#[test]
fn unified_char_size_takes_min_ideal_across_cards_with_floor() {
    // cardH=100 pad=4 hasRoom=true unitH=4: avail=92, reserve=min(22*0.7=15.4,
    // 92*0.35=32.2)=15.4 → nameAvail=76.6 → ideal=19.15 → 钳下限 22。
    let cards = [CardNameInput { card_h: 100.0, has_room: true, unit_h: 4.0 }];
    assert!(bits_eq(unified_char_size(&cards, 4.0, 22.0, 26.0), 22.0));
    // 高卡: cardH=300 → avail=292, reserve=min(15.4,102.2)=15.4 → 276.6/4=69.15
    // → 钳上限 26; 与矮卡同表取最小 22。
    let cards = [
        CardNameInput { card_h: 300.0, has_room: true, unit_h: 4.0 },
        CardNameInput { card_h: 100.0, has_room: true, unit_h: 4.0 },
    ];
    assert!(bits_eq(unified_char_size(&cards, 4.0, 22.0, 26.0), 22.0));
    // 空表 → 上限。
    assert!(bits_eq(unified_char_size(&[], 4.0, 22.0, 26.0), 26.0));
}

// ---- v22 字符级贪心截断(自建) ----

fn measure_at(text: &str, size: f32) -> f32 {
    size * text.chars().count() as f32
}

#[test]
fn truncate_cjk_greedily_then_makes_room_for_ellipsis() {
    let tokens = tokenize_name("高等数学", false);
    let out = truncate_name_tokens(&tokens, 10.0, 35.0, measure_at);
    // 3 字 cum30, 第 4 字 40>35 截断; 30+10>35 → 尾退一字 → 2 字 + 省略号。
    assert_eq!(out.drawn.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), vec!["高", "等"]);
    assert!(out.show_ellipsis);
    assert!(bits_eq(out.cum_h, 20.0));
}

#[test]
fn truncate_fits_all_without_ellipsis() {
    let tokens = tokenize_name("高数", false);
    let out = truncate_name_tokens(&tokens, 10.0, 25.0, measure_at);
    assert_eq!(out.drawn.len(), 2);
    assert!(!out.show_ellipsis);
    assert!(bits_eq(out.cum_h, 20.0));
}

#[test]
fn truncate_latin_group_is_atomic() {
    // LATIN "AB" 组宽 20(charSize10x2字), avail=25: CJK 高 10 + 组 20 = 30 > 25
    // → 组整体截断; 尾退腾省略号: 10+10=20<=25 → ["高"]+…。
    let tokens = tokenize_name("高AB", false);
    let out = truncate_name_tokens(&tokens, 10.0, 25.0, measure_at);
    assert_eq!(out.drawn.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), vec!["高"]);
    assert!(out.show_ellipsis);
}

#[test]
fn truncate_tiny_card_scales_first_glyph_instead_of_blank() {
    let tokens = tokenize_name("高数", false);
    let out = truncate_name_tokens(&tokens, 10.0, 5.0, measure_at);
    // 连一个最小字都放不下 → 首字缩到 5 号, 不画省略号。
    assert_eq!(out.drawn.len(), 1);
    assert_eq!(out.drawn[0].text, "高");
    assert!(bits_eq(out.drawn[0].size, 5.0));
    assert!(bits_eq(out.drawn[0].h, 5.0));
    assert!(!out.show_ellipsis);
}

#[test]
fn truncate_empty_tokens_yield_empty_output() {
    let out = truncate_name_tokens(&[], 10.0, 35.0, measure_at);
    assert!(out.drawn.is_empty());
    assert!(!out.show_ellipsis);
}

// ---- 教室角标截断(自建, 基线 renderBitmap 内联) ----

#[test]
fn room_label_truncates_by_half_em_width_budget() {
    // availRoomW=40 roomSize=10 → maxChars=(40/5.5).toInt()=7 → take(6)+…。
    assert_eq!(room_label_text("ABCDEFGH", 40.0, 10.0), "ABCDEF…");
    // 放得下 → 原样(去空白换行)。
    assert_eq!(room_label_text("A 2\n01", 200.0, 10.0), "A201");
    // 极窄 → maxChars 地板 2 → take(1)+…。
    assert_eq!(room_label_text("ABCD", 1.0, 10.0), "A…");
}
