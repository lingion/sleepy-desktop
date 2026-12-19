//! jw-5 长尾 BnuzEcupl 组: JwBnuzParser.kt(153 行)/JwEcuplParser.kt(106 行)
//! (b356e2349)直译回归。
//! 基线 JwBnuzParserTest.kt 5 例 + JwBnuzOccurrenceTest.kt 4 例 +
//! JwEcuplParserTest.kt 5 例 + JwEcuplAnnualWeekTest.kt 4 例逐字搬入。
//! JwEcuplOccurrenceParityTest 5 例已由 shared_periods.rs ecupl 路由锁覆盖
//! (script/classic/selectBest 三面), JwEcuplFallbackFailureTest 8 例为
//! Kotlin 注入构造+异常抑制链(宿主层 Throwable 语义), Rust total 化
//! 无异常通道, 报告记档; super 首非空分支语义由 AnnualWeek 第 4 例锁。
//! parseHtmlStatic 宿主层记档, parser_for/select_best 双锁替代。
//! bnuz/ecupl 均在 TYPE_PRIORITY(ecupl=16, bnuz 在序), 断言方向为正。

use sleepy_jw::course::Course;
use sleepy_jw::registry::{candidate_types, parser_for, select_best};

fn fixture(path: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../tests/fixtures/android/jw/{path}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
}

fn bnuz(source: &str) -> Vec<Course> {
    let courses = parser_for("bnuz", source).unwrap().courses;
    assert_eq!(
        courses,
        select_best(source, Some("bnuz")).0,
        "selectBest bnuz"
    );
    assert!(candidate_types().contains(&"bnuz"));
    courses
}

// ══ BNUZ: JwBnuzParserTest 5 例 ══

// 基线: bnuz_normal_6条含单双周与多教师。
#[test]
fn bnuz_normal_six_courses_with_parity_and_multiple_teachers() {
    let courses = bnuz(&fixture("pku-bnuz/bnuz_normal.html"));
    assert_eq!(6, courses.len());
    let math = courses.iter().find(|c| c.name == "高等数学").unwrap();
    assert_eq!(
        (1, 1, 2, 1, 16, 0),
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
        ("张老师", "教101"),
        (math.teacher.as_str(), math.room.as_str())
    );
    let mut eng: Vec<&Course> = courses.iter().filter(|c| c.name == "大学英语").collect();
    eng.sort_by_key(|c| c.start_week);
    assert_eq!(2, eng.len());
    assert_eq!(
        (1, 8, 1),
        (eng[0].start_week, eng[0].end_week, eng[0].course_type)
    );
    assert_eq!(
        (9, 16, 2),
        (eng[1].start_week, eng[1].end_week, eng[1].course_type)
    );
    assert_eq!((3, 3, 4), (eng[0].day, eng[0].start_node, eng[0].end_node));
    let pe = courses.iter().find(|c| c.name == "体育").unwrap();
    assert_eq!((5, 5, 6), (pe.day, pe.start_node, pe.end_node));
    assert_eq!("体育馆", pe.room);
    let chem: Vec<&Course> = courses.iter().filter(|c| c.name == "化学实验").collect();
    assert_eq!(2, chem.len());
    assert!(chem
        .iter()
        .any(|c| c.teacher == "张老师" && c.room == "教401"));
    assert!(chem
        .iter()
        .any(|c| c.teacher == "李老师" && c.room == "教402"));
    assert!(chem
        .iter()
        .all(|c| c.day == 2 && c.start_node == 7 && c.end_node == 8));
}

// 基线: bnuz_missing_fields_四行边界只产出1门。
#[test]
fn bnuz_missing_fields_four_boundary_rows_yield_one_course() {
    let courses = bnuz(&fixture("pku-bnuz/bnuz_missing_fields.html"));
    assert_eq!(1, courses.len());
    let c = &courses[0];
    assert_eq!("艺术史", c.name);
    assert_eq!((4, 7, 8), (c.day, c.start_node, c.end_node));
    assert_eq!(
        ("艺术楼201", "艺术老师"),
        (c.room.as_str(), c.teacher.as_str())
    );
}

