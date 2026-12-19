//! jw-5 长尾 THU 族: JwThuparser.kt(145 行) + JwThuScriptParser.kt(314 行)
//! (b356e2349)直译回归。基线 JwThuparserTest 17 例 + JwThuScriptParserTest 6 例
//! + JwThuIntegrationTest 6 例 + JwThuCalendarCaptureTest 6 例(3 例已由
//!   shared_calendar 覆盖, 本批补课程面)+ JwThuBindingResilienceTest 8 例。
//!   宿主层记档: FrameSnapshot/FrameTraversalTree/findAnchors/detectProtocolFromUrl
//!   与 JwThuSemesterCapture.captureWith 网络编排不在本批接缝。
//!   thu 在 TYPE_PRIORITY(16), allCandidates 断言方向为正。
//!   上游协议参考 Starrah/THUCourseHelper(MIT), 仅字段映射; 大节映射与作息表
//!   来自固定版本反编译副本核对, 未复用 wakeup-mod 源码。

use sleepy_jw::calendar::{resolve_week_count, thu as cap};
use sleepy_jw::course::Course;
use sleepy_jw::parsers::{thu, thu_script};
use sleepy_jw::registry::{candidate_types, parser_for, select_best};

fn fixture() -> String {
    std::fs::read_to_string(format!(
        "{}/../../tests/fixtures/android/jw_fixtures/thu/zhkbcx-courses.sample.html",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
}

fn thu_courses(source: &str) -> Vec<Course> {
    let out = parser_for("thu", source).unwrap();
    assert_eq!(
        out.courses,
        select_best(source, Some("thu")).0,
        "selectBest thu"
    );
    assert!(candidate_types().contains(&"thu"));
    out.courses
}

fn occurrences(courses: &[Course]) -> Vec<String> {
    let mut out = Vec::new();
    for c in courses {
        for w in c.start_week..=c.end_week {
            if c.course_type != 0 && w % 2 != c.course_type % 2 {
                continue;
            }
            for n in c.start_node..=c.end_node {
                out.push(format!(
                    "{}|{}|{}|{}|{}|{}",
                    c.name, c.teacher, c.room, c.day, n, w
                ));
            }
        }
    }
    out.sort();
    out
}

fn expected(
    name: &str,
    teacher: &str,
    room: &str,
    day: i32,
    nodes: &[i32],
    weeks: &[i32],
) -> Vec<String> {
    let mut out = Vec::new();
    for w in weeks {
        for n in nodes {
            out.push(format!("{name}|{teacher}|{room}|{day}|{n}|{w}"));
        }
    }
    out.sort();
    out
}

/// JwThuScriptParserTest.normal(:8-16)。
fn normal_script(
    name: &str,
    weeks: &str,
    big: i32,
    day: i32,
    id: &str,
    room: &str,
    teacher: &str,
) -> String {
    format!(
        "strHTML += \"<a class='mainHref' href='page?x=1234567890;{id}'>\";\n\
         strHTML += \"<b>{name}</b>\";\n\
         strHTML1 += \"；{teacher}\";\n\
         strHTML1 += \"；必修\";\n\
         strHTML1 += \"；{weeks}\";\n\
         strHTML1 += \"；{room}\";\n\
         document.getElementById('a{big}_{day}').innerHTML += strHTML;\n"
    )
}

fn script_html(body: &str, metadata: &str) -> String {
    format!("<script>{metadata}\nfunction setInitValue() {{\n{body}\n}}\nEvent.observe();</script>")
}

/// JwThuIntegrationTest.normal(:11-19), trimIndent 后无 document 前缀。
fn integ_normal(id: &str, name: &str, weeks: &str, day: i32) -> String {
    format!(
        "strHTML += \"<a class='mainHref' href='/syxk;{id}'>\";\n\
         strHTML += \"<b>{name}</b>\";\n\
         strHTML1 += \"；王老师\";\n\
         strHTML1 += \"；必修\";\n\
         strHTML1 += \"；{weeks}\";\n\
         strHTML1 += \"；A楼\";\n\
         getElementById('a1_{day}').innerHTML += strHTML;"
    )
}

fn integ_html(body: &str, meta: &str) -> String {
    format!(
        "<html><input name='p_xnxq' value='2026-2027-1'><script>{meta}\nfunction setInitValue() {{\n{body}\n}} Event.observe(window,'load',setInitValue);</script></html>"
    )
}

/// JwThuBindingResilienceTest.normal(:12-18)。
fn binding_normal() -> String {
    "strHTML += \"<a href='page?p_id=ABCDEFG1'>\";\n\
     strHTML += \"<b>数学</b>\";\n\
     strHTML1 += \"；王\"; strHTML1 += \"；必修\";\n\
     strHTML1 += \"；第1,3周\"; strHTML1 += \"；A楼\";\n\
     document.getElementById('a2_3').innerHTML += strHTML;\n"
        .to_string()
}

fn binding_html(body: &str) -> String {
    format!("<script>function setInitValue(){{{body}}}</script>")
}

/// JwThuBindingResilienceTest.renamed(:9-11), 替换顺序照抄(strHTML1 先于 strHTML)。
fn renamed(source: &str) -> String {
    source
        .replace("setInitValue", "renderSchedule")
        .replace("strHTML1", "details")
        .replace("strHTML", "courseMarkup")
        .replace("gridColumns", "headings")
        .replace("gridData", "records")
        .replace("var ", "const ")
}

fn noted(mut c: Course, note: &str) -> Course {
    c.note = note.to_string();
    c
}

fn typed(mut c: Course, ty: i32) -> Course {
    c.course_type = ty;
    c
}

fn clocked(mut c: Course, start: &str, end: &str) -> Course {
    c.start_time = start.to_string();
    c.end_time = end.to_string();
    c
}

// ---- A. JwThuparserTest ----

// 基线: big to start-end node mapping。
#[test]
fn thu_big_to_start_end_node_mapping() {
    assert_eq!(0, thu::START_NODE_MAP[0]);
    assert_eq!(1, thu::START_NODE_MAP[1]);
    assert_eq!(2, thu::END_NODE_MAP[1]);
    assert_eq!(3, thu::START_NODE_MAP[2]);
    assert_eq!(5, thu::END_NODE_MAP[2]);
    assert_eq!(6, thu::START_NODE_MAP[3]);
    assert_eq!(7, thu::END_NODE_MAP[3]);
    assert_eq!(12, thu::START_NODE_MAP[6]);
    assert_eq!(14, thu::END_NODE_MAP[6]);
}

// 基线: 14 section times have 14 entries starting 08 00。
#[test]
fn thu_fourteen_section_times() {
    assert_eq!(14, thu::THU_TIME_SLOTS.len());
    assert_eq!("08:00", thu::THU_TIME_SLOTS[0].0);
    assert_eq!("21:45", thu::THU_TIME_SLOTS[13].1);
}

// 基线: parses 5 courses with exact fields from fixture。
#[test]
fn thu_parses_five_courses_exact_fields() {
    let courses = thu_courses(&fixture());
    assert_eq!(5, courses.len());
    let math = courses.iter().find(|c| c.name == "高等数学").unwrap();
    assert_eq!(
        (1, 1, 2, 1, 8, 0),
        (
            math.day,
            math.start_node,
            math.end_node,
            math.start_week,
            math.end_week,
            math.course_type
        )
    );
    assert_eq!(
        ("张三", "六教6A201"),
        (math.teacher.as_str(), math.room.as_str())
    );
    let phys = courses.iter().find(|c| c.name == "大学物理").unwrap();
    assert_eq!(
        (3, 3, 5, 1, 16, 0),
        (
            phys.day,
            phys.start_node,
            phys.end_node,
            phys.start_week,
            phys.end_week,
            phys.course_type
        )
    );
    assert_eq!(
        ("李四", "主楼401"),
        (phys.teacher.as_str(), phys.room.as_str())
    );
    let eng = courses.iter().find(|c| c.name == "英语").unwrap();
    assert_eq!(
        (5, 10, 11, 1, 16, 1),
        (
            eng.day,
            eng.start_node,
            eng.end_node,
            eng.start_week,
            eng.end_week,
            eng.course_type
        )
    );
    assert_eq!(
        ("王五", "三教305"),
        (eng.teacher.as_str(), eng.room.as_str())
    );
    let pe = courses.iter().find(|c| c.name == "体育").unwrap();
    assert_eq!(
        (2, 6, 7, 2, 16, 2),
        (
            pe.day,
            pe.start_node,
            pe.end_node,
            pe.start_week,
            pe.end_week,
            pe.course_type
        )
    );
    assert_eq!(("赵六", "操场"), (pe.teacher.as_str(), pe.room.as_str()));
    let ds = courses.iter().find(|c| c.name == "数据结构").unwrap();
    assert_eq!(
        (4, 6, 7, 3, 15, 1),
        (
            ds.day,
            ds.start_node,
            ds.end_node,
            ds.start_week,
            ds.end_week,
            ds.course_type
        )
    );
    assert_eq!(("孙七", "主楼510"), (ds.teacher.as_str(), ds.room.as_str()));
}

// 基线: sample yields high confidence with anchor features。
#[test]
fn thu_sample_high_confidence_anchor_features() {
    let out = parser_for("thu", &fixture()).unwrap();
    assert_eq!(5, out.courses.len());
    assert!(out.confidence >= 80, "confidence was {}", out.confidence);
    for anchor in [
        "thu:p_xnxq-form",
        "thu:setInitValue-block",
        "thu:strHTML-course-link",
        "thu:aN_M-innerHTML",
        "thu:xktype-必修/限选/任选",
        "thu:week-text-grammar",
    ] {
        assert!(
            out.matched_features.iter().any(|f| f == anchor),
            "缺少 {anchor}"
        );
    }
}

// 基线: empty html yields zero courses。
#[test]
fn thu_empty_html_yields_zero() {
    let out = parser_for("thu", "<html><body></body></html>").unwrap();
    assert!(out.courses.is_empty());
    assert_eq!(0, out.confidence);
}

// 基线: login-only page yields zero with guard feature。
#[test]
fn thu_login_only_guard_feature() {
    let html = "<html><body>\n<div id='login-form'>\n    <input type='text' name='username' />\n    <form action='/login' method='post'>TUNET CAS 登录</form>\n</div>\n</body></html>";
    let out = parser_for("thu", html).unwrap();
    assert!(out.courses.is_empty());
    assert_eq!(0, out.confidence);
    assert!(out
        .matched_features
        .iter()
        .any(|f| f == "guard:login-only-no-setInitValue"));
}

// 基线: registry routes thu type to JwThuparser(parser_for 三锁替代)。
#[test]
fn thu_registry_routes_thu_type() {
    let out = parser_for("thu", &fixture()).unwrap();
    assert_eq!(5, out.courses.len());
}

// 基线: selectBest with declared thu type returns 5 courses。
#[test]
fn thu_select_best_declared_five_courses() {
    let (courses, attempts) = select_best(&fixture(), Some("thu"));
    assert_eq!(5, courses.len());
    let attempt = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("thu"))
        .expect("thu attempt");
    assert_eq!(5, attempt.course_count);
    assert!(attempt.confidence >= 80);
}

// 基线: directory to frame to registry reaches thu timetable —
// schools.json 段落地; FrameSnapshot/FrameTraversalTree/detectProtocolFromUrl 宿主层记档。
#[test]
fn thu_schools_json_tsinghua_entry() {
    let schools = sleepy_jw::catalog::parse_schools_json(include_str!("../assets/schools.json"))
        .expect("schools.json");
    let school = schools
        .iter()
        .find(|s| s.name == "清华大学")
        .expect("清华大学");
    assert_eq!(Some("thu"), school.ty.as_deref());
    assert_eq!("https://zhjwxk.cic.tsinghua.edu.cn/", school.url);
    let courses = thu_courses(&fixture());
    assert_eq!(5, courses.len());
    assert!(courses
        .iter()
        .all(|c| (1..=7).contains(&c.day) && c.start_node >= 1 && c.end_node >= c.start_node));
}

// 基线: login and unrelated scripts do not enter thu capture —
// findAnchors 宿主层记档, 解析面断言落地。
#[test]
fn thu_login_page_generates_empty() {
    let login = "<html><form action='/login'>Please sign in</form></html>";
    assert!(thu_courses(login).is_empty());
}

// 基线: missing course type still preserves week and location。
#[test]
fn thu_missing_course_type_preserves_week_location() {
    let no_type = fixture().replace("strHTML1 += \"；必修\";\n", "");
    let courses = thu_courses(&no_type);
    let course = courses.iter().find(|c| c.name == "高等数学").unwrap();
    assert_eq!(1, course.start_week);
    assert_eq!(8, course.end_week);
    assert_eq!("六教6A201", course.room);
}

// 基线: c2 without usable schedule never creates a monday placeholder。
#[test]
fn thu_c2_without_schedule_no_monday_placeholder() {
    let c2 = "<html><script>function setInitValue() {\n    strHTML = \"<a class='blue_red_none' href='/x?p_id=12345678'><b><font color='blue'>实验课</font></b></a><font color='blue'>北大</font>\";\n    getElementById('a2_3').innerHTML += strHTML;\n    } Event.observe(window, 'load', setInitValue);</script></html>";
    let (courses, skipped) = thu::generate_counted(c2);
    assert!(courses.is_empty());
    assert_eq!(1, skipped);
    let out = parser_for("thu", c2).unwrap();
    assert!(out
        .matched_features
        .iter()
        .any(|f| f == "thu:skipped-unsupported=1"));
}

// 基线: registry reports skipped C2 in mixed timetable。
#[test]
fn thu_registry_reports_skipped_c2_mixed() {
    let c2 = "strHTML = \"<a class='blue_red_none' href='/x?p_id=12345678'><b><font color='blue'>实验课</font></b></a><font color='blue'>北大</font>\";\ngetElementById('a2_3').innerHTML += strHTML;\n";
    let html = fixture().replace("Event.observe(window", &format!("{c2}Event.observe(window"));
    let (courses, attempts) = select_best(&html, Some("thu"));
    assert_eq!(5, courses.len());
    let attempt = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("thu"))
        .unwrap();
    assert!(attempt
        .matched_features
        .iter()
        .any(|f| f == "thu:skipped-unsupported=1"));
}

