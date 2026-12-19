//! jw-5 FDU 跨仓契约: JwFduCrossRepositoryTest.kt 18 例逐字搬入
//! (合成接口夹具源自 DanXi-Dev/DanXi 3c1f5f026fbc7ca50e151865f813cdb381807abe)。
//! 直构造断言对位 parsers::fdu::generate/confidence/matched_features 自由函数。

use serde_json::{json, Map, Value};

use sleepy_jw::course::Course;
use sleepy_jw::parsers::fdu;

fn parse(source: &str) -> Vec<Course> {
    fdu::generate(source)
}

fn activity(overrides: &[(&str, Value)]) -> Value {
    let mut map: Map<String, Value> = serde_json::from_str(
        r#"{"courseName":" 课程甲 ","teachers":["张老师","王老师"],"room":" H6203 ","weekday":1,"startUnit":3,"endUnit":4,"weekIndexes":[1,3]}"#,
    )
    .unwrap();
    for (key, value) in overrides {
        map.insert((*key).to_string(), value.clone());
    }
    Value::Object(map)
}

fn pg(overrides: &[(&str, Value)]) -> Value {
    let mut map: Map<String, Value> = serde_json::from_str(
        r#"{"KCMC":" 研究生课程 ","JSXM":" 赵老师 ","JASMC":" H3101 ","ZCBH":"101","XQ":2,"KSJCDM":2}"#,
    )
    .unwrap();
    for (key, value) in overrides {
        map.insert((*key).to_string(), value.clone());
    }
    Value::Object(map)
}

fn undergraduate(rows: &[Value]) -> String {
    let items: Vec<String> = rows.iter().map(Value::to_string).collect();
    format!(
        "{{\"studentTableVms\":[{{\"activities\":[{}]}}]}}",
        items.join(",")
    )
}

fn postgraduate(rows: &[Value]) -> String {
    let items: Vec<String> = rows.iter().map(Value::to_string).collect();
    format!("{{\"results\":[{}]}}", items.join(","))
}

fn course(day: i32, first: i32, last: i32, week: i32) -> Course {
    Course::new(
        "课程甲",
        "H6203",
        "张老师/王老师",
        day,
        first,
        last,
        week,
        week,
    )
}

fn pg_course(day: i32, node: i32, week: i32) -> Course {
    Course::new("研究生课程", "H3101", "赵老师", day, node, node, week, week)
}

fn weeks(values: &[i32]) -> Value {
    Value::Array(values.iter().map(|v| json!(v)).collect())
}

#[test]
fn undergraduate_fields_keep_explicit_units_teachers_room_and_every_week() {
    let source = undergraduate(&[activity(&[
        ("startUnit", json!(101)),
        ("endUnit", json!(103)),
        ("weekIndexes", weeks(&[2, 5])),
    ])]);
    assert_eq!(
        vec![course(1, 101, 103, 2), course(1, 101, 103, 5)],
        parse(&source)
    );
    assert_eq!(100, fdu::confidence(&source));
    assert_eq!(
        vec!["fdu-undergraduate-print-data".to_string()],
        fdu::matched_features(&source)
    );
}

#[test]
fn undergraduate_weekdays_and_periods_already_start_at_one() {
    for day in 1..=6 {
        let source = undergraduate(&[activity(&[
            ("weekday", json!(day)),
            ("startUnit", json!(1)),
            ("endUnit", json!(1)),
            ("weekIndexes", weeks(&[1])),
        ])]);
        assert_eq!(vec![course(day, 1, 1, 1)], parse(&source), "weekday={day}");
    }
}

#[test]
fn only_undergraduate_sunday_moves_to_the_previous_monday_based_week() {
    let source = undergraduate(&[activity(&[
        ("weekday", json!(7)),
        ("weekIndexes", weeks(&[1, 2, 4])),
    ])]);
    assert_eq!(vec![course(7, 3, 4, 1), course(7, 3, 4, 3)], parse(&source));
    let source = undergraduate(&[activity(&[
        ("weekday", json!(7)),
        ("weekIndexes", weeks(&[1])),
    ])]);
    assert!(parse(&source).is_empty());
}

