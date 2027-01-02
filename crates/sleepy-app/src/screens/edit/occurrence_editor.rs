//! 课程编辑批义务 2: OccurrenceEditor.kt(b356e2349 全 278 行)表单态与保存管线直译。
//! 表单态: date/node/step/room/custom/start/end 种子; 节次行双头滑杆标准域判定
//! (:67-72 用户裁决「跟编辑节次完全对齐」); 幽灵基线 = 打开时刻 (startNode, step)
//! 重开随实体重算(:72)。保存管线(:74-129) = 快照 → require 校验 → 编辑副本 →
//! destinations 调休审批 → 冲突审批 → saveOccurrence 乐观并发。
//! suspend 折算显式阶段状态机; dismissed 是 saveOccurrence 返 true 的唯一终态信号。

use chrono::NaiveDate;
use sleepy_core::date_utils::{semester_status, SemesterStatus};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::holiday::course_date_for_date;
use sleepy_core::prefs::store::PrefsStore;
use sleepy_core::time_table::{effective_course_time, parse_time_slot_rows};

use crate::render::strings::resolve_string;
use crate::screens::edit::course_occurrence::{
    at_date, conflict_details, without, CourseOccurrence,
};
use crate::screens::edit::save_dialogs::OccurrenceSaveDialogs;
use crate::screens::today::model::{current_day_names, node_string};

/// 节次行滑杆显示口径(:163-166): raw 字符串态 → 夹进 1..maxStd。
/// nodeStart 钳 [1,maxStd]; nodeEnd 钳 [nodeStart,maxStd]; count ≥ 1 恒成立。
pub fn slider_display(raw_start: i32, raw_count: i32, max_std: i32) -> (i32, i32) {
    let node_start = raw_start.clamp(1, max_std);
    let node_end = (raw_start + raw_count - 1).clamp(node_start, max_std);
    (node_start, node_end)
}

/// 节次摘要(:187-191): 单节 slot_summary_period_single, 连节 slot_summary_period_range。
pub fn node_summary(node_start: i32, node_end: i32) -> String {
    let count = node_end - node_start + 1;
    if count <= 1 {
        resolve_string("slot_summary_period_single").replace("%1$d", &node_start.to_string())
    } else {
        resolve_string("slot_summary_period_range")
            .replace("%1$d", &node_start.to_string())
            .replace("%2$d", &node_end.to_string())
            .replace("%3$d", &count.to_string())
    }
}

/// RangeSlider 幽灵可见判据(GlassSlider :137-141): 显示区间任一端离开基线即画。
/// baseline None(新卡/无原值) → 永不画。
pub fn range_ghost_visible(display: (i32, i32), baseline: Option<(i32, i32)>) -> bool {
    let Some(base) = baseline else { return false };
    base.0 != display.0 || base.1 != display.1
}

/// 标准区间卡判定(:68): 起始节在 1..maxStd 连续标准域内且非常规节次卡。
pub fn standard_range(course: &Course, max_std: i32) -> bool {
    course.start_node >= 1 && course.start_node <= max_std && !course.is_irregular_node
}

#[derive(Debug, Clone)]
enum Phase {
    Idle,
    AwaitDelete,
    AwaitDestinations { replacement: Course },
    AwaitConflicts { replacement: Course },
    Done,
}

/// OccurrenceEditor 表单态 + 保存管线。
pub struct OccurrenceEditor {
    pub occurrence: CourseOccurrence,
    pub table: TimeTable,
    pub editing: bool,
    pub busy: bool,
    pub error: Option<String>,
    pub date: NaiveDate,
    pub node: String,
    pub step: String,
    pub room: String,
    pub custom: bool,
    pub start: String,
    pub end: String,
    pub max_std: i32,
    pub standard_range: bool,
    /// 幽灵基线 = 打开时刻原 (startNode, step); 重开随实体重算(新实例)。
    pub ghost_baseline: Option<(i32, i32)>,
    /// saveOccurrence 返 true → onDismiss 的唯一终态信号。
    pub dismissed: bool,
    /// 打开中的日期弹窗状态; None 即未打开。
    pub date_picker: Option<crate::render::date_time_pickers::DatePickerState>,
    pub dialogs: OccurrenceSaveDialogs,
    /// 挂起点前一次读齐的快照/调休(基线 scope.launch 开头读)。
    snapshot_pending: Option<(
        Vec<Course>,
        Vec<sleepy_core::prefs::holiday::HolidayTransferEntry>,
    )>,
    phase: Phase,
}