// 基线: missing room does not consume next course。
#[test]
fn thu_missing_room_does_not_consume_next() {
    let html = fixture().replace("strHTML1 += \"；六教6A201\";", "");
    assert!(!html.contains("六教6A201"));
    let courses = thu_courses(&html);
    assert_eq!(5, courses.len());
    assert_eq!(
        "",
        courses.iter().find(|c| c.name == "高等数学").unwrap().room
    );
    assert_eq!(
        "主楼401",
        courses.iter().find(|c| c.name == "大学物理").unwrap().room
    );
}

// 基线: incomplete course cannot swallow following course。
#[test]
fn thu_incomplete_course_cannot_swallow_following() {
    let html = fixture().replace("getElementById('a1_1').innerHTML += strHTML;", "");
    let (courses, skipped) = thu::generate_counted(&html);
    assert_eq!(4, courses.len());
    assert_eq!(1, skipped);
    assert!(courses.iter().any(|c| c.name == "大学物理"));
}

// 基线: truncated final course is counted。
#[test]
fn thu_truncated_final_course_is_counted() {
    let html = fixture().replace(
        "Event.observe(window",
        "strHTML += \"<a class='mainHref' href='/syxk;ABCDEF12'>\";\nEvent.observe(window",
    );
    let (courses, skipped) = thu::generate_counted(&html);
    assert_eq!(5, courses.len());
    assert_eq!(1, skipped);
}

