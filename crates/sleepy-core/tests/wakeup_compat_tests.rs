//! JwWakeUpCompatParserTest.kt(b356e2349, 353 行)逐条对位 — WakeUp 兼容解析链。
//! 源: data/jw/JwWakeUpCompatParsers.kt + JwXbellsoftParser.kt + JwClassicEamsParser.kt。
//! registry 测试的两处改法(基线接口在 sleepy-jw, 本批落 core):
//!   1. JwParserRegistry.selectBest(xju) → 直接 JwXjuParser 语义(parse_xju + sundayFirst 翻转);
//!   2. JwParserRegistry.parserFor(TYPE_JZ) → jz 声明入口 = 父类 WakeUpCompat.parse(JZ markers)。
//!      夹具: tests/fixtures/android/jw/wakeup/jz_super/jz_njw2017_sample.html(原树拷贝)。

use sleepy_core::wakeup::compat::{
    bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND,
    chaoxing::generate as chaoxing_generate,
    cumtb::generate as cumtb_generate,
    jz::{
        failure_message as jz_native_failure_message, generate as jz_generate,
        parse_jz_native_chain_with_errors,
    },
    kingo::{
        failure_message as kingo_failure_message, generate as kingo_generate,
        generate_with_errors as kingo_generate_with_errors, parse_kingo_super_html,
    },
    parse as compat_parse,
    shuwei::generate as shuwei_generate,
    south_soft::generate as south_soft_generate,
    suda::generate as suda_generate,
    xju::generate as xju_generate,
    JwCourse,
};

const JZ_SAMPLE: &str = include_str!("fixtures/android/jw/wakeup/jz_super/jz_njw2017_sample.html");

/// 测试夹具工厂: 9 参形态对应 JwCourse(name, room, teacher, day, startNode, endNode, from, to[, type])。
fn jc(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    from: i32,
    to: i32,
) -> JwCourse {
    JwCourse::new(name, room, teacher, day, sn, en, from, to)
}

#[test]
fn legacy_chaoxing_uses_kckb_data_schema() {
    let source = r#"{"data":{"kckbData":[{"kcmc":"<b>高等数学</b>","xq":"2","djc":3,"tmc":"张老师","croommc":"教一-101","zc":"1-16,18","zctype":"0"}]}}"#;
    let courses = chaoxing_generate(source);
    assert_eq!(2, courses.len());
    assert_eq!("高等数学", courses[0].name);
    assert_eq!(2, courses[0].day);
    assert_eq!(3, courses[0].start_node);
    assert_eq!(16, courses[0].end_week);
    assert_eq!(18, courses[1].start_week);
}

#[test]
fn cumtb_joins_lesson_names_to_schedule_rows_and_converts_time() {
    let source = r#"{"result":{"lessonList":[{"id":7,"courseName":"数据库"}],"scheduleList":[{"lessonId":7,"personName":"李老师","weekday":4,"weekIndex":6,"startTime":800,"endTime":945,"room":{"nameZh":"信科-201"}}]}}"#;
    let courses = cumtb_generate(source);
    assert_eq!(1, courses.len());
    let c = &courses[0];
    assert_eq!("数据库", c.name);
    assert_eq!(4, c.day);
    assert_eq!(1, c.start_node);
    assert_eq!(2, c.end_node);
    assert_eq!("信科-201", c.room);
    assert_eq!(6, c.start_week);
}

#[test]
fn cumtb_unknown_lesson_falls_back_to_placeholder_not_dropped() {
    // WakeUp oo000o.java:45 — lessonList 缺失的 lessonId → "未知", 行不丢
    let source = r#"{"result":{"lessonList":[],"scheduleList":[{"lessonId":99,"personName":"王老师","weekday":2,"weekIndex":3,"startTime":1400,"endTime":1535,"room":{"nameZh":"教1-102"}}]}}"#;
    let courses = cumtb_generate(source);
    assert_eq!(1, courses.len());
    assert_eq!("未知", courses[0].name);
    assert_eq!(2, courses[0].day);
    assert_eq!(5, courses[0].start_node);
    assert_eq!("教1-102", courses[0].room);
}

#[test]
fn south_soft_parses_xq_key_and_odd_even_week_tokens() {
    let source = r#"[{"KCWZSM":"线性代数","KEY":"xq3_jc2","SKSJ":"[数学][周1-16单][张老师][A-101][第2-3节]"}]"#;
    let courses = south_soft_generate(source);
    assert!(!courses.is_empty());
    let c = &courses[0];
    assert_eq!("线性代数", c.name);
    assert_eq!(3, c.day);
    assert_eq!(2, c.start_node);
    assert_eq!(3, c.end_node);
    assert_eq!(1, c.course_type);
    assert_eq!(16, c.end_week);
}

#[test]
fn jz_json_array_uses_jz_hand_course_info_item_schema() {
    let source = r#"[{"kcmc":"数据结构","xqj":3,"jsxm":"钱老师","skdd":"教2-301","djj":5,"dsz":6,"qmz":"1-8;10-16","bjmc":"计科21","xkkh":"(2025-2026-1)-","lx":1,"mz":2,"qz":0,"rwlx":1}]"#;
    let courses = jz_generate(source);
    assert_eq!(2, courses.len());
    assert_eq!("数据结构", courses[0].name);
    assert_eq!(3, courses[0].day);
    assert_eq!(5, courses[0].start_node);
    assert_eq!("教2-301", courses[0].room);
    assert_eq!("钱老师", courses[0].teacher);
    assert_eq!(1, courses[0].start_week);
    assert_eq!(8, courses[0].end_week);
    assert_eq!(10, courses[1].start_week);
    assert_eq!(16, courses[1].end_week);
}

