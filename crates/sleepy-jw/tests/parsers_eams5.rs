//! JwEams5ParserTest(37) + JwEams5OccurrenceTest(3) + Eams5PathPrefixTest(6 case)
//! 直译(b356e2349)。三形态优先序: studentTableVms/Vm activities → data.lessons
//! → result.lessonList+scheduleList。courseUnitList 布局查表为 issue#46 增补,
//! hfut-portal 夹具在 registry 接缝锁。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::eams5;
use sleepy_jw::registry::parser_for;

fn fixture(name: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/jw/fixtures/eams5/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn gen(source: &str) -> Vec<Course> {
    eams5::generate(source)
}

fn ec(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
) -> Course {
    Course::new(name, room, teacher, day, sn, en, sw, ew)
}

// ══ HFUT datum 样张 ══

#[test]
fn parses_eams5_schedule_total_count_equals_schedule_list_rows() {
    assert_eq!(4, gen(&fixture("schedule-table-datum.sample.json")).len());
}

#[test]
fn lesson_1001_math_maps_to_correct_course_name_and_time() {
    let courses = gen(&fixture("schedule-table-datum.sample.json"));
    let c = courses
        .iter()
        .find(|c| c.name == "高等数学")
        .expect("高等数学");
    assert_eq!(
        (1, 1, 2, 1, 1, 0),
        (
            c.day,
            c.start_node,
            c.end_node,
            c.start_week,
            c.end_week,
            c.course_type
        )
    );
    assert_eq!(("张三", "A楼101"), (c.teacher.as_str(), c.room.as_str()));
}

#[test]
fn lesson_1002_physics_weekday_mapping() {
    let courses = gen(&fixture("schedule-table-datum.sample.json"));
    let c = courses
        .iter()
        .find(|c| c.name == "大学物理")
        .expect("大学物理");
    assert_eq!(
        (3, 3, 4, 1),
        (c.day, c.start_node, c.end_node, c.start_week)
    );
}

#[test]
fn lesson_1003_ds_lab_four_period_row() {
    let courses = gen(&fixture("schedule-table-datum.sample.json"));
    let c = courses
        .iter()
        .find(|c| c.name == "数据结构实验")
        .expect("数据结构实验");
    assert_eq!((5, 5, 8), (c.day, c.start_node, c.end_node));
    assert_eq!(("实验楼401", "王五"), (c.room.as_str(), c.teacher.as_str()));
}

#[test]
fn lesson_id_not_in_lesson_list_falls_back_to_id_string() {
    let source = r#"{"result":{"lessonList":[],"scheduleList":[{"lessonId":9999,"room":null,"weekday":2,"personName":"外教","weekIndex":3,"startTime":1900,"periods":1,"endTime":1950,"date":"2024-09-10","lessonType":""}]}}"#;
    let courses = gen(source);
    assert_eq!(1, courses.len());
    assert_eq!("9999", courses[0].name);
    assert_eq!("", courses[0].room);
}

#[test]
fn cross_section_class_end_time_at_next_section_start() {
    let source = r#"{"result":{"lessonList":[],"scheduleList":[{"lessonId":7,"room":null,"weekday":4,"personName":"X","weekIndex":6,"startTime":1400,"periods":4,"endTime":1755,"date":"2024-09-26","lessonType":""}]}}"#;
    let c = gen(source);
    assert_eq!(1, c.len());
    assert_eq!(8, c[0].end_node);
}

#[test]
fn confidence_is_high_when_json_shape_matches_datum() {
    assert!(eams5::confidence(&fixture("schedule-table-datum.sample.json")) >= 80);
}

#[test]
fn matched_features_lists_datum_shape_anchors() {
    let feats = eams5::matched_features(&fixture("schedule-table-datum.sample.json"));
    assert!(feats.iter().any(|f| f.contains("scheduleList")));
    assert!(feats.iter().any(|f| f.contains("lessonList")));
}

#[test]
fn duration_without_start_time_must_not_invent_the_first_period() {
    let source = r#"{"result":{"lessonList":[{"id":9001,"courseName":"兜底课"}],"scheduleList":[{"lessonId":9001,"weekday":2,"weekIndex":3,"startTime":0,"endTime":0,"periods":3}]}}"#;
    assert!(gen(source).is_empty());
}

#[test]
fn unmappable_start_time_without_periods_info_drops_row() {
    let source = r#"{"result":{"lessonList":[{"id":9002,"courseName":"无信息课"}],"scheduleList":[{"lessonId":9002,"weekday":2,"weekIndex":3,"startTime":0,"endTime":0,"periods":0}]}}"#;
    assert!(gen(source).is_empty());
}

// ══ AHU print-data ══

fn ahu() -> String {
    fixture("get-data-ahu.sample.json")
}

#[test]
fn parses_ahu_print_data_total_count_equals_rle_expanded_rows() {
    assert_eq!(10, gen(&ahu()).len());
}

#[test]
fn ahu_print_data_lesson_1001_math_maps_to_correct_fields() {
    let courses = gen(&ahu());
    let c = courses
        .iter()
        .find(|c| c.name == "高等数学")
        .expect("高等数学");
    assert_eq!(
        (1, 1, 2, 1, 16),
        (c.day, c.start_node, c.end_node, c.start_week, c.end_week)
    );
    assert_eq!("张教授", c.teacher);
    assert_eq!("龙河校区 博学南楼 A101", c.room);
}

#[test]
fn ahu_print_data_1002_physics_multi_teacher_join() {
    let courses = gen(&ahu());
    let c = courses
        .iter()
        .find(|c| c.name == "大学物理")
        .expect("大学物理");
    assert_eq!("李副教授/钱讲师", c.teacher);
    assert_eq!(
        (2, 3, 4, 2, 8, 2),
        (
            c.day,
            c.start_node,
            c.end_node,
            c.start_week,
            c.end_week,
            c.course_type
        )
    );
}

#[test]
fn ahu_print_data_weekday_mapping_across_week() {
    let courses = gen(&ahu());
    let ds = courses
        .iter()
        .find(|c| c.name == "数据结构")
        .expect("数据结构");
    assert_eq!(
        (3, 5, 6, 5),
        (ds.day, ds.start_node, ds.end_node, ds.start_week)
    );
    assert_eq!(3, courses.iter().filter(|c| c.name == "数据结构").count());
}

#[test]
fn ahu_print_data_1005_evening_section_bitmap() {
    let courses = gen(&ahu());
    let c = courses
        .iter()
        .find(|c| c.name == "形势与政策")
        .expect("形势与政策");
    assert_eq!(
        (9, 10, 5, 8),
        (c.start_node, c.end_node, c.day, c.start_week)
    );
}

#[test]
fn ahu_print_data_1003_cross_campus_room() {
    let courses = gen(&ahu());
    let c = courses
        .iter()
        .find(|c| c.name == "数据结构")
        .expect("数据结构");
    assert_eq!("磬苑校区 计算机学院实验楼 301", c.room);
}

#[test]
fn ahu_print_data_confidence_highest_among_ahu_shapes() {
    let json = ahu();
    assert_eq!(100, eams5::confidence(&json));
    assert!(eams5::matched_features(&json)
        .iter()
        .any(|f| f.contains("studentTableVms")));
}

#[test]
fn ahu_print_data_precedence_over_data_lessons_and_hfut_shape() {
    let source = r#"{"code":200,"studentTableVms":[{"activities":[{"lessonId":"A1","courseName":"AHU优先课","teacherNames":["T"],"campus":"X","building":"Y","room":"Z","weekday":1,"weekIndexes":"1-16","startUnit":1,"endUnit":2}]}],"data":{"lessons":[{"lessonId":1,"courseName":"AHU_metadata_课","teacher":"T","room":"R","weekday":1,"weekIndex":1,"startTime":800,"endTime":950,"periods":2}]},"result":{"lessonList":[{"id":"99","courseName":"HFUT抢课"}],"scheduleList":[{"lessonId":99,"weekday":1,"weekIndex":1,"startTime":800,"endTime":950,"periods":2}]}}"#;
    let courses = gen(source);
    assert_eq!(1, courses.len());
    assert_eq!("AHU优先课", courses[0].name);
    assert_eq!("X Y Z", courses[0].room);
}

#[test]
fn ahu_print_data_confidence_falls_back_to_data_lessons_when_no_activities() {
    let source = r#"{"code":200,"data":{"lessons":[{"lessonId":1,"courseName":"AHU_meta_only","teacher":"T","room":"R","weekday":1,"weekIndex":1,"startTime":800,"endTime":950,"periods":2}]}}"#;
    assert_eq!(85, eams5::confidence(source));
    assert_eq!(1, gen(source).len());
}

#[test]
fn ahu_empty_week_indexes_does_not_invent_week_1() {
    let source = r#"{"code":200,"studentTableVms":[{"activities":[{"lessonId":"X","courseName":"TestNoWeek","teacherNames":["T"],"weekday":1,"weekIndexes":"","startUnit":1,"endUnit":2}]}]}"#;
    assert!(gen(source).is_empty());
}

// ══ parseWeekRanges ══

fn one_activity(week_indexes: &str) -> String {
    format!(
        r#"{{"studentTableVms":[{{"activities":[{{"lessonId":"A","courseName":"T","teacherNames":["t"],"weekday":1,"weekIndexes":"{week_indexes}","startUnit":1,"endUnit":2}}]}}]}}"#
    )
}

#[test]
fn parse_week_ranges_1_16_odd_emits_type_1_no_end_shrink() {
    let cs = gen(&one_activity("1-16单"));
    assert_eq!(1, cs.len());
    assert_eq!(
        (1, 16, 1),
        (cs[0].start_week, cs[0].end_week, cs[0].course_type)
    );
}

#[test]
fn parse_week_ranges_2_15_even_emits_type_2_no_end_shrink() {
    let cs = gen(&one_activity("2-15双"));
    assert_eq!(1, cs.len());
    assert_eq!(
        (2, 15, 2),
        (cs[0].start_week, cs[0].end_week, cs[0].course_type)
    );
}

#[test]
fn parse_week_ranges_1_16_full_type_0() {
    let cs = gen(&one_activity("1-16"));
    assert_eq!(1, cs.len());
    assert_eq!(
        (1, 16, 0),
        (cs[0].start_week, cs[0].end_week, cs[0].course_type)
    );
}

#[test]
fn parse_week_ranges_1_16_even_start_lifts_to_first_even() {
    let cs = gen(&one_activity("1-16双"));
    assert_eq!(1, cs.len());
    assert_eq!((2, 2), (cs[0].start_week, cs[0].course_type));
}

#[test]
fn parse_week_ranges_1_16_odd_start_stays_1() {
    let cs = gen(&one_activity("1-16单"));
    assert_eq!(1, cs.len());
    assert_eq!(1, cs[0].start_week);
}

#[test]
fn parse_week_ranges_discrete_emits_multiple_courses() {
    let cs = gen(&one_activity("8,10,12,14"));
    assert_eq!(4, cs.len());
    assert_eq!(
        vec![8, 10, 12, 14],
        cs.iter().map(|c| c.start_week).collect::<Vec<_>>()
    );
    assert!(cs.iter().all(|c| c.course_type == 0));
}

#[test]
fn parse_week_ranges_combined_intervals_emit_two() {
    let cs = gen(&one_activity("1-8,10-16"));
    assert_eq!(2, cs.len());
    assert_eq!(
        (1, 8, 0),
        (cs[0].start_week, cs[0].end_week, cs[0].course_type)
    );
    assert_eq!(
        (10, 16, 0),
        (cs[1].start_week, cs[1].end_week, cs[1].course_type)
    );
}

#[test]
fn parse_week_ranges_5_5_odd_endpoint_equal() {
    let cs = gen(&one_activity("5-5单"));
    assert_eq!(1, cs.len());
    assert_eq!(
        (5, 5, 1),
        (cs[0].start_week, cs[0].end_week, cs[0].course_type)
    );
}

#[test]
fn parse_week_ranges_6_6_even_endpoint_equal() {
    let cs = gen(&one_activity("6-6双"));
    assert_eq!(1, cs.len());
    assert_eq!(
        (6, 6, 2),
        (cs[0].start_week, cs[0].end_week, cs[0].course_type)
    );
}

#[test]
fn parse_week_ranges_even_english_type_2() {
    let cs = gen(&one_activity("1-16 even"));
    assert_eq!(1, cs.len());
    assert_eq!(2, cs[0].course_type);
}

#[test]
fn parse_week_ranges_odd_english_type_1() {
    let cs = gen(&one_activity("1-16 odd"));
    assert_eq!(1, cs.len());
    assert_eq!(1, cs[0].course_type);
}

#[test]
fn parse_week_ranges_5_12_interval_basic() {
    let cs = gen(&one_activity("5-12"));
    assert_eq!(1, cs.len());
    assert_eq!((5, 12), (cs[0].start_week, cs[0].end_week));
}

#[test]
fn parse_week_ranges_single_5_zhou() {
    let cs = gen(&one_activity("5周"));
    assert_eq!(1, cs.len());
    assert_eq!((5, 5), (cs[0].start_week, cs[0].end_week));
}

#[test]
fn parse_week_ranges_mixed_parity_per_segment() {
    let cs = gen(&one_activity("1-8周(单),9-16周(双)"));
    assert_eq!(2, cs.len());
    assert_eq!((1, 1), (cs[0].start_week, cs[0].course_type));
    assert_eq!((10, 2), (cs[1].start_week, cs[1].course_type));
}

#[test]
fn parse_week_ranges_empty_weeks_no_courses() {
    assert!(gen(&one_activity("")).is_empty());
}

// ══ 裸括号 parity 形态(审查 F1 回归锁) ══
// 基线 JwEams5Parser.kt L322 正则第三备选 `\(([单双]|odd|even)周?\)` 为捕获组 5,
// L329 drop(3) 读组 3/4/5; 基线测试类 42 例未覆盖该形态, 本锁按基线正则语义补对照。

#[test]
fn parse_week_ranges_bare_paren_odd_1_16_type_1() {
    let cs = gen(&one_activity("1-16(单)"));
    assert_eq!(1, cs.len());
    assert_eq!(
        (1, 16, 1),
        (cs[0].start_week, cs[0].end_week, cs[0].course_type)
    );
}

#[test]
fn parse_week_ranges_bare_paren_even_start_lifts_to_2() {
    let cs = gen(&one_activity("1-16(双)"));
    assert_eq!(1, cs.len());
    assert_eq!(
        (2, 16, 2),
        (cs[0].start_week, cs[0].end_week, cs[0].course_type)
    );
}

#[test]
fn parse_week_ranges_bare_paren_english_odd_type_1() {
    let cs = gen(&one_activity("1-16(odd)"));
    assert_eq!(1, cs.len());
    assert_eq!(
        (1, 16, 1),
        (cs[0].start_week, cs[0].end_week, cs[0].course_type)
    );
}

#[test]
fn parse_week_ranges_bare_paren_english_even_case_insensitive() {
    let cs = gen(&one_activity("1-16(EVEN)"));
    assert_eq!(1, cs.len());
    assert_eq!(
        (2, 16, 2),
        (cs[0].start_week, cs[0].end_week, cs[0].course_type)
    );
}

#[test]
fn parse_week_ranges_bare_paren_odd_zhou_suffix() {
    let cs = gen(&one_activity("1-16(单周)"));
    assert_eq!(1, cs.len());
    assert_eq!(
        (1, 16, 1),
        (cs[0].start_week, cs[0].end_week, cs[0].course_type)
    );
}

#[test]
fn parse_week_ranges_bare_fullwidth_paren_normalized() {
    let cs = gen(&one_activity("1-16（双）"));
    assert_eq!(1, cs.len());
    assert_eq!(
        (2, 16, 2),
        (cs[0].start_week, cs[0].end_week, cs[0].course_type)
    );
}

#[test]
fn parse_week_ranges_bare_paren_2_16_even_start_stays_2() {
    let cs = gen(&one_activity("2-16(双)"));
    assert_eq!(1, cs.len());
    assert_eq!(
        (2, 16, 2),
        (cs[0].start_week, cs[0].end_week, cs[0].course_type)
    );
}

#[test]
fn parse_week_ranges_bare_paren_2_2_odd_start_exceeds_last_drops_segment() {
    // 2-2(单): parity=1, start 抬到 3 > last 2, continue 丢段, 整体无课。
    assert!(gen(&one_activity("2-2(单)")).is_empty());
}

#[test]
fn parse_week_ranges_mixed_bare_paren_per_segment() {
    let cs = gen(&one_activity("1-8(单),9-16(双)"));
    assert_eq!(2, cs.len());
    assert_eq!(
        (1, 8, 1),
        (cs[0].start_week, cs[0].end_week, cs[0].course_type)
    );
    assert_eq!(
        (10, 16, 2),
        (cs[1].start_week, cs[1].end_week, cs[1].course_type)
    );
}

// ══ teacher 多形态 fallback ══

fn teacher_activity(fields: &str) -> String {
    format!(
        r#"{{"studentTableVms":[{{"activities":[{{"lessonId":"A","courseName":"Test",{fields}"weekday":1,"weekIndexes":"1-16","startUnit":1,"endUnit":2}}]}}]}}"#
    )
}

#[test]
fn ahu_teacher_names_array_join_slash() {
    assert_eq!(
        "张三/李四",
        gen(&teacher_activity(r#""teacherNames":["张三","李四"],"#))[0].teacher
    );
}

#[test]
fn ahu_teachers_array_fallback() {
    assert_eq!(
        "甲/乙/丙",
        gen(&teacher_activity(r#""teachers":["甲","乙","丙"],"#))[0].teacher
    );
}

#[test]
fn ahu_teacher_list_array_fallback() {
    assert_eq!(
        "王老师",
        gen(&teacher_activity(r#""teacherList":["王老师"],"#))[0].teacher
    );
}

#[test]
fn ahu_single_string_teacher_fallback() {
    assert_eq!(
        "外教",
        gen(&teacher_activity(r#""teacher":"外教","#))[0].teacher
    );
}

#[test]
fn ahu_person_name_fallback() {
    assert_eq!(
        "兜底教师",
        gen(&teacher_activity(r#""personName":"兜底教师","#))[0].teacher
    );
}

#[test]
fn ahu_all_teacher_fields_missing_emits_empty() {
    assert_eq!("", gen(&teacher_activity(""))[0].teacher);
}

#[test]
fn ahu_empty_teacher_names_falls_back_to_single_string() {
    assert_eq!(
        "降级到单字符串",
        gen(&teacher_activity(
            r#""teacherNames":[],"teacher":"降级到单字符串","#
        ))[0]
            .teacher
    );
}

// ══ JwEams5OccurrenceTest ══

#[test]
fn all_student_tables_and_numeric_week_arrays_retain_every_occurrence() {
    let source = r#"{
      "studentTableVms":[
        {"activities":[{"courseName":"课程甲","weekday":1,"startUnit":1,"endUnit":2,
          "room":"A101","teachers":["王老师","李老师"],"weekIndexes":[1,5,9]}]},
        {"activities":[{"courseName":"课程乙","weekday":2,"startUnit":3,"endUnit":4,
          "room":"B202","teachers":["张老师"],"weekIndexes":[2,6]}]}
      ],
      "studentTableVm":{"activities":[{"courseName":"课程丙","weekday":7,"startUnit":9,"endUnit":10,
        "room":"C303","teachers":[],"weekIndexes":[8]}]}
    }"#;
    let mut expected: Vec<Course> = Vec::new();
    for w in [1, 5, 9] {
        expected.push(ec("课程甲", "A101", "王老师/李老师", 1, 1, 2, w, w));
    }
    for w in [2, 6] {
        expected.push(ec("课程乙", "B202", "张老师", 2, 3, 4, w, w));
    }
    expected.push(ec("课程丙", "C303", "", 7, 9, 10, 8, 8));
    assert_eq!(expected, gen(source));
}

#[test]
fn missing_weeks_and_invalid_day_cannot_create_a_week_one_class() {
    for weeks in ["[]", "null", "\"\"", "\"invalid\""] {
        let source = format!(
            r#"{{"studentTableVms":[{{"activities":[{{"courseName":"课程","weekday":2,"startUnit":3,"endUnit":4,"weekIndexes":{weeks}}}]}}]}}"#
        );
        assert!(gen(&source).is_empty(), "{weeks}");
    }
    assert!(gen(r#"{"studentTableVms":[{"activities":[{"courseName":"课程","weekday":8,"startUnit":3,"endUnit":4,"weekIndexes":"1-2"}]}]}"#).is_empty());
}

#[test]
fn hfut_datum_keeps_clock_times_even_when_period_mapping_is_approximate() {
    let source = r#"{"result":{"lessonList":[{"id":7,"courseName":"课程"}],"scheduleList":[{"lessonId":7,"weekday":2,"weekIndex":3,"startTime":805,"endTime":940,"periods":2}]}}"#;
    let cs = gen(source);
    assert_eq!(1, cs.len());
    assert_eq!("08:05", cs[0].start_time);
    assert_eq!("09:40", cs[0].end_time);
}

// ══ Eams5PathPrefixTest ══

#[test]
fn deployed_paths_and_unknown_entries_resolve_their_fetch_prefix() {
    let cases = [
        ("https://jxglstu.hfut.edu.cn/", "/eams5-student"),
        (
            "https://jxglstu.hfut.edu.cn/eams5-student/for-std/course-table",
            "/eams5-student",
        ),
        (
            "https://jw.ahu.edu.cn/student/for-std/course-table",
            "/student",
        ),
        (
            "https://jwxt.cumtb.edu.cn/student/for-std/course-table",
            "/student",
        ),
        ("", "/eams5-student"),
        ("https://example.com/", "/eams5-student"),
    ];
    for (url, expected) in cases {
        assert_eq!(expected, eams5::path_prefix_for(url), "{url}");
    }
}

// ══ registry 接缝: eams5/nwpu/jmu/shuwei_new 四键同实现 ══

#[test]
fn registry_eams5_family_keys_share_one_parser() {
    let datum = fixture("schedule-table-datum.sample.json");
    for key in ["eams5", "nwpu", "jmu", "shuwei_new"] {
        let parsed = parser_for(key, &datum).expect("parserFor");
        assert_eq!(4, parsed.courses.len(), "{key}");
        assert_eq!("高等数学", parsed.courses[0].name, "{key}");
    }
}

// ══ JwUstcCrossRepositoryTest EAMS 2 例(jw-5 UstcScu 组随批补落) ══

fn ustc_cross_eams_source() -> String {
    "{\"studentTableVm\":{\"activities\":[{\
    \"courseName\":\"拓扑学\",\"weekday\":3,\"weeksStr\":\"1-5,9-13(单)周\",\
    \"lessonCode\":\"0708\",\"startUnit\":3,\"endUnit\":4,\
    \"startDate\":\"09:45\",\"endDate\":\"11:20\",\"room\":null,\"customPlace\":\"线上教室\",\
    \"teacherDeepVms\":[{\"person\":{\"nameZh\":\"王老师\"}},{\"person\":{\"nameZh\":\"李老师\"}}],\
    \"credits\":2.5,\"lessonRemark\":\"研讨课\"\
    }]}}"
        .to_string()
}

// 基线: EAMS print data supports nested teachers custom place and actual clock。
#[test]
fn eams_print_data_supports_nested_teachers_custom_place_and_actual_clock() {
    let text = ustc_cross_eams_source().replace(
        "\"weeksStr\":\"1-5,9-13(单)周\"",
        "\"weekIndexes\":[2,6,10]",
    );
    let courses = gen(&text);
    assert_eq!(
        vec![2, 6, 10],
        courses.iter().map(|c| c.start_week).collect::<Vec<_>>()
    );
    for c in &courses {
        assert_eq!("王老师/李老师", c.teacher);
        assert_eq!("线上教室", c.room);
        assert_eq!("09:45", c.start_time);
        assert_eq!("11:20", c.end_time);
    }
}

// 基线: EAMS calendar dates do not replace an explicit period schedule with clock times。
#[test]
fn eams_calendar_dates_do_not_replace_explicit_period_schedule() {
    let text = ustc_cross_eams_source()
        .replace("\"weeksStr\":\"1-5,9-13(单)周\"", "\"weekIndexes\":[2]")
        .replace("09:45", "2026-09-07")
        .replace("11:20", "2026-12-18");
    let courses = gen(&text);
    assert_eq!(1, courses.len());
    let course = &courses[0];
    assert_eq!((3, 4), (course.start_node, course.end_node));
    assert_eq!("", course.start_time);
    assert_eq!("", course.end_time);
}
