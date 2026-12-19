//! jw-5 长尾小校 HustAic 组: JwHustParser.kt(41 行)/JwAicParser.kt(42 行)
//! (b356e2349)直译回归。
//! 基线 JwWhutHustAicOccurrenceTest.kt 6 例中 HUST 2 例 + AIC 2 例逐字搬入
//! (WHUT legacy 2 例已由 tests/parsers_wisedu.rs 同名覆盖, 报告记档);
//! JwAicNodeBoundsTest.kt 2 例随组落地。
//! parseHtmlStatic 属宿主层不在本批接缝, parser_for/select_best 双锁替代。
//! allCandidates 断言对位 candidate_types()(两键均不在 TYPE_PRIORITY)。
//! AIC 基线 IllegalArgumentException 经 registry exception 字段透出,
//! 测试以 exception 载荷锁基线异常语义(selectBest.first 恒空的同义面)。

use sleepy_jw::course::Course;
use sleepy_jw::registry::{candidate_types, parser_for, select_best};

/// Kotlin occurrences: name|teacher|room|day|node|week|note。
fn occurrences(rows: &[Course]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in rows {
        for week in r.start_week..=r.end_week {
            if r.course_type != 0 && week % 2 != r.course_type % 2 {
                continue;
            }
            for node in r.start_node..=r.end_node {
                out.push(format!(
                    "{}|{}|{}|{}|{node}|{week}|{}",
                    r.name, r.teacher, r.room, r.day, r.note
                ));
            }
        }
    }
    out.sort();
    out
}

fn verify(ty: &str, html: &str, expected: &[String]) {
    let mut want = expected.to_vec();
    want.sort();
    assert_eq!(
        want,
        occurrences(&parser_for(ty, html).unwrap().courses),
        "parserFor {ty}"
    );
    assert_eq!(
        want,
        occurrences(&select_best(html, Some(ty)).0),
        "selectBest {ty}"
    );
    assert!(!candidate_types().contains(&ty), "allCandidates 不含 {ty}");
}

fn detail(time: &str, teacher: &str, room: &str) -> String {
    format!(
        "<div><span class=text-box>时间:{time}</span><span class=text-box>教师:{teacher}</span><span class=text-box>教室:{room}</span></div>"
    )
}

fn hust_block(name: &str, target: &str, details: &str) -> String {
    format!("<section><p>{name}</p><p>其他信息</p><p>{target}</p><div class=search-details-body>{details}</div></section>")
}

// 基线: HUST preserves teacher room and target per arrangement including repeated course names。
#[test]
fn hust_preserves_teacher_room_and_target_per_arrangement_including_repeated_names() {
    let html = format!(
        "<div class=main-page-block>{}{}</div>",
        hust_block(
            "计算机&amp;基础",
            "一班",
            &format!(
                "{}{}",
                detail("1-3周 星期一 1-2节", "张老师", "A101"),
                detail("6-8周 星期日 9-10节", "李老师", "B202")
            )
        ),
        hust_block(
            "计算机&amp;基础",
            "二班",
            &detail("5-5周 星期三 5-6节", "王老师", "C303")
        )
    );
    let mut expected = Vec::new();
    for w in 1..=3 {
        for n in 1..=2 {
            expected.push(format!("计算机&基础|张老师|A101|1|{n}|{w}|开课对象：一班"));
        }
    }
    for w in 6..=8 {
        for n in 9..=10 {
            expected.push(format!("计算机&基础|李老师|B202|7|{n}|{w}|开课对象：一班"));
        }
    }
    for n in 5..=6 {
        expected.push(format!("计算机&基础|王老师|C303|3|{n}|5|开课对象：二班"));
    }
    verify("hust", &html, &expected);
}

// 基线: HUST missing labels invalid weeks or incomplete detail cannot borrow preceding fields。
#[test]
fn hust_missing_labels_invalid_weeks_or_incomplete_detail_cannot_borrow_preceding_fields() {
    let html = format!(
        "<div class=main-page-block>{}</div>",
        hust_block(
            "课程",
            "一班",
            &format!(
                "{}{}<div><span class=text-box>时间:1-4周 星期一 1-2节</span></div>{}{}",
                detail("-1-4周 星期一 1-2节", "T", "A"),
                detail("4-1周 星期一 1-2节", "T", "A"),
                detail("1-4周 待定 1-2节", "T", "A"),
                detail("9-9周 星期五 3-3节", "U", "B")
            )
        )
    );
    verify(
        "hust",
        &html,
        &["课程|U|B|5|3|9|开课对象：一班".to_string()],
    );
}

