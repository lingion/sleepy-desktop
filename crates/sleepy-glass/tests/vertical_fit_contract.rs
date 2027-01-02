//! 竖排统一字号/截断/极矮卡契约锁(对安卓 v1.1.0 基线 b356e2349
//! WeekGridWidgetProvider.kt)。
//!
//! 度量分离裁决(控制器): 本文件锁算法行为(token 边界/截断决策/字号
//! 选择/兜底触发),度量经 `Measure` 注入;黄金值 = Noto Sans SC 子集
//! 固定度量表(vertical_common,Regular 测单位高 / Bold 测截断,
//! 对基线双 Paint :688 vs :142/:782)。像素级对照归金像轨(CI)。
//!
//! 锁的不变量:
//! 1. 真实可用高不夹下限(:700-702 预算期,:772-775 绘制期——绘制期
//!    availCardH 不夹 0,基线两期口径差异照搬);
//! 2. 统一字号 = 全表最小 ideal 夹 [dp(11), min(headH×0.24, dp(13))]
//!    (:682-710),全表统一,不是逐卡独立;
//! 3. CJK 逐字贪心占高恒 charSize(:802-804),Latin≥2 整组不可拆
//!    (:807-812),PUNCT 逐字按实测宽(:814-819);
//! 4. 省略号占 1 字高(:796),尾部逐字回退(:827-830),清空则不画(:830);
//! 5. 极矮卡首字缩到 nameAvailH 夹 [1px, charSize],一律按 CJK 直立
//!    (:834-841)。

mod vertical_common;

use sleepy_glass::vertical::fit::{
    day_avail_width, fit_vertical_name, measure_unit_height, name_avail_height, name_budget,
    room_reserve, unified_char_size, CardBudget, FitTokenKind as FitTokenType, Measure,
};
use sleepy_glass::vertical::tokenize::tokenize_name;
use vertical_common::TableMeasure;

/// f32 位相等断言(几何/字号契约,禁用容差)。
fn close(actual: f32, expected: f32) {
    assert!(
        actual == expected,
        "actual={actual:?} expected={expected:?} (bits {:08x} vs {:08x})",
        actual.to_bits(),
        expected.to_bits()
    );
}

// ---- 契约 2: 统一字号 (:682-710) ----

#[test]
fn name_ceil_is_min_of_header_cap_and_width_cap() {
    // :684-687 nameMaxDp=min(headH*0.24, dp(13)); nameMaxPxByW=dayAvailW*0.92;
    // nameCeil=min(两者)。density=2: headH=dp(56)=112, dp(13)=26 → head cap 26.88→26。
    let avail_w = day_avail_width(40.0, 8.0, 16.0); // (40-16).max(dp8=16)=24
    close(avail_w, 24.0);
    let b = name_budget(112.0, avail_w, 26.0, 8.0, 22.0);
    close(b.name_ceil, 26.0f32.min(24.0f32 * 0.92f32)); // min(26, 22.08)=22.08
                                                        // dayAvailW 下限 dp(8):dayW=10 → (10-16).max(16)=16 → byW=14.72 < 26 → ceil=14.72。
    let avail_w = day_avail_width(10.0, 8.0, 16.0);
    close(avail_w, 16.0);
    let b = name_budget(112.0, avail_w, 26.0, 8.0, 22.0);
    close(b.name_ceil, 16.0f32 * 0.92f32);
}

#[test]
fn name_budget_density_2_625_matches_rounded_dp() {
    // dp()=round(v*density)(:273)。density=2.625: dp(4)=11 (10.5→11),
    // dp(11)=29 (28.875→29), dp(13)=34, headH=dp(56)=147 → cap 35.28→34。
    let b = name_budget(147.0, day_avail_width(100.0, 11.0, 21.0), 34.0, 11.0, 29.0);
    close(b.name_ceil, 34.0);
    close(b.name_min, 29.0);
}