#[test]
fn undergraduate_disjoint_arrangements_do_not_fill_missing_periods_or_weeks() {
    let source = undergraduate(&[
        activity(&[
            ("startUnit", json!(1)),
            ("endUnit", json!(2)),
            ("weekIndexes", weeks(&[7, 1, 7])),
        ]),
        activity(&[
            ("startUnit", json!(5)),
            ("endUnit", json!(6)),
            ("weekIndexes", weeks(&[3])),
        ]),
    ]);
    assert_eq!(
        vec![course(1, 1, 2, 1), course(1, 1, 2, 7), course(1, 5, 6, 3)],
        parse(&source)
    );
}

#[test]
fn undergraduate_uses_only_the_first_student_table_including_an_empty_first_table() {
    let first = format!("{{\"activities\":[{}]}}", activity(&[]));
    let second = format!(
        "{{\"activities\":[{}]}}",
        activity(&[("courseName", json!("其他课表"))])
    );
    let expected = vec![course(1, 3, 4, 1), course(1, 3, 4, 3)];
    assert_eq!(
        expected,
        parse(&format!("{{\"studentTableVms\":[{first},{second}]}}"))
    );
    assert!(parse(&format!(
        "{{\"studentTableVms\":[{{\"activities\":[]}},{second}]}}"
    ))
    .is_empty());
    assert!(parse(&format!("{{\"studentTableVms\":[{{}},{second}]}}")).is_empty());
}

#[test]
fn undergraduate_malformed_coordinates_do_not_remove_an_independent_good_activity() {
    let bad: Vec<Vec<(&str, Value)>> = vec![
        vec![("weekday", json!(0))],
        vec![("weekday", json!(8))],
        vec![("weekday", json!("1"))],
        vec![("startUnit", json!(0))],
        vec![("weekday", json!(true))],
        vec![("startUnit", json!(1.0))],
        vec![("startUnit", json!(5))],
        vec![("startUnit", json!(1.5))],
        vec![("endUnit", json!(367))],
        vec![("endUnit", json!(2147483648i64))],
        vec![("endUnit", Value::Null)],
        vec![("endUnit", json!("4"))],
        vec![("weekIndexes", weeks(&[0, 3]))],
        vec![("weekIndexes", weeks(&[1, 367]))],
        vec![("weekIndexes", json!("1-3"))],
        vec![("weekIndexes", Value::Null)],
        vec![("weekIndexes", json!([1, "3"]))],
        vec![("weekIndexes", json!([1, 2.5]))],
    ];
    for fields in bad {
        let mut overrides = fields.clone();
        overrides.push(("courseName", json!("坏安排")));
        let source = undergraduate(&[activity(&overrides), activity(&[])]);
        assert_eq!(
            vec![course(1, 3, 4, 1), course(1, 3, 4, 3)],
            parse(&source),
            "{fields:?}"
        );
    }
}

#[test]
fn undergraduate_requires_explicit_endpoints_and_a_week_array() {
    for missing in ["weekday", "startUnit", "endUnit", "weekIndexes"] {
        let mut full = activity(&[]);
        full.as_object_mut().unwrap().remove(missing);
        let source = undergraduate(&[full]);
        assert!(parse(&source).is_empty(), "{missing}");
    }
    let source = undergraduate(&[activity(&[("weekIndexes", json!([]))])]);
    assert!(parse(&source).is_empty());
}

#[test]
fn undergraduate_metadata_never_stringifies_objects_or_invents_absent_values() {
    let bad: Vec<Vec<(&str, Value)>> = vec![
        vec![("courseName", json!(" "))],
        vec![("courseName", json!({}))],
        vec![("teachers", json!("张老师"))],
        vec![("teachers", json!([{}]))],
        vec![("room", json!({}))],
    ];
    for fields in bad {
        let source = undergraduate(&[activity(&fields)]);
        assert!(parse(&source).is_empty(), "{fields:?}");
    }
    let source = undergraduate(&[activity(&[
        ("teachers", Value::Null),
        ("room", Value::Null),
    ])]);
    let mut a = course(1, 3, 4, 1);
    a.room = String::new();
    a.teacher = String::new();
    let mut b = course(1, 3, 4, 3);
    b.room = String::new();
    b.teacher = String::new();
    assert_eq!(vec![a, b], parse(&source));
}