impl OccurrenceEditor {
    /// 打开弹窗: startInEdit = 浮窗「调整本次」入口。
    pub fn new(occurrence: CourseOccurrence, table: TimeTable, start_in_edit: bool) -> Self {
        let course = &occurrence.course;
        let custom = course.own_time;
        let range = effective_course_time(
            custom,
            &course.start_time,
            &course.end_time,
            course.start_node,
            course.step,
            &table.time_json,
        );
        let start = range
            .as_ref()
            .map(|r| r.0.clone())
            .unwrap_or_else(|| "08:00".into());
        let end = range
            .as_ref()
            .map(|r| r.1.clone())
            .unwrap_or_else(|| "09:40".into());
        let max_std = sleepy_core::time_table::max_standard_node(&table.time_json);
        let standard = standard_range(course, max_std);
        let ghost = (course.start_node, course.start_node + course.step - 1);
        Self {
            editing: start_in_edit,
            busy: false,
            error: None,
            date: occurrence.display_date,
            node: course.start_node.to_string(),
            step: course.step.to_string(),
            room: course.room.clone(),
            custom,
            start,
            end,
            max_std,
            standard_range: standard,
            ghost_baseline: Some(ghost),
            dismissed: false,
            date_picker: None,
            dialogs: OccurrenceSaveDialogs::default(),
            snapshot_pending: None,
            occurrence,
            table,
            phase: Phase::Idle,
        }
    }

    /// 滑杆逐帧写回(:198-201): node/step 字符串态, 解析失败落回原值。
    pub fn set_slider_values(&mut self, start: i32, end: i32) {
        self.node = start.to_string();
        self.step = (end - start + 1).to_string();
    }

    /// 当前显示区间(raw → 夹取); 摘要读它。
    pub fn display_range(&self) -> (i32, i32) {
        let raw_start = self
            .node
            .parse::<i32>()
            .unwrap_or(self.occurrence.course.start_node);
        let raw_count = self
            .step
            .parse::<i32>()
            .unwrap_or(self.occurrence.course.step);
        slider_display(raw_start, raw_count, self.max_std)
    }

    /// 当前是否画幽灵。
    pub fn ghost_visible(&self) -> bool {
        range_ghost_visible(self.display_range(), self.ghost_baseline)
    }

    /// 自定义时间开关(:217-220): 开启时用标准域起止预填。
    pub fn set_custom(&mut self, enabled: bool) {
        if enabled {
            let n = self
                .node
                .parse::<i32>()
                .unwrap_or(self.occurrence.course.start_node);
            let count = self
                .step
                .parse::<i32>()
                .unwrap_or(self.occurrence.course.step);
            if let Some((s, e)) =
                effective_course_time(false, "", "", n, count, &self.table.time_json)
            {
                self.start = s;
                self.end = e;
            }
        }
        self.custom = enabled;
    }

    fn finish(&mut self) {
        self.busy = false;
        self.phase = Phase::Done;
    }

    fn fail(&mut self, message: String) {
        self.error = Some(message);
        self.finish();
    }

