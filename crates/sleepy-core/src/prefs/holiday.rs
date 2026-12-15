//! HolidayRange.kt(b356e2349)HolidayRangeOps 全域直译 — 数据类、编解码、
//! 聚合/合并/集合展开、调休映射查询与互斥写入。全部纯函数, 无 Context/网络。
//!
//! 解析口径(core-5 修复 core-2 三处偏差): org.json 宽容词法(wakeup::compat::
//! orgjson, 单引号/尾逗号/数字 optString 强转)、Java ofPattern("yyyy-MM-dd")
//! SMART 日期(单位月日拒/2月31钳到月末)、Kotlin isBlank(JDK 空白集)。

use std::collections::BTreeSet;

use chrono::{Datelike, NaiveDate};
use serde_json::{json, Value};

use crate::date_utils::{current_week, parse_pattern_date, semester_status, SemesterStatus};
use crate::format::kotlin_is_blank;
use crate::model::Course;
use crate::wakeup::compat::orgjson;

/// HolidayManager.TYPE_PUBLIC_HOLIDAY
pub const TYPE_PUBLIC_HOLIDAY: &str = "public_holiday";
/// HolidayManager.TYPE_TRANSFER_WORKDAY
pub const TYPE_TRANSFER_WORKDAY: &str = "transfer_workday";
/// 用户删除段的哨兵类型: 该段整体抹掉。
pub const REMOVED: &str = "removed";

/// 用户可编辑的节假日段 (连续日期范围)。
#[derive(Debug, Clone, PartialEq)]
pub struct HolidayRange {
    pub id: String,
    pub name: String,
    pub start_date: NaiveDate,
    pub end_date: NaiveDate,
    pub kind: String,
    /// 被本段替换/删除的网络段首日标识 "holiday:<date>"/"workday:<date>"; None=纯新增。
    pub source_key: Option<String>,
}

/// issue#44 调休映射: 放假日 → 该天的课调到哪个补班日去上。
#[derive(Debug, Clone, PartialEq)]
pub struct HolidayTransferEntry {
    pub source_date: NaiveDate,
    pub target_date: NaiveDate,
    pub segment_id: String,
}

/// HolidayManager.HolidayEntry: 带名称的节假日/补班日逐日条目。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HolidayEntry {
    pub date: NaiveDate,
    pub name: String,
    pub kind: String,
}

/// newId(): SecureRandom 4 字节 → 8 位小写 hex。uuid v4 随机源对位。
pub fn new_id() -> String {
    let bytes = uuid::Uuid::new_v4().into_bytes();
    bytes[..4].iter().map(|b| format!("{b:02x}")).collect()
}

/// aggregateSegments: 网络逐日条目 → 连续段。按 name+type 相同 + 日期连续聚合;
/// 输入乱序先按 date 稳定排序; 返回按 startDate 排序。
pub fn aggregate_segments(entries: &[HolidayEntry]) -> Vec<HolidayRange> {
    let mut sorted: Vec<&HolidayEntry> = entries.iter().collect();
    sorted.sort_by_key(|e| e.date);
    let mut result: Vec<HolidayRange> = Vec::new();
    for e in sorted {
        let extend = result.last().is_some_and(|last| {
            last.name == e.name && last.kind == e.kind && last.end_date.succ_opt() == Some(e.date)
        });
        if extend {
            result.last_mut().unwrap().end_date = e.date;
        } else {
            result.push(HolidayRange {
                id: new_id(),
                name: e.name.clone(),
                start_date: e.date,
                end_date: e.date,
                kind: e.kind.clone(),
                source_key: None,
            });
        }
    }
    result
}

/// MergeResult: active=生效段, removed=被用户删除的网络段。
#[derive(Debug, Clone, PartialEq)]
pub struct MergeResult {
    pub active: Vec<HolidayRange>,
    pub removed: Vec<HolidayRange>,
}

fn source_key_of(kind: &str, date: NaiveDate) -> String {
    let prefix = if kind == TYPE_TRANSFER_WORKDAY {
        "workday"
    } else {
        "holiday"
    };
    format!("{prefix}:{}", date.format("%Y-%m-%d"))
}