#[test]
fn jz_html_course_form_table_br_split_cells() {
    let source = r#"<html><body><table id="CourseFormTable">
<tr><td class="firstHiddenTd">&nbsp;</td><td style="text-align:center">星期一</td></tr>
<tr><td style="text-align:center">第5节</td>
<td>数据结构<br>1-16单,18<br>钱老师<br>第5-6节<br>教2-301</td></tr>
</table></body></html>"#;
    let courses = jz_generate(source);
    assert!(!courses.is_empty());
    assert_eq!("数据结构", courses[0].name);
    assert_eq!(1, courses[0].day);
    assert_eq!(1, courses[0].course_type);
    assert_eq!("教2-301", courses[0].room);
    assert_eq!("钱老师", courses[0].teacher);
}

#[test]
fn legacy_declared_route_accepts_real_seven_argument_eams_activities() {
    let source = r#"<script>var unitCount=12; var activity=null;
activity=new TaskActivity('T1','钱老师','C1','线性代数','R1','教2-301','0111');
index=4*unitCount+3; table0.marshalTable(1,1,3);</script>"#;
    let expect: Vec<JwCourse> = (1..=3)
        .map(|w| jc("线性代数", "教2-301", "钱老师", 5, 4, 4, w, w))
        .collect();
    assert_eq!(expect, kingo_generate(source));
}

#[test]
fn legacy_declared_route_keeps_sparse_eams_weeks_and_literal_parentheses() {
    let source = r#"<script>var unitCount=12; var activity=null;
activity=new TaskActivity('T1','孙老师','C1','高等代数(上)','R1','博学楼A-302','010101');
index=3*unitCount+2; table0.marshalTable(1,1,5);</script>"#;
    let expect: Vec<JwCourse> = [1, 3, 5]
        .iter()
        .map(|&w| jc("高等代数(上)", "博学楼A-302", "孙老师", 4, 3, 3, w, w))
        .collect();
    assert_eq!(expect, kingo_generate(source));
}

#[test]
fn xju_dg_data_brace_blocks_with_week_parity() {
    let source = r#"<html><body><table id="ctl00_contentParent_dgData">
<tr><th>节次</th><th>星期一</th><th>星期二</th></tr>
<tr><td align="center">第1-2节</td>
<td>{大学物理(1-16周单)[教师:李老师,地点:物理楼-1]}</td><td>&nbsp;</td></tr>
<tr><td align="center">第3-4节</td><td>&nbsp;</td>
<td>{有机化学(2-15周双)[教师:周老师,地点:化学楼-2]}</td></tr>
</table></body></html>"#;
    let courses = xju_generate(source);
    assert!(!courses.is_empty());
    assert_eq!("大学物理", courses[0].name);
    assert_eq!(1, courses[0].day);
    assert_eq!(1, courses[0].start_node);
    assert_eq!("李老师", courses[0].teacher);
    assert_eq!(1, courses[0].course_type);
    assert_eq!("化学楼-2", courses[1].room);
    assert_eq!(2, courses[1].day);
    assert_eq!(2, courses[1].course_type);
}

#[test]
fn suda_grid_rows_use_course_teacher_labels() {
    let source = r#"<html><body><table id="MainWork_DataGrid1">
<tr align="center"><td>星期一</td><td>星期二</td></tr>
<tr><td>高等数学<br>课程:高等数学<br>(博远楼-101)<br>第1-16周<br>主讲教师:张老师</td><td>&nbsp;</td></tr>
<tr><td>&nbsp;</td><td>大学英语<br>课程:大学英语<br>(博远楼-202)<br>第1-16周双<br>主讲教师:刘老师</td></tr>
</table></body></html>"#;
    let courses = suda_generate(source);
    assert!(!courses.is_empty());
    assert_eq!("高等数学", courses[0].name);
    assert_eq!(1, courses[0].day);
    assert_eq!(1, courses[0].start_week);
    assert_eq!(16, courses[0].end_week);
    assert_eq!("张老师", courses[0].teacher);
    assert_eq!("博远楼-101", courses[0].room);
    assert_eq!(2, courses[1].day);
    assert_eq!(2, courses[1].course_type);
}

#[test]
fn suda_rowspan_cell_extends_end_node() {
    // WakeUp dex L00e9 rowspan 折叠: 连堂课单元格占 2 节
    let source = r#"<html><body><table id="MainWork_DataGrid1">
<tr align="center"><td>星期一</td><td>星期二</td></tr>
<tr><td>高等数学<br>课程:高等数学<br>(博远楼-101)<br>第1-16周<br>主讲教师:张老师</td><td rowspan="2">数据结构<br>课程:数据结构<br>(教2-301)<br>第1-16周<br>主讲教师:钱老师</td></tr>
<tr><td>&nbsp;</td></tr>
</table></body></html>"#;
    let courses = suda_generate(source);
    assert!(!courses.is_empty());
    let ds = courses
        .iter()
        .find(|c| c.name == "数据结构")
        .expect("数据结构课");
    assert_eq!(2, ds.day);
    assert_eq!(1, ds.start_node);
    assert_eq!(2, ds.end_node);
}

