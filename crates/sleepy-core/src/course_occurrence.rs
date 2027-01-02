//! CourseOccurrence.kt(b356e2349)单点真源 — core 落地(修复批 B1 / G5)。
//! 首个消费方 = format::schedule_exporter 的 ICS transfers 分支(基线 :121-126)。
//! app screens/edit/course_occurrence.rs 是同语义副本(verify-1 B 类架构收敛账),
//! 副本收敛由 merge 后收敛批承接, 本批不动 app 编辑域文件(所有权面边界)。

use chrono::NaiveDate;

use crate::date_utils::date_of_week;
use crate::model::TimeTable;
use crate::prefs::holiday::HolidayTransferEntry;

/// CourseOccurrences.dates(:78-80): 保存预览/冲突检测/ICS 导出共用的日期集。
/// 全学期逐日(1..maxWeek × 1..7, dateOfWeek) + 调休目标日(transfers.targetDate),
/// 去重排序(distinct+sorted, 与基线集合语义一致)。
pub fn occurrence_dates(table: &TimeTable, transfers: &[HolidayTransferEntry]) -> Vec<NaiveDate> {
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