// 基线: bnuz_empty_全空行返回空。
#[test]
fn bnuz_empty_rows_return_empty() {
    assert_eq!(0, bnuz(&fixture("pku-bnuz/bnuz_empty.html")).len());
}

// 基线: bnuz_login_无table1返回空不抛。
#[test]
fn bnuz_login_without_table1_returns_empty() {
    assert_eq!(0, bnuz(&fixture("pku-bnuz/bnuz_login.html")).len());
}

// 基线: adversarial_bnuz_活体WebForm登录页不误产出。
#[test]
fn bnuz_adversarial_live_login_page_yields_nothing() {
    assert_eq!(
        0,
        bnuz(&fixture("adversarial/bnuz_es_default_login.html")).len()
    );
}

// ══ BNUZ: JwBnuzOccurrenceTest 4 例 ══

fn modern_row(schedules: &[&str]) -> String {
    let ps: String = schedules
        .iter()
        .map(|s| format!("<p ng-repeat=\"t in c.times\">{s}</p>"))
        .collect();
    format!(
        "<tr><td><div ng-repeat=\"c in s.info\"><h4>材料 &amp; 实验</h4>\n<ul><li>{ps}</li></ul>\n</div></td></tr>"
    )
}

fn modern_page(rows: &str) -> String {
    format!("<table id=\"schedule\"><tbody>{rows}</tbody></table>")
}

// 基线: modern rows are weekdays and each paragraph owns its full schedule。
#[test]
fn bnuz_modern_rows_are_weekdays_and_each_paragraph_owns_full_schedule() {
    let source = modern_page(&format!(
        "<tr><td>周一空课</td></tr>{}{}{}",
        modern_row(&[
            "第1-7单,10双周第3-4节[A &amp; B]<span>张老师</span>",
            "第2,6周第8节[C303]<span>李老师</span>",
        ]),
        "<tr><td></td></tr>".repeat(4),
        modern_row(&["第9周第11-13节[线上]<span>王老师</span>"])
    ));
    let expected = vec![
        Course {
            course_type: 1,
            ..Course::new("材料 & 实验", "A & B", "张老师", 2, 3, 4, 1, 7)
        },
        Course {
            course_type: 2,
            ..Course::new("材料 & 实验", "A & B", "张老师", 2, 3, 4, 10, 10)
        },
        Course::new("材料 & 实验", "C303", "李老师", 2, 8, 8, 2, 2),
        Course::new("材料 & 实验", "C303", "李老师", 2, 8, 8, 6, 6),
        Course::new("材料 & 实验", "线上", "王老师", 7, 11, 13, 9, 9),
    ];
    assert_eq!(expected, bnuz(&source));
    assert_eq!(expected, select_best(&source, None).0);
}

// 基线: modern invalid explicit weeks sections and extra weekdays cannot become courses。
#[test]
fn bnuz_modern_invalid_coordinates_cannot_become_courses() {
    for text in [
        "第0-3周第1节[A]",
        "第3-1周第1节[A]",
        "第1,bad周第1节[A]",
        "第1周第0节[A]",
        "第1周第5-2节[A]",
        "第1周[A]",
        "周第1节[A]",
    ] {
        assert!(
            bnuz(&modern_page(&modern_row(&[text]))).is_empty(),
            "{text}"
        );
    }
    let source = modern_page(&format!(
        "{}{}",
        "<tr><td></td></tr>".repeat(7),
        modern_row(&["第1周第1节[A]"])
    ));
    assert!(bnuz(&source).is_empty());
}

// 基线: legacy HTML entities decode once without carrying markup into fields。
#[test]
fn bnuz_legacy_entities_decode_once() {
    let source = "<table id=\"table1\"><tr><td>3</td><td><span></span>材料 &amp; 实验<br>张&amp;李{1-3周}<br>A &amp; B(2节)<br></td></tr></table>";
    assert_eq!(
        vec![Course::new("材料 & 实验", "A & B", "张&李", 1, 3, 4, 1, 3)],
        bnuz(source)
    );
}