#[test]
fn unified_size_is_table_min_not_per_card() {
    // :690-710 全表最小 ideal。两卡:高数(2字,大卡)与
    // 马克思主义基本原理(9字,小卡)——统一号由小卡决定,大卡同用。
    // density=2: pad=8, nameMin=22, nameCeil=26。
    let b = name_budget(112.0, day_avail_width(60.0, 8.0, 16.0), 26.0, 8.0, 22.0);
    // 卡1: cardH=200 → avail=184, unit("高数")=2 → ideal=92→clamp 26。
    // 卡2: cardH=100 → avail=84, unit=9 → ideal=84/9≈9.33→clamp 22。
    let cards = vec![
        CardBudget {
            name: "高数".to_string(),
            card_height: 200.0,
            has_room: false,
        },
        CardBudget {
            name: "马克思主义基本原理".to_string(),
            card_height: 100.0,
            has_room: false,
        },
    ];
    let size = unified_char_size(&b, &cards, false, &TableMeasure::REGULAR);
    close(size, 22.0); // min(26, 22) = 22 全表统一
}

#[test]
fn empty_table_unified_size_is_ceil() {
    // :691 minIdeal 初始=上限,无课程时保持。
    let b = name_budget(112.0, day_avail_width(60.0, 8.0, 16.0), 26.0, 8.0, 22.0);
    close(
        unified_char_size(&b, &[], false, &TableMeasure::REGULAR),
        26.0,
    );
}

#[test]
fn latin_rotation_saves_unit_height_so_unified_can_be_larger() {
    // :703-706 token 单位高度:Latin 组旋转后占高=组宽(textSize=1 实测)。
    // "AB" regular advance A=0.608 B=0.657 → unit=1.265 < 2 字。
    let tokens = tokenize_name("AB", false);
    let unit = measure_unit_height(&tokens, &TableMeasure::REGULAR);
    close(unit, 0.608 + 0.657);
    // 同高卡:2 CJK unit=2 vs Latin unit=1.265 → ideal 更大 → 统一号更大。
    let b = name_budget(112.0, day_avail_width(60.0, 8.0, 16.0), 26.0, 8.0, 22.0);
    let cjk = vec![CardBudget {
        name: "高数".to_string(),
        card_height: 60.0,
        has_room: false,
    }];
    let latin = vec![CardBudget {
        name: "AB".to_string(),
        card_height: 60.0,
        has_room: false,
    }];
    let s1 = unified_char_size(&b, &cjk, false, &TableMeasure::REGULAR);
    let s2 = unified_char_size(&b, &latin, false, &TableMeasure::REGULAR);
    assert!(s2 > s1);
    // avail=44; ideal_cjk=44/2=22; ideal_latin=44/1.265≈34.78→clamp 26。
    close(s1, 22.0);
    close(s2, 26.0);
}

#[test]
fn unit_height_floor_is_1px() {
    // :705 coerceAtLeast(1f)。空 token 列表 unit=0→夹 1。
    let tokens = tokenize_name(" ", false);
    assert!(tokens.is_empty());
    close(measure_unit_height(&tokens, &TableMeasure::REGULAR), 0.0);
    let b = name_budget(112.0, day_avail_width(60.0, 8.0, 16.0), 26.0, 8.0, 22.0);
    let cards = vec![CardBudget {
        name: " ".to_string(),
        card_height: 60.0,
        has_room: false,
    }];
    // avail=44, unit 夹 1 → ideal=44 → clamp 26(不是除零)。
    close(
        unified_char_size(&b, &cards, false, &TableMeasure::REGULAR),
        26.0,
    );
}

// ---- 契约 1: 真实可用高 (:700-702, :772-775) ----

#[test]
fn room_reserve_is_min_of_fixed_and_35pct() {
    // :701/:774 (nameMin*0.7).min(availCardH*0.35);无 room 为 0。
    close(room_reserve(22.0, 184.0, false), 0.0);
    // min(15.4, 64.4)=15.4
    close(room_reserve(22.0, 184.0, true), 22.0f32 * 0.7f32);
    // 矮卡: avail=20 → min(15.4, 7)=7
    close(room_reserve(22.0, 20.0, true), 7.0);
}

#[test]
fn budget_period_clamps_negative_to_zero_but_paint_period_does_not() {
    // 预算期 :700 availCardHPre=(cardH-2pad).max(0)。
    close(name_avail_height(4.0, 8.0, 22.0, true, true), 0.0);
    // 绘制期 :772 availCardH 不夹 0(:775 nameAvailH 夹 0):
    // cardH=4, pad=8 → avail=-12, roomReserve=min(15.4, -4.2)=-4.2,
    // nameAvailH=(-12-(-4.2)).max(0)=0。中间负值照搬,最终仍 0。
    close(name_avail_height(4.0, 8.0, 22.0, true, false), 0.0);
    // 无 room 时绘制期同样最终夹 0。
    close(name_avail_height(4.0, 8.0, 22.0, false, false), 0.0);
    // 正常卡两期同值:cardH=100, pad=8 → avail=84, reserve=min(15.4,29.4)=15.4。
    close(
        name_avail_height(100.0, 8.0, 22.0, true, true),
        84.0f32 - (22.0f32 * 0.7f32),
    );
    close(
        name_avail_height(100.0, 8.0, 22.0, true, false),
        84.0f32 - (22.0f32 * 0.7f32),
    );
}

