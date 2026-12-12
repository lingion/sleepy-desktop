//! 节假日用户覆盖段 + 调休映射的存储编解码 (core-2 设置存储配套)。
//! 安卓源: app/src/main/java/com/lingion/sleepy/util/HolidayRange.kt (基线 b356e2349)
//! 中 HolidayRange/HolidayTransferEntry 数据类与 HolidayRangeOps 的
//! encodeOverrides/decodeOverrides/encodeTransfers/decodeTransfers/withTargetExclusivity。
//! 仅移植 AppPrefs 缓存读写所需的编解码与互斥纯函数; 聚合/学期判定等归各自域任务。

use chrono::NaiveDate;
use serde_json::{json, Value};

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

fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").ok()
}

fn opt_string(obj: &Value, key: &str) -> String {
    obj.get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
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
pub fn decode_overrides(text: &str) -> Vec<HolidayRange> {
    let arr = match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(arr)) => arr,
        _ => return Vec::new(),
    };
    let mut result = Vec::new();
    for obj in arr {
        if !obj.is_object() {
            continue;
        }
        let id = opt_string(&obj, "id");
        let name = opt_string(&obj, "name");
        let Some(start) = parse_date(&opt_string(&obj, "start")) else { continue };
        let Some(end) = parse_date(&opt_string(&obj, "end")) else { continue };
        let kind = opt_string(&obj, "type");
        if id.trim().is_empty() {
            continue;
        }
        if kind != TYPE_PUBLIC_HOLIDAY && kind != TYPE_TRANSFER_WORKDAY && kind != REMOVED {
            continue;
        }
        if end < start {
            continue;
        }
        let sk = match obj.get("sourceKey") {
            Some(Value::String(s)) if !s.trim().is_empty() => Some(s.clone()),
            _ => None,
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
pub fn decode_transfers(text: &str) -> Vec<HolidayTransferEntry> {
    let arr = match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(arr)) => arr,
        _ => return Vec::new(),
    };
    let mut by_source: Vec<HolidayTransferEntry> = Vec::new();
    for obj in arr {
        if !obj.is_object() {
            continue;
        }
        let Some(src) = parse_date(&opt_string(&obj, "sourceDate")) else { continue };
        let Some(dst) = parse_date(&opt_string(&obj, "targetDate")) else { continue };
        let seg = opt_string(&obj, "segmentId");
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
