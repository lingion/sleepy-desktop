//! 作息表列表/编辑页(PeriodTablesScreen.kt + PeriodTableEditScreen.kt)纯逻辑直译。
//! 冻结基线 b356e2349。两类绑定守卫语义不同, 不可混淆:
//! - 放弃未保存新表: deletePeriodTable(id, onlyIfUnbound=true), 被绑定则保留;
//! - 用户明确删除既有表: 允许带绑定删除, 仓库事务先把共享作息冻结进各绑定课表
//!   (core::period_deletion::delete_period_table_atomically, 本层零第二份事务)。
//!   预览算法/唯一名/撞名消费 core::time_table 与 jw import_policy 单点。

use crate::render::strings::{format_string, resolve_string};

use sleepy_core::format::{kotlin_is_blank, kotlin_trim};
use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_core::time_table::{
    build_time_json_from_rows, validate_period_rows, PeriodTablePreview, PeriodValidationResult,
    TimeSlotRow, DEFAULT_TIME_JSON,
};
use sleepy_jw::pipeline::import_policy::{is_table_name_taken, suggest_unique_name};
use sleepy_jw::pipeline::preview::ScheduleImportStore;
use sleepy_jw::pipeline::smart_config::SmartPeriodConfig;

use crate::screens::manage::edit_table::encode_matching_smart_period_config;

/// boundCount(PeriodTablesScreen:255-257): 用已加载列表算, 与 DAO 同口径。
pub fn period_bound_count(period_id: i64, tables: &[TimeTable]) -> usize {
    tables
        .iter()
        .filter(|t| t.period_table_id == Some(period_id))
        .count()
}

/// period_table_bound_count(zh-rCN strings.xml)。
pub fn period_bound_subtitle(period_id: i64, tables: &[TimeTable]) -> String {
    format_string(
        "period_table_bound_count",
        &[&period_bound_count(period_id, tables).to_string()],
    )
}

/// suggestPeriodTableCopyName(ScheduleViewModel:591-598): 源名参与全局唯一顺延。
pub fn suggest_period_copy_name(
    source: &PeriodTable,
    tables: &[TimeTable],
    periods: &[PeriodTable],
) -> Option<String> {
    if !periods.iter().any(|p| p.id == source.id) {
        return None; // repo 查无源 → null
    }
    let course_names: Vec<String> = tables.iter().map(|t| t.name.clone()).collect();
    let period_names: Vec<String> = periods.iter().map(|p| p.name.clone()).collect();
    Some(suggest_unique_name(
        &source.name,
        &course_names,
        &period_names,
        "",
    ))
}

/// copyPeriodTableAs(:604-613)前置校验面: -2 撞名; 空白名回退源名(不 trim 非空名,
/// UI 弹窗已先 trim)。Ready 携带最终落库名。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeriodCopyCheck {
    NameTaken,
    Ready(String),
}

pub fn check_period_copy_name(
    candidate: &str,
    tables: &[TimeTable],
    periods: &[PeriodTable],
    source: &PeriodTable,
) -> PeriodCopyCheck {
    let candidate = kotlin_trim(candidate);
    let course_names: Vec<String> = tables.iter().map(|t| t.name.clone()).collect();
    let period_names: Vec<String> = periods.iter().map(|p| p.name.clone()).collect();
    if !kotlin_is_blank(candidate) && is_table_name_taken(candidate, &course_names, &period_names) {
        return PeriodCopyCheck::NameTaken;
    }
    // ViewModel:612 — 空白名回退源名后再落库。
    let final_name = if kotlin_is_blank(candidate) {
        source.name.clone()
    } else {
        candidate.to_string()
    };
    PeriodCopyCheck::Ready(final_name)
}

/// 弹窗确认名: 空白回退源名(PeriodTablesScreen:230 先 trim; ViewModel:612 ifBlank 回退)。
pub fn confirmed_period_copy_name(raw: &str, source: &PeriodTable) -> String {
    let trimmed = kotlin_trim(raw);
    if kotlin_is_blank(trimmed) {
        source.name.clone()
    } else {
        trimmed.to_string()
    }
}

/// 复制命名弹窗会话态(PeriodTablesScreen.kt:228-250 `copyTarget`/`copyName`
/// 对位; 编辑页同款弹窗复用 `PeriodEditState.show_copy_dialog`/`copy_name`
/// 字段, 不需要本结构体)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodCopyDialog {
    pub source_id: i64,
    pub name: String,
}