/// mergeSegments: 按 overrides 顺序应用。sourceKey 命中网络段(sourceKey==None)
/// → 整段抹除; 同 sourceKey 的先前用户段被后者替换(id 不同)。REMOVED 型只在
/// sourceKey 确实对应网络段时进入 removed 列表。active 按 startDate 稳定排序。
pub fn merge_segments(network: &[HolidayEntry], overrides: &[HolidayRange]) -> MergeResult {
    let mut active = aggregate_segments(network);
    let mut removed: Vec<HolidayRange> = Vec::new();
    let network_keys: BTreeSet<String> = active
        .iter()
        .map(|seg| source_key_of(&seg.kind, seg.start_date))
        .collect();
    for ov in overrides {
        if let Some(sk) = &ov.source_key {
            active.retain(|seg| {
                !((seg.source_key.is_none() && source_key_of(&seg.kind, seg.start_date) == *sk)
                    || (seg.source_key.as_deref() == Some(sk.as_str()) && seg.id != ov.id))
            });
        }
        if ov.kind == REMOVED {
            if let Some(sk) = &ov.source_key {
                if network_keys.contains(sk) {
                    removed.push(ov.clone());
                }
            }
        } else {
            active.push(ov.clone());
        }
    }
    active.sort_by_key(|seg| seg.start_date);
    MergeResult { active, removed }
}

/// toSets: 生效段 → (holidays, workdays) 集合, 供灰显判定。
pub fn to_sets(active: &[HolidayRange]) -> (BTreeSet<NaiveDate>, BTreeSet<NaiveDate>) {
    let mut holidays = BTreeSet::new();
    let mut workdays = BTreeSet::new();
    for seg in active {
        let mut d = seg.start_date;
        while d <= seg.end_date {
            if seg.kind == TYPE_TRANSFER_WORKDAY {
                workdays.insert(d);
            } else {
                holidays.insert(d);
            }
            d = d
                .succ_opt()
                .expect("holiday range dates stay within chrono bounds");
        }
    }
    (holidays, workdays)
}

/// 用户段列表 → JSON 数组 (sourceKey null 时输出 JSON null, 对齐 org.json)。
pub fn encode_overrides(overrides: &[HolidayRange]) -> String {
    let arr: Vec<Value> = overrides
        .iter()
        .map(|ov| {
            json!({
                "id": ov.id,
                "name": ov.name,
                "start": ov.start_date.format("%Y-%m-%d").to_string(),
                "end": ov.end_date.format("%Y-%m-%d").to_string(),
                "type": ov.kind,
                "sourceKey": ov.source_key,
            })
        })
        .collect();
    Value::Array(arr).to_string()
}

/// JSON → 用户段列表 (坏行跳过, start>end 跳过, 类型不认跳过, 解析失败返回空)。
/// org.json: optString 强转/缺失→"", getJSONObject 非对象行跳过, Kotlin isBlank。
pub fn decode_overrides(text: &str) -> Vec<HolidayRange> {
    let arr = match orgjson::strict_array(text) {
        Some(arr) => arr,
        None => return Vec::new(),
    };
    let mut result = Vec::new();
    for obj in arr {
        let Some(obj) = obj.as_object() else { continue };
        let id = orgjson::opt_string(obj, "id");
        let name = orgjson::opt_string(obj, "name");
        let Some(start) = parse_pattern_date(&orgjson::opt_string(obj, "start")) else {
            continue;
        };
        let Some(end) = parse_pattern_date(&orgjson::opt_string(obj, "end")) else {
            continue;
        };
        let kind = orgjson::opt_string(obj, "type");
        if kotlin_is_blank(&id) {
            continue;
        }
        if kind != TYPE_PUBLIC_HOLIDAY && kind != TYPE_TRANSFER_WORKDAY && kind != REMOVED {
            continue;
        }
        if end < start {
            continue;
        }
        // org.json isNull(缺失或 JSON null) → None; 否则 optString 后 ifBlank → None。
        let sk = if orgjson::is_null(obj, "sourceKey") {
            None
        } else {
            let s = orgjson::opt_string(obj, "sourceKey");
            if kotlin_is_blank(&s) {
                None
            } else {
                Some(s)
            }
        };
        result.push(HolidayRange {
            id,
            name,
            start_date: start,
            end_date: end,
            kind,
            source_key: sk,
        });
    }
    result
}

/// 映射列表 → JSON 数组。
pub fn encode_transfers(transfers: &[HolidayTransferEntry]) -> String {
    let arr: Vec<Value> = transfers
        .iter()
        .map(|t| {
            json!({
                "sourceDate": t.source_date.format("%Y-%m-%d").to_string(),
                "targetDate": t.target_date.format("%Y-%m-%d").to_string(),
                "segmentId": t.segment_id,
            })
        })
        .collect();
    Value::Array(arr).to_string()
}

