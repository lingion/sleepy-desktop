//! jw-5 长尾小校 HbmzuNuaStum 组: JwHbmzuParser.kt(31 行)/JwNuaParser.kt(36 行)/
//! JwStumParser.kt(42 行)(b356e2349)直译回归。
//! 基线 JwHbmzuNuaStumOccurrenceTest.kt 6 例逐字搬入。
//! parseHtmlStatic 属宿主层不在本批接缝, parser_for/select_best 双锁;
//! allCandidates 断言对位 candidate_types()(三键均不在 TYPE_PRIORITY)。

use serde_json::{json, Value};

use sleepy_jw::course::Course;
use sleepy_jw::registry::{candidate_types, parser_for, select_best};

fn occurrences(rows: &[Course]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in rows {
        for week in r.start_week..=r.end_week {
            if r.course_type != 0 && week % 2 != r.course_type % 2 {
                continue;
            }
            for node in r.start_node..=r.end_node {
                out.push(format!(
                    "{}|{}|{}|{}|{node}|{week}|{}|{}",
                    r.name, r.teacher, r.room, r.day, r.start_time, r.end_time
                ));
            }
        }
    }
    out.sort();
    out
}

fn verify(ty: &str, source: &str, expected: &[String]) {
    let mut want = expected.to_vec();
    want.sort();
    assert_eq!(
        want,
        occurrences(&parser_for(ty, source).unwrap().courses),
        "parserFor {ty}"
    );
    assert_eq!(
        want,
        occurrences(&select_best(source, Some(ty)).0),
        "selectBest {ty}"
    );
    assert!(!candidate_types().contains(&ty), "allCandidates 不含 {ty}");
}

fn course_p(name: &str, weeks: &str, room: &str, teacher: &str) -> String {
    format!(
        "<p><span>{name}</span><span>{weeks}</span><span>{room}</span><span>{teacher}</span></p>"
    )
}

#[test]
fn hbmzu_first_row_is_periods_one_and_two_and_first_column_is_monday() {
    let html = format!(
        "<table class='list_table tac'><tr><td>{}{}</td><td></td><td>{}</td></tr>\
         <tr><td></td><td></td><td></td></tr><tr><td>{}</td></tr></table>",
        course_p("课&amp;甲", "第1-5单周,第8-10双周", "A", "张"),
        course_p("课乙", "第12周", "B", "李"),
        course_p("课丙", "第3周", "C", "王"),
        course_p("课丁", "第6周", "D", "赵"),
    );
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 3, 5, 8, 10] {
        for n in [1, 2] {
            expected.push(format!("课&甲|张|A|1|{n}|{w}||"));
        }
    }
    for n in [1, 2] {
        expected.push(format!("课乙|李|B|1|{n}|12||"));
    }
    for n in [1, 2] {
        expected.push(format!("课丙|王|C|3|{n}|3||"));
    }
    for n in [5, 6] {
        expected.push(format!("课丁|赵|D|1|{n}|6||"));
    }
    verify("hbmzu", &html, &expected);
}

#[test]
fn hbmzu_invalid_or_incomplete_spans_do_not_inherit_previous_course_fields() {
    let html = format!(
        "<table class='list_table tac'><tr><td>{}<p><span>缺字段</span></p>{}</td></tr></table>",
        course_p("坏周", "第1-4,待定周", "A", "T"),
        course_p("好课", "第9周", "B", "U"),
    );
    let expected: Vec<String> = [1, 2]
        .iter()
        .map(|n| format!("好课|U|B|1|{n}|9||"))
        .collect();
    verify("hbmzu", &html, &expected);
}

fn nua_row(name: &str, time: &str, teacher: &str, room: &str) -> String {
    format!("<tr><td>{name}</td><td>{teacher}</td><td>未用</td><td>{time}</td><td>{room}</td></tr>")
}

