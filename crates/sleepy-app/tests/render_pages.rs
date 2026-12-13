//! render-1 义务8: 主屏绘制面纯文案函数契约测试。
//! 锁的对象 = strings.xml zh 逐字文案与 table_info 三槽替换,
//! 断言与实现共用常量但独立验证分支分流与格式替换顺序。
//! TDD 记档: pages.rs 绘制面先行落地(本批节奏), 本测试为
//! 纯函数补锁, 无先红证据, 偏差如实写入 task-render-1-report.md。

use sleepy_app::render::pages::{
    manage_table_summary, today_empty_message, MANAGE_NO_TABLE, MANAGE_NO_TABLE_HINT,
    TODAY_NO_COURSE, TODAY_SEMESTER_OUT_HINT,
};
use sleepy_app::screens::today::model::EmptyState;
use sleepy_core::model::TimeTable;

fn table() -> TimeTable {
    TimeTable {
        id: 7,
        name: "大三上".to_owned(),
        start_date: "2026-09-07".to_owned(),
        max_week: 20,
        ..TimeTable::default()
    }
}

#[test]
fn manage_summary_with_table_fills_three_slots_in_order() {
    let (title, detail) = manage_table_summary(Some(&table()), 5, 42);
    assert_eq!(title, "大三上");
    // table_info 逐字: 开始日期: X  |  第N周  |  M个上课安排 (双空格竖线)。
    assert_eq!(detail, "开始日期: 2026-09-07  |  第5周  |  42个上课安排");
}

#[test]
fn manage_summary_without_table_shows_empty_hint() {
    let (title, detail) = manage_table_summary(None, 5, 42);
    assert_eq!(title, MANAGE_NO_TABLE);
    assert_eq!(detail, MANAGE_NO_TABLE_HINT);
    assert_eq!(title, "暂无课表");
    assert_eq!(detail, "点击下方“添加课表”导入或创建课表");
}

#[test]
fn today_empty_message_no_course_has_no_hint() {
    let (title, hint) = today_empty_message(EmptyState::NoCourseToday);
    assert_eq!(title, TODAY_NO_COURSE);
    assert_eq!(title, "今日无课程");
    assert!(hint.is_none());
}

#[test]
fn today_empty_message_semester_out_carries_reference_hint() {
    let (before, before_hint) = today_empty_message(EmptyState::SemesterNotStarted);
    assert_eq!(before, "学期未开始");
    assert_eq!(before_hint, Some(TODAY_SEMESTER_OUT_HINT));
    assert_eq!(before_hint, Some("学期范围外，课程仅供参考"));
    let (after, after_hint) = today_empty_message(EmptyState::SemesterEnded);
    assert_eq!(after, "学期已结束");
    assert_eq!(after_hint, Some(TODAY_SEMESTER_OUT_HINT));
}
