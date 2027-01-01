//! 每日/明日汇总议程纯函数 (基线 b356e2349):
//! widget/notification/DailyScheduleSummary.kt (:21-35) + DailyAgenda.kt (:33-86)
//! + DailyAgendaLoader.kt 抑制语义 (:24)。文案兜底串来自 strings.xml :1225/:1229/:910。
//!   desktop-1 批产出; core 侧 screens/widgets 批可直接消费本模块。

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::time_table::parse_nodes;
use std::collections::{BTreeMap, BTreeSet};

fn format_hm(time: NaiveTime) -> String {
    use chrono::Timelike;
    format!("{:02}:{:02}", time.hour(), time.minute())
}

/// Java LocalTime.toString: omit zero seconds; fractions use 3, 6 or 9 digits.
/// Kept within agenda formatting so timetable grids retain their own time format.
fn format_agenda_time(time: NaiveTime) -> String {
    use chrono::Timelike;
    let mut text = format!("{:02}:{:02}", time.hour(), time.minute());
    let nanos = time.nanosecond();
    if time.second() != 0 || nanos != 0 {
        text.push_str(&format!(":{:02}", time.second()));
        if nanos != 0 {
            if nanos.is_multiple_of(1_000_000) {
                text.push_str(&format!(".{:03}", nanos / 1_000_000));
            } else if nanos.is_multiple_of(1_000) {
                text.push_str(&format!(".{:06}", nanos / 1_000));
            } else {
                text.push_str(&format!(".{nanos:09}"));
            }
        }
    }
    text
}

/// Kotlin Char.isWhitespace — core-5 收敛后表名 trim 消费 core 公共谓词单点
/// (真源 = sleepy_core::format, JDK17 oracle 冻结表), 本地副本已删。
use sleepy_core::format::kotlin_char_is_whitespace;

/// 单表课程 (DailyTableCourses :8)。
#[derive(Debug, Clone, PartialEq)]
pub struct DailyTableCourses {
    pub table: TimeTable,
    pub courses: Vec<Course>,
}

/// 汇总条目 (DailyScheduleEntry :10-14)。
#[derive(Debug, Clone, PartialEq)]
pub struct DailyScheduleEntry {
    pub table: TimeTable,
    pub course: Course,
    pub start_time: Option<NaiveTime>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DailyScheduleSummary {
    pub entries: Vec<DailyScheduleEntry>,
}

/// buildDailyScheduleSummary :21-35: 开始时间 None 排最后 (稳定排序), 自定义时间覆盖节次。
pub fn build_daily_schedule_summary(tables: &[DailyTableCourses]) -> DailyScheduleSummary {
    let mut entries: Vec<DailyScheduleEntry> = tables
        .iter()
        .flat_map(|t| {
            let nodes = parse_nodes(&t.table.time_json);
            t.courses.iter().map(move |course| {
                let start_time = if course.own_time
                    && !crate::theme::course_color::kotlin_is_blank(&course.start_time)
                {
                    parse_local_time(&course.start_time)
                } else {
                    nodes
                        .iter()
                        .find(|n| n.node == course.start_node)
                        .map(|n| n.start)
                };
                DailyScheduleEntry {
                    table: t.table.clone(),
                    course: course.clone(),
                    start_time,
                }
            })
        })
        .collect();
    // compareBy { startTime == null }.thenBy { startTime }: None 最后, Some 升序。
    entries.sort_by(|a, b| match (a.start_time, b.start_time) {
        (None, None) => std::cmp::Ordering::Equal,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(_), None) => std::cmp::Ordering::Less,
        (Some(x), Some(y)) => x.cmp(&y),
    });
    DailyScheduleSummary { entries }
}

/// java.time.LocalTime.parse 容错口径: `HH:mm[:ss[.f]]`, 坏值 None。
fn parse_local_time(raw: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(raw, "%H:%M:%S%.f")
        .or_else(|_| NaiveTime::parse_from_str(raw, "%H:%M"))
        .ok()
}

/// DailyAgendaItem (:10-21) + DailyAgenda (:23-30)。
#[derive(Debug, Clone, PartialEq)]
pub struct DailyAgendaItem {
    pub sources: Vec<DailyScheduleEntry>,
    pub end_time: Option<NaiveTime>,
}

impl DailyAgendaItem {
    pub fn first(&self) -> &DailyScheduleEntry {
        &self.sources[0]
    }

    /// timeText :13-15 (`08:00–09:00`)。
    pub fn time_text(&self, unknown_time: &str) -> String {
        match self.first().start_time {
            Some(start) => format!(
                "{}{}",
                format_agenda_time(start),
                self.end_time
                    .map(|e| format!("–{}", format_agenda_time(e)))
                    .unwrap_or_default()
            ),
            None => unknown_time.to_string(),
        }
    }

