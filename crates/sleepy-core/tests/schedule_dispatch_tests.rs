//! 总分派链(ScheduleParser.kt:100-438 + CSV/HTML/文本/ICS)对位测试。
//! core-3 已锁 native 命中路径(A/B/H/L/M/N/O/P/Q/R), 本文件补其余分派:
//! caseC(WakeUp JSON)/caseD(ICS)/caseF(自由文本)/caseG(CSV) + Excel Frameset 逐字文案
//! + WakeUp JSON 三态(缺字段默认/显式非法值/合法值) + 来源元数据原字符保真。
//!   对位: SleepyNativeDispatchTest.kt / ScheduleParserTypeTest.kt / Issue55CsvHtmlTextOwnTimeTest.kt /
//!   WakeUpShareNodesLosslessTest.kt / Issue55OwnTimeRoundTripTest.kt(导入侧) / Ics28NeuPeriodsTest.kt。

use sleepy_core::format::schedule_parser::{self, ParseError, AUTO_COLOR};

fn parse(text: &str) -> Result<sleepy_core::format::native_parser::ParseResult, ParseError> {
    schedule_parser::parse(text, 7, AUTO_COLOR)
}

// ---- §6.3-C/D/F/G: 其余分派路径(core-3 未搬部分) ----

#[test]
fn case_c_wakeup_json_not_hijacked() {
    let json = r#"{"name":"表","startDate":"2026-03-02","courses":[{"name":"高数","teacher":"张三","position":"A101","day":1,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0}]}"#;
    let pr = parse(json).unwrap();
    assert_eq!("表", pr.table_name);
    assert_eq!(1, pr.courses.len());
    assert_eq!("高数", pr.courses[0].course_name);
    assert_eq!("张三", pr.courses[0].teacher);
    assert_eq!("A101", pr.courses[0].room);
    assert_eq!("2026-03-02", pr.start_date);
}

#[test]
fn case_d_ics_not_hijacked() {
    // 无 VEVENT 的日历 → ICS 空表成功语义(不是原生空表"没进去"失败语义)
    let ics = "BEGIN:VCALENDAR\nVERSION:2.0\nEND:VCALENDAR";
    let pr = parse(ics).unwrap();
    assert_eq!("导入的 ICS 课表", pr.table_name);
    assert!(pr.courses.is_empty());
}

#[test]
fn case_f_free_text_not_hijacked() {
    let text = "高数 张三 A101 周一 1-2 1-16 3\n英语 李四 B202 周二 3-4 1-16 0";
    let pr = parse(text).unwrap();
    assert_eq!(2, pr.courses.len());
    assert_eq!("高数", pr.courses[0].course_name);
    assert_eq!(1, pr.courses[0].day);
    assert_eq!(3, pr.courses[0].week_type);
    assert_eq!("英语", pr.courses[1].course_name);
    assert_eq!(2, pr.courses[1].day);
    assert_eq!(0, pr.courses[1].week_type);
}

#[test]
fn case_g_csv_not_hijacked() {
    let csv = "课程,教师,星期,节次,周次\n高数,张三,1,1-2,1-16\n英语,李四,3,3-4,1-16";
    let pr = parse(csv).unwrap();
    assert_eq!(2, pr.courses.len());
    assert_eq!("导入的 CSV 课表", pr.table_name);
    assert_eq!(3, pr.courses[1].day);
}

// ---- G4: 分派序唯一可重叠分支对(verify-1 甲栏 G4, core-4 minor 递延收口) ----
// ScheduleParser.kt:129-130: body.contains("courseDetailJson") 检查先于
// body.startsWith("{") && contains("courses")/("tableInfo") 的 WakeUp JSON 检查。
// 两键并存时必须走分享文本 raw 路径; 本用例以字段语义差做判别:
// raw 路径 room 只读 position、note 恒空(:445-479), WakeUp JSON 路径 room 回退
// room 键、note 读 note 键(:404-411)。走错分支即课程名/字段双双翻车。

#[test]
fn course_detail_json_and_courses_coexist_dispatches_share_text_raw() {
    let detail = "%5B%7B%22name%22%3A%22%E5%88%86%E4%BA%AB%E8%AF%BE%22%2C%22teacher%22%3A%22%E5%B8%88A%22%2C%22room%22%3A%22%E9%94%99%E8%AF%AF%E6%95%99%E5%AE%A4%22%2C%22note%22%3A%22%E9%94%99%E8%AF%AF%E5%A4%87%E6%B3%A8%22%2C%22position%22%3A%22%E6%AD%A3%E6%95%99%E5%AE%A4%22%2C%22day%22%3A2%2C%22startNode%22%3A3%2C%22step%22%3A1%2C%22startWeek%22%3A1%2C%22endWeek%22%3A8%2C%22type%22%3A0%2C%22color%22%3A%22%23112233%22%7D%5D";
    let json = format!(
        r##"{{"name":"重叠对","startDate":"2026-09-07","courseDetailJson":"{detail}","courses":[{{"name":"JSON课","room":"R","note":"N","day":5}}]}}"##
    );
    let pr = parse(&json).unwrap();
    // 判别一: 课程来源必须是 courseDetailJson 解码数组, 不是 courses 键
    assert_eq!(1, pr.courses.len());
    assert_eq!(
        "分享课", pr.courses[0].course_name,
        "并存时必须走分享文本路径(:129 先于 :130)"
    );
    let c = &pr.courses[0];
    // 判别二: raw 路径字段语义(与 WakeUp JSON 路径可区分)
    assert_eq!(
        "正教室", c.room,
        "raw 路径 room 只读 position, 不回退 room 键"
    );
    assert_eq!("", c.note, "raw 路径 note 恒空");
    assert_eq!(2, c.day);
    assert_eq!(8, c.end_week);
}

// ---- 空内容与 v2 显式拒绝(与 core-3 入口同语义) ----

#[test]
fn empty_content_rejected_with_vendor_message() {
    assert_eq!(ParseError::Empty, parse("   \n\t ").unwrap_err());
    assert_eq!("空内容", parse("").unwrap_err().to_string());
}

#[test]
fn v2_rejected_with_upgrade_message() {
    let err = parse("#sleepy-v2\nC高数|1|1-2").unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("升级"), "msg={msg}");
    assert!(msg.contains("v2"), "msg={msg}");
}

#[test]
fn native_doc_still_dispatched_to_native_parser() {
    let doc = "#sleepy-v1\nC高数|1|1-2|1-16|张三|A101";
    let pr = parse(doc).unwrap();
    assert_eq!(1, pr.courses.len());
    assert!(pr.group_ids_authoritative);
}

// ---- Excel Frameset(issue #6): 只认 frameset 不认 meta; 文案逐字 ----

