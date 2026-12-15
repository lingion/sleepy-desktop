//! JwQzAppParserTest.kt(19 用例)直译: 强智移动教务 SPA JSON(type=qz_app)。
//! 夹具: jw/fixtures/qz_app/curriculum{,.multiweek}.sample.json(河北资源环境
//! 职业技术学院学生回传采集包去敏件)。基线 b356e2349。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::qz_app;
use sleepy_jw::registry::{run_factory, select_best};

fn fixture(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn gen(source: &str) -> Vec<Course> {
    qz_app::generate(source).expect("合法 JSON 夹具")
}

fn single() -> String {
    fixture("jw/fixtures/qz_app/curriculum.sample.json")
}

fn multiweek() -> String {
    fixture("jw/fixtures/qz_app/curriculum.multiweek.sample.json")
}

fn week_payload(week: i32, courses_json: &str) -> String {
    format!(
        "{{\"code\":\"1\",\"Msg\":\"success~\",\"data\":[{{\"date\":[\
         {{\"xqmc\":\"一\",\"mxrq\":\"2026-09-07\",\"zc\":\"{week}\",\"xqid\":\"1\",\"rq\":\"07\"}}],\
         \"courses\":[{courses_json}]}}],\"needClassName\":1,\"needClassRoomNub\":1}}"
    )
}

#[test]
fn parses_hebzyhj_fixture_10_rows_expand_to_20_courses() {
    let courses = gen(&single());
    assert_eq!(
        20,
        courses.len(),
        "10 行 → 20 JwCourse (全部两段拆, type=0)"
    );
    let count = |day: i32| courses.iter().filter(|c| c.day == day).count();
    assert_eq!(2, count(1), "周一 2");
    assert_eq!(2, count(2), "周二 2");
    assert_eq!(4, count(3), "周三 4");
    assert_eq!(4, count(4), "周四 4");
    assert_eq!(8, count(5), "周五 8");
    assert_eq!(0, count(6));
    assert_eq!(0, count(7));
}

#[test]
fn class_time_decode_invariant() {
    assert_eq!(vec![(1, 3, 4)], qz_app::parse_class_time("10304"));
    assert_eq!(vec![(7, 1, 1)], qz_app::parse_class_time("701"));
    assert_eq!(vec![(2, 11, 12)], qz_app::parse_class_time("21112"));
    assert_eq!(
        vec![(3, 1, 2), (3, 3, 4)],
        qz_app::parse_class_time("301020304")
    );
    assert!(
        qz_app::parse_class_time("1034").is_empty(),
        "长度 4 拒 (01+34 半对)"
    );
    assert!(qz_app::parse_class_time("1030a").is_empty(), "非数字拒");
    assert!(qz_app::parse_class_time("0304").is_empty(), "day=0 拒");
    assert!(qz_app::parse_class_time("8304").is_empty(), "day=8 拒");
    assert!(qz_app::parse_class_time("14213").is_empty(), "end<start 拒");
    assert!(qz_app::parse_class_time("").is_empty(), "空串拒");
    assert!(qz_app::parse_class_time("-10304").is_empty(), "负号拒");
}

#[test]
fn class_week_gap_split_ads_1_to_4_then_6_to_19() {
    let courses = gen(&single());
    let ads: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "广告策划与创意")
        .collect();
    assert_eq!(2, ads.len(), "两段");
    let ranges: Vec<(i32, i32)> = ads.iter().map(|c| (c.start_week, c.end_week)).collect();
    assert!(ranges.contains(&(1, 4)), "含 1-4");
    assert!(ranges.contains(&(6, 19)), "含 6-19");
    assert!(ads.iter().all(|c| c.course_type == 0), "非步 2 → type=0");
}

#[test]
fn multi_segment_split_business_data_analysis() {
    let courses = gen(&single());
    let biz: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "商务数据分析")
        .collect();
    assert_eq!(4, biz.len(), "双时段各两段 = 4 行");
    let nodes: Vec<(i32, i32)> = biz.iter().map(|c| (c.start_node, c.end_node)).collect();
    assert!(nodes.contains(&(1, 2)), "1-2 节");
    assert!(nodes.contains(&(3, 4)), "3-4 节");
    assert!(
        biz.iter()
            .all(|c| c.room == "Z微机室（二）A102" || c.room.contains("微机室")),
        "非数字房号保留"
    );
    let ranges: Vec<(i32, i32)> = biz
        .iter()
        .filter(|c| c.start_node == 1 && c.end_node == 2)
        .map(|c| (c.start_week, c.end_week))
        .collect();
    assert!(ranges.contains(&(1, 4)), "1-2 节含 1-4");
    assert!(ranges.contains(&(6, 14)), "1-2 节含 6-14");
}