// 基线: legacy invalid fields cannot be clamped into valid courses。
#[test]
fn bnuz_legacy_invalid_fields_cannot_be_clamped() {
    for (node, week, step) in [
        (0, "1周", 1),
        (1, "0周", 1),
        (1, "3-1周", 1),
        (1, "1周", 0),
        (1, "-1周", 1),
    ] {
        let source = format!(
            "<table id=\"table1\"><tr><td>{node}</td><td><span></span>错误课<br>张{{{week}}}<br>A({step}节)<br></td></tr></table>"
        );
        assert!(bnuz(&source).is_empty(), "{node}/{week}/{step}");
    }
}

// ══ ECUPL: JwEcuplParserTest 5 例 ══

fn ecupl(source: &str) -> Vec<Course> {
    let courses = parser_for("ecupl", source).unwrap().courses;
    assert_eq!(
        courses,
        select_best(source, Some("ecupl")).0,
        "selectBest ecupl"
    );
    assert!(candidate_types().contains(&"ecupl"));
    courses
}

// 基线: metadataFixturesNeverInventScheduleCoordinates。
#[test]
fn ecupl_metadata_fixtures_never_invent_schedule_coordinates() {
    assert!(ecupl(&fixture("ecupl_metadata_only.html")).is_empty());
    // Jsoup select("script").remove() 后回 html: 用正则剥 script 块对位。
    let super_sample = fixture("ecupl_super_sample.html");
    let script_re = sleepy_jw::parsers::common::java_regex(r"(?is)<script\b[^>]*>.*?</script\s*>");
    let metadata = script_re.replace_all(&super_sample, "").to_string();
    assert!(ecupl(&metadata).is_empty());
}

// 基线: taskActivityIndexProducesObservedSchedule。
#[test]
fn ecupl_task_activity_index_produces_observed_schedule() {
    let courses = ecupl(&fixture("ecupl_sample.html"));
    assert!(!courses.is_empty());
    let first = &courses[0];
    assert_eq!("民法(总则)", first.name);
    assert_eq!(3.0f32, first.credit);
    assert_eq!("1-16每周", first.note);
    assert_eq!((1, 1), (first.day, first.start_node));
}

// 基线: mainSample yields high confidence with 5+ features。
#[test]
fn ecupl_main_sample_yields_high_confidence_with_features() {
    let out = parser_for("ecupl", &fixture("ecupl_sample.html")).unwrap();
    assert!(out.confidence >= 80, "conf was {}", out.confidence);
    assert!(
        out.matched_features.len() >= 3,
        "features was {:?}",
        out.matched_features
    );
    assert!(out.matched_features.iter().any(|f| f.starts_with("ecupl:")));
}

// 基线: empty HTML yields zero courses and zero confidence。
#[test]
fn ecupl_empty_html_yields_zero_courses_and_confidence() {
    let out = parser_for("ecupl", "<html><body></body></html>").unwrap();
    assert_eq!(0, out.courses.len());
    assert_eq!(0, out.confidence);
}

// 基线: non-ecupl HTML yields empty course list。
#[test]
fn ecupl_non_ecupl_html_yields_empty() {
    assert!(ecupl("<html><body><div>no listTable here</div></body></html>").is_empty());
}

// ══ ECUPL: JwEcuplAnnualWeekTest 4 例 ══

fn annual_page(year: i32, origin: i32, indices: &[i32]) -> String {
    let bitmap: String = (0..54)
        .map(|i| if indices.contains(&i) { '1' } else { '0' })
        .collect();
    format!(
        "<script>var table0=new CourseTable({year},84); var unitCount=12;\nactivity=new TaskActivity(\"T1\",\"甲\",\"C1\",\"法学(一)(C1)\",\"R1\",\"A101\",\"{bitmap}\");\nindex=2*unitCount+4; index=2*unitCount+5; table0.marshalTable({origin},1,20);</script>\n<table class=\"listTable\"><tr><td>课程序号</td><td>课程名称</td><td>教师</td><td>学分</td><td>备注</td></tr>\n<tr><td>C1</td><td>法学(一)</td><td>乙</td><td>2.5</td><td>分组教学</td></tr></table>"
    )
}

fn annual_expected(weeks: &[i32]) -> Vec<Course> {
    weeks
        .iter()
        .map(|w| Course {
            credit: 2.5,
            note: "分组教学".to_string(),
            ..Course::new("法学(一)", "A101", "乙", 3, 5, 6, *w, *w)
        })
        .collect()
}