#[test]
fn nua_inserts_midday_period_and_preserves_every_separated_weekday_and_node() {
    let html = format!(
        "<table><tr><td>装饰表</td></tr></table><table><tr><th>表头</th></tr>{}{}</table>",
        nua_row("绘画", "1-3周 周一4,中午,5 周三1,3", "张", "画室"),
        nua_row("绘画", "6周 周日中午", "李", "工坊"),
    );
    let mut expected: Vec<String> = Vec::new();
    for w in 1..=3 {
        for n in [4, 5, 6] {
            expected.push(format!("绘画|张|画室|1|{n}|{w}||"));
        }
        for n in [1, 3] {
            expected.push(format!("绘画|张|画室|3|{n}|{w}||"));
        }
    }
    expected.push("绘画|李|工坊|7|5|6||".into());
    verify("nua", &html, &expected);
}

#[test]
fn nua_unspecified_schedules_never_become_saturday_periods_one_and_two_for_twenty_weeks() {
    let html = format!(
        "<table><tr><th>表头</th></tr>{}{}{}{}</table>",
        nua_row("待定", "另行通知", "张", "画室"),
        nua_row("坏周", "-1-4周 周一1,2", "张", "画室"),
        nua_row("坏节", "1-4周 周一0,2", "张", "画室"),
        nua_row("坏日", "1-4周 周九1,2", "张", "画室"),
    );
    verify("nua", &html, &[]);
}

fn stum_item(name: &str, teacher: &str, room: &str) -> Value {
    json!({"f1": 1, "f2": name, "f3": teacher, "f4": room, "f5": 0, "f6": [], "f7": ""})
}

fn stum_row(node: &str, day: &str, items: &[Value]) -> Value {
    json!({
        "name": node,
        day: Value::Array(items.to_vec()).to_string(),
        "start_time": "18:30",
        "end_time": "19:15",
    })
}

fn stum_week(week: Value, rows: &[Value]) -> Value {
    json!({"code": 0, "msg": "", "data": {"week": week, "data": rows, "weekdays": []}})
}

#[test]
fn stum_decodes_nested_json_strings_for_all_days_and_a_b_c_without_filling_missing_weeks() {
    let source = Value::Array(vec![
        stum_week(
            json!(1),
            &[
                stum_row(
                    "A",
                    "monday",
                    &[stum_item("课甲", "张", "A"), stum_item("课乙", "李", "B")],
                ),
                stum_row("B", "monday", &[stum_item("课甲", "张", "A")]),
                stum_row("C", "sunday", &[stum_item("课丙", "王", "C")]),
            ],
        ),
        stum_week(
            json!(3),
            &[
                stum_row("A", "monday", &[stum_item("课甲", "赵", "D")]),
                stum_row("10", "wednesday", &[stum_item("课丁", "钱", "E")]),
            ],
        ),
    ])
    .to_string();
    let expected: Vec<String> = [
        "课甲|张|A|1|11|1|18:30|19:15",
        "课乙|李|B|1|11|1|18:30|19:15",
        "课甲|张|A|1|12|1|18:30|19:15",
        "课丙|王|C|7|13|1|18:30|19:15",
        "课甲|赵|D|1|11|3|18:30|19:15",
        "课丁|钱|E|3|10|3|18:30|19:15",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    verify("stum", &source, &expected);
}

#[test]
fn stum_invalid_nodes_weeks_and_cell_payload_never_default_to_period_one() {
    let mut broken_time = stum_row("1", "tuesday", &[stum_item("正常", "U", "B")]);
    broken_time["monday"] = Value::Null;
    broken_time["start_time"] = json!("bad");
    broken_time["end_time"] = json!("19:15");
    let mut broken_json = stum_row("2", "monday", &[stum_item("坏JSON", "T", "A")]);
    broken_json["monday"] = json!("not-json");
    let source = Value::Array(vec![
        stum_week(
            json!(1),
            &[
                stum_row("bad", "monday", &[stum_item("坏节", "T", "A")]),
                broken_time,
                broken_json,
            ],
        ),
        stum_week(
            json!(1.5),
            &[stum_row("1", "monday", &[stum_item("小数周", "T", "A")])],
        ),
        stum_week(
            json!(0),
            &[stum_row("1", "monday", &[stum_item("零周", "T", "A")])],
        ),
    ])
    .to_string();
    verify("stum", &source, &["正常|U|B|2|1|1||".to_string()]);
}
