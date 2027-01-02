//! 逐条移植安卓 `SleepyNativeFormatTest`(b356e2349:SleepyNativeFormatTest.kt:11-224), 22 用例一一对应。
//! 另加 brief 关键契约点 7/8 在安卓原测试未覆盖的显式周集与 token 导出分支补锁(标注 added)。

use std::collections::BTreeSet;

use chrono::NaiveTime;
use sleepy_core::format::native::{
    color_from_token, color_to_token, crc32, detect_version, escape, fmt_time, matches_nd_preset,
    parse_clock, parse_date, parse_day, parse_node_span, parse_week_spec, unescape,
    week_spec_to_token, WeekSpec, AUTO_COLOR, ND_PRESET, PALETTE,
};
use sleepy_core::time_table::{parse_nodes, DEFAULT_TIME_JSON};

fn t(h: u32, m: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(h, m, 0).unwrap()
}

fn ws(start: i32, end: i32, week_type: i32) -> WeekSpec {
    WeekSpec {
        start,
        end,
        week_type,
        selected: None,
    }
}

fn set(weeks: &[i32]) -> Option<BTreeSet<i32>> {
    Some(weeks.iter().copied().collect())
}

// ---- magic 识别 (§6.1, 基线 Format.kt:23-43) ----

#[test]
fn magic_plain() {
    assert_eq!(1, detect_version("#sleepy-v1\nC高数|1|1-2"));
}

#[test]
fn magic_case_insensitive_full_pattern() {
    assert_eq!(1, detect_version("#SLEEPY-V1"));
    assert_eq!(1, detect_version("#Sleepy-V1"));
}

#[test]
fn magic_variants_hit() {
    assert_eq!(1, detect_version("##sleepy-v1"));
    assert_eq!(1, detect_version("# sleepy-v1"));
    assert_eq!(1, detect_version("#sleepy v1"));
    assert_eq!(1, detect_version("#sleepy_v1"));
    assert_eq!(1, detect_version("＃sleepy-v1"));
    assert_eq!(1, detect_version("#sleepy-v1。"));
    assert_eq!(1, detect_version("#sleepy－v1"));
}