#[test]
fn field_mapping_consumer_behavior_uses_classroom_nub() {
    let courses = gen(&single());
    let xfxw = courses
        .iter()
        .find(|c| c.name == "消费行为分析")
        .expect("消费行为分析");
    assert_eq!("Z5-117", xfxw.room, "完整楼栋+房号");
    assert_eq!(4, xfxw.day);
    assert_eq!((1, 2), (xfxw.start_node, xfxw.end_node));
    assert_eq!("胡美娜", xfxw.teacher);
}

#[test]
fn empty_and_adversarial_input_graceful() {
    for invalid in ["", "not json at all"] {
        let (courses, attempts) = select_best(invalid, Some("qz_app"));
        assert!(courses.is_empty());
        assert!(attempts
            .iter()
            .any(|a| a.ty.as_deref() == Some("qz_app") && a.exception.is_some()));
    }
    let unauthorized = r#"{"code":"401","Msg":"非法访问：/student/curriculum","data":null}"#;
    assert_eq!(0, gen(unauthorized).len());
    let no_grid = r#"{"code":"1","Msg":"success~","data":[]}"#;
    assert_eq!(0, gen(no_grid).len());
    let no_courses = r#"{"code":"1","data":[{"date":[]}]}"#;
    assert_eq!(0, gen(no_courses).len());
    let blank_name = r#"{"code":"1","data":[{"courses":[
        {"classTime":"10304","classWeek":"1-4,6-19","courseName":"   "},
        {"classTime":"10304","classWeek":"1-4,6-19","courseName":"正常课"}
    ]}]}"#;
    let mixed = gen(blank_name);
    assert_eq!(2, mixed.len(), "空白名行跳过, 仅正常课 2 行");
    assert!(mixed.iter().all(|c| c.name == "正常课"));
    let bad_time = r#"{"code":"1","data":[{"courses":[
        {"classTime":"X0304","classWeek":"1-4,6-19","courseName":"坏时间"},
        {"classTime":"10304","classWeek":"1-4,6-19","courseName":"好时间"}
    ]}]}"#;
    let skip_bad = gen(bad_time);
    assert_eq!(2, skip_bad.len());
    assert!(skip_bad.iter().all(|c| c.name == "好时间"));
}

#[test]
fn parse_week_spec_handles_range_single_and_mixed_tokens() {
    assert_eq!(vec![1, 2, 3, 4], qz_app::parse_week_spec("1-4"));
    assert_eq!(vec![3], qz_app::parse_week_spec("3"));
    assert_eq!(
        vec![1, 2, 3, 4, 6, 7, 8, 9, 10],
        qz_app::parse_week_spec("1-4,6-10")
    );
    assert_eq!(vec![1, 30], qz_app::parse_week_spec("1,30,31,0,-1,abc,1-"));
    assert!(qz_app::parse_week_spec("").is_empty());
    assert_eq!(vec![1, 2, 3], qz_app::parse_week_spec("1-3,5-2"));
}

#[test]
fn week_runs_single_contiguous_step2_and_multi_split() {
    assert_eq!(vec![(1, 4, 0)], qz_app::week_runs(&[1, 2, 3, 4]));
    assert_eq!(vec![(3, 3, 0)], qz_app::week_runs(&[3]));
    assert_eq!(vec![(1, 9, 1)], qz_app::week_runs(&[1, 3, 5, 7, 9]));
    assert_eq!(vec![(2, 10, 2)], qz_app::week_runs(&[2, 4, 6, 8, 10]));
    assert_eq!(
        vec![(1, 4, 0), (6, 19, 0)],
        qz_app::week_runs(&[1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19])
    );
    assert!(qz_app::week_runs(&[]).is_empty());
}

#[test]
fn confidence_anchors_class_week_details_with_class_time_is_90() {
    let strong = r#"{"code":"1","data":[{"courses":[
        {"classWeekDetails":",1,2,3,4,","classTime":"10304","courseName":"x"}
    ]}]}"#;
    assert_eq!(90, qz_app::confidence(strong));
}

#[test]
fn confidence_anchors_class_week_with_class_time_is_85() {
    let ok = r#"{"code":"1","data":[{"courses":[
        {"classWeek":"1-4,6-19","classTime":"10304","courseName":"x"}
    ]}]}"#;
    assert_eq!(85, qz_app::confidence(ok));
}