// 基线: invalid week ranges are skipped and counted。
#[test]
fn thu_invalid_week_ranges_skipped_and_counted() {
    for week in ["第0-8周", "第8-3周", "第1-367周"] {
        let html = fixture().replace("前八周", week);
        let (courses, skipped) = thu::generate_counted(&html);
        assert_eq!(4, courses.len(), "{week}");
        assert_eq!(1, skipped, "{week}");
    }
}

// ---- B. JwThuScriptParserTest ----

// 基线: normal sparse weeks keep decimal names notes and no identifier credit。
#[test]
fn thu_script_sparse_weeks_decimal_names_notes_no_credit() {
    let meta = "var gridColumns = [\"课程名\",\"任课教师\",\"选课文字说明\"];\n            var gridData = [[\"分析2\",\"备选教师\",\"限选, 实验[甲]\"]];";
    let source = script_html(
        &normal_script("分析2", "第1,3-4周", 2, 3, "12345678", "A", "王"),
        meta,
    );
    let actual = thu_script::generate(&source, None);
    assert_eq!(
        vec![
            noted(
                Course::new("分析2", "A", "王", 3, 3, 5, 1, 1),
                "限选, 实验[甲]"
            ),
            noted(
                Course::new("分析2", "A", "王", 3, 3, 5, 3, 4),
                "限选, 实验[甲]"
            ),
        ],
        actual
    );
    assert_eq!(
        expected("分析2", "王", "A", 3, &[3, 4, 5], &[1, 3, 4]),
        occurrences(&actual)
    );
    assert!(actual.iter().all(|c| c.credit == 0.0));
}

