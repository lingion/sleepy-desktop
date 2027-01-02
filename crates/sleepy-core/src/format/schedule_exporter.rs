//! ScheduleExporter.kt(b356e2349, 223 行)1:1 移植:
//! exportWakeUpJson / exportWakeUpShareText / exportIcs(含非空 transfers 调休分支)。
//! kotlinx prettyPrint = 4 空格缩进 + ": " 分隔; 手写保序渲染(serde_json 默认字母序不可用)。
//! transfers 分支(修复批 B1 / G5)消费本 crate 单点: course_occurrence::occurrence_dates
//! (CourseOccurrences.dates :78-80) + prefs::holiday::courses_for_date(:121-126)。

use std::collections::HashMap;

use chrono::{DateTime, Datelike, NaiveDate, Timelike, Utc};

use super::{kotlin_is_blank, kotlin_trim, monday_of};
use crate::model::{encode_selected_weeks, Course, TimeTable};

/// 导出失败(基线在 LocalDate.parse 抛异常处返回 Err)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportError {
    /// table.startDate / course.fixedDate 非严格 ISO 日期
    InvalidDate(String),
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExportError::InvalidDate(s) => write!(f, "非法日期: {s}"),
        }
    }
}

impl std::error::Error for ExportError {}

// ---- 保序 pretty JSON 渲染(kotlinx prettyPrint 形态) ----

enum J {
    Str(String),
    Int(i64),
    Bool(bool),
    Obj(Vec<(&'static str, J)>),
    Arr(Vec<J>),
}

fn render(j: &J, level: usize) -> String {
    let pad = "    ".repeat(level);
    let inner = "    ".repeat(level + 1);
    match j {
        J::Str(s) => serde_json::to_string(s).unwrap(),
        J::Int(n) => n.to_string(),
        J::Bool(b) => b.to_string(),
        J::Obj(fields) => {
            if fields.is_empty() {
                return "{}".into();
            }
            let body: Vec<String> = fields
                .iter()
                .map(|(k, v)| format!("{inner}\"{k}\": {}", render(v, level + 1)))
                .collect();
            format!("{{\n{}\n{pad}}}", body.join(",\n"))
        }
        J::Arr(items) => {
            if items.is_empty() {
                return "[]".into();
            }
            let body: Vec<String> = items
                .iter()
                .map(|v| format!("{inner}{}", render(v, level + 1)))
                .collect();
            format!("[\n{}\n{pad}]", body.join(",\n"))
        }
    }
}

/// 课程对象键序(对位安卓 v1.1.3 ScheduleExporter): name,teacher,position,day,startNode,step,startWeek,endWeek,type,
/// [selectedWeeks 非空白],[fixedDate 非 null],color,[colorMode 非 0],[note 非空白],[alias 非空白],[isIrregularNode 为真],
/// [startTime,endTime ownTime 三连]。WakeUp JSON 与分享文本共用此对象。
fn course_json(c: &Course) -> J {
    let mut fields: Vec<(&'static str, J)> = vec![
        ("name", J::Str(c.course_name.clone())),
        ("teacher", J::Str(c.teacher.clone())),
        ("position", J::Str(c.room.clone())),
        ("day", J::Int(c.day as i64)),
        ("startNode", J::Int(c.start_node as i64)),
        ("step", J::Int(c.step as i64)),
        ("startWeek", J::Int(c.start_week as i64)),
        ("endWeek", J::Int(c.end_week as i64)),
        ("type", J::Int(c.week_type as i64)),
    ];
    if !kotlin_is_blank(&c.selected_weeks) {
        fields.push(("selectedWeeks", J::Str(c.selected_weeks.clone())));
    }
    if let Some(fd) = &c.fixed_date {
        fields.push(("fixedDate", J::Str(fd.clone())));
    }
    fields.push(("color", J::Str(c.color.clone())));
    if c.color_mode != 0 {
        fields.push(("colorMode", J::Int(c.color_mode as i64)));
    }
    if !kotlin_is_blank(&c.note) {
        fields.push(("note", J::Str(c.note.clone())));
    }
    if !kotlin_is_blank(&c.alias) {
        fields.push(("alias", J::Str(c.alias.clone())));
    }
    if c.is_irregular_node {
        fields.push(("isIrregularNode", J::Bool(true)));
    }
    // issue#55: ownTime 且两时间非空白才写覆盖钟点, 丢了导入端退化成按节次定位
    if c.own_time && !kotlin_is_blank(&c.start_time) && !kotlin_is_blank(&c.end_time) {
        fields.push(("startTime", J::Str(c.start_time.clone())));
        fields.push(("endTime", J::Str(c.end_time.clone())));
    }
    J::Obj(fields)
}

/// 导出 WakeUp 兼容 JSON(:26-68)。根键序 name,startDate,tableInfo,courses。
pub fn export_wakeup_json(table: &TimeTable, courses: &[Course]) -> String {
    let obj = J::Obj(vec![
        ("name", J::Str(table.name.clone())),
        ("startDate", J::Str(table.start_date.clone())),
        (
            "tableInfo",
            J::Obj(vec![
                ("name", J::Str(table.name.clone())),
                ("startDate", J::Str(table.start_date.clone())),
                ("maxWeek", J::Int(table.max_week as i64)),
                ("nodesPerDay", J::Int(table.nodes_per_day as i64)),
                ("time", J::Str(table.time_json.clone())),
                ("importSourceJson", J::Str(table.import_source_json.clone())),
                (
                    "jwSchoolSourceJson",
                    J::Str(table.jw_school_source_json.clone()),
                ),
            ]),
        ),
        ("courses", J::Arr(courses.iter().map(course_json).collect())),
    ]);
    render(&obj, 0)
}

/// Java URLEncoder.encode(s, "UTF-8"): 保留 a-zA-Z0-9 . - * _, 空格转 +, 其余 %XX 大写。
/// 与 crypto::android_quote(JS encodeURIComponent 系, 保留 ~ 且 * 转义)不同 — 分享文本走 Java 语义。
fn java_url_encode(s: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::new();
    for ch in s.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '*' | '_') {
            out.push(ch);
        } else if ch == ' ' {
            out.push('+');
        } else {
            let mut buf = [0u8; 4];
            for b in ch.encode_utf8(&mut buf).as_bytes() {
                out.push('%');
                out.push(HEX[(b >> 4) as usize] as char);
                out.push(HEX[(b & 0xF) as usize] as char);
            }
        }
    }
    out
}

