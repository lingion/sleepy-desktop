//! jw-5 长尾 NEU 组: JwNeuParser.kt(273 行, b356e2349)直译回归。
//! 基线 JwNeuParserTest 20 例逐字搬入(含 BUAA byxt cellDetail 复用形态 5 例)。
//! neu 在 TYPE_PRIORITY(36); parser_for/select_best/draft 三锁接线核验。

use serde_json::json;

use sleepy_jw::course::Course;
use sleepy_jw::registry::{parser_for, select_best};

fn load_json() -> String {
    std::fs::read_to_string(format!(
        "{}/../../tests/fixtures/android/jw/fixtures/neu/courses.sample.json",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
}

fn load_buaa_byxt() -> String {
    std::fs::read_to_string(format!(
        "{}/../../tests/fixtures/android/jw/fixtures/neu/buaa-byxt.sample.json",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
}

fn neu(source: &str) -> Vec<Course> {
    parser_for("neu", source).unwrap().courses
}

fn arranged(row: serde_json::Value) -> String {
    json!({"datas": {"arrangedList": [row]}}).to_string()
}

// 基线: parses NEU courses - total count is correct。
#[test]
fn neu_total_count_eleven() {
    let courses = neu(&load_json());
    assert_eq!(11, courses.len());
    // declared 路由与 draft 往返一致性(接线核验)。
    let fixture = load_json();
    assert_eq!(courses, select_best(&fixture, Some("neu")).0);
    let school = sleepy_jw::catalog::School::new("T", "协议回归", "", Some("neu"));
    let snapshot = sleepy_jw::draft::JwImportDraftSnapshot {
        school,
        courses: courses.clone(),
        ..Default::default()
    };
    let restored = sleepy_jw::draft::JwImportDraftCodec::from_json(
        &sleepy_jw::draft::JwImportDraftCodec::to_json(&snapshot),
    )
    .unwrap();
    assert_eq!(courses, restored.courses);
}

// 基线: parses NEU courses - 高等数学 maps to correct fields。
#[test]
fn neu_math_fields() {
    let courses = neu(&load_json());
    let math = courses
        .iter()
        .find(|c| c.name == "高等数学")
        .expect("高等数学");
    assert_eq!(1, math.day);
    assert_eq!(1, math.start_node);
    assert_eq!(2, math.end_node);
    assert_eq!("王教授", math.teacher);
    assert_eq!("浑南校区一教A楼301", math.room);
    assert_eq!(1, math.start_week);
    assert_eq!(16, math.end_week);
    assert_eq!(0, math.course_type);
}

// 基线: parses NEU courses - 大学物理 weekday 3 nodes 5-6。
#[test]
fn neu_physics_day3_nodes56() {
    let courses = neu(&load_json());
    let phys = courses
        .iter()
        .find(|c| c.name == "大学物理")
        .expect("大学物理");
    assert_eq!(3, phys.day);
    assert_eq!(5, phys.start_node);
    assert_eq!(6, phys.end_node);
    assert_eq!(2, phys.start_week);
    assert_eq!(15, phys.end_week);
}

// 基线: parses NEU courses - 离散周 2,4,6,8,10,12,14,16 expands to eight entries。
#[test]
fn neu_discrete_weeks_eight_entries() {
    let courses = neu(&load_json());
    let lab: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "数据结构实验")
        .collect();
    assert_eq!(8, lab.len());
    assert_eq!(5, lab[0].day);
    assert_eq!(7, lab[0].start_node);
    let mut weeks: Vec<i32> = lab.iter().map(|c| c.start_week).collect();
    weeks.sort();
    assert_eq!(vec![2, 4, 6, 8, 10, 12, 14, 16], weeks);
    assert!(lab.iter().all(|c| c.start_week == c.end_week));
}

// 基线: parses NEU courses - 双周课 carries parity type 2 with even endpoint correction。
#[test]
fn neu_even_parity_endpoint_correction() {
    let courses = neu(&load_json());
    let eng = courses
        .iter()
        .find(|c| c.name == "英语口语")
        .expect("英语口语");
    assert_eq!(2, eng.day);
    assert_eq!(9, eng.start_node);
    assert_eq!(10, eng.end_node);
    assert_eq!(2, eng.start_week);
    assert_eq!(16, eng.end_week);
    assert_eq!(2, eng.course_type);
}

// 基线: parses NEU courses - parenthesized parity week string parses fully。
#[test]
fn neu_ascii_paren_parity_full_parse() {
    let source = arranged(json!({
        "courseName": "概率论",
        "dayOfWeek": 4,
        "beginSection": 3,
        "endSection": 4,
        "weeksAndTeachers": "1-16周(双)/赵老师[主讲]",
        "titleDetail": ["汇总: 1-16周(双) 赵老师", "1-16周(双) 浑南校区一教C楼105"]
    }));
    let courses = neu(&source);
    assert_eq!(1, courses.len());
    assert_eq!(2, courses[0].course_type);
    assert_eq!(2, courses[0].start_week);
    assert_eq!(16, courses[0].end_week);
}

// 基线: parses NEU courses - fullwidth parens parity also stripped。
#[test]
fn neu_fullwidth_paren_parity_stripped() {
    let source = arranged(json!({
        "courseName": "线性代数",
        "dayOfWeek": 2,
        "beginSection": 1,
        "endSection": 2,
        "weeksAndTeachers": "3-15周（单）/钱老师[主讲]",
        "titleDetail": ["汇总: 3-15周（单） 钱老师", "3-15周（单） 南湖校区综合楼201"]
    }));
    let courses = neu(&source);
    assert_eq!(1, courses.len());
    assert_eq!(1, courses[0].course_type);
    assert_eq!(3, courses[0].start_week);
    assert_eq!(15, courses[0].end_week);
}

// 基线: parses NEU courses - weeksAndTeachers extraction。
#[test]
fn neu_teacher_from_weeks_and_teachers() {
    let courses = neu(&load_json());
    let math = courses
        .iter()
        .find(|c| c.name == "高等数学")
        .expect("高等数学");
    assert_eq!("王教授", math.teacher);
}

// 基线: parses NEU courses - titleDetail fallback when only summary。
#[test]
fn neu_summary_only_fallback_empty_room() {
    let source = arranged(json!({
        "courseName": "无地点课程",
        "dayOfWeek": 4,
        "beginSection": 1,
        "endSection": 2,
        "weeksAndTeachers": "1-8周/王老师[主讲]",
        "titleDetail": ["汇总: 1-8周 王老师"]
    }));
    let courses = neu(&source);
    assert_eq!(1, courses.len());
    assert_eq!("无地点课程", courses[0].name);
    assert_eq!("王老师", courses[0].teacher);
    assert_eq!("", courses[0].room);
    assert_eq!(1, courses[0].start_week);
    assert_eq!(8, courses[0].end_week);
}

// 基线: parses NEU courses - multiple titleDetail locations keep their own weeks。
#[test]
fn neu_multiple_locations_own_weeks() {
    let source = arranged(json!({
        "courseName": "Multi-room course",
        "dayOfWeek": 3,
        "beginSection": 5,
        "endSection": 6,
        "weeksAndTeachers": "1-4/Teacher",
        "titleDetail": ["Summary 1-4 Teacher", "1-2 Room-A", "3-4 Room-B"]
    }));
    let courses = neu(&source);
    assert_eq!(2, courses.len());
    let room_a = courses.iter().find(|c| c.room == "Room-A").expect("Room-A");
    let room_b = courses.iter().find(|c| c.room == "Room-B").expect("Room-B");
    assert_eq!(1, room_a.start_week);
    assert_eq!(2, room_a.end_week);
    assert_eq!(3, room_b.start_week);
    assert_eq!(4, room_b.end_week);
}

// 基线: parses NEU lab course with script specific teacher and place fields。
#[test]
fn neu_lab_script_teacher_place() {
    let source = arranged(json!({
        "courseName": "[实] 数据结构实验",
        "dayOfWeek": 5,
        "beginSection": 7,
        "endSection": 8,
        "weeksAndTeachers": "2,4,6,8周[张老师]",
        "titleDetail": ["汇总: 2,4,6,8周 张老师", "2,4,6,8周 张老师"],
        "placeName": "计算机楼401 其他信息"
    }));
    let courses = neu(&source);
    assert_eq!(4, courses.len());
    assert!(courses.iter().all(|c| c.name == "[实] 数据结构实验"));
    assert!(courses.iter().all(|c| c.teacher == "张老师"));
    assert!(courses.iter().all(|c| c.room == "计算机楼401"));
    let mut weeks: Vec<i32> = courses.iter().map(|c| c.start_week).collect();
    weeks.sort();
    assert_eq!(vec![2, 4, 6, 8], weeks);
    assert!(courses.iter().all(|c| c.start_week == c.end_week));
}

// 基线: parses NEU lab course without a classroom as unassigned。
#[test]
fn neu_lab_unassigned_classroom() {
    let source = arranged(json!({
        "courseName": "[实] 实验课",
        "dayOfWeek": 1,
        "beginSection": 1,
        "endSection": 2,
        "weeksAndTeachers": "1-2周[李老师]",
        "titleDetail": ["汇总", "1-2周 李老师"],
        "placeName": "南湖校区)"
    }));
    let courses = neu(&source);
    assert_eq!(1, courses.len());
    assert_eq!("暂未安排教室", courses[0].room);
}

// 基线: parses NEU courses - confidence is high when arrangedList anchor present。
#[test]
fn neu_confidence_high_with_anchor() {
    assert!(parser_for("neu", &load_json()).unwrap().confidence >= 80);
}

// 基线: parses NEU courses - confidence is zero when arrangedList missing。
#[test]
fn neu_confidence_zero_without_anchor() {
    assert_eq!(0, parser_for("neu", "{\"other\":{}}").unwrap().confidence);
}

// 基线: parses NEU courses - matchedFeatures lists arrangedList anchor。
#[test]
fn neu_matched_features_anchor() {
    let features = parser_for("neu", &load_json()).unwrap().matched_features;
    assert!(features
        .iter()
        .any(|f| f.to_lowercase().contains("arrangedlist")));
}

// 基线: parses BUAA byxt cellDetail teacher-week-连续 - 高等数学。
#[test]
fn neu_byxt_math_cell_detail() {
    let courses = neu(&load_buaa_byxt());
    let course = courses
        .iter()
        .find(|c| c.name == "高等数学")
        .expect("高等数学");
    assert_eq!("王教授", course.teacher);
    assert_eq!("沙河校区主M101", course.room);
    assert_eq!(1, course.day);
    assert_eq!(1, course.start_node);
    assert_eq!(2, course.end_node);
    assert_eq!(1, course.start_week);
    assert_eq!(16, course.end_week);
    assert_eq!(0, course.course_type);
}

// 基线: parses BUAA byxt cellDetail teacher-week-离散周 展开为 8 行。
#[test]
fn neu_byxt_lab_discrete_eight() {
    let courses = neu(&load_buaa_byxt());
    let lab: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "数据结构实验")
        .collect();
    assert_eq!(8, lab.len());
    assert_eq!("张老师", lab[0].teacher);
    assert_eq!("沙河校区计算机楼401", lab[0].room);
    assert_eq!(5, lab[0].day);
    assert_eq!(7, lab[0].start_node);
    assert_eq!(8, lab[0].end_node);
    let mut weeks: Vec<i32> = lab.iter().map(|c| c.start_week).collect();
    weeks.sort();
    assert_eq!(vec![2, 4, 6, 8, 10, 12, 14, 16], weeks);
    assert!(lab.iter().all(|c| c.start_week == c.end_week));
}

// 基线: parses BUAA byxt cellDetail 双周 - 端点修正 type=2 起点偶数化。
#[test]
fn neu_byxt_even_parity_correction() {
    let courses = neu(&load_buaa_byxt());
    let eng = courses
        .iter()
        .find(|c| c.name == "英语口语")
        .expect("英语口语");
    assert_eq!("Smith", eng.teacher);
    assert_eq!(2, eng.day);
    assert_eq!(9, eng.start_node);
    assert_eq!(10, eng.end_node);
    assert_eq!(2, eng.start_week);
    assert_eq!(16, eng.end_week);
    assert_eq!(2, eng.course_type);
}

// 基线: extractTeacherFromCellDetail prefers cellDetail over weeksAndTeachers。
#[test]
fn neu_cell_detail_teacher_preferred() {
    let source = arranged(json!({
        "courseName": "X",
        "dayOfWeek": 3,
        "beginSection": 1,
        "endSection": 2,
        "placeName": "教室A",
        "weeksAndTeachers": "",
        "cellDetail": [{"text": "李老师[3-8周]"}, {"text": "教室A"}],
        "titleDetail": ["汇总", "上课地点：学院路校区/教室A"]
    }));
    let courses = neu(&source);
    assert_eq!(1, courses.len());
    assert_eq!("李老师", courses[0].teacher);
    assert_eq!("教室A", courses[0].room);
    assert_eq!(3, courses[0].start_week);
    assert_eq!(8, courses[0].end_week);
}

// 基线: extractCellDetailPairs falls back to placeName when cellDetail empty。
#[test]
fn neu_place_name_fallback_whole_semester() {
    let source = arranged(json!({
        "courseName": "Y",
        "dayOfWeek": 4,
        "beginSection": 5,
        "endSection": 6,
        "placeName": "教室B",
        "weeksAndTeachers": "",
        "titleDetail": ["汇总"]
    }));
    let courses = neu(&source);
    assert_eq!(1, courses.len());
    assert_eq!("教室B", courses[0].room);
}
