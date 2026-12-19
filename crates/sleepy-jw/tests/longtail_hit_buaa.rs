//! jw-5 长尾 HitBuaa 组: JwHitParser.kt(55 行)/JwBuaaParser.kt(50 行)
//! (b356e2349)直译回归。基线 UndergradRoundThreeHitTest 4 例 +
//! JwHitEmptyTeacherTest 2 例 + UndergradRoundThreeBuaaTest 4 例逐字搬入。
//! hit/buaa 均在 DECLARED_ONLY_TYPES(空结果不回退), 不在 TYPE_PRIORITY;
//! parseHtmlStatic/assertDeclaredHtmlFrame 宿主层记档,
//! parser_for/select_best/draft 三锁替代。
//! 两解析器未覆写基类 confidence/matchedFeatures(恒 0/空)。

use serde_json::{json, Value};

use sleepy_jw::catalog::School;
use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::registry::{parser_for, select_best};

fn routes(ty: &str, source: &str) -> Vec<Course> {
    let courses = parser_for(ty, source).unwrap().courses;
    assert_eq!(courses, select_best(source, Some(ty)).0, "selectBest {ty}");
    let school = School::new("T", "协议回归", "", Some(ty));
    let snapshot = JwImportDraftSnapshot {
        school,
        courses: courses.clone(),
        ..Default::default()
    };
    let restored = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot)).unwrap();
    assert_eq!(courses, restored.courses, "draft 往返 {ty}");
    courses
}

fn typed(mut c: Course, ty: i32) -> Course {
    c.course_type = ty;
    c
}

fn full(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
    ty: i32,
    start: &str,
    end: &str,
    credit: f32,
    note: &str,
) -> Course {
    let mut c = Course::new(name, room, teacher, day, sn, en, sw, ew);
    c.course_type = ty;
    c.start_time = start.into();
    c.end_time = end.into();
    c.credit = credit;
    c.note = note.into();
    c
}

// ══ HIT: UndergradRoundThreeHitTest 4 例 ══

/// 基线 hitTable(:46-47)。
fn hit_table(nodes: &str, card: &str, eight_columns: bool, anchor: &str) -> String {
    format!(
        "<table {anchor}><tr>{}<td>{nodes}</td><td>{card}</td>{}</tr></table>",
        if eight_columns { "" } else { "<td>上午</td>" },
        "<td></td>".repeat(6)
    )
}

// 基线: hitPreservesMultipleTeachersLocalParityAndSparseWeeks。
#[test]
fn hit_multiple_teachers_local_parity_sparse_weeks() {
    let source = hit_table(
        "第1-2节",
        "数学<br>王老师[1-5单]周A，李老师[2-8双]周B<br>英语<br>陈老师[1,3,7]周C",
        false,
        "class='xfyq_con'",
    );
    assert_eq!(
        vec![
            typed(Course::new("数学", "A", "王老师", 1, 1, 2, 1, 5), 1),
            typed(Course::new("数学", "B", "李老师", 1, 1, 2, 2, 8), 2),
            Course::new("英语", "C", "陈老师", 1, 1, 2, 1, 1),
            Course::new("英语", "C", "陈老师", 1, 1, 2, 3, 3),
            Course::new("英语", "C", "陈老师", 1, 1, 2, 7, 7),
        ],
        routes("hit", &source)
    );
}

// 基线: hitSupportsEightColumnRowsExplicitNodesAndSameNameContinuation。
#[test]
fn hit_eight_columns_explicit_nodes_continuation() {
    let source = hit_table(
        "第3,5节",
        "数学<br>王老师[1-8]周A第9-10节<br>李老师[9-16]周B第9-10节",
        true,
        "class='xfyq_con'",
    );
    assert_eq!(
        vec![
            Course::new("数学", "A", "王老师", 1, 9, 10, 1, 8),
            Course::new("数学", "B", "李老师", 1, 9, 10, 9, 16),
        ],
        routes("hit", &source)
    );
    assert_eq!(
        vec![
            Course::new("数学", "A", "王老师", 1, 3, 3, 1, 8),
            Course::new("数学", "A", "王老师", 1, 5, 5, 1, 8),
        ],
        routes(
            "hit",
            &hit_table(
                "第3,5节",
                "数学<br>王老师[1-8]周A",
                true,
                "class='xfyq_con'"
            )
        )
    );
}