#[test]
fn suda_align_match_is_exact_not_substring() {
    // G17-001: row.attr("align").equals("center", true) 是精确相等, 不是子串包含。
    // "center-ish" 只包含 "center", 不应被当作 gutter 行/格跳过, 否则会漏算节次推进。
    let source = r#"<html><body><table id="MainWork_DataGrid1">
<tr align="CENTER"><td>星期一</td><td>星期二</td></tr>
<tr align="center-ish"><td>高等数学<br>课程:高等数学<br>(博远楼-101)<br>第1-16周<br>主讲教师:张老师</td><td align="text-center">大学英语<br>课程:大学英语<br>(博远楼-202)<br>第1-16周<br>主讲教师:刘老师</td></tr>
</table></body></html>"#;
    let courses = suda_generate(source);
    let math = courses
        .iter()
        .find(|c| c.name == "高等数学")
        .expect("align=\"center-ish\" 的行不应被当作 gutter 行丢弃");
    assert_eq!(1, math.start_node);
    let english = courses
        .iter()
        .find(|c| c.name == "大学英语")
        .expect("align=\"text-center\" 的格不应被当作 gutter 格跳过");
    assert_eq!(
        1, english.start_node,
        "节次推进不应因含 center 的 align 取值而被跳过"
    );
}

#[test]
fn shuwei_activities_preserve_odd_even_week_ranges() {
    let source = r#"{"activities":[{"courseName":"编译原理","weekday":5,"startSection":7,"endSection":8,"weeksStr":"1-15单,2-16双","room":"C-201","teacher":"王老师"}]}"#;
    let courses = shuwei_generate(source);
    assert_eq!(2, courses.len());
    assert_eq!(1, courses[0].course_type);
    assert_eq!(15, courses[0].end_week);
    assert_eq!(2, courses[1].course_type);
    assert_eq!(16, courses[1].end_week);
}

#[test]
fn xju_dg_data_html_routes_to_xju_parser_with_sunday_first_flip() {
    // 基线走 JwParserRegistry.selectBest; 本批落 core 直测 JwXjuParser 语义。
    let source = r#"<html><head><title>学生课表查询</title></head><body>
<table id="ctl00_contentParent_dgData" border="1">
<tr><th>节次</th><th>星期日</th><th>星期一</th><th>星期二</th><th>星期三</th><th>星期四</th><th>星期五</th><th>星期六</th></tr>
<tr><td align="center">1</td><td></td><td>｛高等数学(1-16周)[教师：张三,地点：X101]｝</td><td></td><td></td><td></td><td></td><td></td></tr>
</table></body></html>"#;
    let courses = xju_generate(source);
    assert!(!courses.is_empty(), "应解析出课程");
    assert_eq!("高等数学", courses[0].name);
    // sundayFirst: 周日列在周一前, 课程在"星期一"列 → day 1
    assert_eq!(1, courses[0].day);
}

#[test]
fn jz_super_parses_el_table_body_wrapper_fixture_without_error() {
    let courses = jz_generate(JZ_SAMPLE);
    assert!(
        !courses.is_empty(),
        "应从 sample2021-2 真实 SPA HTML 解析到至少 1 门课程, 实际 0"
    );
}

#[test]
fn jz_super_fixture_yields_expected_course_count() {
    let courses = jz_generate(JZ_SAMPLE);
    assert!(
        courses.len() >= 5,
        "应至少解析 5 门课 (sample2021-2 真实 HTML), 实际 {}",
        courses.len()
    );
}

#[test]
fn jz_super_strips_leading_asterisk_prefix_from_course_names() {
    let source = r#"<html><body><div class="el-table__body-wrapper"><table><colgroup><col><col><col><col><col><col><col><col></colgroup><tbody>
<tr><td><div class="cell"><span>1-2节</span></div></td>
<td><div class="cell el-tooltip"><div class="cell"><div style="position: relative;"><div></div><div></div><div style="display:none;">* 数 学(1-8周) 1-2节</div><div>* 数学分析</div><div>李老师</div><div>计科21</div><div>1-2节(1-8周)</div><div>A-101</div></div></div></td>
<td></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>
</tbody></table></div></body></html>"#;
    let courses = jz_generate(source);
    assert_eq!(1, courses.len());
    assert_eq!("数学分析", courses[0].name);
    assert_eq!("李老师", courses[0].teacher);
    assert_eq!("A-101", courses[0].room);
    assert_eq!(1, courses[0].day);
    assert_eq!(1, courses[0].start_node);
    assert_eq!(2, courses[0].end_node);
}