    /// notificationLine :16-20 (`08:00 · Math · 101〔Table 1／Table 2〕`)。
    pub fn notification_line(
        &self,
        unknown_time: &str,
        unknown_room: &str,
        source_labels: &BTreeMap<i64, String>,
    ) -> String {
        let source = self
            .sources
            .iter()
            .filter_map(|e| source_labels.get(&e.table.id).cloned())
            .collect::<Vec<_>>()
            .join("／");
        let start = self
            .first()
            .start_time
            .map(format_hm)
            .unwrap_or_else(|| unknown_time.to_string());
        let room = if crate::theme::course_color::kotlin_is_blank(&self.first().course.room) {
            unknown_room.to_string()
        } else {
            self.first().course.room.clone()
        };
        format!(
            "{start} · {} · {room}{}",
            self.first().course.course_name,
            if source.is_empty() {
                String::new()
            } else {
                format!("〔{source}〕")
            }
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DailyAgenda {
    pub date: NaiveDate,
    pub items: Vec<DailyAgendaItem>,
    pub source_tables: Vec<TimeTable>,
}

impl DailyAgenda {
    pub fn notification_sources(&self, unknown_table: &str) -> BTreeMap<i64, String> {
        notification_source_labels(&self.source_tables, unknown_table)
    }

    /// 参与条目去重后的课表数 (:25)。
    pub fn table_count(&self) -> usize {
        let ids: BTreeSet<i64> = self
            .items
            .iter()
            .flat_map(|i| i.sources.iter().map(|s| s.table.id))
            .collect();
        ids.len()
    }

    /// preview :26-29, limit>0; 返回 (可见, 隐藏数)。
    pub fn preview(&self, limit: usize) -> (Vec<&DailyAgendaItem>, usize) {
        assert!(limit > 0, "preview limit must be positive");
        (
            self.items.iter().take(limit).collect(),
            self.items.len().saturating_sub(limit),
        )
    }
}

/// buildDailyAgenda :33-65: 同身份跨表合并 (同名同起止/教室/老师), 同表绝不合并。
pub fn build_daily_agenda(
    date: NaiveDate,
    summary: &DailyScheduleSummary,
    source_tables: &[TimeTable],
) -> DailyAgenda {
    #[derive(Debug, Clone, PartialEq, Eq, Hash)]
    struct Identity {
        date: NaiveDate,
        start: NaiveTime,
        end: NaiveTime,
        name: String,
        room: String,
        teacher: String,
    }
    let mut groups: Vec<DailyAgendaItem> = Vec::new();
    let mut identities: std::collections::HashMap<Identity, Vec<usize>> =
        std::collections::HashMap::new();
    for entry in &summary.entries {
        let course = &entry.course;
        let end = if course.own_time {
            parse_local_time(&course.end_time)
        } else {
            parse_nodes(&entry.table.time_json)
                .into_iter()
                .find(|n| n.node == course.start_node + course.step - 1)
                .map(|n| n.end)
        };
        let start = entry.start_time;
        let identity = match (start, end) {
            (Some(start), Some(end))
                if end > start
                    && !crate::theme::course_color::kotlin_is_blank(&course.course_name)
                    && !crate::theme::course_color::kotlin_is_blank(&course.room) =>
            {
                Some(Identity {
                    date,
                    start,
                    end,
                    name: course.course_name.clone(),
                    room: course.room.clone(),
                    teacher: course.teacher.clone(),
                })
            }
            _ => None,
        };
        let index = identity.as_ref().and_then(|id| {
            identities.get(id).and_then(|indexes| {
                indexes.iter().copied().find(|i| {
                    groups[*i]
                        .sources
                        .iter()
                        .all(|s| s.table.id != entry.table.id)
                })
            })
        });
        match index {
            None => {
                if let Some(id) = identity {
                    identities.entry(id).or_default().push(groups.len());
                }
                groups.push(DailyAgendaItem {
                    sources: vec![entry.clone()],
                    end_time: end,
                });
            }
            Some(i) => {
                groups[i].sources.push(entry.clone());
            }
        }
    }
    DailyAgenda {
        date,
        items: groups,
        source_tables: source_tables.to_vec(),
    }
}

/// notificationSourceLabels :68-82: 单表 → 空 map; 名字去重加 ` #id`;
/// 超 16 字符保留首 8 + … + 尾 7 (按 code point)。
pub fn notification_source_labels(
    tables: &[TimeTable],
    unknown_table: &str,
) -> BTreeMap<i64, String> {
    let mut distinct: Vec<&TimeTable> = Vec::new();
    for table in tables {
        if distinct.iter().all(|t| t.id != table.id) {
            distinct.push(table);
        }
    }
    if distinct.len() <= 1 {
        return BTreeMap::new();
    }
    let shorten = |name: &str| {
        let points: Vec<char> = name.chars().collect();
        if points.len() <= 16 {
            name.to_string()
        } else {
            let head: String = points[..8].iter().collect();
            let tail: String = points[points.len() - 7..].iter().collect();
            format!("{head}…{tail}")
        }
    };
    let mut labels: BTreeMap<i64, String> = distinct
        .iter()
        .map(|t| {
            // :71 name.trim().ifBlank; trim/isBlank 皆 Kotlin Char.isWhitespace 口径
            // (含 NBSP/2007/202F, 不含 NEL), 走 theme course_color 单点谓词 (JDK 核验)。
            let name = t.name.trim_matches(kotlin_char_is_whitespace);
            let name = if name.is_empty() { unknown_table } else { name };
            (t.id, shorten(name))
        })
        .collect();
    loop {
        let values: Vec<String> = labels.values().cloned().collect();
        let unique: BTreeSet<&String> = values.iter().collect();
        if unique.len() == values.len() {
            break;
        }
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for value in &values {
            *counts.entry(value.clone()).or_insert(0) += 1;
        }
        for (id, name) in labels.iter_mut() {
            if counts.get(name).copied().unwrap_or(0) > 1 {
                *name = format!("{name} #{id}");
            }
        }
    }
    labels
}

/// dailyNotificationLifetime :85-86: 下一个本地午夜, 至少 1ms。
pub fn daily_notification_lifetime_ms(now: NaiveDateTime, next_midnight: NaiveDateTime) -> i64 {
    (next_midnight - now).num_milliseconds().max(1)
}