// 基线: hitUsesFirstProductiveHeadSegmentAndSecondSchoolAnchor。
#[test]
fn hit_first_productive_head_segment_second_anchor() {
    let source = format!(
        "<head>metadata</head>{}<head>duplicate</head>{}",
        hit_table("第1-2节", "数学<br>王老师[1-8周]A", false, "id='xszp'"),
        hit_table(
            "第9-10节",
            "数学<br>王老师[1-8]周A",
            false,
            "class='xfyq_con'"
        )
    );
    assert_eq!(
        vec![Course::new("数学", "A", "王老师", 1, 1, 2, 1, 8)],
        routes("hit", &source)
    );
}

// 基线: hitRejectsBadRangesAndNeverBorrowsNameAcrossCells。
#[test]
fn hit_rejects_bad_ranges_no_name_borrow() {
    for (node, raw) in [
        ("第0节", "数学<br>王老师[1-8]周A"),
        ("第1-2节", "数学<br>王老师[8-1]周A"),
        ("第1-2节", "数学<br>王老师[1-367]周A"),
        ("第1-2节", "王老师[1-8]周A"),
        ("第1-2节", "数学<br>王老师[未知]周A"),
    ] {
        assert!(
            routes("hit", &hit_table(node, raw, false, "class='xfyq_con'")).is_empty(),
            "{node} {raw}"
        );
    }
    let source = hit_table(
        "第1-2节",
        "数学<br>王老师[1-8]周A",
        false,
        "class='xfyq_con'",
    )
    .replacen("<td></td>", "<td>李老师[1-8]周B</td>", 1);
    assert_eq!(
        vec![Course::new("数学", "A", "王老师", 1, 1, 2, 1, 8)],
        routes("hit", &source)
    );
}

// ══ HIT: JwHitEmptyTeacherTest 2 例 ══

fn empty_teacher_parse(card: &str) -> Vec<Course> {
    let source = format!(
        "<table class='xfyq_con'><tr><td>上午</td><td>第1-2节</td><td>{card}</td>{}</tr></table>",
        "<td></td>".repeat(6)
    );
    parser_for("hit", &source).unwrap().courses
}

// 基线: preservesSourceArrangementWithoutTeacherOrRoom。
#[test]
fn hit_empty_teacher_preserves_arrangement() {
    assert_eq!(
        vec![Course::new("数学", "A", "", 1, 1, 2, 1, 8)],
        empty_teacher_parse("数学<br>[1-8]周A")
    );
    assert_eq!(
        vec![Course::new("数学", "", "", 1, 1, 2, 1, 8)],
        empty_teacher_parse("数学<br>[1-8]周")
    );
}

// 基线: keepsTeachersScopedToEachArrangementAndRequiresCourseName。
#[test]
fn hit_teachers_scoped_and_course_name_required() {
    assert_eq!(
        vec![
            Course::new("数学", "A", "", 1, 1, 2, 1, 8),
            Course::new("数学", "B", "李老师", 1, 1, 2, 9, 16),
        ],
        empty_teacher_parse("数学<br>[1-8]周A，李老师[9-16]周B")
    );
    assert!(empty_teacher_parse("[1-8]周A").is_empty());
    assert!(empty_teacher_parse("数学<br>[8-1]周A").is_empty());
}

// ══ BUAA: UndergradRoundThreeBuaaTest 4 例 ══

/// 基线 buaaSource(:59-63): titleDetail = 8 空串 + 课程备注。
fn buaa_source(texts: &[&str], credit: &str, start_time: &str, end_time: &str) -> Value {
    let mut title: Vec<Value> = (0..8).map(|_| json!("")).collect();
    title.push(json!("课程备注"));
    json!({
        "datas": {
            "arrangedList": [{
                "courseName": "数学",
                "dayOfWeek": 7,
                "beginSection": 3,
                "endSection": 4,
                "placeName": "A",
                "credit": credit,
                "beginTime": start_time,
                "endTime": end_time,
                "titleDetail": title,
                "cellDetail": texts.iter().map(|t| json!({"text": t})).collect::<Vec<_>>(),
            }]
        }
    })
}