#[test]
fn jz_super_extracts_teacher_room_sections_and_weeks_from_8_div_offsets() {
    let source = r#"<html><body><div class="el-table__body-wrapper"><table><colgroup><col><col><col><col><col><col><col><col></colgroup><tbody>
<tr><td><div class="cell"><span>3-5节</span></div></td>
<td></td>
<td><div class="cell el-tooltip"><div class="cell"><div style="position: relative;"><div></div><div></div><div style="display:none;">线性代数(2-16周)</div><div>线性代数</div><div>王老师</div><div>软工22</div><div>03-04节(2-16周)</div><div>B-202</div></div></div></td>
<td></td><td></td><td></td><td></td><td></td><td></td></tr>
</tbody></table></div></body></html>"#;
    let courses = jz_generate(source);
    assert_eq!(1, courses.len());
    let c = &courses[0];
    assert_eq!("线性代数", c.name);
    assert_eq!("王老师", c.teacher);
    assert_eq!("B-202", c.room);
    assert_eq!(2, c.day);
    assert_eq!(3, c.start_node);
    assert_eq!(4, c.end_node);
    assert_eq!(2, c.start_week);
    assert_eq!(16, c.end_week);
    assert_eq!(0, c.course_type);
}

#[test]
fn jz_super_row_fallback_sets_default_sections_when_jie_keyword_missing() {
    let source = r#"<html><body><div class="el-table__body-wrapper"><table><colgroup><col><col><col><col><col><col><col><col></colgroup><tbody>
<tr><td><div class="cell"><span>1-2节</span></div></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>
<tr><td><div class="cell"><span>3-5节</span></div></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>
<tr><td><div class="cell"><span>6-7节</span></div></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>
<tr><td><div class="cell"><span>8-9节</span></div></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>
<tr><td><div class="cell"><span>10-12节</span></div></td>
<td><div class="cell el-tooltip"><div class="cell"><div style="position: relative;"><div></div><div></div><div style="display:none;">编译原理(1-15周)</div><div>编译原理</div><div>陈老师</div><div>计科21</div><div>(1-15周)</div><div>C-301</div></div></div></td>
<td></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>
<tr><td><div class="cell"><span>13-15节</span></div></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>
</tbody></table></div></body></html>"#;
    let courses = jz_generate(source);
    assert_eq!(1, courses.len());
    assert_eq!(10, courses[0].start_node);
    assert_eq!(12, courses[0].end_node);
}

#[test]
fn jz_super_handles_single_week_parity_keyword() {
    let source = r#"<html><body><div class="el-table__body-wrapper"><table><colgroup><col><col><col><col><col><col><col><col></colgroup><tbody>
<tr><td><div class="cell"><span>1-2节</span></div></td>
<td></td>
<td><div class="cell el-tooltip"><div class="cell"><div style="position: relative;"><div></div><div></div><div style="display:none;">英语(1-15单周)</div><div>大学英语</div><div>赵老师</div><div>软工22</div><div>1-2节(1-15单周)</div><div>D-405</div></div></div></td>
<td></td><td></td><td></td><td></td><td></td><td></td></tr>
</tbody></table></div></body></html>"#;
    let courses = jz_generate(source);
    assert_eq!(1, courses.len());
    assert_eq!(1, courses[0].course_type);
    assert_eq!(15, courses[0].end_week);
}

#[test]
fn jz_super_returns_empty_list_when_el_table_body_wrapper_marker_absent() {
    let source =
        "<html><body><table id='CourseFormTable'><tr><td>fallback</td></tr></table></body></html>";
    let mut errors = Vec::new();
    let courses = parse_kingo_super_html(source, &mut errors);
    assert_eq!(0, courses.len());
    assert!(!errors.is_empty(), "全链降级须聚合错误文案");
}

#[test]
fn resource_bound_constant_matches_baseline() {
    assert_eq!(366, EXPLICIT_SCHEDULE_RESOURCE_BOUND);
}

// ---- 修复轮 F1: org.json HashMap 桶内插入序 ----
// "Aa"/"BB" Java String.hashCode 同为 2112, spread 后同落容量 16 的桶 0;
// 字母序 Aa < BB, JSON 文本插入序与之相反。桶内必须按首次插入序遍历。

fn activity_value(name: &str, day: i32) -> String {
    format!(
        r#"{{"courseName":"{name}","weekday":{day},"startSection":1,"endSection":2,"weeksStr":"1-16","room":"A-101","teacher":"张老师"}}"#
    )
}

#[test]
fn json_courses_same_bucket_keys_follow_text_insertion_order() {
    let source = format!(
        r#"{{"BB":[{}],"Aa":[{}]}}"#,
        activity_value("先插课", 1),
        activity_value("后插课", 2),
    );
    let courses = compat_parse(&source, &[], false);
    assert_eq!(2, courses.len());
    assert_eq!(
        "先插课", courses[0].name,
        "桶内序 = JSON 文本插入序, 非字母序"
    );
    assert_eq!("后插课", courses[1].name);
}

#[test]
fn json_courses_duplicate_key_keeps_first_insertion_slot() {
    // HashMap.put 语义: 重复键覆盖值但保持首插桶内位置 → BB(值三) 仍先于 Aa。
    let source = format!(
        r#"{{"BB":[{}],"Aa":[{}],"BB":[{}]}}"#,
        activity_value("旧值", 1),
        activity_value("中插课", 2),
        activity_value("新值", 3),
    );
    let courses = compat_parse(&source, &[], false);
    assert_eq!(2, courses.len());
    assert_eq!("新值", courses[0].name);
    assert_eq!(3, courses[0].day);
    assert_eq!("中插课", courses[1].name);
}

