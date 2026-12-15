//! core-5 控制器增补 3: jw 谓词区切 core 单点的分叉码点红证。
//! 分叉点 = JDK Char.isWhitespace 含 U+001C..U+001F 而 Rust White_Space 不含;
//! Rust White_Space 含 U+0085 NEL 而 JDK 不含。

use sleepy_jw::pipeline::import_policy::{effective_course_time, merge_time_json};
use sleepy_jw::pipeline::periods::{imported_period_table_draft, usable_combo_schedule_json};

#[test]
fn flexible_local_time_uses_kotlin_trim_on_u001c() {
    // Kotlin trim 剥 U+001C → "8:05" 合法; Rust trim 保留 → toIntOrNull 非 Nd → None。
    let got = effective_course_time(true, "\u{1C}8:05\u{1C}", "\u{1C}9:00\u{1C}", 0, 0, "");
    assert_eq!(Some(("08:05".to_string(), "09:00".to_string())), got);
}

#[test]
fn flexible_local_time_keeps_nel_like_kotlin_trim() {
    // JDK trim 不剥 NEL → "…8" 非数字 → None; Rust trim 剥 NEL 会误收。
    let got = effective_course_time(true, "\u{0085}8:05", "9:00", 0, 0, "");
    assert_eq!(None, got);
}

#[test]
fn imported_draft_blank_predicate_uses_jdk_set_both_directions() {
    // U+001C: JDK isBlank=true → 绑定分支早退 Ok(None); Rust is_whitespace=false → Err。
    assert_eq!(
        Ok(None),
        imported_period_table_draft(Some(7), "表", "", "\u{1C}",)
    );
    // U+0085: JDK isBlank=false → 绑定 + 非空组合 → Err; Rust 视作空白会误放行。
    assert_eq!(
        Err("组合时段不能绑定已有共享作息表，请选择新建作息表".to_string()),
        imported_period_table_draft(Some(7), "表", "", "\u{0085}",)
    );
}

#[test]
fn merge_time_json_blank_branch_accepts_kotlin_blank_input() {
    // 仅 U+001C 在 JDK 是空白 → 视作无当前作息; 结果必须是可用 rows 的规范 JSON。
    let merged = merge_time_json("\u{1C}", r#"[{"node":1,"start":"08:00","end":"08:45"}]"#, 1);
    assert!(merged.contains("\"node\":1") || merged.contains("\"node\": 1"));
}

#[test]
fn usable_combo_blank_branch_accepts_kotlin_blank_input() {
    assert_eq!("", usable_combo_schedule_json("", "\u{1C}"));
}

#[test]
fn draft_int_helper_is_core_function_itself() {
    let jw_fn: fn(&str) -> Option<i32> = sleepy_jw::draft::kotlin_to_int_or_null;
    let core_fn: fn(&str) -> Option<i32> = sleepy_core::format::kotlin_to_int;
    assert!(
        std::ptr::eq(jw_fn as *const (), core_fn as *const ()),
        "draft::kotlin_to_int_or_null 必须收敛 core 单点, 不允许第二份实现"
    );
}
