//! 节假日与调休设置页纯逻辑: 年份边界/覆盖增删恢复/展开集/映射卡/维护组/编辑弹窗。
//! 基线证据 (冻结 b356e2349) — HolidaySettingsScreen.kt:
//! - :110-111 MIN_YEAR=2005 / MAX_YEAR=2049; :274-299 年月翻页按钮在该边界禁用。
//! - :144-147 expandedGroups remember(year, activeTableId) → 换年/换表重置空集,
//!   新遇到的组恒收起; :145-147 toggle。
//! - :172-178 saveRange: 同 id 先滤再加。
//! - :184-198 deleteRange: id 在 overrides → 移除; 否则写 REMOVED 覆盖挂
//!   networkKeyOf(type, startDate) 墓碑。
//! - :200-205 restoreRange: 移除该 id 覆盖 (含 REMOVED), 网络段随之回来。
//! - :242-248 workdayDates: TRANSFER_WORKDAY 段逐日展开 distinct + sorted。
//! - :264-503 页块序: 年份选择 → 数据源卡 → 调休说明卡(含表切换) → 放假日段映射卡
//!   → 日期管理组 → 维护组(孤儿或 removed 非空才出现)。
//! - :398 映射卡仅 PUBLIC_HOLIDAY 段; :404 groupKey "transfer:" + sourceKey ?:
//!   (id 属用户覆盖 ? id : networkKeyOf); :464-466 孤儿 sourceDate 升序不自动删。
//! - :557-573 networkKeyOf / resolveEditTarget (用户段原样, 网络段复制补 sourceKey)。
//! - :576-581 段日期单日 M/d, 跨日 "M/d – M/d" (en dash)。
//! - :634-707 映射卡: 标题 name.ifBlank{首日 M/d}; 行目标 transfers.lastOrNull 同名取最后。
//! - :783-877 下拉候选 = 当年补班日全量升序 + none(无) + other(其他日期…);
//!   选 other 仅触发日期选择器。
//! - :932-1048 编辑弹窗: LocalDate.parse 两段; datesValid = 均有效且 end>=start;
//!   start 错误 = 非空白且解析失败; end 错误 = 非空白且(解析失败或 start 合法时 end<start);
//!   非法提示 = 非 valid 且任一段非空白; 保存 name.trim(); 新段默认当年 1 月 1 日。
//! - :524-555 数据源刷新按钮固定 48dp 触控位, loading 时转圈不可点。
//!   上游单点: merge_segments/aggregate 合并归 sleepy_core::prefs::holiday (core-5),
//!   is_orphan_for/transfer_for 直接消费; 日期文案 shortDateSlash 与 localized_day 复用既有单点。

use std::collections::{BTreeSet, HashSet};

use chrono::{Datelike, NaiveDate};
use sleepy_core::format::kotlin_trim;
use sleepy_core::prefs::holiday::{
    is_orphan_for, new_id, HolidayRange, HolidayTransferEntry, REMOVED, TYPE_PUBLIC_HOLIDAY,
    TYPE_TRANSFER_WORKDAY,
};

use crate::render::strings::resolve_string;
use crate::screens::mine::settings::reminder::short_date_slash;
use crate::screens::today::model::current_day_name;

pub const MIN_YEAR: i32 = 2005;
pub const MAX_YEAR: i32 = 2049;

/// 年份翻页可用性 (:274-299)。
pub fn year_prev_enabled(year: i32) -> bool {
    year > MIN_YEAR
}

pub fn year_next_enabled(year: i32) -> bool {
    year < MAX_YEAR
}

/// networkKeyOf (:558-559): workday/holiday 前缀 + ISO 日期。
pub fn network_key_of(kind: &str, date: NaiveDate) -> String {
    let prefix = if kind == TYPE_TRANSFER_WORKDAY {
        "workday"
    } else {
        "holiday"
    };
    format!("{prefix}:{}", date.format("%Y-%m-%d"))
}