/// 导出 WakeUp 分享文本(:71-110): 前缀 + pretty JSON 根 name,startDate,courseDetailJson,tableInfo。
pub fn export_wakeup_share_text(table: &TimeTable, courses: &[Course]) -> String {
    let arr = J::Arr(courses.iter().map(course_json).collect());
    let encoded = java_url_encode(&render(&arr, 0));
    let root = J::Obj(vec![
        ("name", J::Str(table.name.clone())),
        ("startDate", J::Str(table.start_date.clone())),
        ("courseDetailJson", J::Str(encoded)),
        (
            "tableInfo",
            J::Obj(vec![
                ("importSourceJson", J::Str(table.import_source_json.clone())),
                (
                    "jwSchoolSourceJson",
                    J::Str(table.jw_school_source_json.clone()),
                ),
            ]),
        ),
    ]);
    format!("【来自Sleepy】\n课程分享：\n\n{}", render(&root, 0))
}

// ---- ICS ----

/// Java String.hashCode: UTF-16 码元 h = 31*h + c, 32 位回绕。
fn java_string_hash(s: &str) -> i32 {
    let mut h: u32 = 0;
    for u in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(u as u32);
    }
    h as i32
}

/// 严格 ISO yyyy-MM-dd(java.time.LocalDate.parse 语义, 拒 2026-9-7)。
fn strict_date(s: &str) -> Result<NaiveDate, ExportError> {
    if s.len() != 10 {
        return Err(ExportError::InvalidDate(s.into()));
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| ExportError::InvalidDate(s.into()))
}

fn escape_ics(s: &str) -> String {
    s.replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\\', "\\\\")
        .replace(',', "\\,")
        .replace(';', "\\;")
        .replace('\n', "\\n")
}

/// "HH:mm" → "HHmmss": 去冒号 trim 后长度恰 4 补 "00", 否则原样(怪癖保留, :202-208)。
fn compact_time(hhmm: &str) -> String {
    let no_colon = hhmm.replace(':', "");
    let t = kotlin_trim(&no_colon);
    if t.encode_utf16().count() == 4 {
        format!("{t}00")
    } else {
        t.to_string()
    }
}