fn buaa_default(texts: &[&str]) -> String {
    buaa_source(texts, "2.5", "09:50", "11:25").to_string()
}

// 基线: buaaAssociatesEveryTeacherWithTheirOwnWeeks。
#[test]
fn buaa_every_teacher_own_weeks() {
    let source = buaa_default(&["王老师[1-5周(单)] 李老师[2-8周(双)]"]);
    assert_eq!(
        vec![
            full(
                "数学",
                "A",
                "王老师",
                7,
                3,
                4,
                1,
                5,
                1,
                "09:50",
                "11:25",
                2.5,
                "课程备注"
            ),
            full(
                "数学",
                "A",
                "李老师",
                7,
                3,
                4,
                2,
                8,
                2,
                "09:50",
                "11:25",
                2.5,
                "课程备注"
            ),
        ],
        routes("buaa", &source)
    );
}

// 基线: buaaReadsBothWeekFirstFormsAndPlaceOverrides。
#[test]
fn buaa_week_first_forms_place_overrides() {
    let source = buaa_default(&["1-5周(单),8周 王老师[主讲] B", "2,4,8周 李老师 C 3节"]);
    assert_eq!(
        vec![
            full(
                "数学",
                "B",
                "王老师",
                7,
                3,
                4,
                1,
                5,
                1,
                "09:50",
                "11:25",
                2.5,
                "课程备注"
            ),
            full(
                "数学",
                "B",
                "王老师",
                7,
                3,
                4,
                8,
                8,
                0,
                "09:50",
                "11:25",
                2.5,
                "课程备注"
            ),
            full(
                "数学",
                "C",
                "李老师",
                7,
                3,
                4,
                2,
                2,
                0,
                "09:50",
                "11:25",
                2.5,
                "课程备注"
            ),
            full(
                "数学",
                "C",
                "李老师",
                7,
                3,
                4,
                4,
                4,
                0,
                "09:50",
                "11:25",
                2.5,
                "课程备注"
            ),
            full(
                "数学",
                "C",
                "李老师",
                7,
                3,
                4,
                8,
                8,
                0,
                "09:50",
                "11:25",
                2.5,
                "课程备注"
            ),
        ],
        routes("buaa", &source)
    );
}

// 基线: buaaRejectsInvalidArrangementInsteadOfDefaultingWholeSemester。
#[test]
fn buaa_rejects_invalid_arrangement_no_whole_semester_default() {
    for text in [
        "王老师[8-1周]",
        "王老师[0-8周]",
        "王老师[1-367周]",
        "王老师[未知周]",
        "1-8周",
        "A101",
        "王老师[1-8周] 无法识别尾注",
    ] {
        assert!(routes("buaa", &buaa_default(&[text])).is_empty(), "{text}");
    }
    let base = buaa_source(&["王老师[1-8周]"], "2.5", "09:50", "11:25");
    for (key, value) in [
        ("dayOfWeek", json!(8)),
        ("beginSection", json!(0)),
        ("endSection", json!(2)),
        ("beginTime", json!("23:00")),
        ("endTime", json!("")),
    ] {
        let mut copy = base.clone();
        copy["datas"]["arrangedList"][0][key] = value.clone();
        assert!(
            routes("buaa", &copy.to_string()).is_empty(),
            "{key}={value}"
        );
    }
    let mut no_detail = base.clone();
    no_detail["datas"]["arrangedList"][0]
        .as_object_mut()
        .unwrap()
        .remove("cellDetail");
    assert!(routes("buaa", &no_detail.to_string()).is_empty());
}

// 基线: buaaKeepsPeriodOnlyDataAndNormalizesInvalidCredit。
#[test]
fn buaa_period_only_data_invalid_credit_normalized() {
    for credit in ["NaN", "Infinity", "-2"] {
        assert_eq!(
            vec![full(
                "数学",
                "A",
                "王老师",
                7,
                3,
                4,
                1,
                8,
                0,
                "",
                "",
                0.0,
                "课程备注"
            )],
            routes(
                "buaa",
                &buaa_source(&["王老师[1-8周]"], credit, "", "").to_string()
            ),
            "credit={credit}"
        );
    }
}