#[test]
fn excel_frameset_with_sheet_ref_message_verbatim() {
    let html =
        "<html><head></head><frameset><frame src=\"test.files/sheet001.htm\"></frameset></html>";
    // sheet001.htm 不是 sheet001.html → regex \.files/sheet\d+\.html 不命中,
    // 也没有 excel workbook frameset meta → 不识别为 frameset → 走 HTML 分支
    let err = parse(html).unwrap_err();
    assert_eq!("HTML 中未找到表格", err.to_string());
}

#[test]
fn excel_frameset_error_message_verbatim_with_ref() {
    let html = "<html><frameset><frame src=\"课表.files/sheet001.html\"></frameset></html>";
    let err = parse(html).unwrap_err();
    assert_eq!(
        "这是 Excel 导出的网页（课表在附属文件 课表.files/sheet001.html 里，本应用无法读取），无法直接解析。请在 Excel 中另存为 CSV 文件或普通网页（不要选「单个文件网页/网页-筛选」格式）后重新导入",
        err.to_string()
    );
}

#[test]
fn excel_frameset_error_message_verbatim_without_ref() {
    let html =
        "<html><frameset rows=\"*\"></frameset><meta content=\"Excel Workbook Frameset\"></html>";
    let err = parse(html).unwrap_err();
    assert_eq!(
        "这是 Excel 导出的网页，无法直接解析。请在 Excel 中另存为 CSV 文件或普通网页（不要选「单个文件网页/网页-筛选」格式）后重新导入",
        err.to_string()
    );
}

#[test]
fn excel_meta_without_frameset_is_not_frameset() {
    // 普通 HTML 页带 Office meta 但内容可解析 — 只认 frameset 不认 meta(issue#6 怪癖保留)
    let html = "<html><head><meta content=\"Excel Workbook Frameset\"></head><body><table>\
        <tr><td>课程</td><td>教师</td><td>教室</td><td>星期</td><td>节次</td><td>周次</td></tr>\
        <tr><td>高数</td><td>张三</td><td>A101</td><td>1</td><td>1-2</td><td>1-16</td></tr>\
        </table></body></html>";
    let pr = parse(html).unwrap();
    assert_eq!(1, pr.courses.len());
}

// ---- WakeUp JSON 三态: 缺字段默认 / 显式非法值(intOrZero → 0) / 合法值 ----

#[test]
fn wakeup_json_missing_fields_use_defaults() {
    let json = r#"{"name":"T","startDate":"2026-09-07","courses":[{"name":"X"}]}"#;
    let pr = parse(json).unwrap();
    let c = &pr.courses[0];
    assert_eq!(1, c.day);
    assert_eq!(1, c.start_node);
    assert_eq!(1, c.step);
    assert_eq!(1, c.start_week);
    assert_eq!(16, c.end_week);
    assert_eq!(0, c.week_type);
    assert_eq!(AUTO_COLOR, c.color);
    assert_eq!("", c.teacher);
    assert_eq!("", c.room);
    assert_eq!("", c.note);
    assert!(!c.own_time);
    assert!(c.fixed_date.is_none());
    assert_eq!("", c.selected_weeks);
    assert_eq!(7, c.table_id);
}

#[test]
fn wakeup_json_explicit_illegal_int_becomes_zero_not_default() {
    // intOrZero() = content.toIntOrNull() ?: 0 — 显式非法值 elvis 到 0, 不触发外层默认
    let json = r#"{"name":"T","startDate":"2026-09-07","courses":[{"name":"X","day":"abc","startNode":"x","step":"","startWeek":"1.5","endWeek":null,"type":"?"}]}"#;
    let pr = parse(json).unwrap();
    let c = &pr.courses[0];
    assert_eq!(0, c.day);
    assert_eq!(0, c.start_node);
    assert_eq!(0, c.step);
    assert_eq!(0, c.start_week);
    assert_eq!(0, c.end_week);
    assert_eq!(0, c.week_type);
}

#[test]
fn wakeup_json_legal_values_pass_through() {
    let json = r##"{"name":"T","startDate":"2026-09-07","courses":[{"name":"X","day":3,"startNode":5,"step":2,"startWeek":2,"endWeek":10,"type":1,"color":"#112233","teacher":"T","position":"R","note":"N","selectedWeeks":"2,4","fixedDate":"2026-10-01","startTime":"20:50","endTime":"22:00"}]}"##;
    let pr = parse(json).unwrap();
    let c = &pr.courses[0];
    assert_eq!(3, c.day);
    assert_eq!(5, c.start_node);
    assert_eq!(2, c.step);
    assert_eq!(2, c.start_week);
    assert_eq!(10, c.end_week);
    assert_eq!(1, c.week_type);
    assert_eq!("#112233", c.color);
    assert_eq!("N", c.note);
    assert_eq!("2,4", c.selected_weeks);
    assert_eq!(Some("2026-10-01".to_string()), c.fixed_date);
    assert!(c.own_time);
    assert_eq!("20:50", c.start_time);
    assert_eq!("22:00", c.end_time);
}

#[test]
fn wakeup_json_room_prefers_position_over_room() {
    let json = r#"{"name":"T","startDate":"2026-09-07","courses":[{"name":"X","position":"P","room":"R"}]}"#;
    assert_eq!("P", parse(json).unwrap().courses[0].room);
    let json2 = r#"{"name":"T","startDate":"2026-09-07","courses":[{"name":"X","room":"R"}]}"#;
    assert_eq!("R", parse(json2).unwrap().courses[0].room);
}

#[test]
fn wakeup_json_no_start_date_falls_back_to_today_not_table_info() {
    // parseWakeUpJson 无 tableInfo.startDate 回退(与分享文本路径不同)
    let json = r#"{"name":"T","tableInfo":{"startDate":"2020-01-01","courses":[]},"courses":[{"name":"X"}]}"#;
    let pr = parse(json).unwrap();
    assert_ne!("2020-01-01", pr.start_date);
}

#[test]
fn wakeup_json_pure_time_list_is_legal_shape() {
    // v1.0.56 T11: 只有 tableInfo.timeList 无 courses → 空课 + periodTable 非空
    let json = r#"{"name":"T","startDate":"2026-09-07","tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"},{"node":2,"startTime":"08:55","endTime":"09:40"}]}}"#;
    let pr = parse(json).unwrap();
    assert!(pr.courses.is_empty());
    let pt = pr.period_table.unwrap();
    assert_eq!(0, pt.source_id);
    assert_eq!("T", pt.name);
    assert_eq!(2, pt.nodes_per_day);
    assert_eq!(
        r#"[{"node":1,"start":"08:00","end":"08:45"},{"node":2,"start":"08:55","end":"09:40"}]"#,
        pr.time_json
    );
}

#[test]
fn wakeup_json_missing_courses_without_time_list_rejected() {
    let json = r#"{"name":"T","startDate":"2026-09-07","tableInfo":{}}"#;
    assert_eq!("找不到 courses 数组", parse(json).unwrap_err().to_string());
}