/// 节次号 → (开始, 结束) 的 ICS 时间(HHmmss)。按节次号查表而非数组下标; 同号取最后一条。作息异常 → 空表。
fn parse_node_times(json_str: &str) -> HashMap<i32, (String, String)> {
    crate::time_table::parse_nodes(json_str)
        .into_iter()
        .map(|n| {
            (
                n.node,
                (
                    n.start.format("%H%M%S").to_string(),
                    n.end.format("%H%M%S").to_string(),
                ),
            )
        })
        .collect()
}

/// Java ZonedDateTime.toString 经 strip 非[0-9TZ] + take(15) + "Z"(:172)。
/// 整分(秒=0 纳秒=0)Java 省略秒段 → strip 后仅 14 位, take(15) 连尾 Z 一起保留,
/// 再追加 Z → 双 Z 怪癖, 1:1 保留。其余形态 take(15) 恰截 yyyyMMddTHHmmss。
fn dtstamp(now: &DateTime<Utc>) -> String {
    let mut s = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}",
        now.year(),
        now.month(),
        now.day(),
        now.hour(),
        now.minute()
    );
    if now.second() != 0 || now.nanosecond() != 0 {
        s.push_str(&format!(":{:02}", now.second()));
    }
    s.push('Z');
    let stripped: String = s
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == 'T' || *c == 'Z')
        .collect();
    format!("{}Z", stripped.chars().take(15).collect::<String>())
}

/// 导出 ICS(:113-196), 生产入口取当前 UTC 时刻。
/// 基线签名 exportIcs(table, courses, transfers = emptyList()) — 默认参数面
/// 用空 transfers 委托保留, 调休入口走 export_ics_at_with_transfers 四参版。
pub fn export_ics(table: &TimeTable, courses: &[Course]) -> Result<String, ExportError> {
    Ok(calendar_file(table, courses, &[], Utc::now)?.content)
}

/// 确定时刻版(DTSTAMP 可测试), 空 transfers 主路径。
/// 基线默认参数 transfers = emptyList() 的桌面对位: 三参签名保持既有调用面,
/// 调休入口走 [export_ics_at_with_transfers]。
pub fn export_ics_at(
    table: &TimeTable,
    courses: &[Course],
    now: DateTime<Utc>,
) -> Result<String, ExportError> {
    export_ics_at_with_transfers(table, courses, &[], now)
}

/// 四参全量版(基线 exportIcs(table, courses, transfers) :113)。
/// transfers 非空时逐日投影: CourseOccurrences.dates 全集 × coursesForDate(date), 每次写一条单次事件
/// (无 RRULE, UID 追加 -{日期} 后缀); 只有本来就带 fixedDate 的课才写 X-SLEEPY-FIXED-DATE 标记。
pub fn export_ics_at_with_transfers(
    table: &TimeTable,
    courses: &[Course],
    transfers: &[crate::prefs::holiday::HolidayTransferEntry],
    now: DateTime<Utc>,
) -> Result<String, ExportError> {
    Ok(calendar_file(table, courses, transfers, || now)?.content)
}

pub struct CalendarFile {
    pub content: String,
    pub events: usize,
    pub skipped: usize,
}

/// 单个事件的写出参数。时间戳由调用方在写入前各取一次, 与安卓每个事件调用一次 now() 的次序一致。
struct Event<'a> {
    course: &'a Course,
    date: NaiveDate,
    rrule: Option<String>,
    uid_suffix: String,
    extra: Vec<String>,
    stamp: String,
}

