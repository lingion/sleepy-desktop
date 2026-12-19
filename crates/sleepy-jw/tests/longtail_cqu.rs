//! jw-5 修复轮 1 P1-1: JwCquParser.kt(127 行, b356e2349)JSON 腿移植回归。
//! 夹具 tests/fixtures/android/my_table_cqu.json 六行: 双周/单周位图、
//! 尾段连续、null 教师/教室、多段职称截断、单节 periodFormat、整周占。
//! registry cqu 双路由(JwParserRegistry.kt:170-173): < 开头且含
//! print-schedule-table 走 UndergradC, 其余(JSON)走 JwCquParser。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::cqu;
use sleepy_jw::registry::{parser_for, select_best};

fn fixture() -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/my_table_cqu.json",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn typed(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
    ty: i32,
) -> Course {
    let mut c = Course::new(name, room, teacher, day, sn, en, sw, ew);
    c.course_type = ty;
    c
}

#[test]
fn cqu_json_fixture_maps_all_six_rows_with_week_bitmap_compression() {
    let expected = vec![
        typed("高等数学Ⅰ-1", "A区第一教学楼101", "张三", 1, 1, 2, 1, 17, 0),
        typed("大学物理", "虎溪校区物理实验楼", "李四", 3, 3, 4, 2, 16, 2),
        typed("体育（三）", "篮球场", "王五", 5, 6, 7, 7, 24, 0),
        typed("军事理论", "", "", 2, 10, 11, 1, 5, 0),
        typed("电路与电子Ⅱ", "A区主教206", "赵六", 4, 3, 4, 1, 10, 0),
        typed("金工实习", "工程培训中心", "孙七", 1, 1, 1, 17, 20, 0),
    ];
    assert_eq!(expected, cqu::generate(&fixture()));
}

#[test]
fn cqu_json_routes_through_registry_and_select_best_with_confidence_90() {
    let source = fixture();
    let out = parser_for("cqu", &source).unwrap();
    assert_eq!(6, out.courses.len(), "JSON 腿不得静默空课表");
    assert_eq!(90, out.confidence);
    assert_eq!(
        vec!["classTimetableVOList.rows".to_string()],
        out.matched_features
    );
    assert_eq!(None, out.exception);
    let (best, attempts) = select_best(&source, Some("cqu"));
    assert_eq!(out.courses, best);
    assert_eq!(out.courses, cqu::generate(&source));
    assert!(!attempts.is_empty());
}

#[test]
fn cqu_confidence_and_features_follow_marker_priority() {
    assert_eq!(90, cqu::confidence(r#"{"classTimetableVOList":[]}"#));
    assert_eq!(
        80,
        cqu::confidence(
            "https://my.cqu.edu.cn/api/timetable/class/timetable/student/my-table-detail"
        )
    );
    assert_eq!(0, cqu::confidence("<html>plain</html>"));
    assert_eq!(
        vec![
            "classTimetableVOList.rows".to_string(),
            "my-table-detail".to_string()
        ],
        cqu::matched_features("classTimetableVOList my-table-detail")
    );
    assert_eq!(
        vec!["my-table-detail".to_string()],
        cqu::matched_features("my-table-detail")
    );
    assert!(cqu::matched_features("plain").is_empty());
}

#[test]
fn cqu_week_runs_compresses_single_odd_even_and_split_segments() {
    // 单段 → type 0; 整体 step=2 → 首周奇偶定单/双; 混合 → 拆段 type 0。
    assert_eq!(vec![(1, 5, 0)], cqu::week_runs("11111000"));
    assert_eq!(vec![(1, 9, 1)], cqu::week_runs("101010101"));
    assert_eq!(vec![(2, 8, 2)], cqu::week_runs("01010101"));
    assert_eq!(vec![(1, 5, 0), (8, 8, 0)], cqu::week_runs("11111001"));
    assert!(cqu::week_runs("0000").is_empty());
    assert!(cqu::week_runs("").is_empty());
    // 两点 step=2 也走单/双压缩(weeks.size>=2)。
    assert_eq!(vec![(3, 5, 1)], cqu::week_runs("00101"));
}

#[test]
fn cqu_row_level_defects_skip_row_and_position_falls_back_to_room_name() {
    let source = r#"{"classTimetableVOList":[
      {"courseName":"","weekDay":1,"periodFormat":"1","teachingWeek":"1"},
      {"courseName":"无星期","periodFormat":"1","teachingWeek":"1"},
      {"courseName":"坏节次","weekDay":1,"periodFormat":"x-2","teachingWeek":"1"},
      {"courseName":"非数字节","weekDay":1,"periodFormat":"ab","teachingWeek":"1"},
      {"courseName":"缺尾节","weekDay":9,"periodFormat":"3-x","teachingWeek":"1"},
      {"courseName":"空位图","weekDay":1,"periodFormat":"1","teachingWeek":"000"},
      {"courseName":"回退教室","instructorName":"  ","position":"  ","roomName":"B202","weekDay":0,"periodFormat":"2","teachingWeek":"1"},
      "not-an-object"
    ]}"#;
    // weekDay 9 经 coerceIn(1,7) 兜到 7(合法行); "3-x" 尾段非数字回退
    // startNode=3; 位图 "1" = 第 1 周。
    assert_eq!(
        vec![
            typed("缺尾节", "", "", 7, 3, 3, 1, 1, 0),
            typed("回退教室", "B202", "", 1, 2, 2, 1, 1, 0),
        ],
        cqu::generate(source)
    );
    assert_eq!(
        vec![typed("尾节回退", "", "", 2, 3, 3, 1, 1, 0)],
        cqu::generate(
            r#"{"classTimetableVOList":[{"courseName":"尾节回退","weekDay":2,"periodFormat":"3-","teachingWeek":"1"}]}"#
        )
    );
    assert!(cqu::generate("not json").is_empty());
    assert!(cqu::generate(r#"{"other":[]}"#).is_empty());
}

#[test]
fn cqu_html_print_schedule_table_still_routes_to_undergrad_c() {
    // 双路由另一腿不受 JSON 腿接线影响: < 开头且含 print-schedule-table
    // 走 UndergradC(cqu 布局), 不进 JwCquParser。
    let html = "<html><body>print-schedule-table</body></html>";
    let out = parser_for("cqu", html).unwrap();
    assert!(out.courses.is_empty());
    assert_eq!(
        0, out.confidence,
        "UndergradC 无锚布局 confidence=0, 非 JwCquParser 80"
    );
}
