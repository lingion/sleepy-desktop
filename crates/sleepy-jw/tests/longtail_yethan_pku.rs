//! jw-5 长尾 YethanPku 组: JwYethanParser.kt(173 行)/JwPekingParser.kt(54 行)
//! (b356e2349)直译回归。
//! 基线 JwYethanParserTest.kt 20 例中解析面 17 例 + live 包 5 例逐字搬入
//! (detectProtocolFromUrlForTest 3 断言在 sleepy-app jw_login/protocol_detect.rs,
//! 宿主层不在本批接缝, 报告记档; ALL_TYPES 36 计数+yethan 紧跟 bjtu 归
//! oracle AllTypes 批记档) + UndergradRoundThreeBPkuTest.kt 4 例 +
//! JwJsonDataResilienceTest.kt YETHAN 2 例。
//! assertUndergradBImportRoutes 的 parseHtmlStatic/assertDeclaredHtmlFrame
//! 宿主层记档, parser_for/select_best/draft 三锁替代。
//! 注意: pku/yethan 均在 TYPE_PRIORITY, allCandidates 断言方向与长尾组相反。

use serde_json::{json, Value};

use sleepy_jw::catalog::{parse_schools_json, School};
use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::registry::{candidate_types, parser_for, select_best};

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../tests/fixtures/android/jw_fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
}