// 基线: special course retains actual clocks grid note and metadata teacher。
#[test]
fn thu_script_special_course_clocks_note_teacher() {
    let special = "strHTML = \"<a class='blue_red_none' href='page?p_id=12345678'><b><font color='blue'>实验2</font></b></a><font color='blue'>北大(理科楼；第2,5周；时间：8：05-9：40)</font>\";\n            document.getElementById('a1_7').innerHTML += strHTML;";
    let meta = "var gridColumns = [\"课程名\",\"任课教师\",\"选课文字说明\"];\n            var gridData = [[\"实验2\",\"李, 陈\",\"北大教辅, 必选\"]];";
    let actual = thu_script::generate(&script_html(special, meta), None);
    let want: Vec<Course> = [2, 5]
        .iter()
        .map(|w| {
            noted(
                clocked(
                    Course::new("实验2", "理科楼(北大)", "李, 陈", 7, 1, 2, *w, *w),
                    "08:05",
                    "09:40",
                ),
                "北大教辅, 必选",
            )
        })
        .collect();
    assert_eq!(want, actual);
    assert_eq!(
        expected("实验2", "李, 陈", "理科楼(北大)", 7, &[1, 2], &[2, 5]),
        occurrences(&actual)
    );
}

// 基线: semester rescheduling moves exact original occurrence and suppresses holiday replacement。
#[test]
fn thu_script_reschedule_moves_and_suppresses() {
    let body = format!(
        "{}{}",
        normal_script("周一课程", "第1-3周", 1, 1, "12345678", "A", "王"),
        normal_script("周日课程", "第1-3周", 3, 7, "12345678", "B", "李")
    );
    let semester = r#"{"weekCount":18,"reschedule":[[1,1,2,7],[3,1]]}"#;
    let actual = thu_script::generate(&script_html(&body, ""), Some(semester));
    assert_eq!(
        vec![
            Course::new("周一课程", "A", "王", 1, 1, 2, 2, 2),
            Course::new("周一课程", "A", "王", 7, 1, 2, 2, 2),
            Course::new("周日课程", "B", "李", 7, 6, 7, 1, 1),
            Course::new("周日课程", "B", "李", 7, 6, 7, 3, 3),
        ],
        actual
    );
    let mut want = expected("周一课程", "王", "A", 1, &[1, 2], &[2]);
    want.extend(expected("周一课程", "王", "A", 7, &[1, 2], &[2]));
    want.extend(expected("周日课程", "李", "B", 7, &[6, 7], &[1, 3]));
    want.sort();
    assert_eq!(want, occurrences(&actual));
}

