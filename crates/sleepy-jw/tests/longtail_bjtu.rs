//! jw-5 长尾 BJTU 组: JwBjtuParser.kt(402 行, b356e2349)直译回归。
//! 基线 JwBjtuParserTest 11 例逐字搬入(周次文法表/双端点端到端/
//! 组合源裁决/登录页与异族守卫/registry 路由)。
//! bjtu 在 TYPE_PRIORITY(37); 无表头兜底 undergrad_legacy 单点。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::bjtu;
use sleepy_jw::registry::{parser_for, select_best};

fn res(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../tests/fixtures/android/jw/fixtures/bjtu/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
}

fn stu() -> String {
    res("bjtu-stuschedule.sample.html")
}

fn sched() -> String {
    res("bjtu-schedule.sample.html")
}

fn login() -> String {
    res("bjtu-login.sample.html")
}

fn zf_foreign() -> String {
    res("bjtu-zf-foreign.sample.html")
}

fn combined() -> String {
    format!(
        "{}stuschedule-->{}{}schedule-->{}",
        bjtu::DOC_MARKER_PREFIX,
        stu(),
        bjtu::DOC_MARKER_PREFIX,
        sched()
    )
}

fn login_combined() -> String {
    format!(
        "{}stuschedule-->{}{}schedule-->{}",
        bjtu::DOC_MARKER_PREFIX,
        login(),
        bjtu::DOC_MARKER_PREFIX,
        sched()
    )
}

fn routes(source: &str) -> Vec<Course> {
    let courses = parser_for("bjtu", source).unwrap().courses;
    assert_eq!(
        courses,
        select_best(source, Some("bjtu")).0,
        "selectBest bjtu"
    );
    let school = sleepy_jw::catalog::School::new("T", "协议回归", "", Some("bjtu"));
    let snapshot = sleepy_jw::draft::JwImportDraftSnapshot {
        school,
        courses: courses.clone(),
        ..Default::default()
    };
    let restored = sleepy_jw::draft::JwImportDraftCodec::from_json(
        &sleepy_jw::draft::JwImportDraftCodec::to_json(&snapshot),
    )
    .unwrap();
    assert_eq!(courses, restored.courses, "draft 往返 bjtu");
    courses
}

// 基线: week grammar table。
#[test]
fn bjtu_week_grammar_table() {
    type WeekRuns = Vec<(i32, i32, i32)>;
    let cases: Vec<(&str, WeekRuns)> = vec![
        ("第01-16周", vec![(1, 16, 0)]),
        ("第1-16周(单)", vec![(1, 15, 1)]),
        ("第1-16周（双）", vec![(2, 16, 2)]),
        ("第2,4,6周", vec![(2, 6, 2)]),
        ("第3周", vec![(3, 3, 0)]),
        ("第1-4,6-10周", vec![(1, 4, 0), (6, 10, 0)]),
        ("第1-8周 第9-16周", vec![(1, 8, 0), (9, 16, 0)]),
        ("主校区, 主区, 3-302", vec![]),
        ("第01-16周 单老师", vec![(1, 16, 0)]),
        ("第01-16周(单) 张三 主校区, 主区, 9-101", vec![(1, 15, 1)]),
    ];
    for (text, expected) in cases {
        assert_eq!(expected, bjtu::parse_week_runs(text), "text=[{text}]");
    }
}

// 基线: stuschedule parses 5 courses with exact fields。
#[test]
fn bjtu_stuschedule_five_courses_exact_fields() {
    let courses = routes(&stu());
    assert_eq!(5, courses.len());
    let math = courses
        .iter()
        .find(|c| c.name == "高等数学A(上)")
        .expect("数学");
    assert_eq!(1, math.day);
    assert_eq!(1, math.start_node);
    assert_eq!(2, math.end_node);
    assert_eq!(1, math.start_week);
    assert_eq!(16, math.end_week);
    assert_eq!(0, math.course_type);
    assert_eq!("张三", math.teacher);
    assert_eq!("主校区, 主区, 3-302", math.room);
    let eng = courses
        .iter()
        .find(|c| c.name == "大学英语III")
        .expect("英语");
    assert_eq!(2, eng.day);
    assert_eq!(3, eng.start_node);
    assert_eq!(4, eng.end_node);
    assert_eq!(1, eng.start_week);
    assert_eq!(15, eng.end_week);
    assert_eq!(1, eng.course_type);
    assert_eq!("李梅", eng.teacher);
    assert_eq!("主校区, 主区, 8-201", eng.room);
    let pe = courses.iter().find(|c| c.name == "体育IV").expect("体育");
    assert_eq!(4, pe.day);
    assert_eq!(5, pe.start_node);
    assert_eq!(5, pe.end_node);
    assert_eq!(1, pe.start_week);
    assert_eq!(16, pe.end_week);
    assert_eq!(0, pe.course_type);
    assert_eq!("主校区, 东校区, 田径场", pe.room);
    let ds = courses
        .iter()
        .find(|c| c.name == "数据结构")
        .expect("数据结构");
    assert_eq!(3, ds.day);
    assert_eq!(6, ds.start_node);
    assert_eq!(7, ds.end_node);
    assert_eq!(1, ds.start_week);
    assert_eq!(16, ds.end_week);
    assert_eq!("王强", ds.teacher);
    assert_eq!("主校区, 主区, 9-101", ds.room);
    let os = courses
        .iter()
        .find(|c| c.name == "操作系统")
        .expect("操作系统");
    assert_eq!(5, os.day);
    assert_eq!(6, os.start_node);
    assert_eq!(7, os.end_node);
    assert_eq!(10, os.start_week);
    assert_eq!(17, os.end_week);
    assert_eq!(0, os.course_type);
    assert_eq!("孙敏", os.teacher);
    assert_eq!("主校区, 主区, 2-105", os.room);
}