/// 映射组键 (:404): sourceKey ?: (id 属用户覆盖 ? id : networkKeyOf)。
pub fn transfer_group_key(segment: &HolidayRange, user_range_ids: &HashSet<String>) -> String {
    let key = match &segment.source_key {
        Some(key) => key.clone(),
        None if user_range_ids.contains(&segment.id) => segment.id.clone(),
        None => network_key_of(&segment.kind, segment.start_date),
    };
    format!("transfer:{key}")
}

/// 展开集 (:144-147): 只本次访问/年/表有效, 新组恒收起。
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ExpansionState {
    expanded: HashSet<String>,
}

impl ExpansionState {
    pub fn toggle(&mut self, key: &str) {
        if !self.expanded.remove(key) {
            self.expanded.insert(key.to_string());
        }
    }

    pub fn is_expanded(&self, key: &str) -> bool {
        self.expanded.contains(key)
    }
}

pub fn expansion_state() -> ExpansionState {
    ExpansionState::default()
}

/// saveRange (:172-178): 同 id 替换。
pub fn save_range(overrides: &[HolidayRange], range: HolidayRange) -> Vec<HolidayRange> {
    let mut next: Vec<HolidayRange> = overrides
        .iter()
        .filter(|r| r.id != range.id)
        .cloned()
        .collect();
    next.push(range);
    next
}

/// deleteRange (:184-198): 已有覆盖 → 移除; 网络段 → REMOVED 墓碑挂 sourceKey。
pub fn delete_range(overrides: &[HolidayRange], range: &HolidayRange) -> Vec<HolidayRange> {
    let known = overrides.iter().any(|r| r.id == range.id);
    let mut next: Vec<HolidayRange> = overrides
        .iter()
        .filter(|r| r.id != range.id)
        .cloned()
        .collect();
    if !known {
        next.push(HolidayRange {
            id: new_id(),
            name: range.name.clone(),
            start_date: range.start_date,
            end_date: range.end_date,
            kind: REMOVED.to_string(),
            source_key: Some(network_key_of(&range.kind, range.start_date)),
        });
    }
    next
}

/// restoreRange (:200-205)。
pub fn restore_range(overrides: &[HolidayRange], range: &HolidayRange) -> Vec<HolidayRange> {
    overrides
        .iter()
        .filter(|r| r.id != range.id)
        .cloned()
        .collect()
}

/// workdayDates (:242-248): 补班段逐日展开, distinct 后升序。
pub fn compute_workday_dates(active: &[HolidayRange]) -> Vec<NaiveDate> {
    let mut set = BTreeSet::new();
    for segment in active.iter().filter(|s| s.kind == TYPE_TRANSFER_WORKDAY) {
        let mut date = segment.start_date;
        loop {
            set.insert(date);
            if date >= segment.end_date {
                break;
            }
            date = date.succ_opt().expect("date overflow");
        }
    }
    set.into_iter().collect()
}

/// G 批(:461-466 `yearDates`): 今年生效放假日段(`merged.active` 中
/// `PUBLIC_HOLIDAY` 类型)逐日展开, 供 `orphan_entries` 判定孤儿映射。
pub fn compute_holiday_dates(active: &[HolidayRange]) -> Vec<NaiveDate> {
    let mut set = BTreeSet::new();
    for segment in active.iter().filter(|s| s.kind == TYPE_PUBLIC_HOLIDAY) {
        let mut date = segment.start_date;
        loop {
            set.insert(date);
            if date >= segment.end_date {
                break;
            }
            date = date.succ_opt().expect("date overflow");
        }
    }
    set.into_iter().collect()
}

/// 段逐日展开 (含首尾)。
fn segment_dates(segment: &HolidayRange) -> Vec<NaiveDate> {
    let mut dates = Vec::new();
    let mut date = segment.start_date;
    loop {
        dates.push(date);
        if date >= segment.end_date {
            break;
        }
        date = date.succ_opt().expect("date overflow");
    }
    dates
}

