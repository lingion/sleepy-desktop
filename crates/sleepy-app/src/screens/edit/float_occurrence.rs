//! 课程编辑批义务 3: FloatOccurrenceHandler.kt(b356e2349 全 155 行)直译。
//! 浮起卡落库管线 — 网格 commitFloatDrop / 浮框删除后的单次课移动与删除。
//! Kotlin suspend 折算为显式阶段状态机: 跑到首个 dialogs 挂起点暂停,
//! resume(answer) 继续, 落库只发生在终态之前的一次 save_occurrence。
//! C 契约(网格松手): saved → dismiss, 否决/过期 → spring_float_back;
//! D 契约(空白点击提交 pending 拉伸, resize_only): saved → dismiss, 否决 → revert_span。
//! 上游单点(只读消费): course_occurrence::{resolve, at_date, without, conflict_details};
//! save_dialogs::OccurrenceSaveDialogs; host::repo::Repo::save_occurrence。

use chrono::NaiveDate;
use sleepy_core::date_utils::date_of_week;
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::holiday::HolidayTransferEntry;
use sleepy_core::prefs::store::PrefsStore;
use sleepy_core::time_table::parse_time_slot_rows;

use sleepy_jw::pipeline::preview::ScheduleImportStore;

use crate::host::repo::Repo;
use crate::render::strings::resolve_string;
use crate::screens::edit::course_occurrence::{at_date, conflict_details, resolve, without};
use crate::screens::edit::save_dialogs::OccurrenceSaveDialogs;
use crate::screens::today::model::{current_day_name, current_day_names};

/// FloatEditIntent(:15): 浮起落库的用户动作意图 — 决定首确认标题。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatEditIntent {
    Move,
    SpanResize,
}

/// Outcome(:30)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Saved,
    Stale,
    NotFound,
    Canceled,
}

/// 一次落库管线的全部输入快照(基线挂起点前一次读齐)。
#[derive(Debug, Clone)]
struct MoveCtx {
    original: Course,
    occurrence: crate::screens::edit::course_occurrence::CourseOccurrence,
    target_date: NaiveDate,
    rows: Vec<sleepy_core::time_table::TimeSlotRow>,
    snapshot: Vec<Course>,
    transfers: Vec<HolidayTransferEntry>,
    expected_table: TimeTable,
    node: i32,
    step: i32,
}

#[derive(Debug, Clone)]
enum Phase {
    Idle,
    AwaitConfirm(Box<MoveCtx>),
    AwaitDestinations(Box<MoveCtx>),
    AwaitConflicts {
        ctx: Box<MoveCtx>,
        // 装箱: 内联的 Course 让该变体至少 328 字节, 其余变体最多 8 字节;
        // 与同枚举里已装箱的 MoveCtx 同做法, 只改存放位置, 取值不变。
        replacement: Box<Course>,
    },
    AwaitDelete(Box<MoveCtx>),
    Done(Outcome),
}

/// 确认文案的格位标签(:143-145): 「周二 第4-5节」。
pub fn span_label(day: i32, start_node: i32, step: i32) -> String {
    format!(
        "{} {}",
        current_day_name(day),
        resolve_string("course_node_format")
            .replace("%1$s", &format!("{start_node}-{}", start_node + step - 1))
    )
}

/// 跨周挪动的格位标签(:148-149): 「第 2 周 · 周二 第1-2节」。
pub fn week_span_label(week: i32, day: i32, start_node: i32, step: i32) -> String {
    format!(
        "{} · {}",
        resolve_string("schedule_current_week").replace("%1$d", &week.to_string()),
        span_label(day, start_node, step)
    )
}

/// FloatOccurrenceHandler(:27-154): 同一屏同一表串行使用。
pub struct FloatOccurrenceHandler {
    pub table: TimeTable,
    pub dialogs: OccurrenceSaveDialogs,
    phase: Phase,
}

