//! 与安卓 v1.1.3 ScheduleParser.kt 对齐的导入解析用例:
//! JSON 空值 / 数字与字符串混写 / 星期与节次丢弃 / 第 0 节 / 附加字段读回 /
//! CSV 与 HTML 坏行计入丢弃 / 星期写法前缀。

use std::collections::BTreeSet;

use sleepy_core::format::native_parser::{ParseResult, TableField};
use sleepy_core::format::schedule_parser::{self, AUTO_COLOR};

fn parse(text: &str) -> ParseResult {
    schedule_parser::parse(text, 7, AUTO_COLOR).unwrap()
}

#[test]
fn json_null_fields_fall_back_to_defaults() {
    let json = r#"{"name":null,"startDate":null,"courses":[{"name":"X","teacher":null,"position":null,"room":"R","note":null,"alias":null,"color":null,"selectedWeeks":null,"fixedDate":null,"day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":16,"type":0}]}"#;
    let pr = parse(json);
    assert_eq!("导入的课表", pr.table_name);
    assert_ne!("null", pr.start_date);
    assert_eq!(
        BTreeSet::from([TableField::Name, TableField::StartDate]),
        pr.undeclared
    );
    let c = &pr.courses[0];
    assert_eq!("X", c.course_name);
    assert_eq!("", c.teacher);
    assert_eq!("R", c.room);
    assert_eq!("", c.note);
    assert_eq!("", c.alias);
    assert_eq!(AUTO_COLOR, c.color);
    assert_eq!("", c.selected_weeks);
    assert!(c.fixed_date.is_none());
    assert!(pr.dropped_lines.is_empty());
}

#[test]
fn json_numbers_and_strings_are_both_read() {
    let json = r#"{"name":"T","startDate":"2026-09-07","courses":[{"name":"X","day":"3","startNode":5,"step":"2","startWeek":"2","endWeek":10,"type":"1"}]}"#;
    let pr = parse(json);
    let c = &pr.courses[0];
    assert_eq!(3, c.day);
    assert_eq!(5, c.start_node);
    assert_eq!(2, c.step);
    assert_eq!(2, c.start_week);
    assert_eq!(10, c.end_week);
    assert_eq!(1, c.week_type);
}

#[test]
fn json_day_out_of_range_and_bad_step_go_to_dropped_lines() {
    let json = r#"{"name":"T","startDate":"2026-09-07","courses":[{"name":"A","day":0,"startNode":1,"step":1},{"name":"B","day":8,"startNode":1,"step":1},{"name":"C","day":7,"startNode":1,"step":0},{"name":"D","day":7,"startNode":1,"step":1}]}"#;
    let pr = parse(json);
    assert_eq!(1, pr.courses.len());
    assert_eq!("D", pr.courses[0].course_name);
    assert_eq!(3, pr.dropped_lines.len());
    assert!(pr.dropped_lines[0].contains("\"A\""));
    assert!(pr.dropped_lines[1].contains("\"B\""));
    assert!(pr.dropped_lines[2].contains("\"C\""));
}

#[test]
fn start_node_below_one_dropped_without_declaration() {
    let json = r#"{"name":"T","startDate":"2026-09-07","courses":[{"name":"Z","day":1,"startNode":0,"step":1}]}"#;
    let pr = parse(json);
    assert!(pr.courses.is_empty());
    assert_eq!(1, pr.dropped_lines.len());
}

#[test]
fn start_node_zero_kept_when_time_table_declares_it() {
    let json = r#"{"name":"T","startDate":"2026-09-07","tableInfo":{"time":"[{\"node\":0,\"start\":\"07:00\",\"end\":\"07:45\"},{\"node\":1,\"start\":\"08:00\",\"end\":\"08:45\"}]"},"courses":[{"name":"Z","day":1,"startNode":0,"step":1}]}"#;
    let pr = parse(json);
    assert_eq!(1, pr.courses.len());
    assert_eq!(0, pr.courses[0].start_node);
    assert!(pr.dropped_lines.is_empty());
}