// ---- 修复轮 F3: 失败聚合文案的出口可达性 ----

#[test]
fn kingo_generate_with_errors_aggregates_baseline_message_verbatim() {
    let (courses, errors) = kingo_generate_with_errors("<html><body>没有课表</body></html>");
    assert!(courses.is_empty());
    assert_eq!(
        vec![
            "chain1 #mytable: no valid weekday cell",
            "chain2 thead: no valid course row",
            "chain3 #kbDiv: no valid timetable cell",
            "Classic EAMS TaskActivity 回退解析为空",
            "父类 WakeUpMarkerParser 链 (markers 命中回退) 解析为空",
        ],
        errors,
    );
    assert_eq!(
        "JwKingoParser (新青果 super 2026-10) 全链降级失败:\nchain1 #mytable: no valid weekday cell\nchain2 thead: no valid course row\nchain3 #kbDiv: no valid timetable cell\nClassic EAMS TaskActivity 回退解析为空\n父类 WakeUpMarkerParser 链 (markers 命中回退) 解析为空",
        kingo_failure_message(&errors),
    );
}

#[test]
fn kingo_generate_with_errors_success_path_keeps_errors_empty() {
    let source = r#"<script>var unitCount=12; var activity=null;
activity=new TaskActivity('T1','钱老师','C1','线性代数','R1','教2-301','0111');
index=4*unitCount+3; table0.marshalTable(1,1,3);</script>"#;
    let (courses, errors) = kingo_generate_with_errors(source);
    assert_eq!(3, courses.len());
    assert!(errors.is_empty(), "成功路径不产生错误文案: {errors:?}");
    assert_eq!(kingo_generate(source), courses);
}

#[test]
fn jz_native_chain_with_errors_channel_reachable_on_total_failure() {
    // 无溢出 token 的纯失配输入: 九路皆空且无异常 → errors 空(基线同形返回空列表)。
    let (courses, errors) = parse_jz_native_chain_with_errors("<html><body>没有课表</body></html>");
    assert!(courses.is_empty());
    assert!(errors.is_empty(), "无异常产生点时 errors 为空: {errors:?}");
}

// ---- 修复轮 2: parseWeekTokens .toInt() 溢出异常接入 errors 通道 ----
// 基线 :1278 Regex("\\d+").findAll.map { it.value.toInt() } 溢出抛
// NumberFormatException("For input string: \"...\""), 四路可达(:200/:227/:251/:387),
// :44-45 catch 聚合 (路名, message), 全空时 :47-49 抛 IllegalStateException。

#[test]
fn jz_x_table_overflow_week_token_reports_number_format_exception() {
    // 复审裁决书构造性反例(rereview-core4-fix1-verdict.md F3-③);
    // 容器改写为 div.x-table: 裁决书原 table>div 直挂会被 HTML5 foster-parenting
    // 移出表外(实测 select 命中 0), Jsoup 与 scraper 同为 WHATWG 树构建, 该形态
    // 两端都到不了 parseWeekTokens; 语义意图(进 JinZhiXTable 路)不变。
    let source = "<div class=\"x-table\"><div>课程名<br>张老师<br>1-99999999999周，星期一，第1-2节，A101</div></div>";
    let (courses, errors) = parse_jz_native_chain_with_errors(source);
    assert!(courses.is_empty());
    assert_eq!(
        vec![(
            "JinZhiXTable".to_string(),
            "For input string: \"99999999999\"".to_string()
        )],
        errors,
    );
    assert_eq!(
        "JinZhiXTable: For input string: \"99999999999\"",
        jz_native_failure_message(&errors),
    );
}

#[test]
fn jz_html_overflow_week_token_reachable() {
    let source = "<table id=\"1\"><tr><td>数据结构<br>1-99999999999<br>钱老师<br>第5-6节<br>教2-301</td></tr></table>";
    let (courses, errors) = parse_jz_native_chain_with_errors(source);
    assert!(courses.is_empty());
    assert_eq!(
        vec![(
            "JinZhiCourseFormTable".to_string(),
            "For input string: \"99999999999\"".to_string()
        )],
        errors,
    );
}

#[test]
fn jz_x_overflow_week_token_reachable() {
    let source = "<table class=\"wut_tablex\"><tr><td data-role=\"item\" data-week=\"1\"><div><div></div><div>《线性代数》</div><div>x&nbsp;张老师&nbsp;1-99999999999&nbsp;第1-2节&nbsp;A101</div></div></td></tr></table>";
    let (courses, errors) = parse_jz_native_chain_with_errors(source);
    assert!(courses.is_empty());
    assert_eq!(
        vec![(
            "JinZhiX".to_string(),
            "For input string: \"99999999999\"".to_string()
        )],
        errors,
    );
}

#[test]
fn jz_post_overflow_week_token_reachable() {
    let source = "<table id=\"jsTbl_1\"><tr><td xq=\"1\" jc=\"1\"><div class=\"arrage\"><span>1-99999999999(教1)</span><span>课程名</span><span>张老师</span></div></td></tr></table>";
    let (courses, errors) = parse_jz_native_chain_with_errors(source);
    assert!(courses.is_empty());
    assert_eq!(
        vec![(
            "JinZhiPost".to_string(),
            "For input string: \"99999999999\"".to_string()
        )],
        errors,
    );
}

