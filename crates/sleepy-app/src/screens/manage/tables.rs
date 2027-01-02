//! 全部课表页(AllTablesScreen.kt)+ ScheduleViewModel 课表新建/丢弃决策直译。
//! 冻结基线 b356e2349。复制本体与撞名判定消费 jw-1 单点
//! (pipeline::preview::duplicate_table / import_policy), 本层零第二份实现。

use crate::render::strings::format_string;

use chrono::{Duration, NaiveDate};
use sleepy_core::date_utils::monday_of;
use sleepy_core::format::{kotlin_is_blank, kotlin_trim};
use sleepy_core::model::{PeriodTable, TimeTable};
use sleepy_jw::catalog::School;
use sleepy_jw::draft::JwImportDraftCodec;
use sleepy_jw::pipeline::import_policy::{is_table_name_taken, suggest_unique_name};

/// AllTablesScreen.kt:140-146 — 当前行点击无动作; 其他行选表且留在本页。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableTapDecision {
    Noop,
    Select { table_id: i64, stay_on_page: bool },
}

pub fn table_tap_decision(selected_id: i64, tapped_id: i64) -> TableTapDecision {
    if tapped_id == selected_id {
        TableTapDecision::Noop
    } else {
        TableTapDecision::Select {
            table_id: tapped_id,
            stay_on_page: true,
        }
    }
}

/// 复制弹窗预填(:211-224): suggestUniqueName(源名, 全部课表名, 全部作息表名)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableCopyDialog {
    pub source_id: i64,
    pub name: String,
}

pub fn open_table_copy_dialog(
    tables: &[TimeTable],
    periods: &[PeriodTable],
    source_id: i64,
) -> Option<TableCopyDialog> {
    let source = tables.iter().find(|t| t.id == source_id)?;
    let course_names: Vec<String> = tables.iter().map(|t| t.name.clone()).collect();
    let period_names: Vec<String> = periods.iter().map(|p| p.name.clone()).collect();
    Some(TableCopyDialog {
        source_id,
        name: suggest_unique_name(&source.name, &course_names, &period_names, ""),
    })
}

/// 弹窗确认候选 = copyName.trim()(:304), Kotlin stdlib trim。
pub fn table_copy_candidate(raw: &str) -> String {
    kotlin_trim(raw).to_string()
}

/// nameTaken(:305-309): 非空白且全局精确撞名。jw is_table_name_taken 已含空白恒 false。
pub fn table_copy_name_taken(
    candidate: &str,
    tables: &[TimeTable],
    periods: &[PeriodTable],
) -> bool {
    if kotlin_is_blank(candidate) {
        return false;
    }
    let course_names: Vec<String> = tables.iter().map(|t| t.name.clone()).collect();
    let period_names: Vec<String> = periods.iter().map(|p| p.name.clone()).collect();
    is_table_name_taken(candidate, &course_names, &period_names)
}

/// createEmptyTable(ScheduleViewModel:536-549)的纯草稿面:
/// 名字从「默认{表数+1}」起只查现有课表名; 开始日期 = 本周周一再减一周; 第一张表自动默认。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTableDraft {
    pub name: String,
    pub start_date: String,
    pub is_default: bool,
}

pub fn new_table_draft(existing: &[TimeTable], today: NaiveDate) -> NewTableDraft {
    let mut index = existing.len() as i64 + 1;
    let mut name = format_string("default_table_with_num", &[&index.to_string()]);
    while existing.iter().any(|t| t.name == name) {
        index += 1;
        name = format_string("default_table_with_num", &[&index.to_string()]);
    }
    let last_week_monday = monday_of(today) - Duration::weeks(1);
    NewTableDraft {
        name,
        start_date: last_week_monday.format("%Y-%m-%d").to_string(),
        is_default: existing.is_empty(),
    }
}

/// discardNewTableAndAwait(:707-714)选择回退: 仍存在的前默认表 → 现存 default → 现存第一张。
/// 入参 remaining 为删除后的表列表; 防御性再排除 new_id(对位 :710 filter)。
pub fn fallback_table_after_discard(
    remaining: &[TimeTable],
    new_id: i64,
    fallback_id: Option<i64>,
) -> Option<i64> {
    let live: Vec<&TimeTable> = remaining.iter().filter(|t| t.id != new_id).collect();
    if let Some(id) = fallback_id {
        if live.iter().any(|t| t.id == id) {
            return Some(id);
        }
    }
    live.iter()
        .find(|t| t.is_default)
        .map(|t| t.id)
        .or_else(|| live.first().map(|t| t.id))
}

/// EditTableScreen.kt:97 — tableId 显式目标; null = 编辑当前选中表。
pub fn explicit_table_target(
    tables: &[TimeTable],
    table_id: Option<i64>,
    selected_id: i64,
) -> Option<&TimeTable> {
    match table_id {
        Some(id) => tables.iter().find(|t| t.id == id),
        None => tables.iter().find(|t| t.id == selected_id),
    }
}

/// :101 — liveTable ?: lastTable.takeIf { pendingNewTableId != null }:
/// 删除发布可早于返回动画, 只有新建未保存行允许用最后快照续命。
pub fn resolve_editor_row<'a>(
    live: Option<&'a TimeTable>,
    last: Option<&'a TimeTable>,
    pending_new_table_id: Option<i64>,
) -> Option<&'a TimeTable> {
    live.or_else(|| {
        if pending_new_table_id.is_some() {
            last
        } else {
            None
        }
    })
}

/// :519-521 — 新建未保存表不显示删除按钮(退出即丢弃)。
pub fn table_delete_entry_visible(pending_new: bool) -> bool {
    !pending_new
}

/// :568-574 — 课程数 > 0 用带数量文案, 否则短文案(zh-rCN strings.xml)。
pub fn table_delete_message(table: &TimeTable, course_count: i64) -> String {
    if course_count > 0 {
        format_string(
            "edit_table_delete_msg_count",
            &[&table.name, &course_count.to_string()],
        )
    } else {
        format_string("edit_table_delete_msg", &[&table.name])
    }
}

/// :519-520 用户 2026-09-03 指令: 允许删完, 最后一张表也可删(真空态兜底)。
pub fn table_delete_confirmed(_table_count: usize) -> bool {
    true
}

/// :130-134 + :235 — 「从教务更新」入口可见性: schoolFromSourceJson 非 null。
/// verified=false 恒 None 由 jw-1 codec 保证; 本层只消费。
pub fn jw_update_entry_visible(table: &TimeTable, catalog: &[School]) -> bool {
    JwImportDraftCodec::school_from_source_json(
        &table.jw_school_source_json,
        catalog,
        table.jw_school_source_verified,
    )
    .is_some()
}

/// 弹窗确认(:318-329): candidate 先 trim, 复制本体 = jw-1 duplicate_table 单点
/// (清 jwSchoolSourceJson/verified、组 UUID 重映射、建表+插课同一撤回批)。
/// Ok(None) 对位安卓 -1/-2 失败码; 仅新 id > 0 才关弹窗。
pub fn confirm_table_copy<S: sleepy_jw::pipeline::preview::ScheduleImportStore>(
    store: &mut S,
    source_id: i64,
    raw_name: &str,
) -> Result<Option<i64>, String> {
    sleepy_jw::pipeline::preview::duplicate_table(store, source_id, &table_copy_candidate(raw_name))
}

/// :324 — newId > 0 才关闭复制弹窗, 失败留在弹窗内。
pub fn table_copy_dialog_closes(new_id: Option<i64>) -> bool {
    new_id.is_some_and(|id| id > 0)
}