// ---- 契约 3+4: 贪心截断 (:787-831) ----

/// 用固定 charSize 直接测截断(绕开统一字号选择,锁贪心本身)。
fn fit_at(
    name: &str,
    avail: f32,
    size: f32,
    vert: bool,
) -> sleepy_glass::vertical::fit::VerticalFit {
    fit_vertical_name(name, avail, size, vert, &TableMeasure::BOLD)
}

#[test]
fn cjk_greedy_truncates_at_exact_boundary() {
    // :802 cumH+charSize > nameAvailH 才断(等于边界放得下)。
    // charSize=11, "高等数学" 4字: avail=44 恰好放满,无省略号。
    let f = fit_at("高等数学", 44.0, 11.0, false);
    assert!(!f.truncated);
    assert!(!f.show_ellipsis);
    assert_eq!(f.drawn.len(), 4);
    close(f.cum_height, 44.0);
    // avail=43.9 → 第4字放不下 → 截断;省略号占 11 → 回退到 2字+…(22+11=33≤43.9,
    // 3字+…=44>43.9)。
    let f = fit_at("高等数学", 43.9, 11.0, false);
    assert!(f.truncated);
    assert!(f.show_ellipsis);
    assert_eq!(f.drawn.len(), 2);
    close(f.cum_height, 22.0);
    close(f.block_height, 33.0);
}

#[test]
fn cjk_char_height_is_size_not_measured_advance() {
    // :802-804 CJK 占高恒 charSize(不 measureText)。
    // "高数A" → A 单字改判 CJK → 3×11=33,与 A 的 advance 0.641 无关。
    let f = fit_at("高数A", 100.0, 11.0, false);
    assert_eq!(f.drawn.len(), 3);
    close(f.cum_height, 33.0);
    for d in &f.drawn {
        close(d.height, 11.0);
        close(d.size, 11.0);
    }
}

#[test]
fn latin_group_is_atomic_never_split() {
    // :807-812 Latin 整组 tokH=measureText(text) (Bold)。
    // "Web" bold=2.14×11=23.54。avail=23.54 恰好放得下。
    let f = fit_at("Web", 2.14 * 11.0, 11.0, false);
    assert!(!f.truncated);
    assert_eq!(f.drawn.len(), 1);
    assert_eq!(f.drawn[0].kind, FitTokenType::Latin);
    assert_eq!(f.drawn[0].text, "Web");
    close(
        f.drawn[0].height,
        (0.915f32 + 0.581f32 + 0.644f32) * 11.0f32,
    );
    // 差一丝 → 整组放不下即断,首组即断 → drawn 空 → 极矮兜底接管(见下)。
    // 用带前缀 CJK 的名字验证"整组不进,前缀保留"。
    let f = fit_at("学Web", 11.0 + 2.14 * 11.0 - 0.1, 11.0, false);
    assert!(f.truncated);
    // cum=11, +23.54=34.54 > 34.44 → 断;省略号 11 → 11+11=22 ≤ 34.44 → 保留"学"+…
    assert!(f.show_ellipsis);
    assert_eq!(f.drawn.len(), 1);
    assert_eq!(f.drawn[0].text, "学");
}

#[test]
fn punct_height_is_measured_advance_not_size() {
    // :814-819 PUNCT 逐字 chW=measureText(ch)。'(' bold=0.378。
    // "体(一)" → 体(11) + ((4.158) + 一(11) + )(4.158)。
    let f = fit_at("体(一)", 100.0, 11.0, false);
    assert_eq!(f.drawn.len(), 4);
    close(f.drawn[1].height, 0.378f32 * 11.0f32);
    // 与实现同序累加(体11 → (4.158 → 一11 → )4.158),f32 加法不可结合。
    let expected = ((11.0f32 + 0.378f32 * 11.0f32) + 11.0f32) + 0.378f32 * 11.0f32;
    close(f.cum_height, expected);
    // 截断在 punct 上:avail=11+0.378*11-0.1 → '体'进,'('断;
    // 省略号 11 → 回退掉'体' → drawn 空 → showEllipsis=false → 极矮兜底。
    let f = fit_at("体(一)", 11.0 + 0.378 * 11.0 - 0.1, 11.0, false);
    assert!(f.truncated);
    assert!(!f.show_ellipsis);
    // 兜底:首字'体'按 CJK,tinySize=avail.coerceIn(1,11)=avail。
    assert_eq!(f.drawn.len(), 1);
    assert_eq!(f.drawn[0].text, "体");
}