#[test]
fn magic_quote_prefix_and_late_position() {
    assert_eq!(1, detect_version("> > #sleepy-v1"));
    let chatter = (1..=20)
        .map(|i| format!("转发语第 {i} 行"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        1,
        detect_version(&format!("{chatter}\n#sleepy-v1\nC高数|1|1-2"))
    );
}

#[test]
fn magic_outside_window_miss() {
    let chatter = (1..=40)
        .map(|i| format!("第 {i} 行"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(-1, detect_version(&format!("{chatter}\n#sleepy-v1")));
}

#[test]
fn magic_future_version_detected() {
    assert_eq!(2, detect_version("#sleepy-v2"));
}

#[test]
fn magic_miss_on_other_formats() {
    assert_eq!(-1, detect_version(r#"{"name":"x","courses":[]}"#));
    assert_eq!(-1, detect_version("BEGIN:VCALENDAR"));
    assert_eq!(-1, detect_version("<html><body></body></html>"));
    assert_eq!(-1, detect_version("课程,教师,星期\n高数,张三,1"));
    assert_eq!(-1, detect_version("高数 张三 周一 1-2 1-16 3"));
    assert_eq!(-1, detect_version(""));
}

// ---- 转义往返 (§3.3, 基线 Format.kt:48-87) ----

#[test]
fn escape_unescape_round_trip_all_reserved() {
    let cases = [
        "A|B候选",
        "C:\\fs\\A101",
        "带\"引号",
        "多行\n备注",
        "制表\t符",
        "<frameset",
        "{花括号",
        "(圆括号",
        "全角｜不必转",
        "纯中文",
        "English Name",
        "データベース",
        "Física",
    ];
    for s in cases {
        assert_eq!(s, unescape(&escape(s)), "roundtrip: {s}");
    }
}

#[test]
fn escape_export_never_emits_dangerous_literal() {
    let nasty = "\"courseDetailJson\" <<<SLEEPY-END>>> <frameset | { ( \\";
    let escaped = escape(nasty);
    for needle in ['"', '<', '{', '(', '|'] {
        let pattern = format!("(?<!\\\\){}", regex_like_escape(needle));
        let re = fancy_regex::Regex::new(&pattern).unwrap();
        assert!(
            !re.is_match(&escaped).unwrap(),
            "unescaped {needle} in {escaped}"
        );
    }
    assert!(escape("a\nb").contains("\\n"));
}

fn regex_like_escape(c: char) -> String {
    match c {
        '{' => "\\{".to_string(),
        '(' => "\\(".to_string(),
        '|' => "\\|".to_string(),
        other => other.to_string(),
    }
}

#[test]
fn unescape_n_and_t_pairs() {
    assert_eq!("a\nb", unescape("a\\nb"));
    assert_eq!("a\tb", unescape("a\\tb"));
    assert_eq!("aXb", unescape("a\\Xb"));
    assert_eq!("a\\b", unescape("a\\\\b"));
    assert_eq!("a\\", unescape("a\\"));
}

// ---- 调色板 (§3.2, 基线 Format.kt:91-137) ----

#[test]
fn palette_exact_8_bit_forms() {
    assert_eq!("#FFEADDFF", PALETTE[&1]);
    assert_eq!("#FFF2C4DE", PALETTE[&9]);
    assert_eq!(9, PALETTE.len());
}

#[test]
fn color_to_token_palette_index() {
    assert_eq!("1", color_to_token("#FFEADDFF"));
    assert_eq!("1", color_to_token("#EADDFF"));
    assert_eq!("9", color_to_token("#f2c4de"));
}

#[test]
fn color_to_token_sentinel_empty_auto_color() {
    assert_eq!("", color_to_token(AUTO_COLOR));
    assert_eq!("", color_to_token("#ff6750a4"));
}

#[test]
fn color_to_token_literal_fallback() {
    assert_eq!("#80388E3C", color_to_token("#80388E3C"));
    assert_eq!("#388E3C", color_to_token("#FF388E3C"));
    assert_eq!("", color_to_token("not-a-color"));
}

#[test]
fn color_from_token_all_forms() {
    assert_eq!("#FFEADDFF", color_from_token("1"));
    assert_eq!("#FFEADDFF", color_from_token("#EADDFF"));
    assert_eq!("#FFEADDFF", color_from_token("#FFEADDFF"));
    assert_eq!("#80388E3C", color_from_token("#80388E3C"));
    assert_eq!(AUTO_COLOR, color_from_token(""));
    assert_eq!(AUTO_COLOR, color_from_token("99"));
    assert_eq!(AUTO_COLOR, color_from_token("xyz"));
}

// ---- lenient 时钟 / 日期 / 节次 / 周次 (基线 Format.kt:142-216) ----

#[test]
fn parse_clock_lenient() {
    assert_eq!(Some(t(8, 0)), parse_clock("8:00"));
    assert_eq!(Some(t(8, 0)), parse_clock("08:00"));
    assert_eq!(Some(t(8, 0)), parse_clock("08：00"));
    assert_eq!(None, parse_clock("25:00"));
    assert_eq!(None, parse_clock("abc"));
    assert_eq!(None, parse_clock("8:5"));
}

#[test]
fn parse_date_lenient_norm_to_monday() {
    assert_eq!(Some("2026-03-02".into()), parse_date("2026-03-02"));
    assert_eq!(Some("2026-03-02".into()), parse_date("2026/03/02"));
    assert_eq!(Some("2026-03-02".into()), parse_date("2026.3.2"));
    assert_eq!(Some("2026-03-02".into()), parse_date("20260302"));
    assert_eq!(Some("2026-03-02".into()), parse_date("2026-03-04"));
    assert_eq!(None, parse_date("abc"));
    assert_eq!(None, parse_date("2026-13-40"));
    // added(brief 契约点 5): 周日归「所在周」周一, 不是下周一。2026-03-08 是周日。
    assert_eq!(Some("2026-03-02".into()), parse_date("2026-03-08"));
}

#[test]
fn parse_node_span_shapes() {
    assert_eq!(Some((1, 1)), parse_node_span("1"));
    assert_eq!(Some((3, 4)), parse_node_span("3-4"));
    assert_eq!(None, parse_node_span("abc"));
    assert_eq!(None, parse_node_span("1-2-3"));
}

#[test]
fn parse_week_spec_five_shapes() {
    assert_eq!(Some(ws(1, 16, 0)), parse_week_spec("1-16"));
    assert_eq!(Some(ws(1, 15, 1)), parse_week_spec("1-15单"));
    assert_eq!(Some(ws(2, 16, 2)), parse_week_spec("2-16双"));
    assert_eq!(Some(ws(3, 4, 3)), parse_week_spec("3-4定"));
    assert_eq!(Some(ws(8, 8, 3)), parse_week_spec("8定"));
    assert_eq!(Some(ws(1, 15, 1)), parse_week_spec("1-15奇"));
    assert_eq!(Some(ws(1, 15, 1)), parse_week_spec("1-15odd"));
    assert_eq!(Some(ws(2, 16, 2)), parse_week_spec("2-16even"));
    assert_eq!(Some(ws(2, 16, 2)), parse_week_spec("2-16e"));
    assert_eq!(Some(ws(3, 4, 3)), parse_week_spec("3-4散"));
    assert_eq!(Some(ws(8, 8, 3)), parse_week_spec("8"));
    assert_eq!(None, parse_week_spec("1-16x"));
    assert_eq!(None, parse_week_spec("张三"));
    assert_eq!(Some(ws(16, 1, 0)), parse_week_spec("16-1"));
}

#[test]
fn parse_day_lenient() {
    assert_eq!(Some(1), parse_day("1"));
    assert_eq!(Some(3), parse_day("周三"));
    assert_eq!(Some(7), parse_day("日"));
    assert_eq!(Some(7), parse_day("天"));
    assert_eq!(Some(5), parse_day("星期5"));
    assert_eq!(Some(2), parse_day("礼拜二"));
    assert_eq!(None, parse_day("张三"));
    assert_eq!(None, parse_day("13"));
}

// ---- Nd 冻结预设 (§5, 基线 Format.kt:270-301) ----

#[test]
fn nd_preset_matches_default_time_json() {
    let defaults = parse_nodes(DEFAULT_TIME_JSON);
    assert_eq!(12, ND_PRESET.len());
    assert_eq!(defaults.len(), ND_PRESET.len());
    for (i, n) in defaults.iter().enumerate() {
        assert_eq!(n.start, ND_PRESET[i].0, "node {} start", n.node);
        assert_eq!(n.end, ND_PRESET[i].1, "node {} end", n.node);
        assert_eq!(i as i32 + 1, n.node);
    }
    assert!(matches_nd_preset(DEFAULT_TIME_JSON));
    assert!(!matches_nd_preset(
        r#"[{"node":1,"start":"08:00","end":"08:45"}]"#
    ));
}

// ---- crc32 (基线 Format.kt:308-312) ----

#[test]
fn crc32_known_vector() {
    assert_eq!("cbf43926", crc32(b"123456789"));
    assert_eq!("08:00", fmt_time(t(8, 0)));
}

// ---- added: brief 契约点 7/8, 安卓 FormatTest 未覆盖的显式周集与 token 导出 ----

#[test]
fn added_parse_week_spec_explicit_set() {
    let spec = parse_week_spec("3,5,7-9定").unwrap();
    assert_eq!((3, 9, 3), (spec.start, spec.end, spec.week_type));
    assert_eq!(set(&[3, 5, 7, 8, 9]), spec.selected);
    // 全角逗号/顿号 + 区间反写取 min/max + 升序去重
    let spec = parse_week_spec("9-7，3、5定").unwrap();
    assert_eq!(set(&[3, 5, 7, 8, 9]), spec.selected);
    // 显式集内钳 1..300; 钳后无有效周 → None(基线 explicitWeekList :186-188)
    let spec = parse_week_spec("0,2定").unwrap();
    assert_eq!(set(&[2]), spec.selected);
    assert_eq!(None, parse_week_spec("0,0定"));
    assert_eq!(None, parse_week_spec("301,302定"));
    // 单值+定 走主文法(非显式集分支), 越界原样返回交调用方钳制(基线 :200-215)
    assert_eq!(Some(ws(0, 0, 3)), parse_week_spec("0定"));
    assert_eq!(Some(ws(301, 301, 3)), parse_week_spec("301定"));
    // 缺「定」后缀的逗号形态走不了显式集, 主文法也不收 → None
    assert_eq!(None, parse_week_spec("3,5,7-9"));
    // 区间分隔符全家族 (Format.kt:200)
    for sep in ['-', '~', '–', '—', '〜', '至'] {
        assert_eq!(Some(ws(1, 16, 0)), parse_week_spec(&format!("1{sep}16")));
    }
}

// ---- added: Kotlin/Java 字符口径 parity 锁(自审发现, 先红后绿) ----

#[test]
fn added_kotlin_trim_covers_unicode_whitespace() {
    // Kotlin String.trim = Char.isWhitespace(Character.isWhitespace ∪ isSpaceChar):
    // NBSP U+00A0 与全角空格 U+3000 都要剥(Java String.trim 的 <=0x20 口径是错的)
    assert_eq!(Some(t(8, 0)), parse_clock("8:00\u{00A0}"));
    assert_eq!(Some(t(8, 0)), parse_clock("\u{3000}08:00"));
    assert_eq!(Some("2026-03-02".into()), parse_date("2026-03-02\u{3000}"));
    assert_eq!(Some((1, 2)), parse_node_span("1-2\u{00A0}"));
    assert_eq!(Some(ws(1, 16, 0)), parse_week_spec("1-16\u{3000}"));
    assert_eq!(Some(3), parse_day("周三\u{00A0}"));
    // U+0085 NEL 不属于 Kotlin isWhitespace(既非 isWhitespace 也非 isSpaceChar) → 不剥
    assert_eq!(None, parse_clock("8:00\u{0085}"));
}

#[test]
fn added_parse_day_unicode_nd_code_unit_subtraction() {
    // Kotlin Char.isDigit = Unicode Nd; 值 = code unit - '0'(不是数字语义转换):
    // 全角'１'(0xFF11) → 65249, 阿拉伯-印度'٣'(0x0663) → 1587, 越界交调用方钳制
    assert_eq!(Some(0xFF11 - 0x30), parse_day("１"));
    assert_eq!(Some(0x0663 - 0x30), parse_day("٣"));
    assert_eq!(Some(0xFF13 - 0x30), parse_day("周３"));
    // 增补平面 Nd(如 𑓑 U+114D1): Kotlin t.length==2 → 形状非法 None, 不能按 char 数误判单数字
    assert_eq!(None, parse_day("𑓑"));
}

#[test]
fn added_color_hex_check_unicode_nd() {
    // hex 校验 = Char.isDigit(Unicode Nd) 或 'A'..'F'(ASCII 区间, 全角字母不在内):
    // 6 位分支无校验 → 全角串原样补 FF; 8 位分支全角字母 → AUTO; 全角数字 → 原样保留
    assert_eq!("#FFＥＡＤＤＦＦ", color_from_token("#ＥＡＤＤＦＦ"));
    assert_eq!(AUTO_COLOR, color_from_token("#８０３８８Ｅ３Ｃ"));
    assert_eq!("#８０３８８８３０", color_from_token("#８０３８８８３０"));
    // colorToToken: normalizeColor 的 8 位校验全角字母不通过 → 垃圾 → 空(自动色)
    assert_eq!("", color_to_token("#ＦＦＥＡＤＤＦＦ"));
    // 全角数字 8 位可过校验 → 字面量原样, 但命不中 ASCII 调色板表
    assert_eq!("#８０３８８８３０", color_to_token("#８０３８８８３０"));
}

#[test]
fn added_week_spec_to_token_all_branches() {
    assert_eq!("8-8", week_spec_to_token(8, 8, 0, None));
    assert_eq!("1-16", week_spec_to_token(1, 16, 0, None));
    assert_eq!("1-15单", week_spec_to_token(1, 15, 1, None));
    assert_eq!("2-16双", week_spec_to_token(2, 16, 2, None));
    assert_eq!("8定", week_spec_to_token(8, 8, 3, None));
    assert_eq!("3-4定", week_spec_to_token(3, 4, 3, None));
    assert_eq!(
        "3,5,7-9定",
        week_spec_to_token(3, 9, 3, set(&[3, 5, 7, 8, 9]))
    );
    assert_eq!("8定", week_spec_to_token(8, 8, 3, set(&[8])));
    // 源码 parts.size==1 分支原样行为(Format.kt:235): 全连续集写逗号列举而非区间。
    assert_eq!("3,4定", week_spec_to_token(3, 4, 3, set(&[3, 4])));
    assert_eq!("3,4,5定", week_spec_to_token(3, 5, 3, set(&[3, 4, 5])));
    assert_eq!("1-3,5定", week_spec_to_token(1, 5, 3, set(&[1, 2, 3, 5])));
    // 显式集与原函数 round-trip
    let token = week_spec_to_token(3, 9, 3, set(&[3, 5, 7, 8, 9]));
    assert_eq!(
        set(&[3, 5, 7, 8, 9]),
        parse_week_spec(&token).unwrap().selected
    );
}

// ---- added(修复轮1 FINDING 3): 畸形转义「\+增补平面字符」路径行为锁 ----

#[test]
fn added_unescape_backslash_supplementary_recombines() {
    // Kotlin(基线 :72-79): 消费 \+高位代理, 低位代理下轮原样追加, 两半在 StringBuilder
    // 相邻重组回完整字符。本实现 out 里两半同样相邻, from_utf16_lossy 合法代理对无损重组
    // → 与 Kotlin 一致, 无 U+FFFD。审查提出的「两个 U+FFFD」假设经实测不成立(此锁即证)。
    assert_eq!("😀", unescape("\\😀"));
    assert_eq!("a😀b", unescape("a\\😀b"));
    // 连续两组同样重组
    assert_eq!("😀😀", unescape("\\😀\\😀"));
    // 正常字符与 BMP 转义对不受影响
    assert_eq!("😀", unescape("😀"));
    assert_eq!("a|b", unescape("a\\|b"));
}

// ---- 原生文本解析容忍 (安卓 v1.1.3 对齐) ----

#[test]
fn tolerant_node_span_en_dash() {
    assert_eq!(Some((5, 6)), parse_node_span("5–6"));
}

#[test]
fn tolerant_week_suffix_traditional_odd_even() {
    assert_eq!(Some(ws(1, 15, 1)), parse_week_spec("1-15單"));
    assert_eq!(parse_week_spec("1-15单"), parse_week_spec("1-15單"));
    assert_eq!(Some(ws(2, 16, 2)), parse_week_spec("2-16雙"));
    assert_eq!(parse_week_spec("2-16双"), parse_week_spec("2-16雙"));
}