#[test]
fn wakeup_json_max_week_harvested_from_table_info() {
    let json = r#"{"name":"T","startDate":"2026-09-07","tableInfo":{"maxWeek":19},"courses":[{"name":"X"}]}"#;
    assert_eq!(19, parse(json).unwrap().max_week);
}

// ---- G3: WakeUp JSON 三态(verify-1 甲栏 G3, core-4 minor 递延收口) ----
// 基线真值以本机 jshell 对基线 pin 的 kotlinx-serialization-json-jvm 1.13.0 实测锁定:
// Json { isLenient = true }(ScheduleParser.kt:33), JsonNull.content == "null"(:194),
// JsonTreeReader.readValue: lenient 值走 consumeStringLenient, 数字保留原始字面量。

#[test]
fn wakeup_json_explicit_null_name_reads_literal_null_string() {
    // 显式 null: .jsonPrimitive.content 对 JsonNull 返回字面串 "null", 不落默认名。
    // 探针输出: name=null(kotlinx 1.13.0, JsonNull.content)。
    let json = r#"{"name":null,"startDate":"2026-09-07","courses":[{"name":"X","teacher":null,"color":null,"day":null}]}"#;
    let pr = parse(json).unwrap();
    assert_eq!("null", pr.table_name);
    let c = &pr.courses[0];
    assert_eq!(
        "null", c.teacher,
        "teacher 走 .content, JsonNull → \"null\""
    );
    assert_eq!("null", c.color, "color 走 .content, JsonNull → \"null\"");
    // day 走 intOrZero(): "null".toIntOrNull() = null → 0(显式值不触发外层默认 1)
    assert_eq!(0, c.day);
}

#[test]
fn wakeup_json_explicit_null_table_info_rejected() {
    // tableInfo:null: root["tableInfo"]?.jsonObject 对 JsonNull 抛 IllegalArgumentException
    // ("Element class kotlinx.serialization.json.JsonNull ... is not a JsonObject")。
    // 桌面 get_obj 把 Null 折算成缺省是分歧: 显式 null 必须整表报错。
    let json = r#"{"name":"T","startDate":"2026-09-07","courses":[{"name":"X"}],"tableInfo":null}"#;
    let err = parse(json).unwrap_err();
    assert!(
        err.to_string().contains("not a JsonObject"),
        "tableInfo:null must be rejected like baseline .jsonObject on JsonNull, got: {err}"
    );
}

#[test]
fn wakeup_json_is_lenient_accepts_unquoted_literals() {
    // isLenient=true: 未加引号值/键收为字面量, 数字保原始文本(intOrZero 按 Kotlin 解析)。
    // 探针输出: lenient-name=abc, lenient-course=高数, lenient-day=2,
    // raw-1.50=1.50(intOrNull=null), raw-lead=007(intOrNull=7)。
    // 分派闸(ScheduleParser.kt:130)要求正文含带引号的 "courses"/"tableInfo",
    // 故键保持引号、值未加引号 — isLenient 的收敛面在值侧(consumeStringLenient)。
    let json = r#"{"name":abc,"startDate":"2026-09-07","courses":[{"name":高数,"day":2,"startWeek":007}]}"#;
    let pr = parse(json).unwrap();
    assert_eq!("abc", pr.table_name);
    let c = &pr.courses[0];
    assert_eq!("高数", c.course_name);
    assert_eq!(2, c.day);
    assert_eq!(
        7, c.start_week,
        "007 保原始字面量再走 Kotlin toIntOrNull → 7"
    );
}

// ---- 来源元数据: 全角字符保原样(original 不做全角归一) ----

#[test]
fn source_metadata_keeps_original_full_width_chars() {
    let json = r#"{"name":"T","startDate":"2026-09-07","tableInfo":{"importSourceJson":"来源Ａ","jwSchoolSourceJson":"学校１"},"courses":[{"name":"X"}]}"#;
    let pr = parse(json).unwrap();
    assert_eq!("来源Ａ", pr.import_source_json);
    assert_eq!("学校１", pr.jw_school_source_json);
}

// ---- Sleepy 自家导出 tableInfo.time 原样保真 + 声明节次数不被压掉 ----

#[test]
fn sleepy_time_json_preserved_verbatim_and_declared_nodes_kept() {
    let time =
        r#"[{"node":1,"start":"08:00","end":"08:45"},{"node":12,"start":"21:45","end":"22:30"}]"#;
    let json = format!(
        r#"{{"name":"T","startDate":"2026-09-07","tableInfo":{{"name":"T","startDate":"2026-09-07","maxWeek":20,"nodesPerDay":12,"time":{}}},"courses":[{{"name":"X"}}]}}"#,
        serde_json::to_string(time).unwrap()
    );
    let pr = parse(&json).unwrap();
    assert_eq!(time, pr.time_json);
    assert_eq!(12, pr.nodes_per_day);
    let pt = pr.period_table.unwrap();
    assert_eq!(12, pt.nodes_per_day);
    assert_eq!(time, pt.time_json);
}

// ---- 无损收尾: max(作息声明, 课程到达)(WakeUpShareNodesLosslessTest) ----

#[test]
fn wakeup_share_courses_reach_13_nodes_reported() {
    // 真实分享文本节选(startNode=11 step=3 → 13 节), 无 tableInfo → 不伪造时间
    let detail = r#"%5B%7B%22name%22%3A%22%E8%BF%88%E5%85%8B%E5%B0%94%E9%80%8A-11%232003-3%22%2C%22teacher%22%3A%22%E6%9D%8E%E5%B9%B3%22%2C%22position%22%3A%2211%232003%22%2C%22day%22%3A4%2C%22startNode%22%3A11%2C%22step%22%3A3%2C%22startWeek%22%3A6%2C%22endWeek%22%3A6%2C%22type%22%3A0%2C%22color%22%3A%22%23FF6750A4%22%7D%5D"#;
    let text = format!("【来自Sleepy】\n课程分享：\n\n{{\"name\":\"补实验\",\"startDate\":\"2026-08-31\",\"courseDetailJson\":\"{detail}\"}}");
    let pr = parse(&text).unwrap();
    assert_eq!(1, pr.courses.len());
    assert_eq!(13, pr.nodes_per_day);
    assert!(pr.time_json.is_empty());
    assert_eq!("补实验", pr.table_name);
    assert_eq!("2026-08-31", pr.start_date);
    assert_eq!(11, pr.courses[0].start_node);
    assert_eq!("11#2003", pr.courses[0].room);
    assert_eq!("", pr.courses[0].note);
}