#[test]
fn ellipsis_backoff_removes_from_tail_until_it_fits() {
    // :824-830 尾部逐字回退。"高等数学AB" avail=40:
    // 高11 等22 数33 学44>40 断 → drawn=3, cum=33;33+11=44>40 → 退"数"→22;
    // 22+11=33≤40 → 保留2字+…
    let f = fit_at("高等数学AB", 40.0, 11.0, false);
    assert!(f.truncated);
    assert!(f.show_ellipsis);
    assert_eq!(f.drawn.len(), 2);
    close(f.block_height, 33.0);
}

#[test]
fn ellipsis_char_depends_on_scheme() {
    // :795 useVertForms ? '︙' : '…'。
    let f = fit_at("高等数学", 40.0, 11.0, false);
    assert_eq!(f.ellipsis_char, '…');
    let f = fit_at("高等数学", 40.0, 11.0, true);
    assert_eq!(f.ellipsis_char, '︙');
    // 省略号占高恒 charSize(:796),两方案同值。
    close(f.ellipsis_height, 11.0);
}

#[test]
fn all_backed_off_means_no_ellipsis_and_tiny_fallback() {
    // :830 drawn 清空 → showEllipsis=false;:834 兜底接管。
    // "AB" avail=10:Latin 组 1.297*11≈14.3>10 → 断,drawn 空 → 兜底。
    let f = fit_at("AB", 10.0, 11.0, false);
    assert!(f.truncated);
    assert!(!f.show_ellipsis);
    assert_eq!(f.drawn.len(), 1);
}

// ---- 契约 5: 极矮卡兜底 (:834-841) ----

#[test]
fn tiny_card_first_char_scales_to_avail() {
    // :835 tinySize=avail.coerceIn(1, charSize);:837 tinyH=measureText(首字)。
    // "高数" avail=5, charSize=11 → tinySize=5, tinyH=Bold("高")*5=5。
    let f = fit_at("高数", 5.0, 11.0, false);
    assert_eq!(f.drawn.len(), 1);
    assert_eq!(f.drawn[0].text, "高");
    close(f.drawn[0].size, 5.0);
    close(f.drawn[0].height, 5.0);
    close(f.cum_height, 5.0);
    assert!(!f.show_ellipsis);
}

#[test]
fn tiny_size_floor_is_1px_even_at_zero_avail() {
    // :835 coerceIn(1f, charSize) 下限 1px:avail=0 → tinySize=1。
    let f = fit_at("高数", 0.0, 11.0, false);
    assert_eq!(f.drawn.len(), 1);
    close(f.drawn[0].size, 1.0);
    close(f.drawn[0].height, 1.0); // Bold "高" advance 1.0 × 1
}

#[test]
fn tiny_fallback_renders_first_char_as_cjk_even_if_latin() {
    // :838 兜底一律 DrawnToken(TT.CJK, ...)——首字是 Latin 组首字符也直立。
    let f = fit_at("Web", 3.0, 11.0, false);
    assert_eq!(f.drawn.len(), 1);
    assert_eq!(f.drawn[0].kind, FitTokenType::Cjk);
    assert_eq!(f.drawn[0].text, "W");
    close(f.drawn[0].size, 3.0);
    close(f.drawn[0].height, 0.915f32 * 3.0f32); // Bold W advance × tinySize
}

#[test]
fn tiny_fallback_measures_at_tiny_size_not_char_size() {
    // :836-837 p.textSize=tinySize 后才 measureText——用 Bold 表验证线性缩放。
    let f = fit_at("A高", 2.0, 11.0, false);
    // 首字 A(单字 Latin→CJK token,但兜底取 tokens[0].text.first()='A')。
    assert_eq!(f.drawn[0].text, "A");
    close(f.drawn[0].height, 0.641f32 * 2.0f32);
}