/// 映射卡 (:634-707)。
#[derive(Debug, Clone, PartialEq)]
pub struct TransferCard {
    pub title: String,
    pub subtitle: String,
    pub rows: Vec<TransferCardRow>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransferCardRow {
    pub date: NaiveDate,
    pub target_date: Option<NaiveDate>,
}

pub fn build_transfer_card(
    segment: &HolidayRange,
    transfers: &[HolidayTransferEntry],
) -> TransferCard {
    let title = if sleepy_core::format::kotlin_is_blank(&segment.name) {
        short_date_slash(segment.start_date)
    } else {
        segment.name.clone()
    };
    let rows = segment_dates(segment)
        .into_iter()
        .map(|date| TransferCardRow {
            date,
            // transfers.lastOrNull { it.sourceDate == date }?.targetDate (:672/:698)
            target_date: transfers
                .iter()
                .rev()
                .find(|t| t.source_date == date)
                .map(|t| t.target_date),
        })
        .collect();
    TransferCard {
        title,
        subtitle: segment_date_label(segment),
        rows,
    }
}

/// 下拉候选 (:827-830)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DropdownOption {
    pub id: String,
    pub label: String,
}

pub fn dropdown_candidates(workday_dates: &[NaiveDate]) -> Vec<DropdownOption> {
    let mut sorted: Vec<NaiveDate> = workday_dates.to_vec();
    sorted.sort_unstable();
    let mut options: Vec<DropdownOption> = sorted
        .into_iter()
        .map(|d| DropdownOption {
            id: d.format("%Y-%m-%d").to_string(),
            label: format!(
                "{} ({})",
                short_date_slash(d),
                current_day_name(d.weekday().number_from_monday() as i32)
            ),
        })
        .collect();
    options.push(DropdownOption {
        id: "none".into(),
        label: resolve_string("holiday_makeup_unset"),
    });
    options.push(DropdownOption {
        id: "other".into(),
        label: resolve_string("holiday_transfer_pick_other"),
    });
    options
}

/// 选中处理 (:831-843): none → 清映射; other → 仅弹日期选择器; 其余解析后落映射。
pub fn dropdown_select(selected_id: &str) -> (Option<NaiveDate>, bool) {
    match selected_id {
        "none" => (None, false),
        "other" => (None, true),
        id => (NaiveDate::parse_from_str(id, "%Y-%m-%d").ok(), false),
    }
}

/// 孤儿映射 (:461-466): 不在当年放假日集合, 按 sourceDate 升序, 不自动删。
pub fn orphan_entries(
    transfers: &[HolidayTransferEntry],
    year_holiday_dates: &[NaiveDate],
) -> Vec<HolidayTransferEntry> {
    let dates: BTreeSet<NaiveDate> = year_holiday_dates.iter().copied().collect();
    let mut orphans: Vec<HolidayTransferEntry> = transfers
        .iter()
        .filter(|t| is_orphan_for(t, &dates))
        .cloned()
        .collect();
    orphans.sort_by_key(|t| t.source_date);
    orphans
}

/// 维护组出现条件 (:468)。
pub fn maintenance_visible(has_orphans: bool, has_removed: bool) -> bool {
    has_orphans || has_removed
}

/// 孤儿行文案 (:763-764): "M/d → M/d (周X)"。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrphanRow {
    pub source_date: NaiveDate,
    pub text: String,
}

pub fn build_orphan_rows(orphans: &[HolidayTransferEntry]) -> Vec<OrphanRow> {
    orphans
        .iter()
        .map(|entry| OrphanRow {
            source_date: entry.source_date,
            text: format!(
                "{} → {} ({})",
                short_date_slash(entry.source_date),
                short_date_slash(entry.target_date),
                current_day_name(entry.target_date.weekday().number_from_monday() as i32)
            ),
        })
        .collect()
}

/// 弹窗编辑目标 (:108)。
#[derive(Debug, Clone, PartialEq)]
pub struct EditingTarget {
    pub range: HolidayRange,
    pub is_new: bool,
}