/// 保存和分享共用同一份 ICS 文本，保存对话框另需事件计数。
/// events 为实际写出的事件数; skipped 为没写出任何事件的课程数。
pub fn calendar_file(
    table: &TimeTable,
    courses: &[Course],
    transfers: &[crate::prefs::holiday::HolidayTransferEntry],
    mut now: impl FnMut() -> DateTime<Utc>,
) -> Result<CalendarFile, ExportError> {
    let mut events = 0;
    let mut skipped = 0;
    let mut sb = String::new();
    append_folded(&mut sb, "BEGIN:VCALENDAR");
    append_folded(&mut sb, "VERSION:2.0");
    append_folded(&mut sb, "PRODID:-//Sleepy//课程表//ZH");
    append_folded(&mut sb, "CALSCALE:GREGORIAN");
    append_folded(&mut sb, "METHOD:PUBLISH");
    append_folded(
        &mut sb,
        &format!("X-WR-CALNAME:{}", escape_ics(&table.name)),
    );
    append_folded(
        &mut sb,
        &format!("X-SLEEPY-START-DATE:{}", table.start_date),
    );
    append_folded(&mut sb, &format!("X-SLEEPY-MAX-WEEK:{}", table.max_week));

    // 学期起始日规范化为周一(应用约定 day=1 对应周一;导入数据可能非周一,直接 plusDays(day-1) 会整体偏移)
    let start = monday_of(strict_date(&table.start_date)?);
    let node_times = parse_node_times(&table.time_json);
    let date_of = |week: i32, day: i32| {
        start
            + chrono::Duration::weeks((week - 1) as i64)
            + chrono::Duration::days((day - 1) as i64)
    };

    if transfers.is_empty() {
        for c in courses {
            let before = events;
            let explicit = if c.week_type == 3 {
                c.explicit_weeks()
            } else {
                None
            };
            if let Some(fixed) = &c.fixed_date {
                let ev = Event {
                    course: c,
                    date: strict_date(fixed)?,
                    rrule: None,
                    uid_suffix: format!("-{fixed}"),
                    extra: vec![format!("X-SLEEPY-FIXED-DATE:{fixed}")],
                    stamp: dtstamp(&now()),
                };
                write_event(&mut sb, &node_times, ev);
                events += 1;
            } else if let Some(mut weeks) = explicit {
                // type=3 显式周集: 逐周写单次事件(日期按学期起算的周次定位), 周集合编码后记入 X-SLEEPY-WEEKS
                weeks.sort_unstable();
                let marker = format!(
                    "X-SLEEPY-WEEKS:{}",
                    escape_ics(&encode_selected_weeks(&weeks))
                );
                for week in weeks {
                    let ev = Event {
                        course: c,
                        date: date_of(week, c.day),
                        rrule: None,
                        uid_suffix: format!("-w{week}"),
                        extra: vec![marker.clone()],
                        stamp: dtstamp(&now()),
                    };
                    write_event(&mut sb, &node_times, ev);
                    events += 1;
                }
            } else {
                // 单双周(type=1 单周/2 双周)按起止周奇偶选第一个实际发生周
                let first_week = match c.week_type {
                    1 => {
                        if c.start_week % 2 == 1 {
                            c.start_week
                        } else {
                            c.start_week.wrapping_add(1)
                        }
                    }
                    2 => {
                        if c.start_week % 2 == 0 {
                            c.start_week
                        } else {
                            c.start_week.wrapping_add(1)
                        }
                    }
                    _ => c.start_week,
                };
                // 起止周奇偶不符导致无实际发生周时跳过,避免生成错误事件
                if first_week <= c.end_week {
                    let by_day = match c.day {
                        1 => ";BYDAY=MO",
                        2 => ";BYDAY=TU",
                        3 => ";BYDAY=WE",
                        4 => ";BYDAY=TH",
                        5 => ";BYDAY=FR",
                        6 => ";BYDAY=SA",
                        7 => ";BYDAY=SU",
                        _ => "",
                    };
                    // 单双周加 INTERVAL=2 表示隔周重复
                    let interval = if c.week_type == 1 || c.week_type == 2 {
                        ";INTERVAL=2"
                    } else {
                        ""
                    };
                    let until = format!(
                        ";UNTIL={}T235959Z",
                        date_of(c.end_week, c.day).format("%Y%m%d")
                    );
                    let ev = Event {
                        course: c,
                        date: date_of(first_week, c.day),
                        rrule: Some(format!("RRULE:FREQ=WEEKLY{by_day}{interval}{until}")),
                        uid_suffix: String::new(),
                        extra: Vec::new(),
                        stamp: dtstamp(&now()),
                    };
                    write_event(&mut sb, &node_times, ev);
                    events += 1;
                }
            }
            if events == before {
                skipped += 1;
            }
        }
    } else {
        // 有调休: 调休后的实际日期逐次写出, 不写 RRULE; 只有本来就指定日期的课带固定日期标记
        for date in crate::course_occurrence::occurrence_dates(table, transfers) {
            for c in crate::prefs::holiday::courses_for_date(
                date,
                &table.start_date,
                table.max_week,
                courses,
                transfers,
            ) {
                let extra = if c.fixed_date.is_some() {
                    vec![format!("X-SLEEPY-FIXED-DATE:{date}")]
                } else {
                    Vec::new()
                };
                let ev = Event {
                    course: &c,
                    date,
                    rrule: None,
                    uid_suffix: format!("-{date}"),
                    extra,
                    stamp: dtstamp(&now()),
                };
                write_event(&mut sb, &node_times, ev);
                events += 1;
            }
        }
    }
    append_folded(&mut sb, "END:VCALENDAR");
    Ok(CalendarFile {
        content: sb,
        events,
        skipped,
    })
}

