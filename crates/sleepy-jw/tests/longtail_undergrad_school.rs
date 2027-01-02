//! UndergradSchool 族(hniu/sustech/uic/cityu/stu/nfu)。基线
//! JwUndergradSchoolParser.kt(199 行, b356e2349)。
//! JwUndergradSchoolNodeBoundsTest 13 例 + JwUndergradRoundTwoBatchOneTest
//! 11 例逐字对位。帧遍历树腿尚未移植, 解析/注册/草稿三腿在 imported() 内断言。

use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::registry::{parser_for, select_best};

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
    let mut value = Course::new(name, room, teacher, day, sn, en, sw, ew);
    value.course_type = ty;
    value
}

fn noted(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
    ty: i32,
    note: &str,
) -> Course {
    let mut value = typed(name, room, teacher, day, sn, en, sw, ew, ty);
    value.note = note.into();
    value
}

fn credited(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
    ty: i32,
    credit: f32,
) -> Course {
    let mut value = typed(name, room, teacher, day, sn, en, sw, ew, ty);
    value.credit = credit;
    value
}

fn imported(ty: &str, source: &str) -> Vec<Course> {
    let out = parser_for(ty, source).unwrap();
    assert_eq!(
        out.courses,
        select_best(source, Some(ty)).0,
        "selectBest {ty}"
    );
    let snapshot = JwImportDraftSnapshot {
        school: sleepy_jw::catalog::School {
            sort_key: "T".into(),
            name: "协议回归".into(),
            ty: Some(ty.into()),
            ..Default::default()
        },
        courses: out.courses.clone(),
        ..Default::default()
    };
    assert_eq!(
        out.courses,
        JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot))
            .unwrap()
            .courses
    );
    out.courses
}

// ─── NodeBoundsTest helpers(:92-101) ─────────────────────

fn hniu(content: &str) -> String {
    format!("<table bordercolordark='#FFFFFF'><tbody><tr><td align='center'>时段</td><td valign='top'>{content}</td></tr></tbody></table>")
}

fn sustech(text: &str) -> String {
    format!("[{{\"KEY\":\"xq7_jc1\",\"SKSJ\":\"{text}\"}}]")
}

fn uic(rows: &str) -> String {
    format!(
        "<table class='tablestyle-2'><tbody><tr><td>1</td><td>x</td><td>离散数学</td><td>王老师</td></tr></tbody></table><table id='mytimetable'><tr><th>课表</th></tr>{rows}</table>"
    )
}

fn uic_row(name: &str, day: usize) -> String {
    format!(
        "<tr>{}<td>{name}<br>A</td></tr>",
        "<td></td>".repeat(day - 1)
    )
}

fn cityu(rows: &str) -> String {
    format!("<table class='ctt-matrix'><tr><th>课表</th></tr>{rows}</table>")
}

fn stu(rows: &str) -> String {
    format!("<table id='DataGrid1'>{rows}</table>")
}

fn stu_row(name: &str, sunday: &str, monday: &str) -> String {
    format!("<tr><td>1</td><td>[CS101]{name}</td><td>2.5</td><td>王老师</td><td>A</td><td>2-16</td><td>{sunday}</td><td>{monday}</td></tr>")
}

fn nfu(content: &str) -> String {
    format!(
        "<table><tr class='ui-widget-content'><td><span>离散数学</span>{}<span>{content}</span></td></tr></table>",
        "<span></span>".repeat(8)
    )
}

// ─── JwUndergradSchoolNodeBoundsTest ─────────────────────

#[test]
fn hniu_keeps_high_nodes_and_separate_week_ranges() {
    let source = hniu("离散数学<br>王老师 [1-4,6周][31-33节]<br>A");
    assert_eq!(
        vec![
            typed("离散数学", "A", "王老师", 1, 31, 33, 1, 4, 0),
            typed("离散数学", "A", "王老师", 1, 31, 33, 6, 6, 0),
        ],
        imported("hniu", &source)
    );
}

#[test]
fn hniu_resource_guard_preserves_independent_good_arrangements() {
    let source = hniu("边界课<br>王老师 [2周][366节]<br>A<br>坏课<br>李老师 [3周][367节]<br>B<br>正确<br>陈老师 [4周][1节]<br>C");
    assert_eq!(
        vec![
            typed("边界课", "A", "王老师", 1, 366, 366, 2, 2, 0),
            typed("正确", "C", "陈老师", 1, 1, 1, 4, 4, 0),
        ],
        imported("hniu", &source)
    );
}