// 基线: schedule parses 8 courses incl multi-teacher and parity runs。
#[test]
fn bjtu_schedule_eight_courses_multi_teacher_parity() {
    let courses = routes(&sched());
    assert_eq!(8, courses.len());
    let mut eng: Vec<&Course> = courses.iter().filter(|c| c.name == "大学英语III").collect();
    eng.sort_by_key(|c| c.start_week);
    assert_eq!(2, eng.len());
    assert_eq!(2, eng[0].day);
    assert_eq!(1, eng[0].start_node);
    assert_eq!(2, eng[0].end_node);
    assert_eq!(1, eng[0].start_week);
    assert_eq!(8, eng[0].end_week);
    assert_eq!("王五", eng[0].teacher);
    assert_eq!(9, eng[1].start_week);
    assert_eq!(16, eng[1].end_week);
    assert_eq!("赵六", eng[1].teacher);
    assert_eq!("主校区, 主区, 8-105", eng[0].room);
    let lin = courses.iter().find(|c| c.name == "线性代数").expect("线代");
    assert_eq!(2, lin.day);
    assert_eq!(3, lin.start_node);
    assert_eq!(3, lin.end_node);
    assert_eq!(1, lin.start_week);
    assert_eq!(15, lin.end_week);
    assert_eq!(1, lin.course_type);
    let lab = courses
        .iter()
        .find(|c| c.name == "数据结构实验")
        .expect("实验");
    assert_eq!(5, lab.day);
    assert_eq!(3, lab.start_node);
    assert_eq!(4, lab.end_node);
    assert_eq!(6, lab.start_week);
    assert_eq!(13, lab.end_week);
    let comp = courses
        .iter()
        .find(|c| c.name == "计算机组成原理")
        .expect("计组");
    assert_eq!(1, comp.day);
    assert_eq!(6, comp.start_node);
    assert_eq!(7, comp.end_node);
    assert_eq!(2, comp.start_week);
    assert_eq!(12, comp.end_week);
    assert_eq!(2, comp.course_type);
    assert_eq!("郑浩", comp.teacher);
    assert_eq!("主校区, 9-105", comp.room);
}

// 基线: combined doc adjudicates to schedule section。
#[test]
fn bjtu_combined_adjudicates_schedule() {
    let courses = routes(&combined());
    assert_eq!(8, courses.len());
    assert!(courses
        .iter()
        .any(|c| c.name == "计算机组成原理" && c.course_type == 2));
}

// 基线: combined doc confidence and features。
#[test]
fn bjtu_combined_confidence_features() {
    let out = parser_for("bjtu", &combined()).unwrap();
    assert_eq!(95, out.confidence);
    for f in [
        "bjtu:combined-doc",
        "path:stuschedule",
        "path:schedule",
        "th:星期一",
        "cell:第N节",
        "cell:[HH:MM-HH:MM]",
    ] {
        assert!(out.matched_features.contains(&f.to_string()), "{f}");
    }
}

// 基线: login page yields zero courses with guard feature。
#[test]
fn bjtu_login_page_guard() {
    let out = parser_for("bjtu", &login()).unwrap();
    assert_eq!(0, out.courses.len());
    assert_eq!(0, out.confidence);
    assert!(out
        .matched_features
        .contains(&"guard:login-page".to_string()));
}

// 基线: combined doc skips login section and keeps schedule。
#[test]
fn bjtu_combined_skips_login_section() {
    assert_eq!(8, routes(&login_combined()).len());
}

// 基线: zf foreign page rejected by foreign anchor guard。
#[test]
fn bjtu_zf_foreign_rejected() {
    let out = parser_for("bjtu", &zf_foreign()).unwrap();
    assert_eq!(0, out.courses.len());
    assert_eq!(0, out.confidence);
    assert!(out
        .matched_features
        .contains(&"guard:foreign-anchor".to_string()));
}

// 基线: plain page without table header parses empty。
#[test]
fn bjtu_plain_page_empty() {
    let html = "<html><body><p>学号: 20210001</p></body></html>";
    let out = parser_for("bjtu", html).unwrap();
    assert_eq!(0, out.courses.len());
    assert_eq!(0, out.confidence);
}

// 基线: registry routes bjtu type to JwBjtuParser。
#[test]
fn bjtu_registry_routes_type() {
    let out = parser_for("bjtu", &combined()).expect("bjtu arm");
    assert_eq!(8, out.courses.len());
    assert_eq!(95, out.confidence);
}

// 基线: selectBest with declared bjtu type returns 8 courses。
#[test]
fn bjtu_select_best_declared() {
    let source = combined();
    let (courses, attempts) = select_best(&source, Some("bjtu"));
    assert_eq!(8, courses.len());
    let bjtu_attempt = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("bjtu"))
        .expect("bjtu attempt");
    assert_eq!(8, bjtu_attempt.course_count);
    assert_eq!(95, bjtu_attempt.confidence);
}