#[test]
fn start_node_zero_kept_with_irregular_flag_or_own_time() {
    let json = r#"{"name":"T","startDate":"2026-09-07","courses":[{"name":"A","day":1,"startNode":0,"step":1,"isIrregularNode":true},{"name":"B","day":2,"startNode":0,"step":1,"startTime":"07:00","endTime":"07:45"}]}"#;
    let pr = parse(json);
    assert_eq!(2, pr.courses.len());
    assert!(pr.courses[0].is_irregular_node);
    assert!(pr.courses[1].own_time);
    assert_eq!("07:00", pr.courses[1].start_time);
    assert!(pr.dropped_lines.is_empty());
}

#[test]
fn json_reads_back_note_alias_color_mode_and_irregular_flag() {
    let json = r#"{"name":"T","startDate":"2026-09-07","courses":[{"name":"X","note":"备注","alias":"别名","colorMode":"2","isIrregularNode":"true","day":1,"startNode":1,"step":1},{"name":"Y","colorMode":5,"day":1,"startNode":2,"step":1},{"name":"Z","colorMode":1,"isIrregularNode":"false","day":1,"startNode":3,"step":1}]}"#;
    let pr = parse(json);
    assert_eq!("备注", pr.courses[0].note);
    assert_eq!("别名", pr.courses[0].alias);
    assert_eq!(2, pr.courses[0].color_mode);
    assert!(pr.courses[0].is_irregular_node);
    assert_eq!(0, pr.courses[1].color_mode);
    assert_eq!(1, pr.courses[2].color_mode);
    assert!(!pr.courses[2].is_irregular_node);
}

#[test]
fn json_room_prefers_position_then_falls_back_to_room() {
    let json = r#"{"name":"T","startDate":"2026-09-07","courses":[{"name":"A","position":"P","room":"R","day":1,"startNode":1,"step":1},{"name":"B","room":"R","day":1,"startNode":2,"step":1},{"name":"C","position":"P","day":1,"startNode":3,"step":1}]}"#;
    let pr = parse(json);
    assert_eq!("P", pr.courses[0].room);
    assert_eq!("R", pr.courses[1].room);
    assert_eq!("P", pr.courses[2].room);
}

#[test]
fn csv_bad_rows_counted_as_dropped() {
    let csv = "课程,教师,教室,星期,节次,周次\n高数,张三,A101,1,1-2,1-16\n,李四,B202,2,1-2,1-16\n英语,王五,C303,九,3-4,1-16\n物理,赵六,D404,3,abc,1-16\n化学,钱七,E505,4,5-6,";
    let pr = parse(csv);
    assert_eq!(1, pr.courses.len());
    assert_eq!("高数", pr.courses[0].course_name);
    assert_eq!(4, pr.dropped_lines.len());
    assert!(pr.dropped_lines[0].starts_with(",李四"));
    assert!(pr.dropped_lines[1].contains("九"));
}

#[test]
fn html_bad_rows_counted_as_dropped() {
    let html = "<table><tr><th>课程</th><th>教师</th><th>教室</th><th>星期</th><th>节次</th><th>周次</th></tr>\
        <tr><td>高数</td><td>张三</td><td>A101</td><td>1</td><td>1-2</td><td>1-16</td></tr>\
        <tr><td>英语</td><td>李四</td><td>B202</td><td>X</td><td>1-2</td><td>1-16</td></tr>\
        <tr><td></td><td>王五</td><td>C303</td><td>2</td><td>1-2</td><td>1-16</td></tr>\
        </table>";
    let pr = parse(html);
    assert_eq!(1, pr.courses.len());
    assert_eq!(2, pr.dropped_lines.len());
}

#[test]
fn week_column_accepts_prefixes_zhou_zhou_xingqi_libai_and_traditional() {
    let csv = "课程,教师,教室,星期,节次,周次\n甲,张三,A101,周一,1-2,1-16\n乙,张三,A101,週二,1-2,1-16\n丙,张三,A101,星期三,1-2,1-16\n丁,张三,A101,礼拜四,1-2,1-16\n戊,张三,A101,禮拜五,1-2,1-16\n己,张三,A101,星期日,1-2,1-16";
    let pr = parse(csv);
    let days: Vec<i32> = pr.courses.iter().map(|c| c.day).collect();
    assert_eq!(vec![1, 2, 3, 4, 5, 7], days);
    assert!(pr.dropped_lines.is_empty());
}