#[test]
fn sustech_keeps_explicit_high_sections_instead_of_the_key_section() {
    let source = sustech("离散数学[王老师][教学班-01][1-8单周,10周][A][第30-31节]");
    assert_eq!(
        vec![
            noted("离散数学", "A", "王老师", 7, 30, 31, 1, 8, 1, "01"),
            noted("离散数学", "A", "王老师", 7, 30, 31, 10, 10, 0, "01"),
        ],
        imported("sustech", &source)
    );
}

#[test]
fn sustech_resource_guard_keeps_the_boundary_and_good_rows() {
    let items: Vec<String> = [
        "边界课[王老师][班-1][2周][A][第366节]",
        "坏课[李老师][班-2][3周][B][第367节]",
        "正确[陈老师][班-3][4周][C][第1节]",
    ]
    .iter()
    .map(|it| format!("{{\"KEY\":\"xq7_jc1\",\"SKSJ\":\"{it}\"}}"))
    .collect();
    let source = format!("[{}]", items.join(","));
    assert_eq!(
        vec![
            noted("边界课", "A", "王老师", 7, 366, 366, 2, 2, 0, "1"),
            noted("正确", "C", "陈老师", 7, 1, 1, 4, 4, 0, "3"),
        ],
        imported("sustech", &source)
    );
}

#[test]
fn uic_keeps_physical_rows_sunday_and_teacher_lookup() {
    let source = uic(&format!(
        "{}{}{}",
        "<tr></tr>".repeat(30),
        uic_row("离散数学", 7),
        uic_row("离散数学", 1)
    ));
    assert_eq!(
        vec![
            typed("离散数学", "A", "王老师", 7, 31, 31, 1, 20, 0),
            typed("离散数学", "A", "王老师", 1, 32, 32, 1, 20, 0),
        ],
        imported("uic", &source)
    );
}

#[test]
fn uic_resource_guard_keeps_the_last_supported_row() {
    let source = uic(&format!(
        "{}{}",
        "<tr></tr>".repeat(365),
        uic_row("离散数学", 2).repeat(2)
    ));
    assert_eq!(
        vec![typed("离散数学", "A", "王老师", 2, 366, 366, 1, 20, 0)],
        imported("uic", &source)
    );
}

#[test]
fn cityu_keeps_high_row_spans_and_the_next_weekday() {
    let source = cityu(&format!(
        "{}<tr><td rowspan='2'>代码<br>离散数学<br>A</td></tr><tr><td>代码<br>物理<br>B</td></tr>",
        "<tr></tr>".repeat(30)
    ));
    assert_eq!(
        vec![
            typed("离散数学", "A", "", 1, 31, 32, 1, 20, 0),
            typed("物理", "B", "", 2, 32, 32, 1, 20, 0),
        ],
        imported("cityu", &source)
    );
}

#[test]
fn cityu_resource_guard_keeps_the_last_supported_row() {
    let source = cityu(&format!(
        "{}<tr><td>代码<br>边界课<br>A</td></tr><tr><td>代码<br>过界课<br>B</td></tr>",
        "<tr></tr>".repeat(365)
    ));
    assert_eq!(
        vec![typed("边界课", "A", "", 1, 366, 366, 1, 20, 0)],
        imported("cityu", &source)
    );
}

#[test]
fn cityu_overflow_guard_keeps_the_spanned_column_occupied() {
    let source = cityu(&format!(
        "{}<tr><td rowspan='2147483647'>代码<br>坏课<br>X</td><td>代码<br>正确<br>C</td></tr><tr><td>代码<br>后续课<br>D</td></tr>",
        "<tr></tr>".repeat(30)
    ));
    assert_eq!(
        vec![
            typed("正确", "C", "", 2, 31, 31, 1, 20, 0),
            typed("后续课", "D", "", 2, 32, 32, 1, 20, 0),
        ],
        imported("cityu", &source)
    );
}

