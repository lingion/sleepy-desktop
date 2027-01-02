//! 课程编辑批: CourseOccurrence.kt(b356e2349 全 99 行)直译。
//! 编辑批新落模型 — 后续全 app 共享时可提升 core, 本批零 core 改动(控制器裁决)。
//! 上游单点(只读消费, 禁复制):
//! - 调休投影/反查 = sleepy_core::prefs::holiday::{courses_for_date, course_date_for_date};
//! - 冲突明细 = screens::schedule::conflict::{draft_conflict_details, format_detail};
//! - 周次/日期 = sleepy_core::date_utils;
//! - 归组键/认亲 = sleepy_jw::pipeline::new_table::{import_name_key, normalized_import_groups,
//!   known_name_to_group_id}(与 core native_parser 私有同名口径若分叉, 记档不修 core)。

use chrono::{Datelike, NaiveDate};
use indexmap::IndexMap;
use sleepy_core::date_utils::{current_week, date_of_week, semester_status, SemesterStatus};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::holiday::{course_date_for_date, courses_for_date, HolidayTransferEntry};

use crate::screens::schedule::conflict::{draft_conflict_details, format_detail};

/// CourseOccurrence(:8-12): 标识落库的那一次课, 独立于其投影星期/节次。
#[derive(Debug, Clone, PartialEq)]
pub struct CourseOccurrence {
    pub course: Course,
    pub source_date: NaiveDate,
    pub display_date: NaiveDate,
}

fn weekday(date: NaiveDate) -> i32 {
    date.weekday().number_from_monday() as i32
}

/// mergeMatchingRows(:16-47): 仅当精确教学周能并成一行时合并同容重复行。
/// 分桶键 = copy(id=0, startWeek=0, endWeek=0, type=0) 的全字段相等。
pub fn merge_matching_rows(rows: &[Course]) -> Vec<Course> {
    // groupBy 保序: IndexMap 以首次出现序建桶, values 保持入序。
    let mut buckets: IndexMap<String, Vec<Course>> = IndexMap::new();
    for row in rows {
        buckets
            .entry(bucket_key(row))
            .or_default()
            .push(row.clone());
    }
    let mut out: Vec<Course> = Vec::new();
    for matching in buckets.values() {
        let first = &matching[0];
        if first.fixed_date.is_some() || sleepy_core::format::kotlin_is_blank(&first.group_id) {
            out.extend(matching.iter().cloned());
            continue;
        }
        let mut result: Vec<Course> = matching.to_vec();
        result.sort_by(|a, b| a.start_week.cmp(&b.start_week).then(a.id.cmp(&b.id)));
        let mut changed = true;
        while changed {
            changed = false;
            'search: for i in 0..result.len() {
                for j in (i + 1)..result.len() {
                    if let Some(merged) = merge_two(&result[i], &result[j]) {
                        result[i] = merged;
                        result.remove(j);
                        changed = true;
                        break 'search;
                    }
                }
            }
        }
        out.extend(result);
    }
    out
}

/// 分桶键: 除 id/startWeek/endWeek/type 外全字段(含 selectedWeeks/fixedDate)。
/// 用 JSON 序列化做全字段相等键(core Course 派生 PartialEq, 此处取稳定串)。
fn bucket_key(row: &Course) -> String {
    let mut k = row.clone();
    k.id = 0;
    k.start_week = 0;
    k.end_week = 0;
    k.week_type = 0;
    serde_json::to_string(&k).unwrap_or_default()
}

fn weeks_of(row: &Course) -> Vec<i32> {
    (row.start_week..=row.end_week)
        .filter(|&w| row.in_week(w))
        .collect()
}

/// merge(:21-32): 周集不相交且并集能被某 type 的区间精确表达才合并;
/// retained = id>0 取最小 id, 否则取先出现者(minBy 稳定)。
fn merge_two(left: &Course, right: &Course) -> Option<Course> {
    let left_weeks = weeks_of(left);
    let right_weeks = weeks_of(right);
    if left_weeks.is_empty()
        || right_weeks.is_empty()
        || left_weeks.iter().any(|w| right_weeks.contains(w))
    {
        return None;
    }
    let mut weeks: Vec<i32> = left_weeks.clone();
    weeks.extend(right_weeks.iter().copied());
    weeks.sort_unstable();
    weeks.dedup();
    let retained = if id_rank(left) <= id_rank(right) {
        left
    } else {
        right
    };
    let mut candidate = retained.clone();
    candidate.start_week = left.start_week.min(right.start_week);
    candidate.end_week = left.end_week.max(right.end_week);
    let mut types: Vec<i32> = vec![retained.week_type];
    for t in [0, 1, 2] {
        if !types.contains(&t) {
            types.push(t);
        }
    }
    for t in types {
        let mut row = candidate.clone();
        row.week_type = t;
        if weeks_of(&row) == weeks {
            return Some(row);
        }
    }
    None
}

fn id_rank(c: &Course) -> i64 {
    if c.id > 0 {
        c.id
    } else {
        i64::MAX
    }
}

