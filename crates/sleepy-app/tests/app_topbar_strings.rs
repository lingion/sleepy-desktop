//! app-closeout 义务 6: 顶栏真图标消费键存在性+逐字值锁。
//! 真源 values-zh-rCN / values-en strings.xml(b356e2349):
//! schedule_add_course zh:54/en:50, schedule_switch_table zh:85/en:81,
//! schedule_jump_week zh:1066/en:1020, semester_not_started zh:927/en:924,
//! semester_ended zh:928/en:925。纯追加键, 既有键零触碰。

use sleepy_app::render::strings::{resolve_string, resolve_string_locale};

/// (键, zh 逐字, en 逐字)。en semester_not_started 基线写作
/// `Semester hasn\'t started`(XML 转义), 运行时值含裸撇号。
const TOPBAR_KEYS: &[(&str, &str, &str)] = &[
    ("schedule_add_course", "添加课程", "Add Course"),
    ("schedule_switch_table", "切换课表", "Switch schedule"),
    ("schedule_jump_week", "跳转到周次", "Jump to week"),
    (
        "semester_not_started",
        "学期未开始",
        "Semester hasn't started",
    ),
    ("semester_ended", "学期已结束", "Semester is over"),
];

#[test]
fn android_topbar_keys_resolve_zh_verbatim() {
    for (key, zh, _) in TOPBAR_KEYS {
        assert_eq!(*zh, resolve_string(key), "zh 逐字: {key}");
    }
}

#[test]
fn android_topbar_keys_resolve_en_verbatim() {
    for (key, _, en) in TOPBAR_KEYS {
        assert_eq!(*en, resolve_string_locale(key, "en"), "en 逐字: {key}");
    }
}