#[test]
fn jz_route_overflow_aborts_whole_route_discarding_earlier_rows() {
    // 基线异常从 buildList 抛出 → 该路已积累课程全弃, 不是只丢溢出 token。
    let source = "<div class=\"x-table\"><div>课程甲<br>张老师<br>1-16周，星期一，第1-2节，A101</div><div>课程乙<br>李老师<br>1-99999999999周，星期二，第3-4节，B202</div></div>";
    let (courses, errors) = parse_jz_native_chain_with_errors(source);
    assert!(
        courses.is_empty(),
        "溢出前的合法行也须随整路中止丢弃: {courses:?}"
    );
    assert_eq!(
        vec![(
            "JinZhiXTable".to_string(),
            "For input string: \"99999999999\"".to_string()
        )],
        errors,
    );
}

#[test]
fn jz_later_route_success_swallows_earlier_overflow_errors() {
    // 基线 :42 首个非空即 return, 已聚合 errors 丢弃(不抛)。
    let source = "<table id=\"1\"><tr><td>数据结构<br>1-99999999999<br>钱老师<br>第5-6节<br>教2-301</td></tr></table><div class=\"x-table\"><div>课程甲<br>张老师<br>1-16周，星期一，第1-2节，A101</div></div>";
    let (courses, errors) = parse_jz_native_chain_with_errors(source);
    assert_eq!(1, courses.len());
    assert_eq!("课程甲", courses[0].name);
    assert!(
        errors.is_empty(),
        "后续路成功时基线不抛, errors 须为空: {errors:?}"
    );
}

#[test]
fn jz_native_failure_message_format_matches_baseline_join() {
    // 基线 :47-49 IllegalStateException(errors.joinToString("\n"){"$name: ${error.message.orEmpty()}"})。
    let errors = vec![
        ("JinZhiMtt".to_string(), "boom".to_string()),
        ("XMU".to_string(), String::new()),
    ];
    assert_eq!("JinZhiMtt: boom\nXMU: ", jz_native_failure_message(&errors));
}

#[test]
fn shuwei_visit_same_bucket_keys_follow_text_insertion_order() {
    let source = format!(
        r#"{{"BB":{{"courseUnits":[{}]}},"Aa":{{"courseUnits":[{}]}}}}"#,
        activity_value("先插课", 1),
        activity_value("后插课", 2),
    );
    let courses = shuwei_generate(&source);
    assert_eq!(2, courses.len());
    assert_eq!(
        "先插课", courses[0].name,
        "shuwei visit 桶内序 = JSON 文本插入序"
    );
    assert_eq!("后插课", courses[1].name);
}

// core-4 microfix F1: chain2 课程/教师列基线为 substringAfter(']') 单参
// (missingDelimiterValue = this), 无 ] 前缀时保留原串而不是丢行。
#[test]
fn kingo_format_two_single_arg_substring_after_keeps_headless_name_and_teacher() {
    let html = r#"<table><thead><tr><th>课程</th><th>教师</th><th>地点</th><th>周次</th><th>节次</th><th>单双周</th></tr></thead>
        <tbody><tr><td>算法</td><td>王五</td><td>教二</td><td>1-8</td><td>周三[3-4节]</td><td>单</td></tr></tbody></table>"#;
    let courses = kingo_generate(html);
    assert_eq!(
        1,
        courses.len(),
        "基线 substringAfter(']') 单参缺分隔符保留原串, 课程不得丢行"
    );
    assert_eq!(
        ("算法", "王五", 3, 3, 1),
        (
            courses[0].name.as_str(),
            courses[0].teacher.as_str(),
            courses[0].day,
            courses[0].start_node,
            courses[0].course_type,
        )
    );
}

// core-4 microfix F2: Java Float.parseFloat 全串带符号一次解析;
// 负数不得被后续再乘 sign 翻正。
#[test]
fn java_parse_float_carries_leading_sign_exactly_once() {
    use sleepy_core::wakeup::compat::ecupl_script::java_parse_float;
    assert_eq!(Some(-3.5), java_parse_float("-3.5"));
    assert_eq!(Some(2.0), java_parse_float("+2.0"));
    assert_eq!(Some(-3.5), java_parse_float("-3.5f"));
    assert_eq!(Some(-3.5), java_parse_float("-3.5D"));
    assert_eq!(Some(-3.0), java_parse_float("-3"));
    assert_eq!(Some(f32::NEG_INFINITY), java_parse_float("-Infinity"));
    assert!(java_parse_float("-NaN").expect("NaN").is_nan());
}

