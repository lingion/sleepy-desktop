//! SchoolTable 族(hbut/hnjm/lz/nau/nju/cqupt)。基线 JwSchoolTableParser.kt
//! (b356e2349)。UndergradRoundThreeSchoolTableTest 12 例逐字对位。
//! 帧遍历树腿尚未移植, 解析/注册/草稿三腿在 imported() 内断言。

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
    let mut value = typed(name, room, teacher, day, sn, en, sw, ew, ty);
    value.start_time = start.into();
    value.end_time = end.into();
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

fn nau_table(timing: &str) -> String {
    format!(
        "<table id='content'><tr><th>任课教师</th><th>空</th><th>上课时间及地点</th><th>学分</th><th>空</th><th>课程名称</th><th>空</th><th>空</th></tr><tr><td>王老师</td><td></td><td>{timing}</td><td>2</td><td></td><td>数学</td><td></td><td></td></tr></table>"
    )
}

fn nju_card(name: &str, timing: &str, room: &str) -> String {
    format!(
        "<div class='mtt_arrange_item'><span class='mtt_item_kcmc'>{name}</span><span class='mtt_item_jxbmc'>教学班001</span><span class='mtt_item_room'>{room}</span><span class='mtt_item_sksj'>{timing}</span></div>"
    )
}

fn cqupt_table(mask: &str, duration: &str, teacher: &str) -> String {
    format!(
        "<table id='stuPanel'><tr style='text-align:center'><td>时段</td></tr><tr style='text-align:center'><td>节次</td><td><div zc='{mask}'><span>001-数学</span><br><span>地点：A</span><br><span>{teacher}</span><br><span>{duration}</span></div></td>{}</tr></table>",
        "<td></td>".repeat(6)
    )
}

// ─── UndergradRoundThreeSchoolTableTest ──────────────────

#[test]
fn hbut_preserves_double_break_courses_and_local_week_parity() {
    let source = format!(
        "<div class='table-Schedule'><table><tr><th>表头</th></tr><tr><td>数学<br>王老师<br>第1-5单周 A<br><br>英语<br>第2-8双周 B</td>{}</tr></table></div>",
        "<td></td>".repeat(6)
    );
    assert_eq!(
        vec![
            typed("数学", "A", "王老师", 1, 1, 2, 1, 5, 1),
            typed("英语", "B", "", 1, 1, 2, 2, 8, 2),
        ],
        imported("hbut", &source)
    );
}

#[test]
fn hbut_reads_week_schedule_day_range_and_exact_node_range() {
    let source = "<table id='weekSchedule'><tr><td>物理,说明</td><td>第2~8双周</td><td>星期六~星期日</td><td>第3~5节</td><td>地点:C</td></tr></table>";
    assert_eq!(
        vec![
            typed("物理", "C", "", 6, 3, 5, 2, 8, 2),
            typed("物理", "C", "", 7, 3, 5, 2, 8, 2),
        ],
        imported("hbut", source)
    );
    assert_eq!(
        Vec::<Course>::new(),
        imported("hbut", &source.replace("星期六~星期日", "星期日~星期一"))
    );
}

#[test]
fn hbut_keeps_every_sparse_week_and_node_instead_of_cutting_at_a_comma() {
    let source = "<table id='weekSchedule'><tr><td>物理,实验,说明</td><td>第1,3,7~9双周</td><td>星期日</td><td>第3,5~6节</td><td>地点:C</td></tr></table>";
    assert_eq!(
        vec![
            typed("物理,实验", "C", "", 7, 3, 3, 7, 9, 2),
            typed("物理,实验", "C", "", 7, 5, 6, 7, 9, 2),
        ],
        imported("hbut", source)
    );
    let mixed = source.replace("第1,3,7~9双周", "第1,3,7~9周");
    assert_eq!(
        vec![
            typed("物理,实验", "C", "", 7, 3, 3, 1, 1, 0),
            typed("物理,实验", "C", "", 7, 3, 3, 3, 3, 0),
            typed("物理,实验", "C", "", 7, 3, 3, 7, 9, 0),
            typed("物理,实验", "C", "", 7, 5, 6, 1, 1, 0),
            typed("物理,实验", "C", "", 7, 5, 6, 3, 3, 0),
            typed("物理,实验", "C", "", 7, 5, 6, 7, 9, 0),
        ],
        imported("hbut", &mixed)
    );
    for bad in [
        source.replace("第1,3,7~9双周", "第1,3周,未知"),
        source.replace("星期日", "星期日,未知"),
        source.replace("第3,5~6节", "第3,5节,未知"),
    ] {
        assert_eq!(Vec::<Course>::new(), imported("hbut", &bad), "{bad}");
    }
}