/// 写出一条 VEVENT。行序: UID, DTSTAMP, DTSTART, DTEND, RRULE(可无), SUMMARY, LOCATION(非空白才写), DESCRIPTION,
/// X-SLEEPY-TEACHER, X-SLEEPY-NOTE, OWN-TIME(自定义时间才写), NO-TIME(兜底时间才写), 附加行, END:VEVENT。
fn write_event(sb: &mut String, node_times: &HashMap<i32, (String, String)>, ev: Event<'_>) {
    let c = ev.course;
    let own = c.own_time && !kotlin_is_blank(&c.start_time) && !kotlin_is_blank(&c.end_time);
    // ownTime 课程用自身自定义时间, 否则按节次号反查(作息表可能稀疏或含第 0 节)
    let node_start = node_times.get(&c.start_node).map(|p| p.0.clone());
    let node_end = node_times.get(&c.end_node()).map(|p| p.1.clone());
    let missing = !own && (node_start.is_none() || node_end.is_none());
    let (start_time, end_time) = match (own, node_start, node_end) {
        (true, _, _) => (compact_time(&c.start_time), compact_time(&c.end_time)),
        (false, Some(start), Some(end)) => (start, end),
        // 兜底时间不是真实作息, 回导时不得收进节次表
        _ => ("080000".to_string(), "090000".to_string()),
    };
    let ymd = ev.date.format("%Y%m%d").to_string();
    append_folded(sb, "BEGIN:VEVENT");
    append_folded(
        sb,
        &format!(
            "UID:{}-{}{}@sleepy",
            c.id,
            java_string_hash(&c.course_name),
            ev.uid_suffix
        ),
    );
    append_folded(sb, &format!("DTSTAMP:{}", ev.stamp));
    append_folded(sb, &format!("DTSTART:{ymd}T{start_time}"));
    append_folded(sb, &format!("DTEND:{ymd}T{end_time}"));
    if let Some(rrule) = &ev.rrule {
        append_folded(sb, rrule);
    }
    append_folded(sb, &format!("SUMMARY:{}", escape_ics(&c.course_name)));
    if !kotlin_is_blank(&c.room) {
        append_folded(sb, &format!("LOCATION:{}", escape_ics(&c.room)));
    }
    // DESCRIPTION 布局固定为 节次\n教室\n教师[\n时间], 空项保留空行, 与 WakeUp 按行号读取一致
    let own_time_line = if own {
        format!("\\n{}-{}", c.start_time, c.end_time)
    } else {
        String::new()
    };
    append_folded(
        sb,
        &format!(
            "DESCRIPTION:第{} - {}节\\n{}\\n{}{}",
            c.start_node,
            c.end_node(),
            escape_ics(&c.room),
            escape_ics(&c.teacher),
            own_time_line
        ),
    );
    append_folded(sb, &format!("X-SLEEPY-TEACHER:{}", escape_ics(&c.teacher)));
    append_folded(sb, &format!("X-SLEEPY-NOTE:{}", escape_ics(&c.note)));
    if own {
        append_folded(sb, "X-SLEEPY-OWN-TIME:TRUE");
    }
    if missing {
        append_folded(sb, "X-SLEEPY-NO-TIME:TRUE");
    }
    for line in &ev.extra {
        append_folded(sb, line);
    }
    append_folded(sb, "END:VEVENT");
}

/// RFC 5545: 行尾 CRLF, 单行超过 75 字节时折行(续行以空格开头且计入 75 字节), 不拆开字符。
fn append_folded(sb: &mut String, text: &str) {
    let mut bytes = 0;
    for ch in text.chars() {
        let size = ch.len_utf8();
        if bytes + size > 75 {
            sb.push_str("\r\n ");
            bytes = 1;
        }
        sb.push(ch);
        bytes += size;
    }
    sb.push_str("\r\n");
}

#[cfg(test)]
mod calendar_tests {
    use super::*;
    use chrono::TimeZone;