#[test]
fn explicit_allocation_boundary_does_not_use_the_default_clock_length() {
    let source = undergraduate(&[activity(&[
        ("startUnit", json!(366)),
        ("endUnit", json!(366)),
        ("weekIndexes", weeks(&[366])),
    ])]);
    assert_eq!(vec![course(1, 366, 366, 366)], parse(&source));
    let source = postgraduate(&[pg(&[
        ("XQ", json!(7)),
        ("KSJCDM", json!(366)),
        ("ZCBH", json!(format!("{}1", "0".repeat(365)))),
    ])]);
    assert_eq!(vec![pg_course(7, 366, 366)], parse(&source));
}

#[test]
fn postgraduate_bitmap_starts_at_week_one_and_ksjcdm_is_one_explicit_node() {
    let source = postgraduate(&[pg(&[
        ("XQ", json!(7)),
        ("KSJCDM", json!(5)),
        ("ZCBH", json!("10101")),
        ("JSJCDM", json!(9)),
    ])]);
    assert_eq!(
        vec![pg_course(7, 5, 1), pg_course(7, 5, 3), pg_course(7, 5, 5)],
        parse(&source)
    );
    assert_eq!(100, fdu::confidence(&source));
    assert_eq!(
        vec!["fdu-postgraduate-results".to_string()],
        fdu::matched_features(&source)
    );
}

#[test]
fn postgraduate_disjoint_records_and_nullable_metadata_stay_independent() {
    let source = postgraduate(&[
        pg(&[("KSJCDM", json!(1))]),
        pg(&[
            ("KSJCDM", json!(3)),
            ("JSXM", Value::Null),
            ("JASMC", Value::Null),
        ]),
    ]);
    let mut c = pg_course(2, 3, 1);
    c.room = String::new();
    c.teacher = String::new();
    let mut d = pg_course(2, 3, 3);
    d.room = String::new();
    d.teacher = String::new();
    assert_eq!(
        vec![pg_course(2, 1, 1), pg_course(2, 1, 3), c, d],
        parse(&source)
    );
}

#[test]
fn postgraduate_invalid_bitmap_or_coordinate_does_not_become_another_schedule() {
    let bad: Vec<Vec<(&str, Value)>> = vec![
        vec![("XQ", json!(0))],
        vec![("XQ", json!("2"))],
        vec![("KSJCDM", json!(0))],
        vec![("KSJCDM", json!(367))],
        vec![("KSJCDM", json!(1.5))],
        vec![("KSJCDM", json!(2147483648i64))],
        vec![("ZCBH", json!("10x01"))],
        vec![("ZCBH", json!("1".repeat(367)))],
        vec![("ZCBH", json!(101))],
        vec![("ZCBH", Value::Null)],
        vec![("JSXM", json!([]))],
        vec![("JASMC", json!({}))],
    ];
    for fields in bad {
        let mut overrides = fields.clone();
        overrides.push(("KCMC", json!("坏安排")));
        let source = postgraduate(&[pg(&overrides), pg(&[])]);
        assert_eq!(
            vec![pg_course(2, 2, 1), pg_course(2, 2, 3)],
            parse(&source),
            "{fields:?}"
        );
    }
}

fn html_fixture() -> String {
    "<table class='table table-hover'><tbody>\
     <tr><td>1</td><td>旧课程</td><td>A</td><td>星期一 第1-2节</td><td>第1,3周</td><td>备注</td></tr>\
     <tr><td>B</td><td>星期日 第5-6节</td><td>第8-10双周</td><td>备注</td></tr></tbody></table>"
        .to_string()
}