#[test]
fn csv_courses_reach_beyond_time_table_reported() {
    let csv = "课程,教师,教室,星期,节次,周次,开始时间,结束时间\n\
        高数,张三,A101,1,12-13,1-16,,\n\
        体育,李四,操场,2,1-2,1-16,08:00,09:40";
    let pr = parse(csv).unwrap();
    assert_eq!(2, pr.courses.len());
    assert_eq!(13, pr.nodes_per_day);
}

#[test]
fn html_courses_reach_beyond_reported() {
    let html = "<html><body><table>\
        <tr><th>课程</th><th>教师</th><th>教室</th><th>星期</th><th>节次</th><th>周次</th></tr>\
        <tr><td>高数</td><td>张三</td><td>A101</td><td>1</td><td>11-13</td><td>1-16</td></tr>\
        </table></body></html>";
    let pr = parse(html).unwrap();
    assert_eq!(1, pr.courses.len());
    assert_eq!(13, pr.nodes_per_day);
    // HTML 路径不收割作息
    assert!(pr.time_json.is_empty());
}

// ---- 分享文本: startDate 三级回退 + room 只读 position + note 恒空 + color 恒默认 ----

#[test]
fn share_text_start_date_falls_back_to_table_info() {
    // 含 courseDetailJson 才进分享文本路径; startDate 缺失回退 tableInfo.startDate
    let json = r#"【来自Sleepy】课程分享：
{"name":"T","courseDetailJson":"%5B%7B%22name%22%3A%22X%22%7D%5D","tableInfo":{"startDate":"2026-03-02"}}"#;
    let pr = parse(json).unwrap();
    assert_eq!("2026-03-02", pr.start_date);
    assert_eq!(1, pr.courses.len());
    assert_eq!("X", pr.courses[0].course_name);
}

#[test]
fn share_text_courses_raw_room_only_reads_position() {
    // courseDetailJson 解码后数组含 room/note/color — raw 路径 room 只读 position、
    // note 恒空、color 恒默认(基线 parseCourseJsonArrayRaw 怪癖保留)
    let json = r##"{"name":"T","startDate":"2026-09-07","courseDetailJson":"%5B%7B%22name%22%3A%22X%22%2C%22room%22%3A%22R%22%2C%22note%22%3A%22N%22%2C%22color%22%3A%22%23112233%22%7D%5D"}"##;
    let pr = parse(json).unwrap();
    let c = &pr.courses[0];
    assert_eq!("", c.room, "分享文本 raw 路径 room 只读 position");
    assert_eq!("", c.note, "分享文本 raw 路径 note 恒空");
    assert_eq!(
        "#112233", c.color,
        "color 读 obj.color, 缺失才默认(基线 :473)"
    );
}

#[test]
fn share_text_missing_courses_rejected_verbatim() {
    // courseDetailJson 值为 null: 基线 :260 走 .content(JsonNull → 字面 "null"),
    // URLDecoder.decode("null")="null" → parseToJsonElement("null")=JsonNull →
    // .jsonArray 抛 IllegalArgumentException(1.13.0 jshell 实测)。不走 courses 回退链。
    let json = r#"{"name":"T","startDate":"2026-09-07","courseDetailJson":null}"#;
    assert!(parse(json)
        .unwrap_err()
        .to_string()
        .contains("not a JsonArray"));
}

#[test]
fn share_text_own_time_back_compat_no_fields_stays_false() {
    // Issue55OwnTimeRoundTripTest.parser_backCompat: 原生 WakeUp 分享不带 startTime/endTime
    let raw = "【来自Sleepy】课程分享：\n{\"name\":\"T\",\"startDate\":\"2026-09-07\",\"courseDetailJson\":\"%5B%7B%22name%22%3A%22X%22%2C%22day%22%3A1%2C%22startNode%22%3A1%2C%22step%22%3A1%2C%22startWeek%22%3A1%2C%22endWeek%22%3A16%2C%22type%22%3A0%2C%22color%22%3A%22%23FF6750A4%22%2C%22teacher%22%3A%22%22%2C%22position%22%3A%22%22%7D%5D\"}";
    let pr = parse(raw).unwrap();
    let c = &pr.courses[0];
    assert!(!c.own_time);
    assert_eq!("", c.start_time);
    assert_eq!("", c.end_time);
}

// ---- CSV ownTime 四态(Issue55CsvHtmlTextOwnTimeTest) ----

#[test]
fn csv_marker_yes_restores_own_time_and_excluded_from_node_times() {
    let csv = "课程名,教师,教室,星期,节次,周次,类型,开始时间,结束时间,自定义时间\n\
        晚课,李四,C301,3,11-12,1-16,每周,20:50,22:00,是\n\
        高数,张三,A101,1,1-2,1-16,每周,08:00,08:45,否";
    let pr = parse(csv).unwrap();
    assert_eq!(2, pr.courses.len());
    let own = &pr.courses[0];
    assert!(own.own_time);
    assert_eq!("20:50", own.start_time);
    assert_eq!("22:00", own.end_time);
    assert_eq!(3, own.day);
    assert_eq!(11, own.start_node);
    assert_eq!(2, own.step);
    assert_eq!(0, own.week_type, "每周 → type 0");
    let normal = &pr.courses[1];
    assert!(!normal.own_time);
    assert_eq!("", normal.start_time);
    assert!(!pr.time_json.contains("20:50"));
    assert!(!pr.time_json.contains("22:00"));
    assert!(pr.time_json.contains("08:00"));
}

#[test]
fn csv_marker_true_case_insensitive_restores_own_time() {
    let csv = "课程名,教师,教室,星期,节次,周次,开始时间,结束时间,owntime\n\
        夜自习,王五,D404,5,11,1-8,19:00,20:30,True";
    let c = &parse(csv).unwrap().courses[0];
    assert!(c.own_time);
    assert_eq!("19:00", c.start_time);
    assert_eq!("20:30", c.end_time);
}

#[test]
fn csv_marker_one_restores_own_time() {
    let csv = "课程名,教师,教室,星期,节次,周次,类型,开始时间,结束时间,自定义时间\n\
        选修,赵六,E505,7,9-10,2-12,双,14:00,15:30,1";
    let c = &parse(csv).unwrap().courses[0];
    assert!(c.own_time);
    assert_eq!("14:00", c.start_time);
    assert_eq!("15:30", c.end_time);
    assert_eq!(2, c.week_type, "双 → type 2");
}

#[test]
fn csv_no_marker_column_harvests_times_and_own_time_false() {
    let csv = "课程名,教师,教室,星期,节次,周次,类型,开始时间,结束时间\n\
        高数,张三,A101,1,1-2,1-16,每周,08:00,08:45\n\
        晚课,李四,C301,3,11-12,1-16,每周,20:50,22:00";
    let pr = parse(csv).unwrap();
    assert!(pr.courses.iter().all(|c| !c.own_time));
    assert!(pr.time_json.contains("08:00"));
    assert!(pr.time_json.contains("22:00"));
}