/// resolveEditTarget (:565-573)。
pub fn resolve_edit_target(
    segment: &HolidayRange,
    user_range_ids: &HashSet<String>,
) -> EditingTarget {
    if user_range_ids.contains(&segment.id) {
        EditingTarget {
            range: segment.clone(),
            is_new: false,
        }
    } else {
        EditingTarget {
            range: HolidayRange {
                source_key: Some(network_key_of(&segment.kind, segment.start_date)),
                ..segment.clone()
            },
            is_new: false,
        }
    }
}

/// 新增目标 (:441-451): 空名, 当年 1 月 1 日, PUBLIC_HOLIDAY, 无 sourceKey。
pub fn new_editing_target(year: i32, id: String) -> EditingTarget {
    let jan1 = NaiveDate::from_ymd_opt(year, 1, 1).expect("valid year");
    EditingTarget {
        range: HolidayRange {
            id,
            name: String::new(),
            start_date: jan1,
            end_date: jan1,
            kind: TYPE_PUBLIC_HOLIDAY.to_string(),
            source_key: None,
        },
        is_new: true,
    }
}

/// 弹窗校验状态 (:944-1012)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogState {
    pub dates_valid: bool,
    pub start_is_error: bool,
    pub end_is_error: bool,
    pub error_text_visible: bool,
}

fn parse_iso(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()
}

pub fn editing_dialog_state(start_text: &str, end_text: &str) -> DialogState {
    let start = parse_iso(start_text);
    let end = parse_iso(end_text);
    let dates_valid = matches!((start, end), (Some(s), Some(e)) if !e.lt(&s));
    let start_blank = sleepy_core::format::kotlin_is_blank(start_text);
    let end_blank = sleepy_core::format::kotlin_is_blank(end_text);
    let start_is_error = !start_blank && start.is_none();
    let end_is_error =
        !end_blank && (end.is_none() || matches!((start, end), (Some(s), Some(e)) if e.lt(&s)));
    let error_text_visible = !dates_valid && (!start_blank || !end_blank);
    DialogState {
        dates_valid,
        start_is_error,
        end_is_error,
        error_text_visible,
    }
}

/// 保存 (:949-953): 日期有效才产出; name.trim()。
pub fn dialog_save(
    target: &HolidayRange,
    name: &str,
    start_text: &str,
    end_text: &str,
    kind: &str,
) -> Option<HolidayRange> {
    let start = parse_iso(start_text)?;
    let end = parse_iso(end_text)?;
    if end.lt(&start) {
        return None;
    }
    Some(HolidayRange {
        id: target.id.clone(),
        name: kotlin_trim(name).to_string(),
        start_date: start,
        end_date: end,
        kind: kind.to_string(),
        source_key: target.source_key.clone(),
    })
}

/// 段日期展示 (:576-581)。
pub fn segment_date_label(segment: &HolidayRange) -> String {
    if segment.start_date == segment.end_date {
        short_date_slash(segment.start_date)
    } else {
        format!(
            "{} – {}",
            short_date_slash(segment.start_date),
            short_date_slash(segment.end_date)
        )
    }
}

/// 日期管理行 (:584-623)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DateManagementRow {
    pub title: String,
    pub subtitle: String,
    pub type_label_key: &'static str,
}

pub fn build_date_management_row(segment: &HolidayRange) -> DateManagementRow {
    let label = segment_date_label(segment);
    DateManagementRow {
        // segment.name.ifBlank { segmentDateLabel(segment) } (:595)
        title: if sleepy_core::format::kotlin_is_blank(&segment.name) {
            label.clone()
        } else {
            segment.name.clone()
        },
        subtitle: label,
        type_label_key: if segment.kind == TYPE_TRANSFER_WORKDAY {
            "holiday_type_workday"
        } else {
            "holiday_type_holiday"
        },
    }
}

/// 页块 (:264-503)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HolidayBlockKind {
    YearSelector,
    DataSource,
    MakeupInfo,
    TransferCard,
    DatesGroup,
    MaintenanceGroup,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HolidayBlock {
    pub kind: HolidayBlockKind,
    /// 说明卡副标题资源键 (:368-369)。
    pub subtitle_key: Option<&'static str>,
    /// 卡内课表切换下拉可见性 (:379: activeTableId!=null && tables.size>1)。
    pub show_table_dropdown: bool,
}

