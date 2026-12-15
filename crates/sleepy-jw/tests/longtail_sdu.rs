//! jw-5 长尾小校 Sdu 组: JwSduParser.kt(28 行, b356e2349)直译回归。
//! 基线 JwSduOccurrenceTest.kt 2 例 + JwSduNodeBoundsTest.kt 2 例逐字搬入。
//! parseHtmlStatic 属宿主层不在本批接缝, parser_for/select_best 双锁;
//! 期望是保序 List 断言(非 occurrences 集合)。

use sleepy_jw::course::Course;
use sleepy_jw::registry::{parser_for, run_factory, select_best};

fn row(name: &str, weeks: &str, day: &str, node: &str, teacher: &str, room: &str) -> String {
    let cells = [
        "序号", "代码", name, "无关", "无关", "无关", "无关", teacher, weeks, day, node, "无关",
        room,
    ];
    format!(
        "<tr>{}</tr>",
        cells
            .iter()
            .map(|c| format!("<td>{c}</td>"))
            .collect::<String>()
    )
}

fn table(body: &str) -> String {
    format!("<table id=\"ysjddDataTableId\"><tr><th>排课</th></tr>{body}</table>")
}

fn typed(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    node: i32,
    from: i32,
    to: i32,
    parity: i32,
) -> Course {
    let mut c = Course::new(name, room, teacher, day, node, node, from, to);
    c.course_type = parity;
    c
}

#[test]
fn sdu_fixed_columns_preserve_single_periods_and_local_week_parity() {
    let html = table(&format!(
        "{}{}",
        row("课程甲", "1-5单,8-10双,14周", "2", "7", "李老师", "中心楼A"),
        row("课程甲", "3周", "7", "1", "赵老师", "东楼B"),
    ));
    let expected = vec![
        typed("课程甲", "中心楼A", "李老师", 2, 7, 1, 5, 1),
        typed("课程甲", "中心楼A", "李老师", 2, 7, 8, 10, 2),
        typed("课程甲", "中心楼A", "李老师", 2, 7, 14, 14, 0),
        typed("课程甲", "东楼B", "赵老师", 7, 1, 3, 3, 0),
    ];
    assert_eq!(expected, parser_for("sdu", &html).unwrap().courses);
    assert_eq!(expected, select_best(&html, Some("sdu")).0);
}

#[test]
fn sdu_malformed_rows_do_not_inherit_weeks_or_become_twenty_week_courses() {
    let html = table(&format!(
        "{}{}{}{}{}{}<tr><td>短行</td></tr>{}",
        row("空周", "", "1", "1", "李老师", "中心楼A"),
        row("坏周", "待定", "1", "1", "李老师", "中心楼A"),
        row("混合", "1-4,待定", "1", "1", "李老师", "中心楼A"),
        row("坏日", "1-2周", "0", "1", "李老师", "中心楼A"),
        row("坏节", "1-2周", "1", "0", "李老师", "中心楼A"),
        row("负周", "-1-2周", "1", "1", "李老师", "中心楼A"),
        row("有效", "12周", "6", "3", "李老师", "中心楼A"),
    ));
    assert_eq!(
        vec![typed("有效", "中心楼A", "李老师", 6, 3, 12, 12, 0)],
        select_best(&html, Some("sdu")).0
    );
}

fn bounds_parse(node: i32) -> Vec<Course> {
    let cells = [
        "序号",
        "课程号",
        "数学",
        "",
        "",
        "",
        "",
        "王老师",
        "1-8周",
        "2",
        &node.to_string(),
        "A",
    ];
    let html = format!(
        "<table id='ysjddDataTableId'><tr><th>表头</th></tr><tr>{}</tr></table>",
        cells
            .iter()
            .map(|c| format!("<td>{c}</td>"))
            .collect::<String>()
    );
    run_factory("sdu", &html).courses
}

#[test]
fn keeps_declared_single_periods_above_thirty() {
    for node in [31, 366] {
        assert_eq!(
            vec![Course::new("数学", "A", "王老师", 2, node, node, 1, 8)],
            bounds_parse(node),
            "{node}"
        );
    }
}

#[test]
fn rejects_invalid_and_excessive_periods() {
    for node in [0, -1, 367, 2147483647] {
        assert!(bounds_parse(node).is_empty(), "{node}");
    }
}