/// Occurrence 十字段(name/room/teacher/week/day/node/start/end/credit/note),
/// toSet 语义 = 排序去重 Vec。
fn occurrences(rows: &[Course]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in rows {
        for week in r.start_week..=r.end_week {
            if r.course_type != 0 && week % 2 != r.course_type % 2 {
                continue;
            }
            for node in r.start_node..=r.end_node {
                out.push(format!(
                    "{}|{}|{}|{week}|{}|{node}|{}|{}|{:?}|{}",
                    r.name, r.room, r.teacher, r.day, r.start_time, r.end_time, r.credit, r.note
                ));
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn expected(
    name: &str,
    room: &str,
    teacher: &str,
    weeks: &[i32],
    day: i32,
    nodes: &[i32],
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for week in weeks {
        for node in nodes {
            out.push(format!(
                "{name}|{room}|{teacher}|{week}|{day}|{node}|||0.0|"
            ));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// assertUndergradBImportRoutes 三锁替代: parserFor + selectBest + draft 往返。
/// pku/yethan 在 TYPE_PRIORITY, 候选序必含。
fn routes(ty: &str, html: &str) -> Vec<Course> {
    let courses = parser_for(ty, html).unwrap().courses;
    assert_eq!(courses, select_best(html, Some(ty)).0, "selectBest {ty}");
    assert!(candidate_types().contains(&ty), "allCandidates 必含 {ty}");
    let schools = parse_schools_json(include_str!("../assets/schools.json")).expect("schools.json");
    let school: School = schools
        .iter()
        .find(|s| s.ty.as_deref() == Some(ty))
        .cloned()
        .unwrap_or_default();
    let snapshot = JwImportDraftSnapshot {
        school,
        courses: courses.clone(),
        ..Default::default()
    };
    let restored = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot)).unwrap();
    assert_eq!(courses, restored.courses, "draft 往返 {ty}");
    courses
}

// ══ PKU: UndergradRoundThreeBPkuTest 4 例 ══

fn pku(timing: &str, status: &str) -> String {
    let cells = ["数学", "", "", "", "王师", "", "", timing, status, "", ""];
    let tds: String = cells.iter().map(|c| format!("<td>{c}</td>")).collect();
    format!("<table class='datagrid'><tbody><tr>{tds}</tr></tbody></table>")
}

// 基线: pkuKeepsPositiveWeeksAndNodesWithoutArbitraryCeilings。
#[test]
fn pku_keeps_positive_weeks_and_nodes_without_arbitrary_ceilings() {
    let html = pku("400~401周 周一31~32节 A", "已选");
    assert_eq!(
        expected("数学", "A", "王师", &[400, 401], 1, &[31, 32]),
        occurrences(&routes("pku", &html))
    );
}

// 基线: pkuResetsEachBlockSingleWeekAndSingleNode。
#[test]
fn pku_resets_each_block_single_week_and_single_node() {
    let html = pku("1~5周 周一3~4节(单) A<br>8周 周三7节 B", "已选");
    let mut want = expected("数学", "A", "王师", &[1, 3, 5], 1, &[3, 4]);
    want.extend(expected("数学", "B", "王师", &[8], 3, &[7]));
    want.sort();
    want.dedup();
    assert_eq!(want, occurrences(&routes("pku", &html)));
}

// 基线: pkuMalformedBlockDoesNotInheritEarlierCoordinates(含未选拒)。
#[test]
fn pku_malformed_block_does_not_inherit_earlier_coordinates() {
    let html = pku(
        "1~5周 周一3~4节 A<br>8周 没有时间 B<br>2~4周 周二5~6节 C",
        "已选",
    );
    let mut want = expected("数学", "A", "王师", &[1, 2, 3, 4, 5], 1, &[3, 4]);
    want.extend(expected("数学", "C", "王师", &[2, 3, 4], 2, &[5, 6]));
    want.sort();
    want.dedup();
    assert_eq!(want, occurrences(&routes("pku", &html)));
    assert_eq!(
        Vec::<String>::new(),
        occurrences(&routes("pku", &pku("1~5周 周一3~4节 A", "未选")))
    );
}

// 基线: pkuBracketRoomAndInvalidCoordinates。
#[test]
fn pku_bracket_room_and_invalid_coordinates() {
    assert_eq!(
        expected("数学", "C101", "王师", &[6], 7, &[11]),
        occurrences(&routes("pku", &pku("6周 周日11节(C101)", "已选")))
    );
    for timing in [
        "9~2周 周一1~2节 A",
        "1~8周 周一0节 A",
        "0~8周 周一1~2节 A",
        "1~8周 周一5~3节 A",
    ] {
        assert_eq!(
            Vec::<String>::new(),
            occurrences(&routes("pku", &pku(timing, "已选"))),
            "{timing}"
        );
    }
}

// ══ YETHAN: JwYethanParserTest 样张面 ══

fn yethan_parse() -> Vec<Course> {
    parser_for("yethan", &fixture("yethan-schedule.json"))
        .unwrap()
        .courses
}

// 基线: parses YETHAN schedule - total count。
#[test]
fn yethan_parses_schedule_total_count() {
    assert_eq!(
        6,
        yethan_parse().len(),
        "每个有效 classTime 段应为 1 个 JwCourse"
    );
}

// 基线: dunhao week enumeration - 7、10-12、14-15周 周三5节。
#[test]
fn yethan_dunhao_week_enumeration_shares_one_suffix() {
    let rows = yethan_parse();
    let a: Vec<&Course> = rows
        .iter()
        .filter(|c| c.name == "测试课程A" && c.start_node == 5)
        .collect();
    assert_eq!(3, a.len(), "顿号枚举应拆出 3 个周次段");
    let mut weeks: Vec<(i32, i32)> = a.iter().map(|c| (c.start_week, c.end_week)).collect();
    weeks.sort_by_key(|w| w.0);
    assert_eq!(vec![(7, 7), (10, 12), (14, 15)], weeks);
    assert!(a.iter().all(|c| c.day == 3));
    assert!(a.iter().all(|c| c.start_node == 5 && c.end_node == 5));
}

// 基线: contiguous week range - 1-17周。
#[test]
fn yethan_contiguous_week_range() {
    let rows = yethan_parse();
    let b = rows.iter().find(|c| c.name == "测试课程B").unwrap();
    assert_eq!(
        (5, 3, 4, 1, 17, 0),
        (
            b.day,
            b.start_node,
            b.end_node,
            b.start_week,
            b.end_week,
            b.course_type
        )
    );
}

// 基线: teacher kept whole from staffName。
#[test]
fn yethan_teacher_kept_whole_from_staff_name() {
    let rows = yethan_parse();
    let a = rows.iter().find(|c| c.name == "测试课程A").unwrap();
    assert_eq!("教师甲", a.teacher);
}

// 基线: place bracket discrimination - room(campus)(teacher)。
#[test]
fn yethan_place_double_bracket_drops_teacher() {
    let rows = yethan_parse();
    let a = rows
        .iter()
        .find(|c| c.name == "测试课程A" && c.start_node == 5)
        .unwrap();
    assert_eq!("X30547(犀浦)", a.room);
}

// 基线: place bracket discrimination - room(teacher) no campus with space。
#[test]
fn yethan_place_single_bracket_latin_teacher_with_space() {
    let rows = yethan_parse();
    let a: Vec<&Course> = rows
        .iter()
        .filter(|c| c.name == "测试课程A" && c.start_node != 5)
        .collect();
    assert_eq!(1, a.len());
    assert_eq!("X5218", a[0].room);
}

// 基线: place bracket discrimination - bare room with campus kept whole。
#[test]
fn yethan_place_bare_room_with_campus_kept_whole() {
    let rows = yethan_parse();
    let b = rows.iter().find(|c| c.name == "测试课程B").unwrap();
    assert_eq!("北区田径场(犀浦)", b.room, "单括号是校区不是教师, 原样保留");
}

// 基线: place bracket discrimination - Online(teacher)。
#[test]
fn yethan_place_online_teacher() {
    let rows = yethan_parse();
    let c = rows.iter().find(|c| c.name == "测试课程C").unwrap();
    assert_eq!(
        (1, 1, 1, 3),
        (c.day, c.start_node, c.end_node, c.start_week)
    );
    assert_eq!("Online", c.room);
}

// 基线: confidence anchors on course-schedule marker。
#[test]
fn yethan_confidence_anchors_on_course_schedule_marker() {
    let source = fixture("yethan-schedule.json");
    let out = parser_for("yethan", &source).unwrap();
    assert!(
        out.confidence >= 80,
        "student-course-schedule 锚点应有置信度"
    );
    assert!(!out.matched_features.is_empty());
    assert_eq!(0, parser_for("yethan", "random text").unwrap().confidence);
}

// 基线: empty and malformed input - graceful。
#[test]
fn yethan_empty_and_malformed_input_graceful() {
    assert_eq!(0, parser_for("yethan", "").unwrap().courses.len());
    assert_eq!(0, parser_for("yethan", "not json").unwrap().courses.len());
    assert_eq!(
        0,
        parser_for("yethan", r#"{"code":"00000","data":null}"#)
            .unwrap()
            .courses
            .len()
    );
}

// 基线: expired session code A0422 yields empty list。
#[test]
fn yethan_expired_session_code_a0422_yields_empty_list() {
    let out = parser_for("yethan", r#"{"code":"A0422","message":"登录失效"}"#).unwrap();
    assert_eq!(0, out.courses.len());
    assert!(out.confidence > 0);
}

// 基线: registry dispatches yethan json to JwYethanParser。
#[test]
fn yethan_registry_dispatches_json_to_yethan_parser() {
    let source = fixture("yethan-schedule.json");
    let (courses, attempts) = select_best(&source, Some("yethan"));
    assert_eq!(6, courses.len());
    let attempt = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("yethan"))
        .expect("yethan 行必须被尝试");
    assert!(attempt.confidence >= 80, "YETHAN parser 置信度应 >= 80");
}

// 基线: YETHAN entry in schools json is registered and supported。
#[test]
fn yethan_entry_in_schools_json_is_registered_and_supported() {
    let schools = parse_schools_json(include_str!("../assets/schools.json")).expect("schools.json");
    let matches: Vec<&School> = schools
        .iter()
        .filter(|s| s.name == "西南交通大学")
        .collect();
    assert_eq!(1, matches.len());
    let swjtu = matches[0];
    assert_eq!(Some("yethan"), swjtu.ty.as_deref());
    assert_eq!("https://yhxt.swjtu.edu.cn/", swjtu.url);
    assert!(swjtu.is_supported());
    assert_eq!("xinanjiaotongdaxue", swjtu.sort_key_full);
}

// ══ YETHAN: live 采集包 20261008 回归 5 例 ══

fn yethan_live_parse() -> Vec<Course> {
    parser_for("yethan", &fixture("yethan-schedule-live-20261008.json"))
        .unwrap()
        .courses
}

// 基线: live capture 20261008 - parses all 10 real courses。
#[test]
fn yethan_live_capture_parses_all_ten_real_courses() {
    let courses = yethan_live_parse();
    assert!(!courses.is_empty(), "真实包应解析出非空课程");
    let mut names: Vec<&str> = courses.iter().map(|c| c.name.as_str()).collect();
    names.sort();
    names.dedup();
    let mut want = vec![
        "体育健康课程Ⅰ",
        "形势与政策V",
        "工程沟通与交流技巧2",
        "机械工程素养训练Ⅱ",
        "工程力学",
        "振动与控制",
        "设计与制造2",
        "经济与管理",
        "机电一体化和测量系统",
        "热流体2",
    ];
    want.sort();
    assert_eq!(want, names, "真实采集包含 10 门课");
}

// 基线: live capture 20261008 - total JwCourse rows match python cross-check 98.
#[test]
fn yethan_live_capture_total_rows_match_python_cross_check_98() {
    assert_eq!(
        98,
        yethan_live_parse().len(),
        "真实包应产出 98 条 JwCourse (与 Python 交叉验证一致)"
    );
}

// 基线: live capture 20261008 - no classTime row is silently dropped。
// 反向门: 原始槽位按顿号枚举段数展开 == 解析行数。
#[test]
fn yethan_live_capture_no_class_time_row_is_silently_dropped() {
    let source = fixture("yethan-schedule-live-20261008.json");
    let root: Value = serde_json::from_str(&source).unwrap();
    let rows = root["data"].as_array().unwrap();
    let mut raw_slots = 0;
    let mut expected_total = 0;
    for row in rows {
        let obj = row.as_object().unwrap();
        for i in 1..=40 {
            let key = format!("classTime{i}");
            let v = obj
                .get(&key)
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            if v.is_empty() {
                continue;
            }
            raw_slots += 1;
            // Regex("""^([0-9、\-]+)周""").find(v) 前缀提取对位。
            let prefix: String = v
                .chars()
                .take_while(|ch| ch.is_ascii_digit() || *ch == '、' || *ch == '-')
                .collect();
            let week_list = if !prefix.is_empty() && v[prefix.len()..].starts_with('周') {
                prefix
            } else {
                String::new()
            };
            expected_total += sleepy_jw::parsers::yethan::week_runs(&week_list).len();
        }
    }
    assert!(raw_slots > 0, "原始 classTime 槽位非空数应 > 0");
    assert_eq!(
        expected_total,
        yethan_live_parse().len(),
        "解析行数应与原始槽位展开数一致（无静默丢弃）"
    );
}

// 基线: live capture 20261008 - real world place forms parse without crashing。
#[test]
fn yethan_live_capture_real_world_place_forms_parse_without_crashing() {
    let courses = yethan_live_parse();
    assert!(
        courses.iter().any(|c| c.room == "X30547(犀浦)"),
        "应含双括号形态 room(校区)(教师) 解析结果"
    );
    assert!(
        courses.iter().any(|c| c.room == "Online"),
        "应含 Online 形态"
    );
    assert!(
        courses
            .iter()
            .any(|c| c.room.starts_with("X5213") || c.room.starts_with("X5416")),
        "应含无校区单括号 → 截掉教师"
    );
    assert!(
        courses.iter().all(|c| c
            .room
            .chars()
            .filter(|ch| *ch == '(' || *ch == '（')
            .count()
            < 2),
        "所有 room 不应残留第二个括号中的教师名"
    );
}

// 基线: live capture 20261008 - registry selects yethan with high confidence。
#[test]
fn yethan_live_capture_registry_selects_yethan_with_high_confidence() {
    let source = fixture("yethan-schedule-live-20261008.json");
    let (courses, attempts) = select_best(&source, Some("yethan"));
    assert_eq!(98, courses.len());
    let attempt = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("yethan"))
        .expect("yethan");
    assert!(attempt.confidence >= 90, "真实包置信度应 >= 90");
}

// ══ YETHAN: JwJsonDataResilienceTest 2 例 ══

fn yethan_resilience(slot: &str, time: &str) -> String {
    json!({
        "code": "00000",
        "data": [{
            "courseName": "专题",
            "staffName": "甲",
            format!("classTime{slot}"): time,
            format!("classPlace{slot}"): "A",
        }]
    })
    .to_string()
}

// 基线: YETHAN uses actual numeric schedule slots after forty。
#[test]
fn yethan_uses_actual_numeric_schedule_slots_after_forty() {
    let source = yethan_resilience("41", "1周 星期三 1-2节");
    assert_eq!(
        vec![Course::new("专题", "A", "甲", 3, 1, 2, 1, 1)],
        parser_for("yethan", &source).unwrap().courses
    );
}

// 基线: YETHAN explicit inverted node interval does not manufacture a lesson。
#[test]
fn yethan_explicit_inverted_node_interval_does_not_manufacture_a_lesson() {
    assert!(
        parser_for("yethan", &yethan_resilience("1", "1周 星期三 5-3节"))
            .unwrap()
            .courses
            .is_empty()
    );
    assert!(
        parser_for("yethan", &yethan_resilience("1", "1周 星期三 0节"))
            .unwrap()
            .courses
            .is_empty()
    );
}