#[test]
fn confidence_anchors_no_markers_is_0() {
    assert_eq!(0, qz_app::confidence(r#"{"code":"1"}"#));
    assert_eq!(0, qz_app::confidence(r#"{"classTime":"10304"}"#));
    assert_eq!(0, qz_app::confidence(r#"{"classWeek":"1-4"}"#));
}

#[test]
fn matched_features_list_returns_only_present_markers() {
    let full =
        r#"{"classWeekDetails":",1,","classTime":"10304","courses":[],"code":"1","Msg":"x"}"#;
    let feats = qz_app::matched_features(full);
    assert!(feats.contains(&"classWeekDetails".to_string()));
    assert!(feats.contains(&"classTime".to_string()));
    assert!(feats.contains(&"courses[]".to_string()));
    assert!(feats.contains(&"code/Msg envelope".to_string()));
}

#[test]
fn classroom_nub_field_is_full_room_code_not_just_building() {
    let courses = gen(&single());
    let ads = courses
        .iter()
        .find(|c| c.name == "广告策划与创意")
        .expect("广告策划与创意");
    assert_eq!("Z5-117", ads.room, "完整房号楼栋+房号");
}

#[test]
fn merged_multi_week_source_dedupes_identical_rows() {
    let row = r#"{"courseName":"大学物理","teacherName":"张三",
        "classroomNub":"Z5-117","classTime":"10304","classWeek":"1-4,6-19",
        "classWeekDetails":",1,2,3,4,6,7,8,9,10,11,12,13,14,15,16,17,18,19"}"#;
    let weeks: Vec<String> = (1..=20).map(|w| week_payload(w, row)).collect();
    let source = format!("{{\"weeks\":[{}]}}", weeks.join(","));
    let courses = gen(&source);
    assert_eq!(2, courses.len(), "20 周响应里同一行只保留一份");
    assert_eq!(1, courses[0].start_week);
    assert_eq!(4, courses[0].end_week);
    assert_eq!(6, courses[1].start_week);
    assert_eq!(19, courses[1].end_week);
}

#[test]
fn merged_multi_week_source_keeps_course_only_in_later_week() {
    let w1 = week_payload(
        1,
        r#"{"courseName":"高等数学","teacherName":"李四",
        "classroomNub":"J2-201","classTime":"20102","classWeek":"1-19",
        "classWeekDetails":",1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19"}"#,
    );
    let w8 = week_payload(
        8,
        r#"{"courseName":"大学物理实验","teacherName":"王五",
        "classroomNub":"S1-302","classTime":"50506","classWeek":"8-10",
        "classWeekDetails":",8,9,10"}"#,
    );
    let source = format!("{{\"weeks\":[{w1},{w8}]}}");
    let courses = gen(&source);
    let names: Vec<&str> = courses.iter().map(|c| c.name.as_str()).collect();
    assert!(
        names.contains(&"大学物理实验"),
        "只存在于后续周的课必须被保留: got {names:?}"
    );
    let lab: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "大学物理实验")
        .collect();
    assert_eq!(1, lab.len());
    assert_eq!(8, lab[0].start_week);
    assert_eq!(10, lab[0].end_week);
}

#[test]
fn empty_weeks_array_and_non_object_elements_are_skipped() {
    assert!(gen(r#"{"weeks":[]}"#).is_empty());
    assert!(gen(r#"{"weeks":[null,"x",3,{"data":{"courses":[]}}]}"#).is_empty());
}

#[test]
fn multiweek_real_captures_9_courses_29_rows_no_loss() {
    let courses = gen(&multiweek());
    assert_eq!(29, courses.len());
    let mut names: Vec<&str> = courses.iter().map(|c| c.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    let mut expected = vec![
        "ITMC市场营销沙盘模拟（二）",
        "商务数据分析",
        "客户关系管理",
        "广告策划与创意",
        "数字营销",
        "消费行为分析",
        "短视频策划与制作",
        "管理学",
        "财务管理（市场营销专业）",
    ];
    expected.sort_unstable();
    assert_eq!(
        expected, names,
        "9 门课全保留 (ITMC 曾因 9 位 classTime 被丢)"
    );
}

#[test]
fn multiweek_real_captures_itmc_two_back_to_back_segments_wednesday() {
    let courses = gen(&multiweek());
    let itmc: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "ITMC市场营销沙盘模拟（二）")
        .collect();
    let mut segs: Vec<(i32, i32, i32)> = itmc
        .iter()
        .map(|c| (c.day, c.start_node, c.end_node))
        .collect();
    segs.sort_unstable();
    segs.dedup();
    assert_eq!(vec![(3, 1, 2), (3, 3, 4)], segs, "周三 1-2 与 3-4 两段都在");
    assert!(
        itmc.iter().all(|c| c.start_week == 11 && c.end_week == 19),
        "周次 11-19"
    );
}

#[test]
fn multiweek_real_captures_cross_week_duplicates_collapsed_distinct_rooms_kept() {
    let courses = gen(&multiweek());
    let ad117: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "广告策划与创意" && c.room == "Z5-117")
        .collect();
    let ad103: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "广告策划与创意" && c.room == "Z5-103")
        .collect();
    assert!(!ad117.is_empty(), "Z5-117 行保留");
    assert!(!ad103.is_empty(), "Z5-103 行保留 (只在 7-15 周响应出现)");
    assert_eq!(7, ad103[0].start_week);
    assert_eq!(15, ad103[0].end_week);
}

#[test]
fn registry_qz_app_wired_with_diag_name() {
    let out = run_factory("qz_app", &single());
    assert_eq!(20, out.courses.len());
    assert_eq!(90, out.confidence);
    let (_, attempts) = select_best(&single(), Some("qz_app"));
    let attempt = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("qz_app"))
        .expect("attempt");
    assert_eq!("JwQzAppParser", attempt.parser_name);
}
