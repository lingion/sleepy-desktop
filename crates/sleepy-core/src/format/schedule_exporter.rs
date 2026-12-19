//! ScheduleExporter.kt(b356e2349, 223 行)1:1 移植:
//! exportWakeUpJson / exportWakeUpShareText / exportIcs(含非空 transfers 调休分支)。
//! kotlinx prettyPrint = 4 空格缩进 + ": " 分隔; 手写保序渲染(serde_json 默认字母序不可用)。
//! transfers 分支(修复批 B1 / G5)消费本 crate 单点: course_occurrence::occurrence_dates
//! (CourseOccurrences.dates :78-80) + prefs::holiday::courses_for_date(:121-126)。

use chrono::{DateTime, Datelike, NaiveDate, Timelike, Utc};
use serde_json::Value;

use super::{kotlin_is_blank, kotlin_trim, monday_of};
use crate::model::{Course, TimeTable};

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
    Obj(Vec<(&'static str, J)>),
    Arr(Vec<J>),
}

fn render(j: &J, level: usize) -> String {
    let pad = "    ".repeat(level);
    let inner = "    ".repeat(level + 1);
    match j {
        J::Str(s) => serde_json::to_string(s).unwrap(),
        J::Int(n) => n.to_string(),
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

/// 课程对象键序(:29-48): name,teacher,position,day,startNode,step,startWeek,endWeek,type,
/// [selectedWeeks 非空白],[fixedDate 非 null],color,[startTime,endTime ownTime 三连]。
/// 注意与 WakeUpShareClient.buildScheduleJson 不同: 这里不写 note, 写 color/selectedWeeks/fixedDate。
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
    s.replace('\\', "\\\\")
        .replace(',', "\\,")
        .replace(';', "\\;")
        .replace('\n', "\\n")
}

/// "HH:mm" → "HHmmss": 去冒号 trim 后长度恰 4 补 "00", 否则原样(怪癖保留, :202-208)。
fn compact_time(hhmm: &str) -> String {
    let no_colon = hhmm.replace(':', "");
    let t = kotlin_trim(&no_colon);
    if t.chars().count() == 4 {
        format!("{t}00")
    } else {
        t.to_string()
    }
}

/// (:210-222) 作息 JSON → [(startCompact, endCompact)]; 任何异常 → 空表。
/// 元素非对象 / start 非 primitive → ClassCastException → 整表空。
fn parse_node_times(json_str: &str) -> Vec<(String, String)> {
    let Ok(Value::Array(arr)) = serde_json::from_str::<Value>(json_str) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for obj in &arr {
        let Some(o) = obj.as_object() else {
            return Vec::new();
        };
        let content = |key: &str| -> Option<String> {
            match o.get(key) {
                None => Some("00:00".into()),
                Some(Value::Null) => Some("null".into()),
                Some(Value::String(s)) => Some(s.clone()),
                Some(Value::Bool(b)) => Some(b.to_string()),
                Some(Value::Number(n)) => Some(n.to_string()),
                Some(_) => None, // 复合值 cast JsonPrimitive 失败
            }
        };
        let (Some(start), Some(end)) = (content("start"), content("end")) else {
            return Vec::new();
        };
        let pad = |s: String| {
            let c = s.replace(':', "");
            if c.chars().count() == 4 {
                format!("{c}00")
            } else {
                c
            }
        };
        out.push((pad(start), pad(end)));
    }
    out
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
/// 用空 transfers 委托保留, 调休入口走 export_ics_at 四参版。
pub fn export_ics(table: &TimeTable, courses: &[Course]) -> Result<String, ExportError> {
    export_ics_at(table, courses, Utc::now())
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
/// transfers 非空走基线 :121-126 逐日投影: CourseOccurrences.dates 全集 ×
/// coursesForDate(date), 每行 copy(fixedDate = date.toString()) → 后续共享事件循环
/// 走 fixedDate 单事件(无 RRULE, UID 追加 -{fixedDate} 后缀)。
pub fn export_ics_at_with_transfers(
    table: &TimeTable,
    courses: &[Course],
    transfers: &[crate::prefs::holiday::HolidayTransferEntry],
    now: DateTime<Utc>,
) -> Result<String, ExportError> {
    let mut sb = String::new();
    sb.push_str("BEGIN:VCALENDAR\n");
    sb.push_str("VERSION:2.0\n");
    sb.push_str("PRODID:-//Sleepy//课程表//ZH\n");
    sb.push_str("CALSCALE:GREGORIAN\n");
    sb.push_str("METHOD:PUBLISH\n");
    sb.push_str(&format!("X-WR-CALNAME:{}\n", table.name));

    // 学期起始日规范化为周一(导入数据可能非周一, 直接 plusDays(day-1) 会整体偏移)
    let start = monday_of(strict_date(&table.start_date)?);
    let node_times = parse_node_times(&table.time_json);
    let stamp = dtstamp(&now);

    // 基线 :121-126: transfers 空 → 原课程列表; 非空 → 逐日投影并标注 fixedDate。
    let projected: Vec<Course>;
    let exported: &[Course] = if transfers.is_empty() {
        courses
    } else {
        projected = crate::course_occurrence::occurrence_dates(table, transfers)
            .iter()
            .flat_map(|date| {
                crate::prefs::holiday::courses_for_date(
                    *date,
                    &table.start_date,
                    table.max_week,
                    courses,
                    transfers,
                )
                .into_iter()
                .map(|mut c| {
                    c.fixed_date = Some(date.format("%Y-%m-%d").to_string());
                    c
                })
                .collect::<Vec<Course>>()
            })
            .collect();
        &projected
    };

    for c in exported {
        // 单双周按起止周奇偶选第一个实际发生周; 无实际发生周整课跳过
        let first_week = match c.week_type {
            1 => {
                if c.start_week % 2 == 1 {
                    c.start_week
                } else {
                    c.start_week + 1
                }
            }
            2 => {
                if c.start_week % 2 == 0 {
                    c.start_week
                } else {
                    c.start_week + 1
                }
            }
            _ => c.start_week,
        };
        if first_week > c.end_week {
            continue;
        }

        let (start_date, end_date) = match &c.fixed_date {
            Some(fd) => {
                let d = strict_date(fd)?;
                (d, d)
            }
            None => (
                start
                    + chrono::Duration::weeks((first_week - 1) as i64)
                    + chrono::Duration::days((c.day - 1) as i64),
                start
                    + chrono::Duration::weeks((c.end_week - 1) as i64)
                    + chrono::Duration::days((c.day - 1) as i64),
            ),
        };

        // ownTime 课程用自身自定义时间, 否则按节次反查(越界含负下标 → 默认)
        let get = |idx: i32| -> Option<&(String, String)> {
            if idx < 0 {
                None
            } else {
                node_times.get(idx as usize)
            }
        };
        let (start_time, end_time) =
            if c.own_time && !kotlin_is_blank(&c.start_time) && !kotlin_is_blank(&c.end_time) {
                (compact_time(&c.start_time), compact_time(&c.end_time))
            } else {
                (
                    get(c.start_node - 1)
                        .map(|p| p.0.clone())
                        .unwrap_or_else(|| "080000".into()),
                    get(c.start_node + c.step - 2)
                        .map(|p| p.1.clone())
                        .unwrap_or_else(|| "090000".into()),
                )
            };

        let day_compact = start_date.format("%Y%m%d").to_string();
        let dt_start = format!("{day_compact}T{start_time}");
        let dt_end = format!("{day_compact}T{end_time}");

        let by_day = match c.day {
            1 => Some("MO"),
            2 => Some("TU"),
            3 => Some("WE"),
            4 => Some("TH"),
            5 => Some("FR"),
            6 => Some("SA"),
            7 => Some("SU"),
            _ => None,
        };
        let interval = if c.week_type == 1 || c.week_type == 2 {
            ";INTERVAL=2"
        } else {
            ""
        };
        let until = format!(";UNTIL={}T235959Z", end_date.format("%Y%m%d"));

        sb.push_str("BEGIN:VEVENT\n");
        let fd_suffix = c
            .fixed_date
            .as_ref()
            .map(|fd| format!("-{fd}"))
            .unwrap_or_default();
        sb.push_str(&format!(
            "UID:{}-{}{fd_suffix}@sleepy\n",
            c.id,
            java_string_hash(&c.course_name)
        ));
        sb.push_str(&format!("DTSTAMP:{stamp}\n"));
        sb.push_str(&format!("DTSTART:{dt_start}\n"));
        sb.push_str(&format!("DTEND:{dt_end}\n"));
        if c.fixed_date.is_some() {
            // 具体日期是单事件(含调休 occurrence), 不写 RRULE
        } else if let Some(bd) = by_day {
            sb.push_str(&format!("RRULE:FREQ=WEEKLY;BYDAY={bd}{interval}{until}\n"));
        } else {
            sb.push_str(&format!("RRULE:FREQ=WEEKLY{interval}{until}\n"));
        }
        sb.push_str(&format!("SUMMARY:{}\n", escape_ics(&c.course_name)));
        if !kotlin_is_blank(&c.room) {
            sb.push_str(&format!("LOCATION:{}\n", escape_ics(&c.room)));
        }
        // v7.10.16k 无损闭环: DESCRIPTION = 第X - Y节[\n教室][\n教师][\nHH:mm-HH:mm](字面 \n)
        let own_line =
            if c.own_time && !kotlin_is_blank(&c.start_time) && !kotlin_is_blank(&c.end_time) {
                format!("\\n{}-{}", c.start_time, c.end_time)
            } else {
                String::new()
            };
        sb.push_str(&format!(
            "DESCRIPTION:第{} - {}节{}{}{own_line}\n",
            c.start_node,
            c.start_node + c.step - 1,
            if kotlin_is_blank(&c.room) {
                String::new()
            } else {
                format!("\\n{}", escape_ics(&c.room))
            },
            if kotlin_is_blank(&c.teacher) {
                String::new()
            } else {
                format!("\\n{}", escape_ics(&c.teacher))
            },
        ));
        sb.push_str("END:VEVENT\n");
    }
    sb.push_str("END:VCALENDAR\n");
    Ok(sb)
}