#[test]
fn csv_marker_yes_but_invalid_time_range_demotes_to_own_time_false() {
    let csv = "课程名,教师,教室,星期,节次,周次,开始时间,结束时间,自定义时间\n\
        夜课,钱七,F606,4,8,1-4,22:00,20:00,是";
    let c = &parse(csv).unwrap().courses[0];
    assert!(!c.own_time);
    assert_eq!(4, c.day);
}

#[test]
fn csv_single_digit_hour_normalized_to_two_digits() {
    let csv = "课程名,教师,教室,星期,节次,周次,开始时间,结束时间,自定义时间\n\
        早八,孙八,G707,2,1,1-16,8:00,8:45,是";
    let c = &parse(csv).unwrap().courses[0];
    assert_eq!("08:00", c.start_time);
    assert_eq!("08:45", c.end_time);
}

// ---- CSV 缺列文案逐字 ----

#[test]
fn csv_missing_columns_messages_verbatim() {
    // isLikelyCsv 需要课程类键才进 CSV 分支 — "课程名"含"名称"?不含。
    // 用 "course" 命中判别但列名是 "coursecode"(contains name 命中? 无) → name 列找得到吗:
    // findCol("课程名","课程","名称","course","name") — coursecode contains course → 命中。
    // 故用表头 "课名,bar"(含 name? 否; 判别键 hasCourse 需 课程/course/name) → 不进 CSV。
    // 结论: 找不到课程名列 在总分派下不可达(判别键与 findCol 键集重叠), 该文案只锁其余三条。
    assert_eq!(
        "找不到星期列",
        parse("课程,教师\n高数,张三").unwrap_err().to_string()
    );
    assert_eq!(
        "找不到星期列",
        parse("课程,教师\n高数,张三").unwrap_err().to_string()
    );
    assert_eq!(
        "找不到周次列",
        parse("课程,星期\n高数,1").unwrap_err().to_string()
    );
    assert_eq!(
        "找不到节次列（需要 '节次' 或 '开始节数'+'结束节数'）",
        parse("课程,星期,周次\n高数,1,1-16")
            .unwrap_err()
            .to_string()
    );
    // 尾部换行会被入口 trim 剥掉 → 单行不进 CSV; 引号内换行才可达 rows<2 分支
    assert_eq!(
        "CSV 至少需要表头 + 1 行数据",
        parse("课程,教师,星期,节次,\"周\n次\"")
            .unwrap_err()
            .to_string()
    );
}

// ---- CSV 周次多区间展开 + 引号转义 ----

#[test]
fn csv_week_ranges_expand_to_multiple_courses() {
    let csv = "课程,教师,教室,星期,节次,周次\n实验,张三,A101,1,1-2,\"2-5,7-9,11,13\"";
    let pr = parse(csv).unwrap();
    let spans: Vec<(i32, i32)> = pr
        .courses
        .iter()
        .map(|c| (c.start_week, c.end_week))
        .collect();
    assert_eq!(vec![(2, 5), (7, 9), (11, 11), (13, 13)], spans);
}

#[test]
fn csv_quoted_fields_with_escaped_quotes_and_newlines() {
    // "" 转义 + 引号内换行/逗号原样保留
    let csv = "课程,教师,教室,星期,节次,周次\n\"高\"\"数\",\"张\n三\",\"A,101\",1,1-2,1-16";
    let pr = parse(csv).unwrap();
    assert_eq!(1, pr.courses.len());
    assert_eq!("高\"数", pr.courses[0].course_name);
    assert_eq!("张\n三", pr.courses[0].teacher);
    assert_eq!("A,101", pr.courses[0].room);
}

// ---- HTML ownTime ----

#[test]
fn html_marker_yes_restores_own_time() {
    let html = "<table>\
        <tr><td>课程</td><td>教师</td><td>教室</td><td>星期</td><td>节次</td><td>周次</td><td>开始时间</td><td>结束时间</td><td>自定义时间</td></tr>\
        <tr><td>晚课</td><td>李四</td><td>C301</td><td>3</td><td>11-12</td><td>1-16</td><td>20:50</td><td>22:00</td><td>是</td></tr>\
        <tr><td>高数</td><td>张三</td><td>A101</td><td>1</td><td>1-2</td><td>1-16</td><td>08:00</td><td>08:45</td><td></td></tr>\
        </table>";
    let pr = parse(html).unwrap();
    assert_eq!(2, pr.courses.len());
    assert!(pr.courses[0].own_time);
    assert_eq!("20:50", pr.courses[0].start_time);
    assert_eq!("22:00", pr.courses[0].end_time);
    assert!(!pr.courses[1].own_time);
    assert_eq!("导入的 HTML 课表", pr.table_name);
}

#[test]
fn html_no_marker_column_ignores_own_time() {
    let html = "<table>\
        <tr><td>课程</td><td>教师</td><td>教室</td><td>星期</td><td>节次</td><td>周次</td></tr>\
        <tr><td>高数</td><td>张三</td><td>A101</td><td>1</td><td>1-2</td><td>1-16</td></tr>\
        </table>";
    let pr = parse(html).unwrap();
    assert_eq!(1, pr.courses.len());
    assert!(!pr.courses[0].own_time);
}

#[test]
fn html_without_header_falls_back_to_simple_text() {
    // 无表头 → flatten join "\n" 走 parseSimpleText — 每单元格一行, 6 字段行才成活。
    // 构造 6 个 td 恰好一行六列语义不可达(每 td 独立成行), 基线该退化路径在
    // "单元格本身就是完整课程行"时生效: 单 td 内嵌整行文本。
    let html = "<table><tr><td>高数 张三 A101 1 1-2 1-16 0</td></tr></table>";
    let pr = parse(html).unwrap();
    assert_eq!(1, pr.courses.len());
    assert_eq!("高数", pr.courses[0].course_name);
    assert_eq!(0, pr.courses[0].week_type);
}

#[test]
fn html_entities_decoded() {
    let html = "<table>\
        <tr><td>课程</td><td>教师</td><td>教室</td><td>星期</td><td>节次</td><td>周次</td></tr>\
        <tr><td>A&amp;B&nbsp;C</td><td>&quot;张&quot;</td><td>A101</td><td>1</td><td>1-2</td><td>1-16</td></tr>\
        </table>";
    let pr = parse(html).unwrap();
    assert_eq!("A&B C", pr.courses[0].course_name);
    assert_eq!("\"张\"", pr.courses[0].teacher);
}

#[test]
fn html_no_table_rejected_verbatim() {
    assert_eq!(
        "HTML 中未找到表格",
        parse("<html><body>没有表格</body></html>")
            .unwrap_err()
            .to_string()
    );
}

// ---- 文本 ownTime 与类型语义 ----