// 基线: captured week count applies only to known whole semester markers。
#[test]
fn thu_script_week_count_whole_semester_markers() {
    let body = format!(
        "{}{}{}",
        normal_script("全学期", "全周", 6, 6, "12345678", "A", "王"),
        normal_script("后半", "后八周", 5, 5, "12345678", "A", "王"),
        normal_script("单周课", "单周", 4, 4, "12345678", "A", "王")
    );
    let actual = thu_script::generate(&script_html(&body, ""), Some(r#"{"weekCount":18}"#));
    assert_eq!(
        Course::new("全学期", "A", "王", 6, 12, 14, 1, 18),
        actual[0]
    );
    assert_eq!(Course::new("后半", "A", "王", 5, 10, 11, 9, 18), actual[1]);
    assert_eq!(
        vec![typed(Course::new("单周课", "A", "王", 4, 8, 9, 1, 18), 1)],
        actual[2..].to_vec()
    );
    let mut want = expected(
        "全学期",
        "王",
        "A",
        6,
        &[12, 13, 14],
        &(1..=18).collect::<Vec<_>>(),
    );
    want.extend(expected(
        "后半",
        "王",
        "A",
        5,
        &[10, 11],
        &(9..=18).collect::<Vec<_>>(),
    ));
    want.extend(expected(
        "单周课",
        "王",
        "A",
        4,
        &[8, 9],
        &(1..=17).step_by(2).collect::<Vec<_>>(),
    ));
    want.sort();
    assert_eq!(want, occurrences(&actual));
}

// 基线: unknown weeks malformed semester and invalid clocks do not create records。
#[test]
fn thu_script_unknown_weeks_malformed_semester_invalid_clocks() {
    let unknown = script_html(
        &normal_script("未知", "待定", 2, 3, "12345678", "A", "王"),
        "",
    );
    assert!(thu_script::generate(&unknown, None).is_empty());
    let known = script_html(
        &normal_script("已知", "第5周", 2, 3, "12345678", "A", "王"),
        "",
    );
    for json in [
        r#"{"weekCount":2.5}"#,
        r#"{"reschedule":[[1,1,2]]}"#,
        r#"{"reschedule":[[1,1,2,7],[1,1,3,7]]}"#,
    ] {
        assert!(
            thu_script::generate(&known, Some(json)).is_empty(),
            "{json}"
        );
    }
    let bad = "strHTML = \"<a class='blue_red_none'><b><font color='blue'>坏时间</font></b></a><font color='blue'>本校(A；第5周；时间：10:00-9:00)</font>\";\n            document.getElementById('a1_1').innerHTML += strHTML;";
    assert!(thu_script::generate(&script_html(bad, ""), None).is_empty());
}

// 基线: comments cannot create courses and missing fields cannot steal next record。
#[test]
fn thu_script_comments_and_missing_fields_no_steal() {
    let commented = normal_script("注释", "第1周", 2, 3, "12345678", "A", "王")
        .trim()
        .replace('\n', "\n// ");
    let source = script_html(
        &format!(
            "// {commented}\nstrHTML += \"<a href='x1234567890;12345678'>\";strHTML += \"<b>缺周</b>\";document.getElementById('a1_1').innerHTML += strHTML;{}",
            normal_script("保留2", "第5周", 1, 2, "12345678", "http://room", "李")
        ),
        "",
    );
    let actual = thu_script::generate(&source, None);
    assert_eq!(
        vec![Course::new("保留2", "http://room", "李", 2, 1, 2, 5, 5)],
        actual
    );
    assert_eq!(
        expected("保留2", "李", "http://room", 2, &[1, 2], &[5]),
        occurrences(&actual)
    );
}

// ---- C. JwThuIntegrationTest ----

// 基线: sameCourseIdCanReuseAllFieldsInLaterGrid。
#[test]
fn thu_integ_same_course_id_reuses_fields() {
    let body = format!(
        "{}\nstrHTML += \"<a class='mainHref' href='/syxk;ABCDEFG1'>\";\ngetElementById('a2_4').innerHTML += strHTML;",
        integ_normal("ABCDEFG1", "数学", "第1-3周", 1)
    );
    assert_eq!(
        vec![
            Course::new("数学", "A楼", "王老师", 1, 1, 2, 1, 3),
            Course::new("数学", "A楼", "王老师", 4, 3, 5, 1, 3),
        ],
        thu_courses(&integ_html(&body, ""))
    );
}

// 基线: oddAndEvenWholeSemesterStayCompactWithoutMoves。
#[test]
fn thu_integ_odd_even_whole_semester_compact() {
    let body = format!(
        "{}{}",
        integ_normal("ABCDEFG1", "数学", "单周", 1),
        integ_normal("ABCDEFG2", "数学", "双周", 2)
    );
    assert_eq!(
        vec![
            typed(Course::new("数学", "A楼", "王老师", 1, 1, 2, 1, 16), 1),
            typed(Course::new("数学", "A楼", "王老师", 2, 1, 2, 2, 16), 2),
        ],
        thu_courses(&integ_html(&body, ""))
    );
}

// 基线: unsupportedAndTruncatedCandidatesAreCountedOnceAndReset。
#[test]
fn thu_integ_unsupported_truncated_counted_once_reset() {
    let body = format!(
        "{}{}\nstrHTML += \"<a class='mainHref' href='/syxk;ABCDEFG3'>\";",
        integ_normal("ABCDEFG1", "数学", "待定", 1),
        integ_normal("ABCDEFG2", "数学", "第2周", 1)
    );
    let html = integ_html(&body, "");
    let (courses, skipped) = thu::generate_counted(&html);
    assert_eq!(1, courses.len());
    assert_eq!(2, skipped);
    let (courses2, skipped2) = thu::generate_counted(&html);
    assert_eq!(courses, courses2);
    assert_eq!(2, skipped2);
}

// 基线: wrapperKeepsExistingDiagnosticsAndFiveCourseFixture。
#[test]
fn thu_integ_wrapper_keeps_diagnostics_and_fixture() {
    let out = parser_for("thu", &fixture()).unwrap();
    assert_eq!(5, out.courses.len());
    assert!(out.confidence >= 80);
    assert!(out
        .matched_features
        .iter()
        .any(|f| f == "thu:week-text-grammar"));
    let special = "strHTML = \"<a class='blue_red_none' href='/x?p_id=ABCDEFG1'><b><font color='blue'>缺失详情</font></b></a><font color='blue'>北大</font>\";\ngetElementById('a1_1').innerHTML += strHTML;";
    let invalid = integ_html(special, "");
    let (courses, skipped) = thu::generate_counted(&invalid);
    assert!(courses.is_empty());
    assert_eq!(1, skipped);
    let out = parser_for("thu", &invalid).unwrap();
    assert!(out
        .matched_features
        .iter()
        .any(|f| f == "thu:skipped-unsupported=1"));
}

// 基线: sameNameMetadataDoesNotOverwriteOtherClass。
#[test]
fn thu_integ_same_name_metadata_no_overwrite() {
    let meta = "var gridColumns = [\"课程名\",\"任课教师\",\"选课文字说明\"]; var gridData = [[\"数学\",\"甲老师\",\"甲班说明\"],[\"数学\",\"乙老师\",\"乙班说明\"]];";
    let special = "strHTML = \"<a class='blue_red_none' href='/x?p_id=ABCDEFG1'><b><font color='blue'>数学</font></b></a><font color='blue'>北大(A；第1周)</font>\"; getElementById('a1_1').innerHTML += strHTML;";
    let courses = thu_courses(&integ_html(special, meta));
    assert_eq!(1, courses.len());
    assert_eq!("", courses[0].teacher);
    assert_eq!("", courses[0].note);
}

// 基线: explicitCourseIdInMetadataLinkHasPriorityOverRepeatedName。
#[test]
fn thu_integ_explicit_course_id_metadata_priority() {
    let meta = "var gridColumns = [\"课程名\",\"任课教师\",\"选课文字说明\"]; var gridData = [[\"<a href='/x?p_id=ABCDEFG1'>数学</a>\",\"甲老师\",\"甲班说明\"],[\"<a href='/x?p_id=ABCDEFG2'>数学</a>\",\"乙老师\",\"乙班说明\"]];";
    let special = "strHTML = \"<a class='blue_red_none' href='/x?p_id=ABCDEFG1'><b><font color='blue'>数学</font></b></a><font color='blue'>北大(A；第1周)</font>\"; getElementById('a1_1').innerHTML += strHTML;";
    let courses = thu_courses(&integ_html(special, meta));
    assert_eq!(1, courses.len());
    assert_eq!("甲老师", courses[0].teacher);
    assert_eq!("甲班说明", courses[0].note);
}

// ---- D. JwThuCalendarCaptureTest(课程面; URL/网络编排已由 shared_calendar 覆盖) ----

fn capture_html(semester: &str) -> String {
    format!(
        "<input name='p_xnxq' value='{semester}'><script>function setInitValue() {{\n    strHTML += \"<a class='mainHref' href='/x;ABCDEFG1'>\";\n    strHTML += \"<b>清华课程</b>\";\n    strHTML1 += \"；王老师\";\n    strHTML1 += \"；全周\";\n    strHTML1 += \"；主楼\";\n    getElementById('a1_1').innerHTML += strHTML;\n    }} Event.observe(window,'load',setInitValue);</script>"
    )
}

// 基线: explicitSemesterSelectsTheOnlySourceCalendarUrl — captureWith 网络
// 编排宿主层记档; calendar_url 断言 + envelope 课程面落地。
#[test]
fn thu_capture_url_and_envelope_courses() {
    let html = capture_html("2026-2027-1");
    assert_eq!(
        Some("https://schedule-data.netlify.app/2026-2027-1.json".to_string()),
        cap::calendar_url(&html)
    );
    let envelope = cap::wrap(&html, r#"{"weekCount":18,"reschedule":[[1,1,2,7],[3,1]]}"#).unwrap();
    assert_eq!(
        vec![
            Course::new("清华课程", "主楼", "王老师", 1, 1, 2, 2, 2),
            Course::new("清华课程", "主楼", "王老师", 1, 1, 2, 4, 18),
            Course::new("清华课程", "主楼", "王老师", 7, 1, 2, 2, 2),
        ],
        thu_courses(&envelope)
    );
}

// 基线: capturedCalendarSurvivesRegistryStaticAndDraftWithItsWeekCount。
#[test]
fn thu_capture_survives_registry_static_week_count() {
    let payload = cap::wrap(
        &capture_html("2026-2027-1"),
        r#"{"weekCount":18,"reschedule":[[1,1,2,7],[3,1]]}"#,
    )
    .unwrap();
    assert_eq!(
        vec![
            Course::new("清华课程", "主楼", "王老师", 1, 1, 2, 2, 2),
            Course::new("清华课程", "主楼", "王老师", 1, 1, 2, 4, 18),
            Course::new("清华课程", "主楼", "王老师", 7, 1, 2, 2, 2),
        ],
        thu_courses(&payload)
    );
    assert_eq!(18, resolve_week_count(&payload, Some("thu"), ""));
    let wrong = payload.replace(
        "\"semester\":\"2026-2027-1\"",
        "\"semester\":\"2026-2027-2\"",
    );
    assert_ne!(wrong, payload, "envelope 序列化含学期字段");
    assert!(select_best(&wrong, Some("thu")).0.is_empty());
    assert_eq!(0, resolve_week_count(&wrong, Some("thu"), ""));
}

// 基线: changedSemesterAndMalformedEnvelopeAreRejected。
#[test]
fn thu_capture_changed_semester_malformed_envelope_rejected() {
    let valid = cap::wrap(&capture_html("2026-2027-1"), r#"{"weekCount":18}"#).unwrap();
    let courses = thu_courses(&valid);
    assert_eq!(1, courses.len());
    assert_eq!(18, courses[0].end_week);
    let wrong_semester = valid.replace(
        "\"semester\":\"2026-2027-1\"",
        "\"semester\":\"2026-2027-2\"",
    );
    let zero_count = valid.replace("\"weekCount\":18", "\"weekCount\":0");
    let string_flag = valid.replace("\"sleepyThuCapture\":true", "\"sleepyThuCapture\":\"true\"");
    for raw in [&wrong_semester, &zero_count, &string_flag] {
        assert_ne!(raw, &valid);
        assert!(thu_courses(raw).is_empty(), "{raw}");
    }
}

// ---- E. JwThuBindingResilienceTest ----

// 基线: THU function and buffers can be renamed with coordinate whitespace。
#[test]
fn thu_binding_renamed_with_coordinate_whitespace() {
    let original = fixture();
    let variant = renamed(&original)
        .replace("getElementById(", "getElementById ( ")
        .replace(").innerHTML", " ) . innerHTML");
    let expected = thu_courses(&original);
    assert_eq!(5, expected.len());
    assert_eq!(expected, thu_courses(&variant));
    assert!(parser_for("thu", &variant).unwrap().confidence >= 90);
    assert_eq!(expected, select_best(&variant, Some("thu")).0);
}

// 基线: renamed metadata keeps special clocks teacher and note。
#[test]
fn thu_binding_renamed_metadata_special_clocks() {
    let source = binding_html(
        "\n            var gridColumns=[\"课程名\",\"任课教师\",\"选课文字说明\"];\n            var gridData=[[\"实验\",\"李, 陈\",\"必选, 甲[班]\"]];\n            strHTML=\"<a class='blue_red_none' href='page?p_id=ABCDEFG1'><b><font color='blue'>实验</font></b></a><font color='blue'>北大(A楼；第2,5周；时间：8:05-9:40)</font>\";\n            document.getElementById('a1_7').innerHTML += strHTML;\n        ",
    );
    let want: Vec<Course> = [2, 5]
        .iter()
        .map(|w| {
            noted(
                clocked(
                    Course::new("实验", "A楼(北大)", "李, 陈", 7, 1, 2, *w, *w),
                    "08:05",
                    "09:40",
                ),
                "必选, 甲[班]",
            )
        })
        .collect();
    assert_eq!(want, thu_courses(&renamed(&source)));
}

// 基线: unrelated semicolon strings do not enter renamed details。
#[test]
fn thu_binding_unrelated_semicolon_strings_excluded() {
    let source = renamed(&binding_html(&binding_normal())).replace(
        "details += \"；A楼\";",
        "noise += \"；无关地点\"; details += \"；A楼\";",
    );
    assert_eq!(
        thu_courses(&binding_html(&binding_normal())),
        thu_courses(&source)
    );
}

// 基线: renamed inherited course keeps its fields across coordinates。
#[test]
fn thu_binding_renamed_inherited_course_fields() {
    let source = binding_html(&format!(
        "{}strHTML += \"<a href='page?p_id=ABCDEFG1'>\";\n            document.getElementById('a2_4').innerHTML += strHTML;",
        binding_normal()
    ));
    let want: Vec<Course> = [3, 4]
        .iter()
        .flat_map(|day| {
            [1, 3]
                .iter()
                .map(move |w| Course::new("数学", "A楼", "王", *day, 3, 5, *w, *w))
        })
        .collect();
    assert_eq!(want, thu_courses(&renamed(&source)));
}

// 基线: separate scripts cannot complete another scripts course。
#[test]
fn thu_binding_separate_scripts_cannot_complete() {
    let normal = binding_normal();
    let partial = normal.split("document.getElementById").next().unwrap();
    let source = format!(
        "<script>function setInitValue(){{{partial}}}</script><script>document.getElementById('a2_3').innerHTML += strHTML;</script>"
    );
    assert!(thu_courses(&source).is_empty());
}

// 基线: quoted and commented coordinate examples cannot create courses。
#[test]
fn thu_binding_quoted_commented_examples_no_courses() {
    let body = renamed(&binding_normal());
    let quoted = serde_json::to_string(&body).unwrap();
    for text in [
        format!("/*{body}*/"),
        format!("const example={quoted};"),
        format!("const example=`{body}`;"),
    ] {
        assert!(
            thu_courses(&format!("<script>{text}</script>")).is_empty(),
            "{text}"
        );
    }
}

// 基线: unrelated arrays do not remove metadata from a matching course。
#[test]
fn thu_binding_unrelated_arrays_keep_metadata() {
    let special = "courseMarkup=\"<a class='blue_red_none' href='page?p_id=ABCDEFG1'><b><font color='blue'>实验</font></b></a><font color='blue'>北大(A楼；第2周)</font>\";\n            document.getElementById('a1_7').innerHTML += courseMarkup;";
    let metadata = "const headings=[\"课程名\",\"任课教师\",\"选课文字说明\"];\n            const records=[[\"实验\",\"李老师\",\"必选说明\"]];";
    let noise = "const unrelated=[[\"菜单\",\"无关教师\",\"无关说明\"]];";
    let want = vec![noted(
        Course::new("实验", "A楼(北大)", "李老师", 7, 1, 2, 2, 2),
        "必选说明",
    )];
    for body in [
        format!("{noise}{metadata}{special}"),
        format!("{metadata}{noise}{special}"),
    ] {
        assert_eq!(want, thu_courses(&binding_html(&body)));
    }
}

// 基线: unrelated heading schema does not select columns for course metadata。
#[test]
fn thu_binding_unrelated_heading_schema_not_selected() {
    let body = "const menuHeadings=[\"编号\",\"课程名\"];\n            const menuRows=[[\"课程列表\",\"无关\"]];\n            const headings=[\"任课教师\",\"选课文字说明\",\"课程名\"];\n            const records=[[\"李老师\",\"必选说明\",\"实验\"]];\n            courseMarkup=\"<a class='blue_red_none' href='page?p_id=ABCDEFG1'><b><font color='blue'>实验</font></b></a><font color='blue'>北大(A楼；第2周)</font>\";\n            document.getElementById('a1_7').innerHTML += courseMarkup;";
    assert_eq!(
        vec![noted(
            Course::new("实验", "A楼(北大)", "李老师", 7, 1, 2, 2, 2),
            "必选说明"
        )],
        thu_courses(&binding_html(body))
    );
}
