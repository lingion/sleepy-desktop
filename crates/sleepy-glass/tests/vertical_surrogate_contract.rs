//! 增补平面(代理对)字符三层路径锁 — glass-4 修复轮 1 FINDING 1。
//!
//! 移植分歧声明(fit.rs 移植边界注释 + 报告 §7.1):基线贪心按 Kotlin
//! Char(UTF-16 码元)迭代,增补平面字符会被拆成两个代理半字;Rust
//! String 无法表示孤立代理,本移植按 Unicode 标量迭代。分歧只声明
//! 不锁会静默漂移,本文件把移植侧实际行为钉死在三层:
//! ① tokenize_name: 增补字符落 else→CJK(:990),整标量单 token 不拆;
//! ② fit_vertical_name: 贪心按整标量进出(截断边界/极矮兜底首字);
//! ③ measure_unit_height: 仍按 UTF-16 码元计数(:1015),增补字符计 2。
//!
//! 红绿证据(修复轮):实现行为已与断言一致,红用临时变异证明用例
//! 咬合(把 encode_utf16().count() 变异为 chars().count() → ③ 两例红),
//! 还原后全绿;命令与输出见报告 Fix round 1。

mod vertical_common;

use sleepy_glass::vertical::fit::{
    day_avail_width, fit_vertical_name, measure_unit_height, name_budget, unified_char_size,
    CardBudget,
};
use sleepy_glass::vertical::tokenize::{tokenize_name, TokenType};
use vertical_common::TableMeasure;

fn close(actual: f32, expected: f32) {
    assert!(
        actual == expected,
        "actual={actual:?} expected={expected:?} (bits {:08x} vs {:08x})",
        actual.to_bits(),
        expected.to_bits()
    );
}

// ---- ① token 化:整标量单 token 不拆 ----

#[test]
fn astral_char_falls_to_cjk_else_branch_as_whole_scalar() {
    // 🀄 U+1F004 不在 is_cjk 三段区间,也非 Latin/PUNCT → else→CJK(:990)。
    // Rust 侧一个标量一个 char,与相邻 CJK 并成同一 run,不拆半字。
    let tokens = tokenize_name("高🀄数", false);
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].kind, TokenType::Cjk);
    assert_eq!(tokens[0].text, "高🀄数");
    // chars 计数 3,UTF-16 计数 4 — token 文本保整标量。
    assert_eq!(tokens[0].text.chars().count(), 3);
    assert_eq!(tokens[0].text.encode_utf16().count(), 4);
}

#[test]
fn consecutive_astral_chars_merge_into_one_cjk_run() {
    let tokens = tokenize_name("🀄🀄", false);
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].kind, TokenType::Cjk);
    assert_eq!(tokens[0].text, "🀄🀄");
    // 方案B 不影响增补字符(不在 VERT_FORM_MAP)。
    let tokens = tokenize_name("🀄(一)", true);
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].text, "🀄︵一︶");
}

// ---- ② 贪心:整标量进出 ----

#[test]
fn greedy_counts_astral_scalar_as_one_char_height() {
    // 移植侧行为:🀄 整标量占 1×charSize(基线会拆两个半字各占
    // charSize,分歧已声明)。avail=33 恰好放 3 个标量。
    let f = fit_vertical_name("高🀄数", 33.0, 11.0, false, &TableMeasure::BOLD);
    assert!(!f.truncated);
    assert_eq!(f.drawn.len(), 3);
    assert_eq!(f.drawn[1].text, "🀄");
    close(f.drawn[1].height, 11.0);
    close(f.cum_height, 33.0);
    // 差一丝 → 第 3 标量断;省略号回退:22+11>32.9 → 退🀄 → 11+11≤32.9。
    let f = fit_vertical_name("高🀄数", 32.9, 11.0, false, &TableMeasure::BOLD);
    assert!(f.truncated);
    assert!(f.show_ellipsis);
    assert_eq!(f.drawn.len(), 1);
    assert_eq!(f.drawn[0].text, "高");
}

#[test]
fn astral_scalar_enters_or_breaks_as_a_whole_never_half() {
    // avail=22:高+🀄 恰好放满(cum=22),数断;回退退🀄 后 11+11=22≤22。
    let f = fit_vertical_name("高🀄数", 22.0, 11.0, false, &TableMeasure::BOLD);
    assert!(f.truncated);
    assert_eq!(f.drawn.len(), 1);
    close(f.block_height, 22.0);
    // 🀄 单独成卡:avail=11 整标量恰好放进(半字拆分会画 2 个 token)。
    let f = fit_vertical_name("🀄", 11.0, 11.0, false, &TableMeasure::BOLD);
    assert!(!f.truncated);
    assert_eq!(f.drawn.len(), 1);
    assert_eq!(f.drawn[0].text, "🀄");
    close(f.drawn[0].height, 11.0);
}

#[test]
fn tiny_fallback_first_char_is_whole_astral_scalar() {
    // :837 tokens[0].text.first():移植侧取整标量 🀄,不是高代理半字。
    let f = fit_vertical_name("🀄数", 3.0, 11.0, false, &TableMeasure::BOLD);
    assert_eq!(f.drawn.len(), 1);
    assert_eq!(f.drawn[0].text, "🀄");
    assert_eq!(f.drawn[0].kind, TokenType::Cjk);
    close(f.drawn[0].size, 3.0);
    // mock 表缺 🀄 字形 → 兜底满宽 1.0×3(只锁算术,不锁字体行为)。
    close(f.drawn[0].height, 3.0);
}

// ---- ③ 单位高:仍按 UTF-16 码元计数(:1015) ----

#[test]
fn unit_height_counts_astral_as_two_utf16_units() {
    // "高🀄数":chars=3,UTF-16=4 → unit=4(基线 String.length 口径)。
    let tokens = tokenize_name("高🀄数", false);
    close(measure_unit_height(&tokens, &TableMeasure::REGULAR), 4.0);
    let tokens = tokenize_name("🀄", false);
    close(measure_unit_height(&tokens, &TableMeasure::REGULAR), 2.0);
}

#[test]
fn unified_size_uses_utf16_unit_count_for_astral_names() {
    // 端到端:avail=88(cardH=104,pad=8,无 room),unit=4 → ideal=22;
    // 若误按 chars=3 → 88/3≈29.3 → clamp 26,本例变红。
    let b = name_budget(112.0, day_avail_width(60.0, 8.0, 16.0), 26.0, 8.0, 22.0);
    let cards = vec![CardBudget {
        name: "高🀄数".to_string(),
        card_height: 104.0,
        has_room: false,
    }];
    close(
        unified_char_size(&b, &cards, false, &TableMeasure::REGULAR),
        22.0,
    );
}