#[test]
fn stu_keeps_high_letter_runs_and_never_fills_unadvertised_gaps() {
    let source = stu(&(stu_row("离散数学", "UVWZ双", "") + &stu_row("物理", "", "U-Z单")));
    assert_eq!(
        vec![
            credited("离散数学", "A", "王老师", 7, 31, 33, 2, 16, 2, 2.5),
            credited("离散数学", "A", "王老师", 7, 36, 36, 2, 16, 2, 2.5),
            credited("物理", "A", "王老师", 1, 31, 36, 2, 16, 1, 2.5),
        ],
        imported("stu", &source)
    );
}

#[test]
fn stu_still_rejects_unknown_codes_and_reversed_ranges() {
    let mut rows = String::new();
    for code in ["Z-U", "UVa", "0", "U-?", "U单双"] {
        rows.push_str(&stu_row("坏课", code, ""));
    }
    rows.push_str(&stu_row("正确", "Z", ""));
    assert_eq!(
        vec![credited("正确", "A", "王老师", 7, 36, 36, 2, 16, 0, 2.5)],
        imported("stu", &stu(&rows))
    );
}

#[test]
fn nfu_keeps_high_sunday_nodes_and_optional_rooms() {
    let source = nfu("第1-8周 第31-32节 王老师 A 单周/第10周 第35节 李老师");
    assert_eq!(
        vec![
            typed("离散数学", "A", "王老师", 7, 31, 32, 1, 8, 1),
            typed("离散数学", "", "李老师", 7, 35, 35, 10, 10, 0),
        ],
        imported("nfu", &source)
    );
}

#[test]
fn nfu_resource_guard_keeps_good_arrangements_after_bad_ones() {
    let source = nfu("第2周 第367节 李老师 B/第3周 第366节 王老师 A/第4周 第1节 陈老师 C");
    assert_eq!(
        vec![
            typed("离散数学", "A", "王老师", 7, 366, 366, 3, 3, 0),
            typed("离散数学", "C", "陈老师", 7, 1, 1, 4, 4, 0),
        ],
        imported("nfu", &source)
    );
}

// ─── JwUndergradRoundTwoBatchOneTest ─────────────────────

#[test]
fn hniu_reads_its_own_table_and_discontinuous_weeks() {
    let source = "<table bordercolordark=\"#FFFFFF\"><tbody><tr><td align=\"center\">时间</td><td valign=\"top\">离散数学<br>王老师 [1-4,6周][3-4节]<br>理科楼201</td></tr></tbody></table>";
    assert_eq!(
        vec![
            typed("离散数学", "理科楼201", "王老师", 1, 3, 4, 1, 4, 0),
            typed("离散数学", "理科楼201", "王老师", 1, 3, 4, 6, 6, 0),
        ],
        imported("hniu", source)
    );
}

#[test]
fn sustech_uses_section_bracket_and_keeps_week_segments() {
    let source = "[{\"KCWZSM\":null,\"RWH\":null,\"FILEURL\":null,\"SKSJ\":\"离散数学[王老师][教学班-01][1-8单周,10周][理科楼201][第3-4节]\",\"XB\":null,\"SKSJ_EN\":null,\"KEY\":\"xq7_jc1\"},{\"KCWZSM\":null,\"RWH\":null,\"FILEURL\":null,\"SKSJ\":\"备注\",\"XB\":null,\"SKSJ_EN\":null,\"KEY\":\"bz\"}]";
    assert_eq!(
        vec![
            noted("离散数学", "理科楼201", "王老师", 7, 3, 4, 1, 8, 1, "01"),
            noted("离散数学", "理科楼201", "王老师", 7, 3, 4, 10, 10, 0, "01"),
        ],
        imported("sustech", source)
    );
}

#[test]
fn uic_keeps_adjacent_single_periods_and_teacher_lookup() {
    let source = "<table class=\"tablestyle-2\"><tbody><tr><td>1</td><td>x</td><td>离散数学</td><td>王老师</td></tr></tbody></table><table id=\"mytimetable\"><tr><th>星期一</th></tr><tr><td>离散数学<br>理科楼201</td></tr><tr><td>离散数学<br>理科楼201</td></tr></table>";
    assert_eq!(
        vec![
            typed("离散数学", "理科楼201", "王老师", 1, 1, 1, 1, 20, 0),
            typed("离散数学", "理科楼201", "王老师", 1, 2, 2, 1, 20, 0),
        ],
        imported("uic", source)
    );
}