fn fill(key: &str, args: &[String]) -> String {
    let mut s = resolve_string(key);
    for (i, arg) in args.iter().enumerate() {
        let n = i + 1;
        s = s
            .replace(&format!("%{n}$s"), arg)
            .replace(&format!("%{n}$d"), arg);
    }
    s
}

impl FloatOccurrenceHandler {
    pub fn new(table: TimeTable) -> Self {
        Self {
            table,
            dialogs: OccurrenceSaveDialogs::default(),
            phase: Phase::Idle,
        }
    }

    /// 终态取走; 未到终态返回 None。
    pub fn outcome(&self) -> Option<Outcome> {
        match &self.phase {
            Phase::Done(o) => Some(*o),
            _ => None,
        }
    }

    pub fn busy(&self) -> bool {
        !matches!(self.phase, Phase::Idle | Phase::Done(_))
    }

    pub fn deleting(&self) -> bool {
        matches!(self.phase, Phase::AwaitDelete(_))
    }

    fn finish(&mut self, outcome: Outcome) -> Outcome {
        self.phase = Phase::Done(outcome);
        outcome
    }

    /// move(:57-121)。跑到首个挂起点暂停或直接到终态。
    #[allow(clippy::too_many_arguments)]
    pub fn start_move<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        repo: &mut Repo<S, F>,
        projected: &Course,
        week: i32,
        day: i32,
        node: i32,
        step: i32,
        intent: FloatEditIntent,
        source_week: i32,
    ) {
        self.phase = Phase::Idle;
        let transfers = repo.prefs_mut().get_holiday_transfers(self.table.id);
        let snapshot = repo.get_courses(self.table.id);
        let Some(original) = snapshot.iter().find(|c| c.id == projected.id).cloned() else {
            self.finish(Outcome::NotFound);
            return;
        };
        let display_date = date_of_week(&self.table.start_date, source_week, projected.day);
        let Some(occurrence) = resolve(&original, display_date, &transfers) else {
            self.finish(Outcome::NotFound);
            return;
        };
        let target_date = date_of_week(&self.table.start_date, week, day);
        let rows = parse_time_slot_rows(&self.table.time_json);
        if node < 1 || step < 1 || (node..node + step).any(|n| !rows.iter().any(|r| r.node == n)) {
            self.finish(Outcome::NotFound);
            return;
        }
        let displayed = original.normalize_node(&self.table.time_json);
        let cross_week = week != source_week;
        let geometry_changed = cross_week
            || day != projected.day
            || node != displayed.start_node
            || step != displayed.step;
        // 几何未变: 直接完成, 不拆课程、不写库、不捕获撤回快照。
        if !geometry_changed {
            self.finish(Outcome::Saved);
            return;
        }
        let span_confirm = !cross_week
            && (intent == FloatEditIntent::SpanResize
                || (day == projected.day && node == displayed.start_node));
        let title = if span_confirm {
            "occurrence_span_confirm_title"
        } else {
            "occurrence_move_confirm_title"
        };
        let message = fill(
            "occurrence_change_confirm_message",
            &[
                original.course_name.clone(),
                if cross_week {
                    week_span_label(
                        source_week,
                        projected.day,
                        displayed.start_node,
                        displayed.step,
                    )
                } else {
                    span_label(projected.day, displayed.start_node, displayed.step)
                },
                if cross_week {
                    week_span_label(week, day, node, step)
                } else {
                    span_label(day, node, step)
                },
            ],
        );
        let ctx = Box::new(MoveCtx {
            original,
            occurrence,
            target_date,
            rows,
            snapshot,
            transfers,
            expected_table: self.expected_table(repo),
            node,
            step,
        });
        self.dialogs
            .ask_plain(title, &message, vec![resolve_string("ok")], false);
        self.phase = Phase::AwaitConfirm(ctx);
    }

    /// saveOccurrence 的期望表 = 库内行水合(基线 VM 传 effectiveCurrentTable;
    /// 注入时钟决定 hydratedWith 的 combo 日期, 与 repo 事务内同一 now_date)。
    fn expected_table<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &self,
        repo: &mut Repo<S, F>,
    ) -> TimeTable {
        let stored = repo
            .get_table(self.table.id)
            .unwrap_or_else(|| self.table.clone());
        let bound = stored.period_table_id.and_then(|id| repo.get_period(id));
        let date = chrono::DateTime::from_timestamp_millis(ScheduleImportStore::now_millis(repo))
            .map(|t| t.with_timezone(&chrono::Local).date_naive())
            .unwrap_or_default();
        stored.hydrated_with(bound.as_ref(), date)
    }

    /// 回答首确认/目的地/冲突任一挂起点后推进; 返回新的挂起点是否仍在。
    pub fn resume<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        repo: &mut Repo<S, F>,
        index: Option<usize>,
    ) {
        match std::mem::replace(&mut self.phase, Phase::Idle) {
            Phase::AwaitConfirm(ctx) => {
                self.dialogs.answer(index);
                if index.is_none() {
                    self.finish(Outcome::Canceled);
                    return;
                }
                // 时间模式沿用原课; ownTime/不规则时段课换格即换成目标节次栅格时间。
                let custom = ctx.original.own_time;
                let start = ctx
                    .rows
                    .iter()
                    .find(|r| r.node == ctx.node)
                    .map(|r| r.start.clone())
                    .unwrap_or_default();
                let end = ctx
                    .rows
                    .iter()
                    .find(|r| r.node == ctx.node + ctx.step - 1)
                    .map(|r| r.end.clone())
                    .unwrap_or_default();
                let edited = Course {
                    start_node: ctx.node,
                    step: ctx.step,
                    own_time: custom,
                    is_irregular_node: ctx
                        .rows
                        .iter()
                        .any(|r| r.node == ctx.node && r.edge_class.is_some()),
                    start_time: if custom { start } else { String::new() },
                    end_time: if custom { end } else { String::new() },
                    ..ctx.original.clone()
                }
                .normalize_node(&self.table.time_json);
                if ctx.target_date == ctx.occurrence.display_date {
                    let replacement = at_date(
                        &edited,
                        ctx.occurrence.source_date,
                        &self.table,
                        ctx.original.fixed_date.is_some(),
                    );
                    self.enter_conflicts(ctx, replacement);
                } else {
                    let seed = at_date(&edited, ctx.target_date, &self.table, false);
                    self.dialogs
                        .start_destinations(&[seed], &self.table, &ctx.transfers);
                    self.phase = Phase::AwaitDestinations(ctx);
                }
                self.pump(repo);
            }
            Phase::AwaitDestinations(ctx) => {
                self.dialogs.answer(index);
                self.phase = Phase::AwaitDestinations(ctx);
                self.pump(repo);
            }
            Phase::AwaitConflicts { ctx, replacement } => {
                self.dialogs.answer(index);
                self.phase = Phase::AwaitConflicts { ctx, replacement };
                self.pump(repo);
            }
            other => {
                self.phase = other;
            }
        }
    }

    fn enter_conflicts(&mut self, ctx: Box<MoveCtx>, replacement: Course) {
        let remaining = without(
            &ctx.original,
            ctx.occurrence.source_date,
            &self.table.start_date,
        );
        let mut stored: Vec<Course> = ctx
            .snapshot
            .iter()
            .filter(|c| c.id != ctx.original.id)
            .cloned()
            .collect();
        stored.extend(remaining);
        let day_names = current_day_names();
        let day_refs: Vec<&str> = day_names.iter().map(String::as_str).collect();
        let details = conflict_details(
            std::slice::from_ref(&replacement),
            &stored,
            &self.table,
            &ctx.transfers,
            &day_refs,
            &resolve_string("conflict_detail_line"),
        );
        self.dialogs.start_confirm_conflicts(&details);
        self.phase = Phase::AwaitConflicts {
            ctx,
            replacement: Box::new(replacement),
        };
    }

    /// 连续推进: 目的地完成 → 冲突询问; 冲突通过 → 一次落库。
    fn pump<S: PrefsStore, F: Fn() -> i64 + Clone>(&mut self, repo: &mut Repo<S, F>) {
        loop {
            match std::mem::replace(&mut self.phase, Phase::Idle) {
                Phase::AwaitDestinations(ctx) => match self.dialogs.destinations_result.clone() {
                    None => {
                        self.phase = Phase::AwaitDestinations(ctx);
                        return;
                    }
                    Some(None) => {
                        self.finish(Outcome::Canceled);
                        return;
                    }
                    Some(Some(rows)) => {
                        if rows.len() != 1 {
                            self.finish(Outcome::Canceled);
                            return;
                        }
                        self.enter_conflicts(ctx, rows[0].clone());
                    }
                },
                Phase::AwaitConflicts { ctx, replacement } => match self.dialogs.conflicts_result {
                    None => {
                        self.phase = Phase::AwaitConflicts { ctx, replacement };
                        return;
                    }
                    Some(false) => {
                        self.finish(Outcome::Canceled);
                        return;
                    }
                    Some(true) => {
                        let saved = repo.save_occurrence(
                            &ctx.occurrence,
                            Some(*replacement),
                            &ctx.snapshot,
                            &ctx.expected_table,
                            &ctx.transfers,
                        );
                        self.finish(if saved {
                            Outcome::Saved
                        } else {
                            Outcome::Stale
                        });
                        return;
                    }
                },
                other => {
                    self.phase = other;
                    return;
                }
            }
        }
    }

    /// delete(:152-...): 先确认弹窗, replacement=None 拆行落库。
    pub fn start_delete<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        repo: &mut Repo<S, F>,
        projected: &Course,
        week: i32,
    ) {
        self.phase = Phase::Idle;
        let transfers = repo.prefs_mut().get_holiday_transfers(self.table.id);
        let snapshot = repo.get_courses(self.table.id);
        let Some(original) = snapshot.iter().find(|c| c.id == projected.id).cloned() else {
            self.finish(Outcome::NotFound);
            return;
        };
        let display_date = date_of_week(&self.table.start_date, week, projected.day);
        let Some(occurrence) = resolve(&original, display_date, &transfers) else {
            self.finish(Outcome::NotFound);
            return;
        };
        let message = format!(
            "{}\n{} · {}",
            original.course_name,
            occurrence.display_date.format("%Y-%m-%d"),
            crate::screens::today::model::node_string(&original)
        );
        let ctx = Box::new(MoveCtx {
            original,
            occurrence,
            target_date: display_date,
            rows: Vec::new(),
            snapshot,
            transfers,
            expected_table: self.expected_table(repo),
            node: 0,
            step: 0,
        });
        self.dialogs.ask_plain(
            "occurrence_delete_title",
            &message,
            vec![resolve_string("occurrence_delete")],
            true,
        );
        self.phase = Phase::AwaitDelete(ctx);
    }

    pub fn resume_delete<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        repo: &mut Repo<S, F>,
        index: Option<usize>,
    ) {
        match std::mem::replace(&mut self.phase, Phase::Idle) {
            Phase::AwaitDelete(ctx) => {
                self.dialogs.answer(index);
                if index.is_none() {
                    self.finish(Outcome::Canceled);
                    return;
                }
                let saved = repo.save_occurrence(
                    &ctx.occurrence,
                    None,
                    &ctx.snapshot,
                    &ctx.expected_table,
                    &ctx.transfers,
                );
                self.finish(if saved {
                    Outcome::Saved
                } else {
                    Outcome::Stale
                });
            }
            other => self.phase = other,
        }
    }
}