/// 页输入快照。
#[derive(Debug, Clone, PartialEq)]
pub struct HolidayPageInput {
    pub active_segments: Vec<HolidayRange>,
    pub has_orphans: bool,
    pub has_removed: bool,
    pub active_table_id: Option<i64>,
    pub table_count: usize,
}

pub fn page_blocks(input: &HolidayPageInput) -> Vec<HolidayBlock> {
    let mut blocks = vec![
        HolidayBlock {
            kind: HolidayBlockKind::YearSelector,
            subtitle_key: None,
            show_table_dropdown: false,
        },
        HolidayBlock {
            kind: HolidayBlockKind::DataSource,
            subtitle_key: None,
            show_table_dropdown: false,
        },
        HolidayBlock {
            kind: HolidayBlockKind::MakeupInfo,
            subtitle_key: Some(if input.active_table_id.is_none() {
                "holiday_makeup_no_table"
            } else {
                "holiday_makeup_subtitle"
            }),
            show_table_dropdown: input.active_table_id.is_some() && input.table_count > 1,
        },
    ];
    for segment in input
        .active_segments
        .iter()
        .filter(|s| s.kind == TYPE_PUBLIC_HOLIDAY)
    {
        blocks.push(HolidayBlock {
            kind: HolidayBlockKind::TransferCard,
            subtitle_key: None,
            show_table_dropdown: false,
        });
        let _ = segment;
    }
    blocks.push(HolidayBlock {
        kind: HolidayBlockKind::DatesGroup,
        subtitle_key: None,
        show_table_dropdown: false,
    });
    if maintenance_visible(input.has_orphans, input.has_removed) {
        blocks.push(HolidayBlock {
            kind: HolidayBlockKind::MaintenanceGroup,
            subtitle_key: None,
            show_table_dropdown: false,
        });
    }
    blocks
}

/// 数据源刷新按钮 (:524-555): 48dp 固定触控位, loading 转圈不可点。
pub const SOURCE_ACTION_TOUCH_TARGET_DP: f32 = 48.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataSourceAction {
    pub is_loading: bool,
    pub clickable: bool,
}

pub fn data_source_action(is_loading: bool) -> DataSourceAction {
    DataSourceAction {
        is_loading,
        clickable: !is_loading,
    }
}

/// 数据源卡状态机 (:100-104, :218-226): Loading/Failed/Empty/Loaded 四态,
/// 与安卓 `HolidayUiState` 枚举逐一对应。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataSourceUiState {
    Loading,
    Failed,
    Empty,
    Loaded,
}

/// 数据源卡失败/空行二选一 (:333-347): Failed 优先于 Empty 判定, 其余态不出行。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataSourceLine {
    None,
    Failed,
    Empty,
}

pub fn data_source_line(state: DataSourceUiState) -> DataSourceLine {
    match state {
        DataSourceUiState::Failed => DataSourceLine::Failed,
        DataSourceUiState::Empty => DataSourceLine::Empty,
        DataSourceUiState::Loading | DataSourceUiState::Loaded => DataSourceLine::None,
    }
}

/// 批次D: 数据源卡状态机落点(`HolidaySettingsScreen.load`:218-226) ——
/// `entries.isEmpty() && isYearFetchFailed(targetYear) -> Failed, 否则 ->
/// Loaded(entries)`(安卓 `load()` 真实只产出 Loading/Failed/Loaded 三态,
/// `Empty` 变体在 :103 声明但 `load()` 从未构造, 死分支——本函数逐字对位,
/// 同样不产出 `Empty`, 不做比安卓多的状态)。`is_loading` 对位局部变量
/// `isLoading`(loadJob 协程挂起期间为真, 优先于 entries/fetch_failed 判定,
/// :136, :210, :221 三处读写)。纯函数, 不碰网络/缓存, 供单测零网络覆盖。
pub fn holiday_data_source_ui_state(
    is_loading: bool,
    entries_empty: bool,
    fetch_failed: bool,
) -> DataSourceUiState {
    if is_loading {
        return DataSourceUiState::Loading;
    }
    if entries_empty && fetch_failed {
        return DataSourceUiState::Failed;
    }
    DataSourceUiState::Loaded
}