#[test]
fn hnjm_uses_day_titles_and_complete_school_clock() {
    let source = "<div class='Sub-kcbt'>上午</div><br><div class='Sub-kcbt'>星期日</div><table><tr><td>9-10节</td><td>英语 2-8周 （图301）】</td><td>王老师</td></tr><tr><td>3-4节</td><td>物理 1-5周 【说明；A101】</td><td>李老师</td></tr></table>";
    assert_eq!(
        vec![
            timed(
                "英语",
                "图301",
                "王老师",
                7,
                9,
                10,
                2,
                8,
                0,
                "19:00",
                "20:40"
            ),
            timed("物理", "A101", "李老师", 7, 3, 4, 1, 5, 0, "10:15", "11:55"),
        ],
        imported("hnjm", source)
    );
    assert_eq!(
        vec![typed("英语", "图301", "王老师", 7, 11, 12, 2, 8, 0)],
        imported(
            "hnjm",
            &source
                .replace("9-10节", "11-12节")
                .replace("1-5周", "8-1周")
        )
    );
}

#[test]
fn lz_reads_both_cell_forms_and_does_not_apply_parity_to_previous_course() {
    let source = "<table id='TableLCRoomOccupy'><tbody><tr><td class='PuTongCell' id='jieci3day1'><div>数学<br>王老师<br>教室:A(教室人数50)<br>备注<br>周次:1-5周[单],8周</div></td><td class='PuTongCell'>英语<br>李老师<br>B<br>2-8周,双周[9-10节]</td></tr></tbody></table>";
    assert_eq!(
        vec![
            typed("数学", "A", "王老师", 1, 3, 3, 1, 5, 1),
            typed("数学", "A", "王老师", 1, 3, 3, 8, 8, 0),
            typed("英语", "B", "李老师", 2, 9, 10, 2, 8, 2),
        ],
        imported("lz", source)
    );
    assert_eq!(
        Vec::<Course>::new(),
        imported(
            "lz",
            "<table id='TableLCRoomOccupy'><tr><td class='PuTongCell'>单周</td></tr></table>"
        )
    );
}

#[test]
fn nau_reads_dynamic_headers_and_multiple_places() {
    let source = nau_table("上课地点：A 上课时间：第1-5周之单周 星期 1 第 3-4节上课地点：B 上课时间：第2-8周之双周 星期 7 第 9-10节");
    assert_eq!(
        vec![
            credited("数学", "A", "王老师", 1, 3, 4, 1, 5, 1, 2.0),
            credited("数学", "B", "王老师", 7, 9, 10, 2, 8, 2, 2.0),
        ],
        imported("nau", &source)
    );
    assert_eq!(
        Vec::<Course>::new(),
        imported("nau", &source.replace("任课教师", "未识别"))
    );
    assert_eq!(
        Vec::<Course>::new(),
        imported(
            "nau",
            &nau_table("上课地点：A 上课时间：第1-8周 星期 8 第 3-4节")
        )
    );
}

#[test]
fn nju_uses_every_card_and_both_period_endpoint_clocks() {
    let source = format!(
        "<div id='kcb_container'><table class='wut_table'><tbody><tr><th>表头</th></tr><tr><td class='mtt_bgcolor_grey' data-unit='3'>第3节(09:40~10:25)</td><td data-role='item'>{}{}</td></tr><tr><td class='mtt_bgcolor_grey' data-unit='4'>第4节(10:35~11:20)</td></tr></tbody></table></div>",
        nju_card("CODE 数学 1班", "周日 3-4节 1-5单周,8周", "A"),
        nju_card("CODE 英语 2班", "周二 3节 2周", "B")
    );
    assert_eq!(
        vec![
            timed("数学", "A", "教学班001", 7, 3, 4, 1, 5, 1, "09:40", "11:20"),
            timed("数学", "A", "教学班001", 7, 3, 4, 8, 8, 0, "09:40", "11:20"),
            timed("英语", "B", "教学班001", 2, 3, 3, 2, 2, 0, "09:40", "10:25"),
        ],
        imported("nju", &source)
    );
}

#[test]
fn nju_does_not_default_missing_weeks_or_create_half_clock_pairs() {
    let source = format!(
        "<div id='kcb_container'><table class='wut_table'><tbody><tr><th>表头</th></tr><tr><td class='mtt_bgcolor_grey' data-unit='3'>第3节(09:40~10:25)</td><td data-role='item'>{}</td></tr></tbody></table></div>",
        nju_card("CODE 物理", "周一 3-4节 2-8双周", "A")
    );
    assert_eq!(
        vec![typed("物理", "A", "教学班001", 1, 3, 4, 2, 8, 2)],
        imported("nju", &source)
    );
    for bad in [
        "周一 3-4节",
        "周八 3-4节 1-8周",
        "周一 4-3节 1-8周",
        "周一 3-4节 8-1周",
    ] {
        assert_eq!(
            Vec::<Course>::new(),
            imported("nju", &source.replace("周一 3-4节 2-8双周", bad)),
            "{bad}"
        );
    }
}