    fn table() -> TimeTable {
        TimeTable {
            name: "秋".into(),
            start_date: "2026-09-09".into(),
            max_week: 5,
            time_json: r#"[{"node":3,"start":"10:00","end":"11:00"},{"node":1,"start":"08:00","end":"08:45"}]"#.into(),
            ..TimeTable::default()
        }
    }

    fn course() -> Course {
        Course {
            id: 7,
            course_name: "A".into(),
            end_week: 5,
            ..Course::default()
        }
    }

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 9, 1, 0, 0, 0).unwrap()
    }

    /// 物理行以 CRLF 分隔, 头部 8 行之后为事件部分; 末尾空串与 split 语义一致保留。
    fn event_lines(content: &str) -> Vec<&str> {
        content.split("\r\n").skip(8).collect()
    }

    #[test]
    fn contiguous_weekly_type0_exports_every_week() {
        let c = Course {
            week_type: 0,
            end_week: 4,
            day: 5,
            ..course()
        };
        let file = calendar_file(&table(), &[c], &[], now).unwrap();
        assert_eq!(
            event_lines(&file.content),
            [
                "BEGIN:VEVENT",
                "UID:7-65@sleepy",
                "DTSTAMP:20260901T0000ZZ",
                "DTSTART:20260911T080000",
                "DTEND:20260911T084500",
                "RRULE:FREQ=WEEKLY;BYDAY=FR;UNTIL=20261002T235959Z",
                "SUMMARY:A",
                "DESCRIPTION:第1 - 1节\\n\\n",
                "X-SLEEPY-TEACHER:",
                "X-SLEEPY-NOTE:",
                "END:VEVENT",
                "END:VCALENDAR",
                "",
            ]
        );
    }

    #[test]
    fn single_week_type1_shifts_to_next_odd_week_and_sets_interval() {
        let c = Course {
            week_type: 1,
            start_week: 2,
            end_week: 7,
            day: 3,
            start_node: 4,
            ..course()
        };
        let file = calendar_file(&table(), &[c], &[], now).unwrap();
        assert_eq!(
            event_lines(&file.content),
            [
                "BEGIN:VEVENT",
                "UID:7-65@sleepy",
                "DTSTAMP:20260901T0000ZZ",
                "DTSTART:20260923T080000",
                "DTEND:20260923T090000",
                "RRULE:FREQ=WEEKLY;BYDAY=WE;INTERVAL=2;UNTIL=20261021T235959Z",
                "SUMMARY:A",
                "DESCRIPTION:第4 - 4节\\n\\n",
                "X-SLEEPY-TEACHER:",
                "X-SLEEPY-NOTE:",
                "X-SLEEPY-NO-TIME:TRUE",
                "END:VEVENT",
                "END:VCALENDAR",
                "",
            ]
        );
    }

    /// type=3 显式周集: 每个周次各写一条单次事件, 周次去重、升序, 周集合记入 X-SLEEPY-WEEKS。
    #[test]
    fn explicit_weeks_write_one_single_event_per_week_with_marker() {
        let c = Course {
            week_type: 3,
            selected_weeks: "4,2,2,6".into(),
            ..course()
        };
        let file = calendar_file(&table(), &[c], &[], now).unwrap();
        assert_eq!((file.events, file.skipped), (2, 0));
        assert_eq!(
            event_lines(&file.content),
            [
                "BEGIN:VEVENT",
                "UID:7-65-w2@sleepy",
                "DTSTAMP:20260901T0000ZZ",
                "DTSTART:20260914T080000",
                "DTEND:20260914T084500",
                "SUMMARY:A",
                "DESCRIPTION:第1 - 1节\\n\\n",
                "X-SLEEPY-TEACHER:",
                "X-SLEEPY-NOTE:",
                "X-SLEEPY-WEEKS:2\\,4",
                "END:VEVENT",
                "BEGIN:VEVENT",
                "UID:7-65-w4@sleepy",
                "DTSTAMP:20260901T0000ZZ",
                "DTSTART:20260928T080000",
                "DTEND:20260928T084500",
                "SUMMARY:A",
                "DESCRIPTION:第1 - 1节\\n\\n",
                "X-SLEEPY-TEACHER:",
                "X-SLEEPY-NOTE:",
                "X-SLEEPY-WEEKS:2\\,4",
                "END:VEVENT",
                "END:VCALENDAR",
                "",
            ]
        );
    }

    #[test]
    fn fixed_date_course_is_single_event_with_fixed_date_marker_and_escaped_fields() {
        let teacher = "教师".repeat(20);
        let c = Course {
            course_name: "A,;\\\n课".into(),
            fixed_date: Some("2026-09-12".into()),
            room: "东,一;楼".into(),
            teacher: format!("{teacher}\n乙"),
            own_time: true,
            start_time: "08:15".into(),
            end_time: "10:30".into(),
            step: 2,
            ..course()
        };
        let stamp = Utc.with_ymd_and_hms(2026, 9, 1, 12, 34, 56).unwrap();
        let file = calendar_file(&table(), &[c], &[], || stamp).unwrap();
        // 折行后逐行还原: 去掉 CRLF+空格 的折行即得到完整逻辑行
        let unfolded = file.content.replace("\r\n ", "");
        let lines: Vec<&str> = unfolded.split("\r\n").skip(8).collect();
        let description = format!(r"DESCRIPTION:第1 - 2节\n东\,一\;楼\n{teacher}\n乙\n08:15-10:30");
        let teacher_line = format!("X-SLEEPY-TEACHER:{teacher}\\n乙");
        assert_eq!(
            lines,
            [
                "BEGIN:VEVENT",
                "UID:7-1903411968-2026-09-12@sleepy",
                "DTSTAMP:20260901T123456Z",
                "DTSTART:20260912T081500",
                "DTEND:20260912T103000",
                r"SUMMARY:A\,\;\\\n课",
                r"LOCATION:东\,一\;楼",
                description.as_str(),
                teacher_line.as_str(),
                "X-SLEEPY-NOTE:",
                "X-SLEEPY-OWN-TIME:TRUE",
                "X-SLEEPY-FIXED-DATE:2026-09-12",
                "END:VEVENT",
                "END:VCALENDAR",
                "",
            ]
        );
    }

    #[test]
    fn even_weeks_use_first_matching_date_and_missing_node_defaults() {
        let c = Course {
            week_type: 2,
            day: 3,
            start_node: 4,
            ..course()
        };
        // 单周起止区间内无实际发生周(偶数周起始 1、止 1), 整课跳过并计入 skipped。
        let empty = Course {
            week_type: 2,
            end_week: 1,
            ..course()
        };
        let file = calendar_file(&table(), &[empty, c], &[], now).unwrap();
        assert_eq!((file.events, file.skipped), (1, 1));
        assert_eq!(
            event_lines(&file.content),
            [
                "BEGIN:VEVENT",
                "UID:7-65@sleepy",
                "DTSTAMP:20260901T0000ZZ",
                "DTSTART:20260916T080000",
                "DTEND:20260916T090000",
                "RRULE:FREQ=WEEKLY;BYDAY=WE;INTERVAL=2;UNTIL=20261007T235959Z",
                "SUMMARY:A",
                "DESCRIPTION:第4 - 4节\\n\\n",
                "X-SLEEPY-TEACHER:",
                "X-SLEEPY-NOTE:",
                "X-SLEEPY-NO-TIME:TRUE",
                "END:VEVENT",
                "END:VCALENDAR",
                "",
            ]
        );
    }

    #[test]
    fn transferred_explicit_weeks_use_source_week_and_target_date() {
        let transfer = crate::prefs::holiday::HolidayTransferEntry {
            source_date: NaiveDate::from_ymd_opt(2026, 9, 7).unwrap(),
            target_date: NaiveDate::from_ymd_opt(2026, 9, 19).unwrap(),
            segment_id: "h".into(),
        };
        let c = Course {
            week_type: 3,
            selected_weeks: "1,3".into(),
            ..course()
        };
        let mut times = [now(), now() + chrono::Duration::seconds(1)].into_iter();
        let file = calendar_file(&table(), &[c], &[transfer], || times.next().unwrap()).unwrap();
        assert_eq!(
            file.content
                .lines()
                .filter(|line| line.starts_with("DTSTAMP:")
                    || line.starts_with("DTSTART:")
                    || line.starts_with("UID:"))
                .collect::<Vec<_>>(),
            [
                "UID:7-65-2026-09-19@sleepy",
                "DTSTAMP:20260901T0000ZZ",
                "DTSTART:20260919T080000",
                "UID:7-65-2026-09-21@sleepy",
                "DTSTAMP:20260901T000001Z",
                "DTSTART:20260921T080000",
            ]
        );
    }
}