/// 列表页点复制图标开弹窗(:228-233): 预填名用既有
/// `suggest_period_copy_name`(源名参与全局唯一顺延); 源不存在时不开弹窗。
pub fn open_period_copy_dialog(
    tables: &[TimeTable],
    periods: &[PeriodTable],
    source_id: i64,
) -> Option<PeriodCopyDialog> {
    let source = periods.iter().find(|p| p.id == source_id)?;
    let name = suggest_period_copy_name(source, tables, periods)?;
    Some(PeriodCopyDialog { source_id, name })
}

/// copyPeriodTableAs(ScheduleViewModel:604-613) 对位。落库前用仓库当下
/// 最新列表再查一次撞名(kt 原注: "the repository rechecks names if lists
/// changed while the form was open"), 不信任弹窗打开时的旧快照。内容与源表
/// 相同(nodes_per_day/time_json/smart_config_json/combo_schedule_json 原样
/// 带过去), 只有 name/id/created_at/updated_at 换新。
/// Ok(None) = 源不存在或撞名(安卓 -1/-2 失败码)。
pub fn confirm_period_copy<S: ScheduleImportStore>(
    store: &mut S,
    source_id: i64,
    raw_name: &str,
) -> Result<Option<i64>, String> {
    let Some(source) = store.get_period(source_id) else {
        return Ok(None);
    };
    let tables = store.get_all_tables();
    let periods = store.get_all_period_tables();
    let final_name = match check_period_copy_name(raw_name, &tables, &periods, &source) {
        PeriodCopyCheck::NameTaken => return Ok(None),
        PeriodCopyCheck::Ready(name) => name,
    };
    let now = store.now_millis();
    let copied = PeriodTable {
        id: 0,
        name: final_name,
        created_at: now,
        updated_at: now,
        ..source
    };
    let new_id = store.insert_period_table(copied)?;
    Ok(Some(new_id))
}

/// 保存预览范围(PeriodTableEditScreen:319-326): 全库课程按绑定表过滤,
/// 禁止用当前选中表课程(会漏其他绑定表)。
pub fn preview_scope_course_ids(
    period_id: i64,
    tables: &[TimeTable],
    all_courses: &[Course],
) -> Vec<i64> {
    let bound: Vec<i64> = tables
        .iter()
        .filter(|t| t.period_table_id == Some(period_id))
        .map(|t| t.id)
        .collect();
    all_courses
        .iter()
        .filter(|c| bound.contains(&c.table_id))
        .map(|c| c.id)
        .collect()
}

/// 预览弹窗展示面(:394-425): 汇总一行 + 最多 8 行变化课 + 剩余数量。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodPreviewDisplay {
    pub summary: String,
    pub rows: Vec<String>,
    pub more: Option<String>,
}

pub fn period_preview_display(
    bound_count: usize,
    preview: &PeriodTablePreview,
) -> PeriodPreviewDisplay {
    let summary = format_string(
        "period_table_preview_summary",
        &[
            &bound_count.to_string(),
            &preview.changed_courses.len().to_string(),
            &preview.unchanged_count.to_string(),
        ],
    );
    let rows = preview
        .changed_courses
        .iter()
        .take(8)
        .map(|change| {
            let old = change.old_time.as_deref().unwrap_or("?");
            let new = change.new_time.as_deref().unwrap_or("?");
            let nodes_tag = if change.changed_nodes.len() == 1 {
                format_string(
                    "course_node_format",
                    &[&change.changed_nodes[0].to_string()],
                )
            } else {
                format!(
                    "{}-{}",
                    change.changed_nodes.first().unwrap(),
                    change.changed_nodes.last().unwrap()
                )
            };
            format!("{}({}): {} → {}", change.course_name, nodes_tag, old, new)
        })
        .collect();
    let more = if preview.changed_courses.len() > 8 {
        Some(format_string(
            "period_table_preview_more",
            &[&(preview.changed_courses.len() - 8).to_string()],
        ))
    } else {
        None
    };
    PeriodPreviewDisplay {
        summary,
        rows,
        more,
    }
}

/// pendingSave/pendingPreview 双槽(:366-387): 取消 = 双槽清空零写库;
/// 确认 = 取出待存行并双槽清空(写库由调用方接缝执行, 成功后清 unsavedNew)。
#[derive(Debug, Clone, PartialEq)]
pub struct PeriodPreviewPending<T> {
    pub table: Option<PeriodTable>,
    pub preview: Option<T>,
}