/// resolve(:49-54): fixedDate 优先解析; 否则调休反查; 当天被调走 → None。
pub fn resolve(
    course: &Course,
    date: NaiveDate,
    transfers: &[HolidayTransferEntry],
) -> Option<CourseOccurrence> {
    let source = match &course.fixed_date {
        Some(s) => NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()?,
        None => course_date_for_date(date, transfers)?,
    };
    Some(CourseOccurrence {
        course: course.clone(),
        source_date: source,
        display_date: date,
    })
}

/// without(:57-68): 恰好移除一个实际教学周, 保留单双周与其余字段。
/// fixedDate 行要求 sourceDate 逐字相等, 返回空; 否则拆前后两段, 首段保留原 id。
pub fn without(course: &Course, source_date: NaiveDate, start_date: &str) -> Vec<Course> {
    if let Some(fixed) = &course.fixed_date {
        assert_eq!(fixed, &source_date.format("%Y-%m-%d").to_string());
        return Vec::new();
    }
    let week = current_week(start_date, source_date);
    assert!(course.day == weekday(source_date) && course.in_week(week));
    let ranges: [(i32, i32); 2] = [(course.start_week, week - 1), (week + 1, course.end_week)];
    let mut rows: Vec<Course> = Vec::new();
    for (lo, hi) in ranges {
        let weeks: Vec<i32> = (lo..=hi).filter(|&w| course.in_week(w)).collect();
        if weeks.is_empty() {
            continue;
        }
        let mut row = course.clone();
        row.start_week = weeks[0];
        row.end_week = weeks[weeks.len() - 1];
        rows.push(row);
    }
    for (index, row) in rows.iter_mut().enumerate() {
        row.id = if index == 0 { course.id } else { 0 };
    }
    rows
}

/// atDate(:70-75): 投影到指定日期的单次行; require 学期内; fixed 时写 fixedDate。
pub fn at_date(course: &Course, date: NaiveDate, table: &TimeTable, fixed: bool) -> Course {
    assert_eq!(
        semester_status(&table.start_date, table.max_week, date),
        SemesterStatus::InRange
    );
    let week = current_week(&table.start_date, date);
    let mut row = course.clone();
    row.id = 0;
    row.table_id = table.id;
    row.day = weekday(date);
    row.start_week = week;
    row.end_week = week;
    row.week_type = 0;
    row.fixed_date = if fixed {
        Some(date.format("%Y-%m-%d").to_string())
    } else {
        None
    };
    row
}

/// dates(:78-80): 保存预览与冲突检测共用的日期集, 含跨周调休目标日。
pub fn dates(table: &TimeTable, transfers: &[HolidayTransferEntry]) -> Vec<NaiveDate> {
    let mut all: Vec<NaiveDate> = Vec::new();
    for week in 1..=table.max_week {
        for day in 1..=7 {
            all.push(date_of_week(&table.start_date, week, day));
        }
    }
    all.extend(transfers.iter().map(|t| t.target_date));
    all.sort_unstable();
    all.dedup();
    all
}

/// conflictDetails(:82-98): 逐日投影草稿/存量, 外部冲突 + 草稿内部冲突,
/// 格式化为 "$date · $detail", 全列表去重保序。
pub fn conflict_details(
    drafts: &[Course],
    stored: &[Course],
    table: &TimeTable,
    transfers: &[HolidayTransferEntry],
    day_names: &[&str],
    template: &str,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for date in dates(table, transfers) {
        let week = current_week(&table.start_date, date);
        let project = |rows: &[Course]| -> Vec<Course> {
            courses_for_date(date, &table.start_date, table.max_week, rows, transfers)
                .into_iter()
                .map(|mut c| {
                    c.day = weekday(date);
                    c.start_week = week;
                    c.end_week = week;
                    c.week_type = 0;
                    c
                })
                .collect()
        };
        let incoming = project(drafts);
        let existing = project(stored);
        let mut details = draft_conflict_details(&incoming, &existing, day_names, &table.time_json);
        for (i, row) in incoming.iter().enumerate() {
            details.extend(draft_conflict_details(
                std::slice::from_ref(row),
                &incoming[i + 1..],
                day_names,
                &table.time_json,
            ));
        }
        for d in details {
            out.push(format!(
                "{} · {}",
                date.format("%Y-%m-%d"),
                format_detail(&d, template)
            ));
        }
    }
    // distinct 保序。
    let mut seen: Vec<String> = Vec::new();
    let mut deduped: Vec<String> = Vec::new();
    for line in out {
        if !seen.contains(&line) {
            seen.push(line.clone());
            deduped.push(line);
        }
    }
    deduped
}

// ---- 归组键/认亲: 只读转发 jw 单点(禁第二份实现) ----

/// importNameKey 转发(NewTableImport.kt:63-64)。
pub fn import_name_key(course_name: &str) -> String {
    sleepy_jw::pipeline::new_table::import_name_key(course_name)
}

/// normalizedImportGroups 转发(NewTableImport.kt:43-61)。
pub fn normalized_import_groups(
    courses: &[Course],
    known_name_to_group: &IndexMap<String, String>,
) -> Vec<Course> {
    sleepy_jw::pipeline::new_table::normalized_import_groups(courses, known_name_to_group)
}

/// knownNameToGroupId 转发(NewTableImport.kt:71-79)。
pub fn known_name_to_group_id(existing_rows: &[Course]) -> IndexMap<String, String> {
    sleepy_jw::pipeline::new_table::known_name_to_group_id(existing_rows)
}
