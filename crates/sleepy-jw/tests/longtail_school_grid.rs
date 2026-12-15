//! SchoolGrid 族(gxic/gxnu/jxnu/nnutc)。基线 JwSchoolGridParser.kt(b356e2349)。
//! UndergradRoundThreeSchoolGridTest 8 例 + UndergradRoundThreeNodeRangeTest
//! 的 gxnu 31-32 节 1 例逐字对位。帧遍历树腿(FrameTraversalTree)尚未移植,
//! 解析/注册/草稿三腿在 imported() 内断言。

use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::registry::{parser_for, select_best};

fn timed(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
    ty: i32,
    start: &str,
    end: &str,
) -> Course {
    let mut value = Course::new(name, room, teacher, day, sn, en, sw, ew);
    value.course_type = ty;
    value.start_time = start.into();
    value.end_time = end.into();
    value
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
    let mut value = Course::new(name, room, teacher, day, sn, en, sw, ew);
    value.course_type = ty;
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

// 周次实义走 title 文本注入(上课周次行), 不设独立 weeks 形参。
fn gxic_table(first_day: &str, second_day: &str, node: &str, title: &str, name: &str) -> String {
    format!(
        "<table width='98%'><tr><th>节次</th><th>{first_day}</th><th>{second_day}</th></tr><tr><td>{node}</td><td><a title='{title}'>{name}<br>备注</a></td>{}</tr></table>",
        "<td></td>".repeat(6)
    )
}

fn gxnu_table(timing: &str, credit: &str) -> String {
    let cells = [
        ("rkjs", "王老师"),
        ("sksjdd", timing),
        ("xf", credit),
        ("kcmc", "数学"),
    ]
    .iter()
    .map(|(key, value)| format!("<td aria-describedby='xkjbgzszGridIdGrid_{key}'>{value}</td>"))
    .collect::<String>();
    format!("<table id='xkjbgzszGridIdGrid'><tbody><tr>{cells}</tr></tbody></table>")
}

fn nnutc_table(fields: &[(&str, &str)]) -> String {
    let body = fields
        .iter()
        .map(|(icon, value)| format!("<svg data-icon=\"{icon}\"></svg><label>{value}</label>"))
        .collect::<String>();
    format!(
        "<table><tbody><tr><td>标签</td><td><div class='course'>{body}</div></td>{}</tr></tbody></table>",
        "<td></td>".repeat(6)
    )
}

// ─── UndergradRoundThreeSchoolGridTest ───────────────────

#[test]
fn gxic_maps_sunday_first_preserves_local_parity_and_school_clock() {
    let source = gxic_table(
        "星期天",
        "星期一",
        "第0910节",
        "授课教师：王老师\n开课地点：A\n上课周次：1-5(单),8\n",
        "离散数学",
    );
    assert_eq!(
        vec![
            timed(
                "离散数学",
                "A",
                "王老师",
                7,
                9,
                10,
                1,
                5,
                1,
                "19:40",
                "21:10"
            ),
            timed(
                "离散数学",
                "A",
                "王老师",
                7,
                9,
                10,
                8,
                8,
                0,
                "19:40",
                "21:10"
            ),
        ],
        imported("gxic", &source)
    );
}

#[test]
fn gxic_maps_monday_first_and_rejects_unknown_rows_and_weeks() {
    let plain = "授课教师：王老师\n开课地点：A\n上课周次：2-8(双)\n";
    assert_eq!(
        vec![timed(
            "物理",
            "A",
            "王老师",
            1,
            3,
            4,
            2,
            8,
            2,
            "10:30",
            "12:00"
        )],
        imported(
            "gxic",
            &gxic_table("星期一", "星期天", "第0304节", plain, "物理")
        )
    );
    for (node, week) in [
        ("第1112节", "1-8"),
        ("第0102节", "8-1"),
        ("第0102节", "0-8"),
        ("第0102节", "1-367"),
    ] {
        let title = format!("授课教师：王老师\n开课地点：A\n上课周次：{week}\n");
        assert_eq!(
            Vec::<Course>::new(),
            imported(
                "gxic",
                &gxic_table("星期一", "星期天", node, &title, "数学")
            ),
            "{node} {week}"
        );
    }
}

#[test]
fn gxnu_uses_aria_fields_and_independent_semicolon_arrangements() {
    let source = gxnu_table(
        "第1-5(单),8周 星期日 3,5节【A】;第2-8(双)周 星期二 9-10节【B】",
        "2.5",
    );
    assert_eq!(
        vec![
            credited("数学", "A", "王老师", 7, 3, 3, 1, 5, 1, 2.5),
            credited("数学", "A", "王老师", 7, 3, 3, 8, 8, 0, 2.5),
            credited("数学", "A", "王老师", 7, 5, 5, 1, 5, 1, 2.5),
            credited("数学", "A", "王老师", 7, 5, 5, 8, 8, 0, 2.5),
            credited("数学", "B", "王老师", 2, 9, 10, 2, 8, 2, 2.5),
        ],
        imported("gxnu", &source)
    );
}

#[test]
fn gxnu_rejects_malformed_timing_and_normalizes_invalid_credit() {
    for credit in ["NaN", "Infinity", "-2"] {
        assert_eq!(
            vec![typed("数学", "A", "王老师", 1, 1, 2, 1, 8, 0)],
            imported("gxnu", &gxnu_table("第1-8周 星期一 1-2节【A】", credit)),
            "{credit}"
        );
    }
    for timing in [
        "第8-1周 星期一 1-2节【A】",
        "第1-8周 星期八 1-2节【A】",
        "第1-8周 星期一 0节【A】",
        "第1-8周 星期一 1-2节",
        "第1-8周 星期一 未知节【A】",
    ] {
        assert_eq!(
            Vec::<Course>::new(),
            imported("gxnu", &gxnu_table(timing, "2")),
            "{timing}"
        );
    }
}

#[test]
fn jxnu_keeps_mapped_period_rows_and_teacher_fallback() {
    let rows: String = (0..9)
        .map(|row| match row {
            0 => "<tr><th>表头</th></tr>".to_string(),
            1 => "<tr><td bgcolor='#00ccff'>上午</td><td bgcolor='#cccccc'>1-2节</td><td><div>数学<br>(A)</div></td><td><div>英语<br>(B)</div></td></tr>".to_string(),
            5 => "<tr bgcolor='#00ccff'><td><div>午休</div></td></tr>".to_string(),
            8 => "<tr><td bgcolor='#cccccc'>10节</td><td><div>数学<br>(C)</div></td></tr>".to_string(),
            _ => "<tr></tr>".to_string(),
        })
        .collect();
    let source = format!(
        "<table id='_ctl1_dgStudentLesson'><tr><td>序号</td><td>数学</td><td></td><td></td><td>王老师</td></tr><tr><td></td><td>英语</td><td></td><td>李老师</td><td>忽略</td></tr></table><table id='_ctl1_NewKcb'>{rows}</table>"
    );
    assert_eq!(
        vec![
            typed("数学", "A", "王老师", 1, 1, 2, 1, 20, 0),
            typed("英语", "B", "李老师", 2, 1, 2, 1, 20, 0),
            typed("数学", "C", "王老师", 1, 10, 10, 1, 20, 0),
        ],
        imported("jxnu", &source)
    );
}

#[test]
fn jxnu_does_not_invent_teacher_or_course_from_empty_and_rest_cells() {
    let source = "<table id='_ctl1_NewKcb'><tr></tr><tr><td bgcolor='#cccccc'>标签</td><td><div>物理</div></td><td><div><br></div></td></tr></table>";
    assert_eq!(
        vec![typed("物理", "", "", 1, 1, 2, 1, 20, 0)],
        imported("jxnu", source)
    );
    assert_eq!(
        Vec::<Course>::new(),
        imported(
            "jxnu",
            "<table id='_ctl1_NewKcb'><tr><td>表头</td></tr></table>"
        )
    );
}

#[test]
fn nnutc_keeps_teacher_after_room_and_sparse_periods() {
    let fields = [
        ("calculator", "数学"),
        ("environment", "A[1-5,8单]"),
        ("user", "王老师"),
        ("clock", "第3,5节"),
    ];
    assert_eq!(
        vec![
            typed("数学", "A", "王老师", 1, 3, 3, 1, 5, 1),
            typed("数学", "A", "王老师", 1, 5, 5, 1, 5, 1),
        ],
        imported("nnutc", &nnutc_table(&fields))
    );
}

#[test]
fn nnutc_resets_teacher_at_next_course_and_rejects_mismatched_icons() {
    let fields = [
        ("calculator", "数学"),
        ("user", "王老师"),
        ("environment", "A[1-8]"),
        ("calculator", "英语"),
        ("environment", "B[2-6双]"),
        ("clock", "第9-10节"),
    ];
    let base = nnutc_table(&fields);
    assert_eq!(
        vec![
            typed("数学", "A", "王老师", 1, 9, 10, 1, 8, 0),
            typed("英语", "B", "", 1, 9, 10, 2, 6, 2),
        ],
        imported("nnutc", &base)
    );
    let no_teacher = base.replace("data-icon=\"user\"", "data-other=\"user\"");
    assert_eq!(
        vec![
            typed("数学", "A", "", 1, 9, 10, 1, 8, 0),
            typed("英语", "B", "", 1, 9, 10, 2, 6, 2),
        ],
        imported("nnutc", &no_teacher)
    );
    assert_eq!(
        Vec::<Course>::new(),
        imported("nnutc", &base.replace("第9-10节", "第0节"))
    );
    assert_eq!(
        vec![typed("英语", "B", "", 1, 9, 10, 2, 6, 2)],
        imported("nnutc", &base.replace("A[1-8]", "A[8-1]"))
    );
    assert_eq!(
        Vec::<Course>::new(),
        imported(
            "nnutc",
            &base.replacen("<svg data-icon=\"calculator\"></svg>", "", 1)
        )
    );
}

// ─── UndergradRoundThreeNodeRangeTest: gxnu 31-32 ────────

#[test]
fn grid_preserves_explicit_sections_thirty_one_and_thirty_two() {
    let source = "<table id='xkjbgzszGridIdGrid'><tbody><tr><td aria-describedby='xkjbgzszGridIdGrid_kcmc'>物理</td><td aria-describedby='xkjbgzszGridIdGrid_rkjs'>王老师</td><td aria-describedby='xkjbgzszGridIdGrid_xf'>2</td><td aria-describedby='xkjbgzszGridIdGrid_sksjdd'>第1-2周 星期一 31-32节【A】</td></tr></tbody></table>";
    assert_eq!(
        vec![credited("物理", "A", "王老师", 1, 31, 32, 1, 2, 0, 2.0)],
        imported("gxnu", source)
    );
}