// ---- vts-fold 消费点 1: xbellsoft integer 标量 Double 面 ----
// 基线 JwXbellsoftParser.kt:14-15 opt(key).toString().trim() + Regex(-?[0-9]+)
// + toIntOrNull: Double 标量 toString=Double.toString(保留 .0), "5.0" 正则
// 拒绝丢行(serde/容器 numberToString 折整会错误产课, 红)。
#[test]
fn android_xbellsoft_integer_double_scalar_keeps_dot_zero_and_rejects_row() {
    // 直调 xbellsoft::generate(基线 JwXbellsoftParser 直构面): jz 链先经
    // root.toString 容器面 numberToString 折整(3.0→3), 标量面判别不可经 jz。
    use sleepy_core::wakeup::compat::xbellsoft::generate as xb_generate;
    let source = r#"[{"kcmc":"数据结构","xqj":3.0,"jsxm":"钱老师","skdd":"教2-301","djj":5,"dsz":2,"qmz":"1-8"}]"#;
    assert!(
        xb_generate(source).is_empty(),
        "xqj=3.0 Double.toString=\"3.0\" 正则拒绝 → 丢行; 折整实现错误产课"
    );
    let source = r#"[{"kcmc":"数据结构","xqj":3,"djj":5.0,"dsz":2,"qmz":"1-8"}]"#;
    assert!(xb_generate(source).is_empty(), "djj=5.0 同理丢行");
    let source = r#"[{"kcmc":"数据结构","xqj":3,"djj":5,"dsz":2.0,"qmz":"1-8"}]"#;
    assert!(xb_generate(source).is_empty(), "dsz=2.0 同理丢行");
    // 整数标量原样(基线正例, 口径不回退)。
    let source = r#"[{"kcmc":"数据结构","xqj":3,"jsxm":"钱老师","skdd":"教2-301","djj":5,"dsz":2,"qmz":"1-8"}]"#;
    assert_eq!(
        1,
        xb_generate(source).len(),
        "整数 xqj/djj/dsz 正常产课(单段 qmz=1-8 一课)"
    );
}

// ---- vts-fold 消费点 2: cumtb 标量 Double 面 + 容器保序 ----
#[test]
fn android_cumtb_double_id_and_clock_rejected_but_string_integer_accepted() {
    // lesson id=7.0: Double.toString="7.0" → toIntOrNull 失败 → 名字表空,
    // 课程行回退 "未知"(折整实现会错误 join 名字, 红)。
    let source = r#"{"result":{"lessonList":[{"id":7.0,"courseName":"数据库"}],"scheduleList":[{"lessonId":7,"weekday":4,"weekIndex":6,"startTime":800,"endTime":945}]}}"#;
    let courses = cumtb_generate(source);
    assert_eq!(1, courses.len());
    assert_eq!(
        "未知", courses[0].name,
        "id=7.0 Double.toString 拒绝入表 → 未知; 折整实现 join 数据库"
    );
    // 时刻 800.0: Double.toString="800.0" → 丢行(折整实现错误产课, 红)。
    let source = r#"{"result":{"lessonList":[],"scheduleList":[{"lessonId":99,"weekday":4,"weekIndex":6,"startTime":800.0,"endTime":945}]}}"#;
    assert!(
        cumtb_generate(source).is_empty(),
        "startTime=800.0 拒绝丢行"
    );
    // 字符串 "800": toIntOrNull 接受(标量 String 原样, 正例)。
    let source = r#"{"result":{"lessonList":[],"scheduleList":[{"lessonId":99,"personName":"王老师","weekday":2,"weekIndex":3,"startTime":"800","endTime":945}]}}"#;
    assert_eq!(1, cumtb_generate(source).len(), "字符串时刻 800 接受产课");
}

#[test]
fn android_cumtb_container_name_and_teacher_serialize_insertion_order() {
    // optString 容器 → toString 插入序紧凑文本(协议字段本为字符串, 容器属
    // 异常输入但安卓口径下可达; 基线 JwWakeUpCompatParsers.kt:511/:534)。
    let source = r#"{"result":{"lessonList":[{"id":7,"courseName":{"z":1.0,"a":"p/q"}}],"scheduleList":[{"lessonId":7,"personName":{"z":1,"a":2},"weekday":4,"weekIndex":6,"startTime":800,"endTime":945,"room":{"nameZh":"信科-201"}}]}}"#;
    let courses = cumtb_generate(source);
    assert_eq!(1, courses.len());
    assert_eq!(
        r#"{"z":1,"a":"p\/q"}"#, courses[0].name,
        "courseName 容器 → 插入序 toString(z 前 a 后), numberToString + quote"
    );
    assert_eq!(
        r#"{"z":1,"a":2}"#, courses[0].teacher,
        "personName 容器同口径"
    );
}

// vts-fold 消费点 2 构造词法: 安卓 JSONObject 拒对象尾逗号(整源空),
// 尾部垃圾容忍; JVM parse_json 双向偏差。
#[test]
fn android_cumtb_constructor_rejects_object_trailing_comma_tolerates_garbage() {
    let trailing = r#"{"result":{"lessonList":[{"id":7,"courseName":"数据库",}],"scheduleList":[{"lessonId":7,"weekday":4,"weekIndex":6,"startTime":800,"endTime":945}]}}"#;
    assert!(
        cumtb_generate(trailing).is_empty(),
        "对象尾逗号安卓构造 JSONException → 空; JVM 面接受产课"
    );
    let garbage = r#"{"result":{"lessonList":[{"id":7,"courseName":"数据库"}],"scheduleList":[{"lessonId":7,"weekday":4,"weekIndex":6,"startTime":800,"endTime":945}]}} 尾部垃圾"#;
    let courses = cumtb_generate(garbage);
    assert_eq!(1, courses.len(), "尾部垃圾安卓构造容忍 → 正常产课");
    assert_eq!("数据库", courses[0].name);
}