#[test]
fn text_trailing_two_time_fields_restores_own_time() {
    let c = &parse("晚课\t李四\tC301\t3\t11-12\t1-16\t0\t20:50\t22:00")
        .unwrap()
        .courses[0];
    assert!(c.own_time);
    assert_eq!("20:50", c.start_time);
    assert_eq!("22:00", c.end_time);
}

#[test]
fn text_trailing_single_time_range_restores_own_time() {
    let c = &parse("夜自习\t王五\tD404\t5\t11\t1-8\t0\t19:00-20:30")
        .unwrap()
        .courses[0];
    assert!(c.own_time);
    assert_eq!("19:00", c.start_time);
    assert_eq!("20:30", c.end_time);
}

#[test]
fn text_no_trailing_time_own_time_false() {
    let c = &parse("高数\t张三\tA101\t1\t1-2\t1-16\t0").unwrap().courses[0];
    assert!(!c.own_time);
    assert_eq!("", c.start_time);
    assert_eq!("", c.end_time);
}

#[test]
fn text_trailing_invalid_time_demotes_to_own_time_false() {
    let c = &parse("夜课\t钱七\tF606\t4\t8\t1-4\t0\t25:00-26:00")
        .unwrap()
        .courses[0];
    assert!(!c.own_time);
}

#[test]
fn text_missing_type_defaults_to_3_and_in_week() {
    let text = "<<<SLEEPY-BEGIN>>>\n<<<SLEEPY-TIME-BEGIN>>>\n第1节 08:00-08:45\n<<<SLEEPY-TIME-END>>>\n迈克尔逊-11#2003-3\t李平\t-\t4\t11-13\t6\n<<<SLEEPY-END>>>";
    let pr = parse(text).unwrap();
    assert_eq!(1, pr.courses.len());
    let c = &pr.courses[0];
    assert_eq!(3, c.week_type);
    assert_eq!(6, c.start_week);
    assert_eq!(6, c.end_week);
    assert!(c.in_week(6));
    assert!(!c.in_week(5));
    assert!(!c.in_week(7));
    assert_eq!(
        13, pr.nodes_per_day,
        "max(作息声明 1, 课程到达 13) 无损收尾"
    );
    assert!(pr.time_json.contains("08:00"));
}

#[test]
fn text_explicit_type_0_remains_0() {
    assert_eq!(
        0,
        parse("高数\t张老师\tA101\t1\t1-2\t1-16\t0")
            .unwrap()
            .courses[0]
            .week_type
    );
}

#[test]
fn text_reversed_ranges_sorted_and_day_clamped() {
    let c = &parse("高数\t张三\tA101\t8\t2-1\t16-1").unwrap().courses[0];
    assert_eq!(7, c.day, "day 越界钳到 1..7");
    assert_eq!(1, c.start_node);
    assert_eq!(2, c.step);
    assert_eq!(1, c.start_week);
    assert_eq!(16, c.end_week);
}

#[test]
fn text_markdown_table_stripped() {
    let text = "| **高数** | 张三 | A101 | 1 | 1-2 | 1-16 | 0 |\n|---|---|---|---|---|---|---|";
    let pr = parse(text).unwrap();
    assert_eq!(1, pr.courses.len());
    assert_eq!("高数", pr.courses[0].course_name);
}

#[test]
fn text_dropped_lines_recorded_head_40_chars() {
    let text = "高数 张三 A101 1 1-2 1-16 0\n这是一行垃圾";
    let pr = parse(text).unwrap();
    assert_eq!(1, pr.courses.len());
    assert_eq!(vec!["这是一行垃圾".to_string()], pr.dropped_lines);
}

#[test]
fn text_nothing_parseable_rejected_verbatim() {
    assert_eq!(
        "未能解析任何课程",
        parse("垃圾一行").unwrap_err().to_string()
    );
}

#[test]
fn text_full_width_digits_and_dash_normalized() {
    let text = "高数　张三　A101　１　１－２　１－１６　０";
    let pr = parse(text).unwrap();
    assert_eq!(1, pr.courses[0].day);
    assert_eq!(2, pr.courses[0].step);
    assert_eq!(16, pr.courses[0].end_week);
}

// ---- ICS: 锚点/聚合/轮转(IcsWakeUpImportTest 内联夹具) ----

fn vevent(summary: &str, dt: &str, until: &str, interval: i32, loc: &str, desc: &str) -> String {
    format!(
        "BEGIN:VEVENT\nDTSTAMP:20260824T110751Z\nSUMMARY:{summary}\nDTSTART;TZID=Asia/Shanghai:{dt}T082000\nDTEND;TZID=Asia/Shanghai:{dt}T100000\nRRULE:FREQ=WEEKLY;UNTIL={until}T160000Z;INTERVAL={interval}\nLOCATION:{loc}\nDESCRIPTION:{desc}\nEND:VEVENT"
    )
}

fn real_ics() -> String {
    format!(
        "BEGIN:VCALENDAR\nVERSION:2.0\nPRODID:-//YZune//WakeUpSchedule//EN\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}\nEND:VCALENDAR",
        vevent("算法设计与分析（理论）", "20260831", "20261122", 1, "三教337 王锐", "第1 - 2节\\n三教337\\n王锐"),
        vevent("毛泽东思想和中国特色社会主义理论体系概论（理论）", "20260910", "20260916", 1, "二教B121 赵丽娜", "第5 - 6节\\n二教B121\\n赵丽娜"),
        vevent("毛泽东思想和中国特色社会主义理论体系概论（理论）", "20260924", "20260930", 1, "二教B121 赵丽娜", "第5 - 6节\\n二教B121\\n赵丽娜"),
        vevent("创业基础（理论）", "20260908", "20260914", 1, "二教B203 李力", "第9 - 10节\\n二教B203\\n李力"),
        vevent("创业基础（理论）", "20261013", "20261019", 1, "二教B203 李力", "第9 - 10节\\n二教B203\\n李力"),
        vevent("创业基础（理论）", "20261110", "20261116", 1, "二教B203 李力", "第9 - 10节\\n二教B203\\n李力"),
        vevent("线性代数A3（理论）", "20260911", "20260917", 2, "二教B203 张艳妮", "第1 - 2节\\n二教B203\\n张艳妮"),
        vevent("Linux操作系统课程实训（环节）", "20261221", "20261227", 1, "三教337 辛钢", "第1 - 4节\\n三教337\\n辛钢"),
    )
}

#[test]
fn ics_anchor_is_monday_of_earliest_dtstart() {
    let pr = parse(&real_ics()).unwrap();
    assert_eq!("2026-08-31", pr.start_date);
    // 聚合后行数: 算法1 + 毛概1 + 创业3 + 线代1 + 实训1 = 7(RealUserIcsTest 只锁非空)
    assert_eq!(7, pr.courses.len());
    assert_eq!("导入的 ICS 课表", pr.table_name);
}

