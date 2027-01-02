//! core-5 谓词收敛单点锁: app theme/desktop 谓词面必须就是 core 公共函数本体
//! (函数指针相等), 不允许语义相同的第二份实现。
//! 红证: 收敛前 course_color 持本地副本, 指针与 core 函数不等。

use sleepy_core::format;

#[test]
fn course_color_blank_is_core_function_itself() {
    let app_fn: fn(&str) -> bool = sleepy_app::theme::course_color::kotlin_is_blank;
    let core_fn: fn(&str) -> bool = format::kotlin_is_blank;
    assert!(
        std::ptr::eq(app_fn as *const (), core_fn as *const ()),
        "course_color::kotlin_is_blank 必须 re-export core 单点, 不允许本地副本"
    );
}

#[test]
fn agenda_table_name_trim_uses_jdk_divergent_codepoints() {
    // agenda 表名 trim 消费点: U+1C(Java 空白/Rust 非空白)应剥, NEL 应保留。
    let tables = vec![sleepy_app::desktop::agenda::DailyTableCourses {
        table: sleepy_core::model::TimeTable {
            name: "\u{1C}课表\u{0085}".to_string(),
            ..Default::default()
        },
        courses: vec![sleepy_core::model::Course {
            course_name: "数学".to_string(),
            day: 1,
            start_node: 1,
            step: 2,
            start_time: "08:00".to_string(),
            end_time: "09:40".to_string(),
            ..Default::default()
        }],
    }];
    let summary = sleepy_app::desktop::agenda::build_daily_schedule_summary(&tables);
    assert_eq!(1, summary.entries.len());
    assert_eq!(
        "课表\u{0085}",
        summary.entries[0]
            .table
            .name
            .trim_matches(format::kotlin_char_is_whitespace)
    );
}