/// JSON → 映射列表 (坏行跳过; 同 sourceDate 只留最后一条; 解析失败返回空; 按 sourceDate 排序)。
/// LinkedHashMap last-wins: 同键覆盖值保持首插位置, 再按 sourceDate 排序。
pub fn decode_transfers(text: &str) -> Vec<HolidayTransferEntry> {
    let arr = match orgjson::strict_array(text) {
        Some(arr) => arr,
        None => return Vec::new(),
    };
    let mut by_source: Vec<HolidayTransferEntry> = Vec::new();
    for obj in arr {
        let Some(obj) = obj.as_object() else { continue };
        let Some(src) = parse_pattern_date(&orgjson::opt_string(obj, "sourceDate")) else {
            continue;
        };
        let Some(dst) = parse_pattern_date(&orgjson::opt_string(obj, "targetDate")) else {
            continue;
        };
        let seg = orgjson::opt_string(obj, "segmentId");
        let entry = HolidayTransferEntry {
            source_date: src,
            target_date: dst,
            segment_id: seg,
        };
        if let Some(slot) = by_source.iter_mut().find(|e| e.source_date == src) {
            *slot = entry;
        } else {
            by_source.push(entry);
        }
    }
    by_source.sort_by_key(|e| e.source_date);
    by_source
}

/// 互斥写入: 移除同 targetDate 或同 sourceDate 的既有条目后追加, 按 sourceDate 排序。
pub fn with_target_exclusivity(
    existing: &[HolidayTransferEntry],
    new_entry: HolidayTransferEntry,
) -> Vec<HolidayTransferEntry> {
    let mut next: Vec<HolidayTransferEntry> = existing
        .iter()
        .filter(|e| {
            e.target_date != new_entry.target_date && e.source_date != new_entry.source_date
        })
        .cloned()
        .collect();
    next.push(new_entry);
    next.sort_by_key(|e| e.source_date);
    next
}

// ===== HolidayTransferOps 查询面 =====

/// transferFor: lastOrNull(sourceDate == date) — 同键多条取最后一条。
pub fn transfer_for(
    date: NaiveDate,
    transfers: &[HolidayTransferEntry],
) -> Option<HolidayTransferEntry> {
    transfers
        .iter()
        .rev()
        .find(|t| t.source_date == date)
        .cloned()
}

/// effectiveDayOfWeek: 命中映射 → targetDate 自然星期; 未命中 → 当天自然星期。
pub fn effective_day_of_week(date: NaiveDate, transfers: &[HolidayTransferEntry]) -> i32 {
    match transfer_for(date, transfers) {
        Some(hit) => hit.target_date.weekday().number_from_monday() as i32,
        None => date.weekday().number_from_monday() as i32,
    }
}

/// courseDateForDate: 反向一步查。补班日(target 最后命中) → sourceDate;
/// 被调走的放假日(source 命中) → None(当天无课); 未命中 → 当天。
/// 映射同时生效不递归。
pub fn course_date_for_date(
    date: NaiveDate,
    transfers: &[HolidayTransferEntry],
) -> Option<NaiveDate> {
    if let Some(hit) = transfers.iter().rev().find(|t| t.target_date == date) {
        return Some(hit.source_date);
    }
    if transfers.iter().any(|t| t.source_date == date) {
        return None;
    }
    Some(date)
}

/// courseDayForDate: courseDateForDate 的自然星期; 无课 → None。
pub fn course_day_for_date(date: NaiveDate, transfers: &[HolidayTransferEntry]) -> Option<i32> {
    course_date_for_date(date, transfers).map(|d| d.weekday().number_from_monday() as i32)
}

/// coursesForDate: 内容跟源日, 展示/闹钟时间保持目标日。fixedDate 命中恒保留;
/// 源日不在学期内只回 fixed; 否则按源日星期+源周 inWeek 过滤, fixed 追加在后。
pub fn courses_for_date(
    date: NaiveDate,
    start_date: &str,
    max_week: i32,
    courses: &[Course],
    transfers: &[HolidayTransferEntry],
) -> Vec<Course> {
    let date_str = date.format("%Y-%m-%d").to_string();
    let fixed: Vec<Course> = courses
        .iter()
        .filter(|c| c.fixed_date.as_deref() == Some(date_str.as_str()))
        .cloned()
        .collect();
    let Some(source) = course_date_for_date(date, transfers) else {
        return fixed;
    };
    if semester_status(start_date, max_week, source) != SemesterStatus::InRange {
        return fixed;
    }
    let week = current_week(start_date, source);
    let mut result: Vec<Course> = courses
        .iter()
        .filter(|c| {
            c.fixed_date.is_none()
                && c.day == source.weekday().number_from_monday() as i32
                && c.in_week(week)
        })
        .cloned()
        .collect();
    result.extend(fixed);
    result
}

/// isOrphanFor: sourceDate 不在当年放假日集合 → 失效(数据保留, UI 灰显, 用户手清)。
pub fn is_orphan_for(
    entry: &HolidayTransferEntry,
    year_holiday_dates: &BTreeSet<NaiveDate>,
) -> bool {
    !year_holiday_dates.contains(&entry.source_date)
}