#[test]
fn ics_biweekly_two_spaced_events_collapsed_to_type_2() {
    let pr = parse(&real_ics()).unwrap();
    let mg: Vec<_> = pr
        .courses
        .iter()
        .filter(|c| c.course_name.contains("毛泽东"))
        .collect();
    assert_eq!(1, mg.len());
    assert_eq!(2, mg[0].week_type);
    assert_eq!(2, mg[0].start_week);
    assert_eq!(4, mg[0].end_week);
    assert_eq!(4, mg[0].day);
}

#[test]
fn ics_scattered_isolated_weeks_per_segment() {
    let pr = parse(&real_ics()).unwrap();
    let mut cy: Vec<_> = pr
        .courses
        .iter()
        .filter(|c| c.course_name.contains("创业基础"))
        .collect();
    cy.sort_by_key(|c| c.start_week);
    assert_eq!(3, cy.len());
    let starts: Vec<i32> = cy.iter().map(|c| c.start_week).collect();
    assert_eq!(vec![2, 7, 11], starts);
    assert!(cy.iter().all(|c| c.start_week == c.end_week));
    assert!(cy.iter().all(|c| c.week_type == 0));
}

#[test]
fn ics_interval_2_single_event_type_0_documented_quirk() {
    // spans.size==1 分支先命中 → type=0(基线缺陷保留)
    let pr = parse(&real_ics()).unwrap();
    let x: Vec<_> = pr
        .courses
        .iter()
        .filter(|c| c.course_name.contains("线性代数"))
        .collect();
    assert_eq!(1, x.len());
    assert_eq!(2, x[0].start_week);
    assert_eq!(0, x[0].week_type);
}

#[test]
fn ics_single_week_practicum() {
    let pr = parse(&real_ics()).unwrap();
    let s: Vec<_> = pr
        .courses
        .iter()
        .filter(|c| c.course_name.contains("实训"))
        .collect();
    assert_eq!(1, s.len());
    assert_eq!(17, s[0].start_week);
    assert_eq!(17, s[0].end_week);
    assert_eq!(1, s[0].start_node);
    assert_eq!(4, s[0].step);
}

#[test]
fn ics_algo_teacher_and_room_split_from_description() {
    let pr = parse(&real_ics()).unwrap();
    let a = pr
        .courses
        .iter()
        .find(|c| c.course_name.contains("算法"))
        .unwrap();
    assert_eq!("王锐", a.teacher);
    assert_eq!("三教337", a.room);
    assert_eq!(1, a.start_node);
    assert_eq!(2, a.step);
    assert_eq!(1, a.start_week);
    assert_eq!(12, a.end_week, "UNTIL 20261122 对齐回最后发生周 12");
    assert_eq!(0, a.week_type);
    assert!(!a.own_time);
}

// ---- ICS: ownTime 行恢复(Issue55IcsOwnTimeRoundTripTest 导入侧) ----

#[test]
fn ics_own_time_line_restores_own_time() {
    let ics = "BEGIN:VCALENDAR\nVERSION:2.0\nPRODID:-//Sleepy//课程表//ZH\nBEGIN:VEVENT\nUID:1@sleepy\nDTSTAMP:20260922T000000Z\nDTSTART:20260908T205000\nDTEND:20260908T220000\nRRULE:FREQ=WEEKLY;BYDAY=TU;UNTIL=20261222T235959Z\nSUMMARY:OwnTimeCourse\nLOCATION:B201\nDESCRIPTION:第11 - 12节\\nB201\\nProf X\\n20:50-22:00\nEND:VEVENT\nEND:VCALENDAR";
    let pr = parse(ics).unwrap();
    assert_eq!(1, pr.courses.len());
    let c = &pr.courses[0];
    assert!(c.own_time);
    assert_eq!("20:50", c.start_time);
    assert_eq!("22:00", c.end_time);
    assert_eq!(11, c.start_node);
    assert_eq!(2, c.step);
}

#[test]
fn ics_wakeup_native_without_time_line_stays_false() {
    let ics = "BEGIN:VCALENDAR\nVERSION:2.0\nPRODID:-//WakeUpSchedule//Course//CN\nBEGIN:VEVENT\nUID:1@wakeup\nDTSTAMP:20260922T000000Z\nDTSTART:20260908T205000\nDTEND:20260908T220000\nRRULE:FREQ=WEEKLY;BYDAY=TU;UNTIL=20261222T235959Z\nSUMMARY:WakeUpCourse\nLOCATION:教室W\nDESCRIPTION:第11 - 12节\\n教室W\\n王老师\nEND:VEVENT\nEND:VCALENDAR";
    let pr = parse(ics).unwrap();
    let c = &pr.courses[0];
    assert!(!c.own_time);
    assert_eq!("", c.start_time);
    assert_eq!("", c.end_time);
    assert_eq!("王老师", c.teacher);
}

#[test]
fn ics_room_line_clock_pair_does_not_set_own_time() {
    // 修复轮 F2 缺陷锁: 基线 ownTime 只读 descLines[3](ScheduleParser.kt:539-544)。
    // 第三方 ICS 教室行含 HH:mm-HH:mm 不得被判成 ownTime 时间行。
    let ics = "BEGIN:VCALENDAR\nVERSION:2.0\nPRODID:-//ThirdParty//Schedule//CN\nBEGIN:VEVENT\nUID:1@third\nDTSTAMP:20260922T000000Z\nDTSTART:20260908T205000\nDTEND:20260908T220000\nRRULE:FREQ=WEEKLY;BYDAY=TU;UNTIL=20261222T235959Z\nSUMMARY:ThirdPartyCourse\nLOCATION:B201\nDESCRIPTION:第11 - 12节\\nB201(19:00-21:00)\\n王老师\nEND:VEVENT\nEND:VCALENDAR";
    let pr = parse(ics).unwrap();
    let c = &pr.courses[0];
    assert!(!c.own_time, "教室行含钟点对不得置 ownTime");
    assert_eq!("", c.start_time);
    assert_eq!("", c.end_time);
    assert_eq!("B201(19:00-21:00)", c.room);
    assert_eq!("王老师", c.teacher);
}

#[test]
fn ics_time_line_at_index_one_is_not_read_as_own_time() {
    // 基线缺陷保留: exportIcs 教室/教师缺失时时间行落 [1], 基线只读 [3] → 往返丢 ownTime。
    let ics = "BEGIN:VCALENDAR\nVERSION:2.0\nPRODID:-//Sleepy//课程表//ZH\nBEGIN:VEVENT\nUID:1@sleepy\nDTSTAMP:20260922T000000Z\nDTSTART:20260908T205000\nDTEND:20260908T220000\nRRULE:FREQ=WEEKLY;BYDAY=TU;UNTIL=20261222T235959Z\nSUMMARY:PartialCourse\nDESCRIPTION:第11 - 12节\\n20:50-22:00\nEND:VEVENT\nEND:VCALENDAR";
    let pr = parse(ics).unwrap();
    let c = &pr.courses[0];
    assert!(!c.own_time, "基线只读第 4 行, [1] 的时间行按基线缺陷丢弃");
    assert_eq!("", c.start_time);
    assert_eq!("", c.end_time);
}