// 基线: annual bitmap uses marshal origin and details replace incomplete fields。
#[test]
fn ecupl_annual_bitmap_uses_marshal_origin_and_details_replace_fields() {
    let source = annual_page(2024, 36, &[35, 37]);
    assert_eq!(annual_expected(&[1, 3]), ecupl(&source));
    assert_eq!(annual_expected(&[1, 3]), select_best(&source, None).0);
}

// 基线: next year bitmap shifts into current academic semester。
#[test]
fn ecupl_next_year_bitmap_shifts_into_current_semester() {
    assert_eq!(
        annual_expected(&[7, 9]),
        ecupl(&annual_page(2024, 50, &[3, 5]))
    );
}

// 基线: Saturday year end uses the extra calendar week。
#[test]
fn ecupl_saturday_year_end_uses_extra_calendar_week() {
    assert_eq!(
        annual_expected(&[8, 10]),
        ecupl(&annual_page(2022, 50, &[3, 5]))
    );
}

// 基线: super keeps successful annual branch instead of merging a second timetable。
#[test]
fn ecupl_super_keeps_successful_annual_branch() {
    let script = "<script language=\"JavaScript\">new CourseTable('2026-09-07',[[800,845]]);\nnewActivity(\"T1\",\"甲\",\"C2\",\"另一课(02)\",\"R1\",\"A101\",\"2026-09-07\",2);\naddActivityByTime(activity,1,800,845);</script>";
    let source = format!("{}{script}", annual_page(2024, 36, &[35, 37]));
    assert_eq!(
        annual_expected(&[1, 3]),
        parser_for("ecupl_super", &source).unwrap().courses
    );
}
// ══ G9 修复轮1: jw ecupl_script 生产入口负例锁(rereview-fix-b1-verdict) ══
// 基线 JwEcuplScriptParser.kt:49 runCatching { JSONArray("[${group}]") }.getOrNull()
// ?: return null; :52 optJSONArray(index)?.takeIf { length==2 } ?: return null。
// 机制: 安卓数组尾逗号不抛, 产生 Java null 占位行 → optJSONArray 返 null → 整表回退
// (对象尾逗号/NaN 才是构造期抛)。JVM strict_array 丢占位行照常产课 = 分歧。
// 复审实证 jw 本体(ecupl/script.rs 308 行全量实现, registry.rs:198-200 分派)未切词法;
// core wakeup/compat 侧修复只盖 wakeup 链。

fn ecupl_script_page(matrix: &str) -> String {
    format!(
        "<script language=\"JavaScript\">new CourseTable('2026-09-07',[{}]);\nvar activity=newActivity(\"T1\",\"甲\",\"C2\",\"另一课(02)\",\"R1\",\"A101\",\"2026-09-07\",2);\naddActivityByTime(activity,1,800,845);</script>",
        matrix
    )
}

#[test]
fn ecupl_script_matrix_trailing_comma_falls_back_whole_table_via_registry() {
    // 判别口径 = 复审同款判别探针(经 jw 生产入口, 非 core compat):
    // 尾逗号矩阵 [[800,845],] 能过 RE_COURSE_TABLE 正则, 安卓词法产 null 占位行
    // → 行匹配失败整表回退; JVM 词法丢占位行 → 照常产课(红)。
    let source = ecupl_script_page("[800,845],");
    assert!(
        sleepy_jw::ecupl::script::generate(&source).is_empty(),
        "jw 本体入口: 矩阵尾逗号 → null 占位行 → optJSONArray 拒 → 整表回退空(基线 :49-52)"
    );
    assert!(
        parser_for("ecupl_script", &source)
            .unwrap()
            .courses
            .is_empty(),
        "registry ecupl_script 分派必须吃到新词法"
    );
    // 正例对照: 同一页无尾逗号正常产课, 证明回退不误伤好数据。
    let ok = ecupl_script_page("[800,845]");
    assert_eq!(1, sleepy_jw::ecupl::script::generate(&ok).len());
    assert_eq!(1, parser_for("ecupl_script", &ok).unwrap().courses.len());
}