fn aic_course(name: &str, teacher: &str, room: &str, weeks: Option<&str>) -> String {
    let week_span = weeks
        .map(|w| format!("<span class=weekDetail>{w}</span>"))
        .unwrap_or_default();
    format!(
        "<div class=courseInfo><span>{name}</span><span class=teacher>{teacher}</span><span class=place>{room}</span>{week_span}</div>"
    )
}

fn aic_table(content: &str) -> String {
    format!("<table id=\"table\"><tr><th>节次</th><th>一</th><th>二</th></tr>{content}</table>")
}

// 基线: AIC selects semester table and preserves empty rows and columns as single periods。
#[test]
fn aic_selects_semester_table_and_preserves_empty_rows_and_columns_as_single_periods() {
    let weekly = aic_table(&format!(
        "<tr><td>1</td><td>{}</td></tr>",
        aic_course("周表", "错", "错", Some("1周"))
    ));
    let semester = aic_table(&format!(
        "<tr><td>1</td><td>{}{}</td><td></td></tr><tr><td>2</td><td></td><td></td></tr><tr><td>3</td><td></td><td>{}</td></tr>",
        aic_course("课程甲", "张", "A", Some("第1-5(单周),第8-10(双周)")),
        aic_course("课程乙", "李", "B", Some("第12周")),
        aic_course("课程甲", "王", "C", Some("第6周"))
    ));
    let html = format!(
        "{weekly}<script>getSchedule.do()</script>{semester}<script>getScheduleNew.do()</script>"
    );
    let mut expected: Vec<String> = [1, 3, 5, 8, 10]
        .iter()
        .map(|w| format!("课程甲|张|A|1|1|{w}|"))
        .collect();
    expected.push("课程乙|李|B|1|1|12|".to_string());
    expected.push("课程甲|王|C|2|3|6|".to_string());
    verify("aic", &html, &expected);
}

// 基线: AIC weekly table or missing weekDetail cannot fabricate a semester。
// 基线 generateCourseList 抛 IllegalArgumentException("请选择学期课表后再导入"),
// registry 捕获进 exception 字段; selectBest.first 恒空为同义断言。
#[test]
fn aic_weekly_table_or_missing_week_detail_cannot_fabricate_a_semester() {
    let weekly = aic_table(&format!(
        "<tr><td>1</td><td>{}</td></tr>",
        aic_course("课程", "T", "A", None)
    ));
    for html in [
        weekly.clone(),
        format!("{weekly}<script>getScheduleNew.do()</script>"),
    ] {
        assert!(select_best(&html, Some("aic")).0.is_empty(), "{html}");
        let out = parser_for("aic", &html).unwrap();
        assert!(out.courses.is_empty());
        let exception = out.exception.unwrap_or_default();
        assert!(
            exception.starts_with("IllegalArgumentException"),
            "{exception}"
        );
        assert!(exception.contains("请选择学期课表后再导入"), "{exception}");
    }
}

fn aic_bounds_table(node: i32) -> String {
    let mut out = String::from("<table id=\"table\"><tr><td>节次</td><td>星期一</td></tr>");
    for index in 1..=node {
        out.push_str(&format!("<tr><td>{index}</td><td>"));
        if index == node {
            out.push_str("<div class=\"courseInfo\"><b>实验</b><span class=\"weekDetail\">第2-3周</span><span class=\"teacher\">张老师</span><span class=\"place\">实训楼</span></div>");
        }
        out.push_str("</td></tr>");
    }
    out.push_str("</table><script>getScheduleNew.do</script>");
    out
}

// 基线 JwAicNodeBoundsTest: semester grid preserves actual row thirty one after empty rows。
#[test]
fn aic_semester_grid_preserves_actual_row_thirty_one_after_empty_rows() {
    assert_eq!(
        vec![Course::new("实验", "实训楼", "张老师", 1, 31, 31, 2, 3)],
        sleepy_jw::parsers::aic::generate_result(&aic_bounds_table(31)).unwrap()
    );
}

// 基线 JwAicNodeBoundsTest: last bounded row is preserved and oversized row is rejected。
#[test]
fn aic_last_bounded_row_is_preserved_and_oversized_row_is_rejected() {
    assert_eq!(
        vec![Course::new("实验", "实训楼", "张老师", 1, 366, 366, 2, 3)],
        sleepy_jw::parsers::aic::generate_result(&aic_bounds_table(366)).unwrap()
    );
    assert!(
        sleepy_jw::parsers::aic::generate_result(&aic_bounds_table(367))
            .unwrap()
            .is_empty()
    );
}