#[test]
fn cityu_recovers_weekday_after_row_spans() {
    let source = "<table class=\"ctt-matrix\"><tr><th>课表</th></tr><tr><td class=\"ctt-matrix-td-time\">08:00</td><td rowspan=\"2\">代码<br>离散数学<br>理科楼201</td><td rowspan=\"2\">代码<br>英语<br>文科楼101</td><td></td></tr><tr><td class=\"ctt-matrix-td-time\">09:00</td><td>代码<br>物理<br>实验楼301</td></tr></table>";
    assert_eq!(
        vec![
            typed("离散数学", "理科楼201", "", 1, 1, 2, 1, 20, 0),
            typed("英语", "文科楼101", "", 2, 1, 2, 1, 20, 0),
            typed("物理", "实验楼301", "", 3, 2, 2, 1, 20, 0),
        ],
        imported("cityu", source)
    );
}

#[test]
fn stu_decodes_sunday_letters_credit_and_parity() {
    let source = "<table id=\"DataGrid1\"><tr class=\"DGHeaderStyle\"><td>表头</td></tr><tr><td>1</td><td>[CS101]离散数学</td><td>2.5</td><td>王老师</td><td>理科楼201</td><td>2-16</td><td>AB双</td><td></td><td></td><td></td><td></td><td></td><td></td></tr><tr class=\"DGFooterStyle\"><td>页脚</td></tr></table>";
    assert_eq!(
        vec![credited(
            "离散数学",
            "理科楼201",
            "王老师",
            7,
            11,
            12,
            2,
            16,
            2,
            2.5
        )],
        imported("stu", source)
    );
}

#[test]
fn nfu_keeps_multiple_sunday_occurrences_and_optional_room() {
    let source = "<table><tr class=\"ui-widget-content\"><td><span>离散数学</span><span></span><span></span><span></span><span></span><span></span><span></span><span></span><span></span><span>第1-8周 第3-4节 王老师 理科楼201 单周/第10周 第5节 王老师</span></td></tr></table>";
    assert_eq!(
        vec![
            typed("离散数学", "理科楼201", "王老师", 7, 3, 4, 1, 8, 1),
            typed("离散数学", "", "王老师", 7, 5, 5, 10, 10, 0),
        ],
        imported("nfu", source)
    );
}

#[test]
fn cityu_restores_columns_after_empty_and_expired_row_spans() {
    let source = "<table class=\"ctt-matrix\"><tr><th>课表</th></tr><tr><td class=\"ctt-matrix-td-time\">08:00</td><td rowspan=\"2\">代码<br>离散数学<br>A</td><td></td></tr><tr><td class=\"ctt-matrix-td-time\">09:00</td><td></td></tr><tr><td class=\"ctt-matrix-td-time\">10:00</td><td rowspan=\"2\">代码<br>英语<br>B</td><td></td></tr><tr><td class=\"ctt-matrix-td-time\">11:00</td><td>代码<br>物理<br>C</td></tr></table>";
    assert_eq!(
        vec![
            typed("离散数学", "A", "", 1, 1, 2, 1, 20, 0),
            typed("英语", "B", "", 1, 3, 4, 1, 20, 0),
            typed("物理", "C", "", 2, 4, 4, 1, 20, 0),
        ],
        imported("cityu", source)
    );
}

#[test]
fn stu_does_not_create_unadvertised_periods_or_invalid_credit() {
    for credit in ["NaN", "Infinity", "-2.5"] {
        let source = format!(
            "<table id=\"DataGrid1\"><tr><td>1</td><td>[CS101]离散数学</td><td>{credit}</td><td>王老师</td><td>A</td><td>1-8</td><td>135</td></tr></table>"
        );
        assert_eq!(
            vec![
                typed("离散数学", "A", "王老师", 7, 1, 1, 1, 8, 0),
                typed("离散数学", "A", "王老师", 7, 3, 3, 1, 8, 0),
                typed("离散数学", "A", "王老师", 7, 5, 5, 1, 8, 0),
            ],
            imported("stu", &source),
            "{credit}"
        );
    }
}