/// 调休说明卡内课表切换下拉回显 (:379 activeTableId!=null && tables.size>1 时显示;
/// 选项文案即表名 `schedule_switch_table`)。按 id 匹配当前课表名, 供绘制层回显
/// 当前选中项; 未匹配到(课表已被删除等边界)时回落 None, 绘制层不展示选中态。
pub fn active_table_name(tables: &[(i64, String)], active_table_id: Option<i64>) -> Option<&str> {
    let id = active_table_id?;
    tables
        .iter()
        .find(|(table_id, _)| *table_id == id)
        .map(|(_, name)| name.as_str())
}

#[cfg(test)]
mod data_source_and_year_tests {
    use super::*;

    #[test]
    fn year_pager_boundary_matches_min_max() {
        assert!(!year_prev_enabled(MIN_YEAR));
        assert!(year_prev_enabled(MIN_YEAR + 1));
        assert!(year_next_enabled(MAX_YEAR - 1));
        assert!(!year_next_enabled(MAX_YEAR));
    }

    #[test]
    fn data_source_action_clickable_iff_not_loading() {
        assert_eq!(
            data_source_action(false),
            DataSourceAction {
                is_loading: false,
                clickable: true,
            }
        );
        assert_eq!(
            data_source_action(true),
            DataSourceAction {
                is_loading: true,
                clickable: false,
            }
        );
    }

    #[test]
    fn data_source_line_failed_takes_priority_over_empty() {
        assert_eq!(
            data_source_line(DataSourceUiState::Failed),
            DataSourceLine::Failed
        );
        assert_eq!(
            data_source_line(DataSourceUiState::Empty),
            DataSourceLine::Empty
        );
        assert_eq!(
            data_source_line(DataSourceUiState::Loading),
            DataSourceLine::None
        );
        assert_eq!(
            data_source_line(DataSourceUiState::Loaded),
            DataSourceLine::None
        );
    }

    #[test]
    fn holiday_data_source_ui_state_loading_takes_priority() {
        assert_eq!(
            holiday_data_source_ui_state(true, true, true),
            DataSourceUiState::Loading
        );
        assert_eq!(
            holiday_data_source_ui_state(true, false, false),
            DataSourceUiState::Loading
        );
    }

    #[test]
    fn holiday_data_source_ui_state_failed_needs_empty_and_failed() {
        assert_eq!(
            holiday_data_source_ui_state(false, true, true),
            DataSourceUiState::Failed
        );
        assert_eq!(
            holiday_data_source_ui_state(false, false, true),
            DataSourceUiState::Loaded,
            "失败但仍有旧缓存条目不算 Failed(对位 :223 entries 非空走 Loaded 分支)"
        );
        assert_eq!(
            holiday_data_source_ui_state(false, true, false),
            DataSourceUiState::Loaded,
            "未失败且为空(如未来年份确无节假日)一律 Loaded, 不产出死分支 Empty"
        );
    }

    #[test]
    fn holiday_data_source_ui_state_loaded_when_entries_present() {
        assert_eq!(
            holiday_data_source_ui_state(false, false, false),
            DataSourceUiState::Loaded
        );
    }
}

#[cfg(test)]
mod makeup_table_dropdown_tests {
    use super::active_table_name;

    #[test]
    fn active_table_name_matches_by_id() {
        let tables = vec![
            (1_i64, "高一(上)".to_string()),
            (2_i64, "高一(下)".to_string()),
        ];
        assert_eq!(active_table_name(&tables, Some(2)), Some("高一(下)"));
    }

    #[test]
    fn active_table_name_none_when_no_active_or_unmatched() {
        let tables = vec![(1_i64, "高一(上)".to_string())];
        assert_eq!(active_table_name(&tables, None), None);
        assert_eq!(active_table_name(&tables, Some(99)), None);
        assert_eq!(active_table_name(&[], Some(1)), None);
    }
}
