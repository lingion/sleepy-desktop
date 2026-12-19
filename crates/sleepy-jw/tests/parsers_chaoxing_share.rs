//! JwChaoxingShareOccurrenceTest(7 例, b356e2349)直译: LessonArray 公开
//! 分享协议。URL_PATTERN/FETCH_JS 常量逐字锁; mergeCourseWeeks 共享单点
//! (weeks.rs); draft/entity 映射用例属宿主层接缝, 本批以 parser_for +
//! select_best 双锁对位 assertRoutes。
//! share URL 识别用例(detectProtocolFromUrlImpl)属宿主层, 以 is_share_url 锁。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::chaoxing_share;
use sleepy_jw::registry::{parser_for, select_best};

fn typed(mut course: Course, ty: i32) -> Course {
    course.course_type = ty;
    course
}

fn jc(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    from: i32,
    to: i32,
) -> Course {
    Course::new(name, room, teacher, day, sn, en, from, to)
}

fn assert_routes(source: &str, expected: Vec<Course>) {
    assert_eq!(
        expected,
        parser_for("chaoxing_share", source)
            .expect("parserFor")
            .courses
    );
    assert_eq!(expected, select_best(source, Some("chaoxing_share")).0);
}

#[test]
fn share_url_is_recognized_independently_of_academic_tenant_domains() {
    assert!(chaoxing_share::is_share_url(
        "https://kb.chaoxing.com/curriculum/share.html?id=sample"
    ));
    for url in [
        "https://kb.chaoxing.com.evil.test/share.html?id=x",
        "https://example.test/?next=https://kb.chaoxing.com/share.html?id=x",
        "https://kb.chaoxing.com/share.html",
    ] {
        assert!(!chaoxing_share::is_share_url(url), "{url}");
    }
}

#[test]
fn fetch_js_constant_matches_baseline_byte_for_byte() {
    // 基线侧独立来源(审查 F4): 冻结参照树 JwChaoxingShareCapture.kt blob
    // (b356e2349) 内 FETCH_JS raw string 逐字 python 导出的第二份快照,
    // 与实现侧常量消费的 chaoxing_share_fetch.js 夹具来源分离,
    // 任一侧偏离基线原文即可检出。
    let baseline_blob = include_str!(
        "../../../tests/fixtures/android/jw/fixtures/chaoxing_share_fetch_baseline_blob.js"
    );
    assert_eq!(baseline_blob, chaoxing_share::FETCH_JS);
    assert_eq!(
        r"^https?://kb\.chaoxing\.com/[^?#]*\.html\?[^#]+(?:#.*)?$",
        chaoxing_share::URL_PATTERN
    );
}

#[test]
fn length_online_location_and_unordered_sparse_weeks_preserve_all_fields() {
    let source = r#"[
        {"name":"实验","dayOfWeek":7,"beginNumber":3,"length":3,"location":"A301","onlineLocation":"线上会议123","teacherName":"张老师","weeks":"7, 1,3,3,5"},
        {"name":"同名课","dayOfWeek":1,"beginNumber":8,"length":2,"location":null,"onlineLocation":"线上B","teacherName":null,"weeks":"2,4,10"}
    ]"#;
    assert_routes(
        source,
        vec![
            typed(jc("实验", "A301线上会议123", "张老师", 7, 3, 5, 1, 7), 1),
            typed(jc("同名课", "线上B", "", 1, 8, 9, 2, 4), 2),
            jc("同名课", "线上B", "", 1, 8, 9, 10, 10),
        ],
    );
}

#[test]
fn repeated_weekly_fetch_rows_do_not_duplicate_lessons_or_merge_changed_rooms() {
    let a = r#"{"name":"实验","dayOfWeek":2,"beginNumber":1,"length":2,"location":"A","teacherName":"张","weeks":"1,3"}"#;
    let b = r#"{"name":"实验","dayOfWeek":2,"beginNumber":3,"length":1,"location":"B","teacherName":"张","weeks":"5"}"#;
    assert_routes(
        &format!("[{a},{a},{b}]"),
        vec![
            typed(jc("实验", "A", "张", 2, 1, 2, 1, 3), 1),
            jc("实验", "B", "张", 2, 3, 3, 5, 5),
        ],
    );
}

#[test]
fn missing_malformed_or_nonpositive_coordinates_never_fall_back_to_a_generic_parser() {
    for (day, begin, length, weeks) in [
        ("0", "1", "2", "1"),
        ("8", "1", "2", "1"),
        ("1", "0", "2", "1"),
        ("1", "1", "0", "1"),
        ("1", "1", "-1", "1"),
        ("1", "2147483647", "2", "1"),
        ("1", "1", "2", ""),
        ("1", "1", "2", "0,1"),
        ("1", "1", "2", "1,x"),
        ("1", "1", "2", "1-3"),
    ] {
        let source = format!(
            r#"[{{"name":"错误课","dayOfWeek":{day},"beginNumber":{begin},"length":{length},"weeks":"{weeks}"}}]"#
        );
        assert_routes(&source, Vec::new());
    }
    assert_routes(
        r#"[{"name":"缺长度","dayOfWeek":1,"beginNumber":1,"weeks":"1"}]"#,
        Vec::new(),
    );
    assert_routes(
        r#"{"rows":[{"kcmc":"其他协议","xingqi":1,"xjc":1,"zcstr":"1"}]}"#,
        Vec::new(),
    );
}

#[test]
fn overlapping_weekly_responses_produce_exactly_one_occurrence_per_unchanged_lesson() {
    let first = r#"{"name":"实验","dayOfWeek":2,"beginNumber":1,"length":2,"location":"A","teacherName":"张","weeks":"1,3,5"}"#;
    let second = r#"{"name":"实验","dayOfWeek":2,"beginNumber":1,"length":2,"location":"A","teacherName":"张","weeks":"3,5,7"}"#;
    let room_change = r#"{"name":"实验","dayOfWeek":2,"beginNumber":1,"length":2,"location":"B","teacherName":"张","weeks":"3,5"}"#;
    let teacher_change = r#"{"name":"实验","dayOfWeek":2,"beginNumber":1,"length":2,"location":"A","teacherName":"李","weeks":"3"}"#;
    assert_routes(
        &format!("[{first},{second},{room_change},{teacher_change}]"),
        vec![
            typed(jc("实验", "A", "张", 2, 1, 2, 1, 7), 1),
            typed(jc("实验", "B", "张", 2, 1, 2, 3, 5), 1),
            jc("实验", "A", "李", 2, 1, 2, 3, 3),
        ],
    );
}

#[test]
fn week_values_beyond_the_shared_draft_bound_cannot_produce_unusable_courses() {
    assert_routes(
        r#"[{"name":"错误课","dayOfWeek":2,"beginNumber":1,"length":2,"weeks":"1,367"}]"#,
        Vec::new(),
    );
}