// ---- ICS: 换教室合并(room 不进键)+ 真双周 ----

#[test]
fn ics_room_not_in_slot_key_merges_contiguous() {
    // 换教室连续两周 → room 不进键 → contiguous 合并 1 行 type0, room 取首 chunk
    let ics = format!(
        "BEGIN:VCALENDAR\n{}\n{}\nEND:VCALENDAR",
        vevent(
            "管理心理学",
            "20260907",
            "20260913",
            1,
            "A101 王",
            "第1 - 2节\\nA101\\n王"
        ),
        vevent(
            "管理心理学",
            "20260914",
            "20260920",
            1,
            "B202 王",
            "第1 - 2节\\nB202\\n王"
        ),
    );
    let pr = parse(&ics).unwrap();
    assert_eq!(1, pr.courses.len());
    assert_eq!(0, pr.courses[0].week_type);
    assert_eq!(1, pr.courses[0].start_week);
    assert_eq!(2, pr.courses[0].end_week);
    assert_eq!("A101", pr.courses[0].room);
}

#[test]
fn ics_room_change_scattered_per_room_run() {
    // 散周换教室(周1 A101 / 周4 B202): 非连续非同奇偶 → room-run 分段各 1 行
    let ics = format!(
        "BEGIN:VCALENDAR\n{}\n{}\nEND:VCALENDAR",
        vevent(
            "管理心理学",
            "20260907",
            "20260913",
            1,
            "A101 王",
            "第1 - 2节\\nA101\\n王"
        ),
        vevent(
            "管理心理学",
            "20260928",
            "20261004",
            1,
            "B202 王",
            "第1 - 2节\\nB202\\n王"
        ),
    );
    let pr = parse(&ics).unwrap();
    assert_eq!(2, pr.courses.len());
    assert_eq!("A101", pr.courses[0].room);
    assert_eq!(1, pr.courses[0].start_week);
    assert_eq!("B202", pr.courses[1].room);
    assert_eq!(4, pr.courses[1].start_week);
    assert!(pr
        .courses
        .iter()
        .all(|c| c.start_week == c.end_week && c.week_type == 0));
}

// ---- ICS: 作息收割(非 NEU 逐事件) ----

#[test]
fn ics_node_times_harvested() {
    let pr = parse(&real_ics()).unwrap();
    assert!(
        pr.time_json
            .contains(r#"{"node":1,"start":"08:20","end":"10:00"}"#),
        "timeJson={}",
        pr.time_json
    );
    assert_eq!(10, pr.nodes_per_day);
}

// ---- NEU 块模型(Ics28NeuPeriodsTest, 真实夹具) ----

fn neu_ics() -> &'static str {
    include_str!("fixtures/android/ics/neu-schedule-2026-2027-1.ics")
}

#[test]
fn neu_ics_events_span_atomic_blocks_not_inflated() {
    let pr = parse(neu_ics()).unwrap();
    let expected: std::collections::BTreeSet<(i32, i32)> =
        [(1, 2), (1, 4), (3, 2), (5, 2), (5, 4), (7, 2), (9, 4)]
            .into_iter()
            .collect();
    let actual: std::collections::BTreeSet<(i32, i32)> =
        pr.courses.iter().map(|c| (c.start_node, c.step)).collect();
    assert_eq!(expected, actual);
}

#[test]
fn neu_ics_timetable_complete_monotonic_and_anchored() {
    let pr = parse(neu_ics()).unwrap();
    assert_eq!(12, pr.nodes_per_day);
    let rows = sleepy_core::time_table::parse_nodes(&pr.time_json);
    let nodes: Vec<i32> = rows.iter().map(|r| r.node).collect();
    assert_eq!((1..=12).collect::<Vec<i32>>(), nodes);
    for w in rows.windows(2) {
        assert!(w[0].start < w[1].start, "node {} start 必须递增", w[1].node);
    }
    for r in &rows {
        assert!(r.start < r.end, "node {} start<end", r.node);
    }
    let anchors = [
        (1, "08:00"),
        (2, "09:40"),
        (3, "10:00"),
        (4, "11:40"),
        (5, "14:00"),
        (6, "15:40"),
        (7, "16:00"),
        (8, "17:40"),
        (9, "18:30"),
        (12, "22:00"),
    ];
    for (node, time) in anchors {
        let r = rows.iter().find(|r| r.node == node).unwrap();
        let actual = if matches!(node, 1 | 3 | 5 | 7 | 9) {
            r.start
        } else {
            r.end
        };
        assert_eq!(time, actual.format("%H:%M").to_string(), "node {node}");
    }
}

#[test]
fn undeclared_fields_follow_the_input_for_native_json_and_ics() {
    use sleepy_core::format::native_parser::TableField;
    use std::collections::BTreeSet;

    let native = parse("#sleepy-v1\nC高数|2|1-2").unwrap();
    assert_eq!(
        BTreeSet::from([TableField::Name, TableField::StartDate, TableField::MaxWeek]),
        native.undeclared
    );

    let declared = r#"{"name":"表","startDate":"2026-03-02","courses":[{"name":"高数","teacher":"张三","position":"A101","day":1,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0}]}"#;
    assert!(parse(declared).unwrap().undeclared.is_empty());
    let blank_name = declared.replacen(r#""name":"表""#, r#""name":" ""#, 1);
    assert_eq!(
        BTreeSet::from([TableField::Name]),
        parse(&blank_name).unwrap().undeclared
    );

    let ics = "BEGIN:VCALENDAR\nVERSION:2.0\nPRODID:-//Sleepy//课程表//ZH\nBEGIN:VEVENT\nUID:1@sleepy\nDTSTAMP:20260922T000000Z\nDTSTART:20260908T205000\nDTEND:20260908T220000\nRRULE:FREQ=WEEKLY;BYDAY=TU;UNTIL=20261222T235959Z\nSUMMARY:OwnTimeCourse\nLOCATION:B201\nDESCRIPTION:第11 - 12节\\nB201\\nProf X\\n20:50-22:00\nEND:VEVENT\nEND:VCALENDAR";
    assert_eq!(
        BTreeSet::from([TableField::Name]),
        parse(ics).unwrap().undeclared
    );
    let named = parse(&ics.replace("VERSION:2.0\n", "VERSION:2.0\nX-WR-CALNAME:秋季\n")).unwrap();
    assert_eq!("秋季", named.table_name);
    assert!(named.undeclared.is_empty());
}