    /// save(:74-129)。delete=false 走调整分支; true 走删除确认分支。
    pub fn save<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        repo: &mut crate::host::repo::Repo<S, F>,
        delete: bool,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.error = None;
        let course = self.occurrence.course.clone();
        let snapshot = repo.get_courses(self.table.id);
        let transfers = repo.prefs_mut().get_holiday_transfers(self.table.id);
        self.snapshot_pending = Some((snapshot.clone(), transfers.clone()));
        let original_transfers = course_date_for_date(self.occurrence.display_date, &transfers);
        if course.fixed_date.is_none() && original_transfers != Some(self.occurrence.source_date) {
            self.fail(resolve_string("occurrence_transfer_changed"));
            return;
        }
        if delete {
            let message = format!(
                "{}\n{} · {}",
                course.course_name,
                self.occurrence.display_date.format("%Y-%m-%d"),
                node_string(&course)
            );
            self.dialogs.ask_plain(
                "occurrence_delete_title",
                &message,
                vec![resolve_string("occurrence_delete")],
                true,
            );
            self.phase = Phase::AwaitDelete;
            return;
        }
        let target = self.date;
        if target != self.occurrence.display_date
            && semester_status(&self.table.start_date, self.table.max_week, target)
                != SemesterStatus::InRange
        {
            self.fail(resolve_string("occurrence_invalid_date"));
            return;
        }
        let Some(n) = self.node.parse::<i32>().ok() else {
            self.fail(resolve_string("occurrence_invalid_nodes"));
            return;
        };
        let Some(count) = self.step.parse::<i32>().ok() else {
            self.fail(resolve_string("occurrence_invalid_nodes"));
            return;
        };
        let rows = parse_time_slot_rows(&self.table.time_json);
        let nodes_ok = rows.iter().any(|r| r.node == n)
            && count > 0
            && count as usize <= rows.len()
            && (n as i64 + count as i64) <= i32::MAX as i64
            && (n..n + count).all(|v| rows.iter().any(|r| r.node == v));
        if !nodes_ok {
            self.fail(resolve_string("occurrence_invalid_nodes"));
            return;
        }
        if self.custom {
            let s = crate::screens::edit::validation::parse_hm(&self.start);
            let e = crate::screens::edit::validation::parse_hm(&self.end);
            match (s, e) {
                (Some(s), Some(e)) if e > s => {}
                _ => {
                    self.fail(resolve_string("occurrence_invalid_time"));
                    return;
                }
            }
        }
        // 库 room 可带首尾空白: 未改动必须逐字相同, 改动才 trim。
        let saved_room = if self.room == course.room {
            course.room.clone()
        } else {
            sleepy_core::format::kotlin_trim(&self.room).to_string()
        };
        let edited = Course {
            start_node: n,
            step: count,
            own_time: self.custom,
            is_irregular_node: rows.iter().any(|r| r.node == n && r.edge_class.is_some()),
            start_time: if self.custom {
                sleepy_core::format::kotlin_trim(&self.start).into()
            } else {
                String::new()
            },
            end_time: if self.custom {
                sleepy_core::format::kotlin_trim(&self.end).into()
            } else {
                String::new()
            },
            room: saved_room,
            ..course.clone()
        }
        .normalize_node(&self.table.time_json);
        if target == self.occurrence.display_date {
            let replacement = at_date(
                &edited,
                self.occurrence.source_date,
                &self.table,
                course.fixed_date.is_some(),
            );
            self.enter_conflicts(replacement, snapshot, transfers);
            // 空明细直接放行时立即落库(基线协程不挂起)。
            if self.dialogs.conflicts_result == Some(true) {
                self.answer(repo, None);
            }
        } else {
            let seed = at_date(&edited, target, &self.table, false);
            self.dialogs
                .start_destinations(std::slice::from_ref(&seed), &self.table, &transfers);
            self.phase = Phase::AwaitDestinations { replacement: seed };
            self.snapshot_pending = Some((snapshot, transfers));
        }
    }

    /// 目的地完成后的冲突审批 + 落库。
    pub fn answer<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        repo: &mut crate::host::repo::Repo<S, F>,
        index: Option<usize>,
    ) {
        match std::mem::replace(&mut self.phase, Phase::Idle) {
            Phase::AwaitDelete => {
                self.dialogs.answer(index);
                if index.is_none() {
                    self.finish();
                    return;
                }
                let (snapshot, transfers) = self.snapshot_pending.take().unwrap_or_default();
                let expected = self.expected_table(repo);
                let saved =
                    repo.save_occurrence(&self.occurrence, None, &snapshot, &expected, &transfers);
                if saved {
                    self.dismissed = true;
                } else {
                    self.error = Some(resolve_string("occurrence_stale"));
                }
                self.finish();
            }
            Phase::AwaitDestinations { replacement } => {
                self.dialogs.answer(index);
                match self.dialogs.destinations_result.clone() {
                    None => {
                        self.phase = Phase::AwaitDestinations { replacement };
                    }
                    Some(None) => self.finish(),
                    Some(Some(rows)) => {
                        if rows.len() != 1 {
                            self.finish();
                            return;
                        }
                        let (snapshot, transfers) =
                            self.snapshot_pending.take().unwrap_or_default();
                        self.enter_conflicts(rows[0].clone(), snapshot, transfers);
                    }
                }
            }
            Phase::AwaitConflicts { replacement } => {
                self.dialogs.answer(index);
                match self.dialogs.conflicts_result {
                    None => self.phase = Phase::AwaitConflicts { replacement },
                    Some(false) => self.finish(),
                    Some(true) => {
                        let (snapshot, transfers) =
                            self.snapshot_pending.take().unwrap_or_default();
                        let expected = self.expected_table(repo);
                        let saved = repo.save_occurrence(
                            &self.occurrence,
                            Some(replacement),
                            &snapshot,
                            &expected,
                            &transfers,
                        );
                        if saved {
                            self.dismissed = true;
                        } else {
                            self.error = Some(resolve_string("occurrence_stale"));
                        }
                        self.finish();
                    }
                }
            }
            other => self.phase = other,
        }
    }

    fn enter_conflicts(
        &mut self,
        replacement: Course,
        snapshot: Vec<Course>,
        transfers: Vec<sleepy_core::prefs::holiday::HolidayTransferEntry>,
    ) {
        let remaining = without(
            &self.occurrence.course,
            self.occurrence.source_date,
            &self.table.start_date,
        );
        let mut stored: Vec<Course> = snapshot
            .iter()
            .filter(|c| c.id != self.occurrence.course.id)
            .cloned()
            .collect();
        stored.extend(remaining);
        let day_names = current_day_names();
        let day_refs: Vec<&str> = day_names.iter().map(String::as_str).collect();
        let details = conflict_details(
            std::slice::from_ref(&replacement),
            &stored,
            &self.table,
            &transfers,
            &day_refs,
            &resolve_string("conflict_detail_line"),
        );
        self.dialogs.start_confirm_conflicts(&details);
        self.snapshot_pending = Some((snapshot, transfers));
        self.phase = Phase::AwaitConflicts { replacement };
    }

    fn expected_table<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &self,
        repo: &mut crate::host::repo::Repo<S, F>,
    ) -> TimeTable {
        use sleepy_jw::pipeline::preview::ScheduleImportStore;
        let stored = repo
            .get_table(self.table.id)
            .unwrap_or_else(|| self.table.clone());
        let bound = stored.period_table_id.and_then(|id| repo.get_period(id));
        let date = chrono::DateTime::from_timestamp_millis(ScheduleImportStore::now_millis(repo))
            .map(|t| t.with_timezone(&chrono::Local).date_naive())
            .unwrap_or_default();
        stored.hydrated_with(bound.as_ref(), date)
    }
}