#[test]
fn empty_name_produces_no_tokens_no_fallback() {
    // :834 tokens.isNotEmpty() 才兜底。
    let f = fit_at("", 5.0, 11.0, false);
    assert!(f.drawn.is_empty());
    assert!(!f.show_ellipsis);
    close(f.cum_height, 0.0);
    let f = fit_at(" \n ", 5.0, 11.0, false);
    assert!(f.drawn.is_empty());
}

// ---- 方案B 消费点核对 (契约 7) ----

#[test]
fn scheme_b_mapped_punct_draws_upright_as_cjk() {
    // :985 替换后归 CJK → :802-804 占高恒 charSize(不再是 0.378 实测)。
    // "体(一)" vert=true → "体︵一︶" 全 CJK,4×11=44。
    let f = fit_at("体(一)", 100.0, 11.0, true);
    assert_eq!(f.drawn.len(), 4);
    close(f.cum_height, 44.0);
    for d in &f.drawn {
        assert_eq!(d.kind, FitTokenType::Cjk);
    }
    // 方案A' 同输入 22+8.316=30.316(对比锁定开关生效)。
    let f = fit_at("体(一)", 100.0, 11.0, false);
    // 与实现同序累加(体11 → (4.158 → 一11 → )4.158),f32 加法不可结合。
    let expected = ((11.0f32 + 0.378f32 * 11.0f32) + 11.0f32) + 0.378f32 * 11.0f32;
    close(f.cum_height, expected);
}

#[test]
fn scheme_b_unmapped_punct_still_rotates_with_measured_width() {
    // '、' 不在 VERT_FORM_MAP → 仍 PUNCT,Bold advance 1.0。
    let f = fit_at("高、数", 100.0, 11.0, true);
    assert_eq!(f.drawn.len(), 3);
    assert_eq!(f.drawn[1].kind, FitTokenType::Punct);
    close(f.drawn[1].height, 11.0);
}

// ---- 度量注入本身 ----

#[test]
fn measure_trait_is_the_only_font_dependency() {
    // 换一个假度量(所有字符宽 0.5)验证算法完全由注入决定。
    struct Half;
    impl Measure for Half {
        fn measure_text(&self, text: &str, text_size: f32) -> f32 {
            text.chars().count() as f32 * 0.5 * text_size
        }
    }
    // "AB" Latin 组 → 2×0.5×11=11 → avail=11 恰好放得下。
    let f = fit_vertical_name("AB", 11.0, 11.0, false, &Half);
    assert!(!f.truncated);
    close(f.drawn[0].height, 11.0);
}

#[test]
fn regular_vs_bold_tables_differ_so_dual_paint_is_real() {
    // 基线 :688 measurePaint 无 typeface(NORMAL),:142/:782 BOLD。
    // 两表 advance 不同 → 单位高与截断宽不可混用同一张表。
    let unit_regular = TableMeasure::REGULAR.measure_text("Web", 1.0);
    let width_bold = TableMeasure::BOLD.measure_text("Web", 1.0);
    close(unit_regular, 0.878f32 + 0.554f32 + 0.618f32);
    close(width_bold, 0.915f32 + 0.581f32 + 0.644f32);
    assert!(unit_regular != width_bold);
}

#[test]
fn unified_size_feeds_paint_consistently() {
    // issue#26 (:674-675): 预算与绘制用同一个名字。端到端:统一号 22 时
    // "高等数学" 在 avail=84 放 3字+…(66+22=88>84 → 2字+…=66)。
    let b = name_budget(112.0, day_avail_width(60.0, 8.0, 16.0), 26.0, 8.0, 22.0);
    let cards = vec![CardBudget {
        name: "高等数学".to_string(),
        card_height: 100.0,
        has_room: true,
    }];
    let size = unified_char_size(&b, &cards, false, &TableMeasure::REGULAR);
    // avail=84-15.4=68.6; unit=4 → ideal=17.15 → clamp 22。
    close(size, 22.0);
    let avail = name_avail_height(100.0, 8.0, 22.0, true, false);
    close(avail, 84.0f32 - (22.0f32 * 0.7f32));
    let f = fit_at("高等数学", avail, size, false);
    // 22×3=66≤68.6, 第4字 88>68.6 断;省略号 22 → 66+22=88>68.6 → 退1字
    // → 44+22=66≤68.6 → 2字+…
    assert!(f.show_ellipsis);
    assert_eq!(f.drawn.len(), 2);
    close(f.block_height, 66.0);
}