#[test]
fn nju_preserves_sparse_weeks_and_nodes_and_rejects_unexplained_timing_text() {
    let source = format!(
        "<div id='kcb_container'><table class='wut_table'><tbody><tr><th>表头</th></tr><tr><td class='mtt_bgcolor_grey' data-unit='3'>第3节</td><td data-role='item'>{}</td></tr></tbody></table></div>",
        nju_card("CODE 物理", "周一 3,5节 1,3,7周", "A")
    );
    assert_eq!(
        vec![
            typed("物理", "A", "教学班001", 1, 3, 3, 1, 1, 0),
            typed("物理", "A", "教学班001", 1, 3, 3, 3, 3, 0),
            typed("物理", "A", "教学班001", 1, 3, 3, 7, 7, 0),
            typed("物理", "A", "教学班001", 1, 5, 5, 1, 1, 0),
            typed("物理", "A", "教学班001", 1, 5, 5, 3, 3, 0),
            typed("物理", "A", "教学班001", 1, 5, 5, 7, 7, 0),
        ],
        imported("nju", &source)
    );
    assert_eq!(
        Vec::<Course>::new(),
        imported("nju", &source.replace("1,3,7周", "1,3,7周 未知"))
    );
}

#[test]
fn nju_keeps_ambiguous_course_digits_and_provided_teacher_text() {
    for (label, expected_name) in [
        ("数学分析21班", "数学分析21班"),
        ("数学分析2 1班", "数学分析2"),
        ("数学分析2（1班）", "数学分析2"),
    ] {
        let source = format!(
            "<div id='kcb_container'><table class='wut_table'><tbody><tr><th>表头</th></tr><tr><td class='mtt_bgcolor_grey' data-unit='3'>第3节</td><td data-role='item'>{}</td></tr></tbody></table></div>",
            nju_card(&format!("CODE {label}"), "周一 3-4节 1-2周", "A").replace("教学班001", "王老师")
        );
        assert_eq!(
            vec![typed(expected_name, "A", "王老师", 1, 3, 4, 1, 2, 0)],
            imported("nju", &source),
            "{label}"
        );
    }
}

#[test]
fn cqupt_uses_week_mask_sparse_weeks_and_consecutive_duration() {
    let source = cqupt_table("1010001", "3节连上", "王老师 2.5学分");
    assert_eq!(
        vec![
            credited("数学", "A", "王老师", 1, 3, 5, 1, 1, 0, 2.5),
            credited("数学", "A", "王老师", 1, 3, 5, 3, 3, 0, 2.5),
            credited("数学", "A", "王老师", 1, 3, 5, 7, 7, 0, 2.5),
        ],
        imported("cqupt", &source)
    );
    assert_eq!(
        vec![credited("数学", "A", "王老师", 1, 3, 4, 1, 8, 0, 2.5)],
        imported("cqupt", &cqupt_table("11111111", "", "王老师 2.5学分"))
    );
}

#[test]
fn table_layouts_preserve_source_sections_beyond_thirty() {
    let hbut = "<table id='weekSchedule'><tr><td>物理,说明</td><td>第1~2周</td><td>星期一</td><td>第31~32节</td><td>地点:A</td></tr></table>";
    assert_eq!(
        vec![typed("物理", "A", "", 1, 31, 32, 1, 2, 0)],
        imported("hbut", hbut)
    );
    let lz = "<table id='TableLCRoomOccupy'><tr><td class='PuTongCell'>物理<br>王老师<br>A<br>1-2周[31-32节]</td></tr></table>";
    assert_eq!(
        vec![typed("物理", "A", "王老师", 1, 31, 32, 1, 2, 0)],
        imported("lz", lz)
    );
    assert_eq!(
        vec![credited("数学", "A", "王老师", 1, 31, 32, 1, 2, 0, 2.0)],
        imported(
            "nau",
            &nau_table("上课地点：A 上课时间：第1-2周 星期 1 第 31-32节")
        )
    );
    let nju = format!(
        "<div id='kcb_container'><table class='wut_table'><tbody><tr><th>表头</th></tr><tr><td class='mtt_bgcolor_grey' data-unit='31'>第31节</td><td data-role='item'>{}</td></tr></tbody></table></div>",
        nju_card("CODE 物理", "周一 31-32节 1-2周", "A")
    );
    assert_eq!(
        vec![typed("物理", "A", "教学班001", 1, 31, 32, 1, 2, 0)],
        imported("nju", &nju)
    );
    assert_eq!(
        vec![credited("数学", "A", "王老师", 1, 3, 33, 1, 2, 0, 2.0)],
        imported("cqupt", &cqupt_table("11", "31节连上", "王老师 2学分"))
    );
    assert_eq!(
        Vec::<Course>::new(),
        imported(
            "cqupt",
            &cqupt_table("11", "2147483647节连上", "王老师 2学分")
        )
    );
}

#[test]
fn table_layouts_reject_malformed_masks_bounds_and_short_rows() {
    for source in [
        cqupt_table("10x1", "", "王老师 2学分"),
        cqupt_table("0000", "", "王老师 2学分"),
        cqupt_table(&"1".repeat(367), "", "王老师 2学分"),
        cqupt_table("11", "0节连上", "王老师 2学分"),
    ] {
        assert_eq!(Vec::<Course>::new(), imported("cqupt", &source), "{source}");
    }
    for ty in ["hbut", "hnjm", "lz", "nau", "nju", "cqupt"] {
        assert_eq!(
            Vec::<Course>::new(),
            imported(ty, "<table><tr><td>未知</td></tr></table>"),
            "{ty}"
        );
    }
}