#[test]
fn unrelated_json_and_ambiguous_envelopes_are_never_timetables() {
    let act = activity(&[]);
    let row = pg(&[]);
    let cases = vec![
        "{}".to_string(),
        "[]".to_string(),
        "null".to_string(),
        "{broken}".to_string(),
        "{\"results\":[]}".to_string(),
        "{\"results\":[{\"KCMC\":\"成绩\",\"XF\":3,\"CJ\":\"A\"}]}".to_string(),
        format!("{{\"activities\":[{act}]}}"),
        format!("{{\"studentTableVm\":{{\"activities\":[{act}]}}}}"),
        format!("{{\"data\":{{\"studentTableVms\":[{{\"activities\":[{act}]}}]}}}}"),
        format!("{{\"studentTableVms\":{{}},\"results\":[{row}]}}"),
        format!("{{\"studentTableVms\":[{{\"activities\":[{act}]}}],\"results\":[{row}]}}"),
        json!({"message": html_fixture()}).to_string(),
    ];
    for source in cases {
        assert!(parse(&source).is_empty(), "{source}");
        assert_eq!(0, fdu::confidence(&source), "{source}");
        assert!(fdu::matched_features(&source).is_empty(), "{source}");
    }
}

#[test]
fn malformed_undergraduate_envelope_cannot_select_another_container() {
    for tables in [
        "null",
        "[]",
        "[null]",
        "[{}]",
        "[{\"activities\":null}]",
        "[{\"activities\":{}}]",
    ] {
        let source = format!("{{\"studentTableVms\":{tables}}}");
        assert!(parse(&source).is_empty(), "{source}");
        assert_eq!(0, fdu::confidence(&source), "{source}");
    }
}

#[test]
fn non_object_rows_do_not_remove_good_rows_and_empty_bitmaps_do_not_invent_weeks() {
    let activity_rows = format!("[null,42,\"invalid\",{}]", activity(&[]));
    assert_eq!(
        vec![course(1, 3, 4, 1), course(1, 3, 4, 3)],
        parse(&format!(
            "{{\"studentTableVms\":[{{\"activities\":{activity_rows}}}]}}"
        ))
    );
    assert_eq!(
        vec![pg_course(2, 2, 1), pg_course(2, 2, 3)],
        parse(&format!(
            "{{\"results\":[null,42,\"invalid\",{}]}}",
            pg(&[])
        ))
    );
    for bitmap in ["", "000"] {
        let source = postgraduate(&[pg(&[("ZCBH", json!(bitmap))])]);
        assert!(parse(&source).is_empty(), "{bitmap}");
    }
}

#[test]
fn json_must_be_a_complete_strict_document() {
    let valid = undergraduate(&[activity(&[])]);
    for source in [
        format!("{valid} trailing"),
        valid.replace("\"studentTableVms\"", "studentTableVms"),
        valid.replace("\"courseName\"", "'courseName'"),
    ] {
        assert!(parse(&source).is_empty(), "{source}");
        assert_eq!(0, fdu::confidence(&source), "{source}");
    }
}

#[test]
fn existing_html_continuation_rows_retain_their_own_room_and_weeks() {
    let source = html_fixture();
    let mut third = Course::new("旧课程", "B", "", 7, 5, 6, 8, 10);
    third.course_type = 2;
    assert_eq!(
        vec![
            Course::new("旧课程", "A", "", 1, 1, 2, 1, 1),
            Course::new("旧课程", "A", "", 1, 1, 2, 3, 3),
            third,
        ],
        parse(&source)
    );
    assert_eq!(100, fdu::confidence(&source));
    assert_eq!(
        vec!["declared-fdu-list".to_string()],
        fdu::matched_features(&source)
    );
}

#[test]
fn existing_html_malformed_rows_do_not_carry_names_into_another_table() {
    let source = "<table class='table table-hover'><tbody>\
        <tr><td>A</td><td>星期一 第1节</td><td>1周</td><td>备注</td></tr>\
        <tr><td>1</td><td>坏课程</td><td>B</td><td>星期一 第1节</td><td>第1-3,未知周</td><td>备注</td></tr>\
        <tr><td>2</td><td></td><td>C</td><td>星期一 第1节</td><td>1周</td><td>备注</td></tr>\
        </tbody></table><table class='table table-hover'><tbody>\
        <tr><td>D</td><td>星期一 第1节</td><td>1周</td><td>备注</td></tr></tbody></table>";
    assert!(parse(source).is_empty());
}