#[test]
fn sustech_rejects_invalid_days_sections_and_weeks() {
    let arrangements = [
        ("xq0_jc1", "课名[老师][班-1][1-8周][A][第1-2节]"),
        ("xq8_jc1", "课名[老师][班-1][1-8周][A][第1-2节]"),
        ("xq1_jc1", "课名[老师][班-1][1-8周][A][第0-2节]"),
        ("xq1_jc1", "课名[老师][班-1][1-8周][A][第366-367节]"),
        ("xq1_jc1", "课名[老师][班-1][0-8周][A][第1-2节]"),
        ("xq1_jc1", "课名[老师][班-1][1-367周][A][第1-2节]"),
        ("xq1_jc1", "课名[老师][班-1][8-1周][A][第1-2节]"),
    ];
    for (key, text) in arrangements {
        let source = format!("[{{\"KEY\":\"{key}\",\"SKSJ\":\"{text}\"}}]");
        assert_eq!(
            Vec::<Course>::new(),
            imported("sustech", &source),
            "{key} {text}"
        );
    }
}

#[test]
fn sustech_high_sections_survive_declared_selection_import_and_draft() {
    let source =
        "[{\"KEY\":\"xq7_jc1\",\"SKSJ\":\"离散数学[王老师][教学班-01][2-8双周][A][第30-31节]\"}]";
    assert_eq!(
        vec![noted("离散数学", "A", "王老师", 7, 30, 31, 2, 8, 2, "01")],
        imported("sustech", source)
    );
}
// ─── jw-5 修复轮 1 P1-2: JwHniuparser confidence/features 覆写 ──
// 基线 JwHniuParser.kt:13-19: source.lowercase 含 bordercolordark="#ffffff"
// 时 confidence=100, matchedFeatures=["bordercolordark=#FFFFFF"], 否则 0/空。
// generate 委托 JwUndergradSchoolParser(source, "hniu") 不变。

#[test]
fn hniu_confidence_and_features_override_follows_bordercolordark_anchor() {
    let anchored = "<table bordercolordark=\"#FFFFFF\"><tbody><tr><td align=\"center\">时间</td><td valign=\"top\">离散数学<br>王老师 [1-4,6周][3-4节]<br>理科楼201</td></tr></tbody></table>";
    let out = parser_for("hniu", anchored).unwrap();
    assert_eq!(100, out.confidence, "锚命中必须 100 而非基类 0");
    assert_eq!(
        vec!["bordercolordark=#FFFFFF".to_string()],
        out.matched_features
    );
    assert!(!out.courses.is_empty(), "generate 委托不变仍产课");
    // 大小写不敏感: lowercase 比较。
    let lower = anchored.replace("#FFFFFF", "#ffffff");
    assert_eq!(100, parser_for("hniu", &lower).unwrap().confidence);
    // 无锚 → 0 与空; 同族其余键不受 hniu 覆写影响。
    let plain = "<table><tbody><tr><td>plain</td></tr></tbody></table>";
    let out_plain = parser_for("hniu", plain).unwrap();
    assert_eq!(0, out_plain.confidence);
    assert!(out_plain.matched_features.is_empty());
    let sustech = parser_for("sustech", anchored).unwrap();
    assert_eq!(0, sustech.confidence, "覆写只属于 hniu 键");
    assert!(sustech.matched_features.is_empty());
}

#[test]
fn hniu_hundred_confidence_wins_select_best_competition() {
    let anchored = "<table bordercolordark=\"#FFFFFF\"><tbody><tr><td align=\"center\">时间</td><td valign=\"top\">离散数学<br>王老师 [1-4,6周][3-4节]<br>理科楼201</td></tr></tbody></table>";
    // 无声明竞争面: hniu 100 分强证据必须赢过其余候选(基类族 0 分)。
    let (best, attempts) = select_best(anchored, None);
    let hniu_attempt = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("hniu"))
        .unwrap();
    assert_eq!(100, hniu_attempt.confidence);
    assert_eq!(
        vec!["bordercolordark=#FFFFFF".to_string()],
        hniu_attempt.matched_features
    );
    assert_eq!(
        parser_for("hniu", anchored).unwrap().courses,
        best,
        "100 分应胜出竞争"
    );
    // 声明 hniu 时结果一致。
    assert_eq!(best, select_best(anchored, Some("hniu")).0);
}
