//! 逐条移植安卓 `SleepyNativeAliasTest`(b356e2349:SleepyNativeAliasTest.kt:14-153), 8 用例一一对应。
//! issue#26: C 行可选第 11 列 = 课程别名(escape 后写入); 缺列/空值 → ""。

use sleepy_core::format::native::AUTO_COLOR;
use sleepy_core::format::native_exporter::export_file;
use sleepy_core::format::native_parser::parse;
use sleepy_core::model::Course;

fn p(text: &str) -> sleepy_core::format::native_parser::ParseResult {
    parse(text, 1, AUTO_COLOR).unwrap()
}

fn course(
    name: &str,
    alias: &str,
    day: i32,
    start_node: i32,
    step: i32,
    teacher: &str,
    room: &str,
) -> Course {
    Course {
        table_id: 1,
        course_name: name.to_string(),
        alias: alias.to_string(),
        teacher: teacher.to_string(),
        room: room.to_string(),
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: AUTO_COLOR.to_string(),
        ..Course::default()
    }
}

/// 对位 Kotlin `line.split(Regex("(?<!\\\\)\\|"))`: 前一个字符不是反斜杠的竖线才是分隔符。
fn split_unescaped_pipe(line: &str) -> Vec<String> {
    let re = fancy_regex::Regex::new(r"(?<!\\)\|").unwrap();
    let mut cols = Vec::new();
    let mut last = 0usize;
    for m in re.find_iter(line) {
        let m = m.unwrap();
        cols.push(line[last..m.start()].to_string());
        last = m.end();
    }
    cols.push(line[last..].to_string());
    cols
}

// ---- 导出 ----

#[test]
fn export_writes_alias_as_11th_column_when_non_empty() {
    let out = export_file(
        "测试表",
        "2026-03-02",
        20,
        12,
        "",
        &[course("高等数学", "微积分", 1, 1, 2, "", "")],
        None,
        "",
        "",
    );
    let line = out.lines().find(|l| l.starts_with('C')).unwrap();
    let cols = split_unescaped_pipe(line);
    assert_eq!(11, cols.len(), "11 columns: {line}");
    assert_eq!("微积分", cols[10]);
}

#[test]
fn export_omits_11th_column_when_alias_empty() {
    let out = export_file(
        "测试表",
        "2026-03-02",
        20,
        12,
        "",
        &[course("高等数学", "", 1, 1, 2, "", "")],
        None,
        "",
        "",
    );
    let line = out.lines().find(|l| l.starts_with('C')).unwrap();
    assert_eq!(10, split_unescaped_pipe(line).len(), "line={line}");
}

// ---- 导入 ----

#[test]
fn import_reads_alias_from_11th_column() {
    let doc = "#sleepy-v1\nC高等数学|2|1-2|1-16|张三|A101|0|||g1|微积分";
    let r = p(doc);
    assert_eq!(1, r.courses.len());
    assert_eq!("微积分", r.courses[0].alias);
    assert_eq!("高等数学", r.courses[0].course_name);
    assert_eq!("张三", r.courses[0].teacher);
    assert_eq!("A101", r.courses[0].room);
}

#[test]
fn import_old_v1_file_without_alias_column_yields_empty_alias_and_all_other_fields_intact() {
    let doc = "#sleepy-v1\nC高等数学|2|1-2|1-16|张三|A101|0|备注||g1";
    let r = p(doc);
    assert_eq!(1, r.courses.len());
    let c = &r.courses[0];
    assert_eq!("", c.alias);
    assert_eq!("高等数学", c.course_name);
    assert_eq!("张三", c.teacher);
    assert_eq!("A101", c.room);
    assert_eq!("备注", c.note);
    assert_eq!(2, c.day);
    assert_eq!(1, c.start_node);
    assert_eq!(2, c.step);
    assert_eq!(1, c.start_week);
    assert_eq!(16, c.end_week);
}

#[test]
fn import_alias_blank_value_normalizes_to_empty() {
    let doc = "#sleepy-v1\nC高等数学|2|1-2|1-16|||||||   ";
    let r = p(doc);
    assert_eq!(1, r.courses.len());
    assert_eq!("", r.courses[0].alias);
}

// ---- 往返 ----

#[test]
fn round_trip_alias_preserved_with_all_other_fields() {
    let courses = vec![
        course("高等数学", "微积分", 2, 1, 2, "张三", "A101"),
        course("大学英语", "", 3, 3, 2, "李四", "B202"),
        course("数据结构", "DS", 5, 6, 1, "", ""),
    ];
    let out = export_file("测试表", "2026-03-02", 20, 12, "", &courses, None, "", "");
    let r = p(&out);
    assert_eq!(3, r.courses.len());
    assert!(r.dropped_lines.is_empty(), "dropped={:?}", r.dropped_lines);
    assert!(r.warnings.is_empty(), "warnings={:?}", r.warnings);
    let by_name = |n: &str| r.courses.iter().find(|c| c.course_name == n).unwrap();
    let math = by_name("高等数学");
    assert_eq!("微积分", math.alias);
    assert_eq!("张三", math.teacher);
    assert_eq!("A101", math.room);
    assert_eq!(2, math.day);
    assert_eq!(1, math.start_node);
    assert_eq!(2, math.step);
    assert_eq!(1, math.start_week);
    assert_eq!(16, math.end_week);
    assert!(!math.own_time);
    assert_eq!("", by_name("大学英语").alias);
    assert_eq!("李四", by_name("大学英语").teacher);
    assert_eq!("DS", by_name("数据结构").alias);
    assert_eq!(
        math.group_id,
        r.courses
            .iter()
            .find(|c| c.course_name == "高等数学")
            .unwrap()
            .group_id
    );
}

#[test]
fn round_trip_alias_with_pipe_and_escapes_survives() {
    let out = export_file(
        "测试表",
        "2026-03-02",
        20,
        12,
        "",
        &[course("影视鉴赏", "A|B\\C组", 1, 1, 2, "", "")],
        None,
        "",
        "",
    );
    let line = out.lines().find(|l| l.starts_with('C')).unwrap();
    assert!(line.contains(r"A\|B\\C组"), "alias col escaped: {line}");
    let r = p(&out);
    assert_eq!(1, r.courses.len());
    assert_eq!("A|B\\C组", r.courses[0].alias);
}

#[test]
fn round_trip_chk_still_valid_with_alias_column() {
    let out = export_file(
        "测试表",
        "2026-03-03",
        18,
        12,
        "",
        &[course("高等数学", "微积分", 1, 1, 2, "", "")],
        None,
        "",
        "",
    );
    assert!(out.contains("z|chk=crc32:"));
    let r = p(&out);
    assert!(
        r.warnings.iter().all(|w| !w.contains("完整性")),
        "warnings={:?}",
        r.warnings
    );
    assert_eq!("微积分", r.courses[0].alias);
}