impl<T> PeriodPreviewPending<T> {
    pub fn cancel(&mut self) {
        self.table = None;
        self.preview = None;
    }

    pub fn confirm(&mut self) -> Option<PeriodTable> {
        let table = self.table.take();
        self.preview = None;
        table
    }
}

/// :378-381 — 确认保存成功后 unsavedNew=false, 返回不再清行。
pub fn period_is_unsaved_new_after_confirm() -> bool {
    false
}

/// 删除确认弹窗(:438-477)。明确删除不带 onlyIfUnbound; 绑定提示只报数量。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodDeleteDialog {
    pub visible: bool,
    pub body: String,
    pub bound_hint: Option<String>,
    pub only_if_unbound: bool,
}

pub fn period_delete_dialog(
    source: &PeriodTable,
    tables: &[TimeTable],
    unsaved_new: bool,
) -> Option<PeriodDeleteDialog> {
    if unsaved_new {
        return None; // :341-343 新建未保存不显示删除键
    }
    let count = period_bound_count(source.id, tables);
    Some(PeriodDeleteDialog {
        visible: true,
        body: format_string("period_table_delete_msg_body", &[&source.name]),
        bound_hint: if count > 0 {
            Some(format_string(
                "period_table_delete_bound_hint",
                &[&count.to_string()],
            ))
        } else {
            None
        },
        only_if_unbound: false,
    })
}

/// handlePeriodBack(:156-165): saving 中不动作由壳层判断;
/// unsavedNew+有 onDiscardPending → 走 pending 清理(close_after_cleanup=false 表示
/// 关闭时机归清理回调); 否则 unsavedNew 先 discard(onlyIfUnbound)再返回。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodBackDecision {
    pub discard_unsaved: bool,
    pub only_if_unbound: bool,
    pub close_after_cleanup: bool,
}

pub fn period_back_decision(unsaved_new: bool, has_discard_pending: bool) -> PeriodBackDecision {
    if unsaved_new && has_discard_pending {
        PeriodBackDecision {
            discard_unsaved: true,
            only_if_unbound: true,
            close_after_cleanup: false,
        }
    } else if unsaved_new {
        PeriodBackDecision {
            discard_unsaved: true,
            only_if_unbound: true,
            close_after_cleanup: true,
        }
    } else {
        PeriodBackDecision {
            discard_unsaved: false,
            only_if_unbound: false,
            close_after_cleanup: true,
        }
    }
}

/// PeriodTableCopyNavigationTest: 未保存新表复制成功 → 保留副本、清源草稿(onlyIfUnbound)、
/// 清完列表才返回; 已有表复制 → 默认 back。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeriodCopyStep {
    Copy,
    DiscardSourceUnboundOnly,
    Back,
}

pub fn period_copy_navigation(unsaved_new: bool) -> Vec<PeriodCopyStep> {
    if unsaved_new {
        vec![
            PeriodCopyStep::Copy,
            PeriodCopyStep::DiscardSourceUnboundOnly,
            PeriodCopyStep::Back,
        ]
    } else {
        vec![PeriodCopyStep::Copy, PeriodCopyStep::Back]
    }
}

/// newPeriodEditorCreation(ScheduleViewModel:174-186): 真实默认 JSON 的新建行草稿。
pub fn new_period_editor_draft() -> PeriodTable {
    PeriodTable {
        name: resolve_string("period_table_new"),
        nodes_per_day: 12,
        time_json: DEFAULT_TIME_JSON.into(),
        ..PeriodTable::default()
    }
}

/// 保存 onClick(:299-328)前半: 校验失败零 pending; 通过则产出待存行。
/// 空白名沿用原名; nodesPerDay = 行数下限 1; 配置只持久化能 derive 当前行者。
pub fn prepare_period_save(
    source: &PeriodTable,
    name: &str,
    rows: &[TimeSlotRow],
    stored_config: Option<&SmartPeriodConfig>,
) -> Result<PeriodTable, PeriodValidationResult> {
    let validation = validate_period_rows(rows);
    if validation != PeriodValidationResult::Valid {
        return Err(validation);
    }
    Ok(PeriodTable {
        name: if kotlin_is_blank(name) {
            source.name.clone()
        } else {
            name.to_string()
        },
        time_json: build_time_json_from_rows(rows),
        smart_config_json: encode_matching_smart_period_config(rows, stored_config),
        nodes_per_day: (rows.len() as i32).max(1),
        ..source.clone()
    })
}