// ---- vts-fold 消费点 3: parse_jz_json root.toString 序列化面 ----
// 基线 JwWakeUpCompatParsers.kt:56 root.toString() → JwXbellsoftParser 重解析。
#[test]
fn android_jz_json_root_double_fields_survive_to_string_roundtrip() {
    // xqj=3.0: root.toString 容器面 numberToString → "3" → 重解析整数接受;
    // 标量面 Double.toString="3.0" 会被正则拒(两口径判别, 容器面才正确)。
    let source = r#"[{"kcmc":"数据结构","xqj":3.0,"jsxm":"钱老师","skdd":"教2-301","djj":5,"dsz":2,"qmz":"1-8"}]"#;
    assert_eq!(
        1,
        jz_generate(source).len(),
        "root.toString numberToString 3.0→3 → 重解析接受产课"
    );
}

#[test]
fn android_jz_json_root_string_fields_android_quote_roundtrip() {
    // kcmc 含 '/': root.toString quote → "a\/b" 重解析还原 "a/b"(serde quote
    // 不转义同样还原, 锁面 = 安卓 quote 转义序列化 + 重解析字段还原)。
    let source = r#"[{"kcmc":"a/b 数据结构","xqj":3,"jsxm":"钱/师","skdd":"教2-301","djj":5,"dsz":2,"qmz":"1-8"}]"#;
    let courses = jz_generate(source);
    assert_eq!(1, courses.len());
    assert_eq!("a/b 数据结构", courses[0].name, "quote 转义重解析还原字段");
    assert_eq!("钱/师", courses[0].teacher);
}

// ---- vts-fold 消费点 4: ecupl_script 矩阵标量域(基线可达域恒整数) ----
// RE_COURSE_TABLE 字符类 [\d\[\],\s]+ 只容整数; :81/:82 标量面恒整数,
// 口径差异不可达。锁整数矩阵正常 + 整数同语义。
#[test]
fn android_ecupl_declared_matrix_integer_pairs_produce_periods() {
    let source = r#"<script language="JavaScript">new CourseTable('2026-09-07',[[800,845],[900,945]]);
var activity=newActivity("T1","甲","C2","另一课(02)","R1","A101","2026-09-07",2);
addActivityByTime(activity,1,800,845);</script>"#;
    let courses = sleepy_core::wakeup::compat::ecupl_script::generate(source);
    assert!(!courses.is_empty(), "整数矩阵 [800,845] 标量面正常声明节次");
    assert_eq!("08:00", courses[0].start_time);
    assert_eq!("08:45", courses[0].end_time);
}

// ---- G9 负例(verify-1 甲栏 G9): 安卓 JSONArray 词法 → 整表回退 ----
// 基线 JwXbellsoftParser.kt:9 / JwEcuplScriptParser.kt:49 均为
// runCatching { JSONArray(text) }.getOrNull() ?: 回退。对象尾逗号/NaN 构造期即抛;
// 数组尾逗号产 null 占位行, 由行消费位拒收(ecupl :52 optJSONArray ?: return null)。
// JVM 词法 strict_array 收这些输入 → 桌面旧实现产课(红)。

#[test]
fn android_xbellsoft_object_trailing_comma_falls_back_whole_table() {
    use sleepy_core::wakeup::compat::xbellsoft::generate as xb_generate;
    let source = r#"[{"kcmc":"数据结构","xqj":3,"djj":5,"dsz":2,"qmz":"1-8",}]"#;
    assert!(
        xb_generate(source).is_empty(),
        "行对象尾逗号 → JSONArray 构造失败 → 整表回退空(不是逐行跳过)"
    );
    // NaN 字面量同属构造期拒收域(整表回退)。
    let source = r#"[{"kcmc":"数据结构","xqj":NaN,"djj":5,"dsz":2,"qmz":"1-8"}]"#;
    assert!(xb_generate(source).is_empty(), "NaN → 构造失败 → 整表回退");
    // 正例对照: 同一行无尾逗号正常产课, 证明回退不是把好数据也灭了。
    let source = r#"[{"kcmc":"数据结构","xqj":3,"djj":5,"dsz":2,"qmz":"1-8"}]"#;
    assert_eq!(1, xb_generate(source).len());
}

#[test]
fn android_ecupl_matrix_trailing_comma_falls_back_whole_table() {
    // RE_COURSE_TABLE 字符类容许尾逗号通过正则; 安卓词法产 null 占位行,
    // 行匹配(基线 :52 optJSONArray)拒收 → declared_source None 整表回退。
    let bad = r#"<script language="JavaScript">new CourseTable('2026-09-07',[[800,845],]);
var activity=newActivity("T1","甲","C2","另一课(02)","R1","A101","2026-09-07",2);
addActivityByTime(activity,1,800,845);</script>"#;
    assert!(
        sleepy_core::wakeup::compat::ecupl_script::generate(bad).is_empty(),
        "矩阵尾逗号 → JSONArray 构造失败 → 整表回退空"
    );
    let ok = r#"<script language="JavaScript">new CourseTable('2026-09-07',[[800,845]]);
var activity=newActivity("T1","甲","C2","另一课(02)","R1","A101","2026-09-07",2);
addActivityByTime(activity,1,800,845);</script>"#;
    assert!(!sleepy_core::wakeup::compat::ecupl_script::generate(ok).is_empty());
}
