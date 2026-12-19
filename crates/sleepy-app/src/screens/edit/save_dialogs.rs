//! 课程编辑批: OccurrenceSaveDialogs.kt(b356e2349 :28-96)直译。
//! Kotlin suspendCancellableCoroutine 挂起点折算为同步状态机:
//! 协程跑到首个 ask 暂停 → question 暂存 → answer(index) 恢复跑到下一挂起点或完成。
//! destinations 的目的地询问/二次覆盖警告/源日警告三分支与基线逐字对位;
//! confirmConflicts 空明细直接放行。
//! 上游单点(只读消费): course_occurrence::{at_date, without};
//! core date_utils / prefs::holiday::course_date_for_date。

use chrono::{Datelike, NaiveDate};
use sleepy_core::date_utils::{current_week, semester_status, SemesterStatus};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::holiday::HolidayTransferEntry;

use crate::render::strings::resolve_string;
use crate::screens::edit::course_occurrence::{at_date, without};

/// 文案来源: Keys = 注入的 string 回调返回资源键名(基线测试 `{ id, _ -> id.toString() }` 折算),
/// Resolved = render::strings 单点解析并填充位置占位。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextSource {
    Keys,
    Resolved,
}

/// Question(:32): 一次挂起点的对话框内容。
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub title: String,
    pub message: String,
    pub choices: Vec<String>,
    pub destructive: bool,
}

/// destinations 运行内部阶段。
#[derive(Debug, Clone, PartialEq)]
enum DestPhase {
    NextDraft,
    NextDate,
    AwaitDestination {
        date: NaiveDate,
        incoming_source: NaiveDate,
    },
    AwaitOverwritten {
        date: NaiveDate,
    },
    AwaitTransfer {
        date: NaiveDate,
        outgoing_target: NaiveDate,
    },
}

#[derive(Debug, Clone)]
struct DestState {
    drafts: Vec<Course>,
    table: TimeTable,
    transfers: Vec<HolidayTransferEntry>,
    result: Vec<Course>,
    draft_i: usize,
    remaining: Vec<Course>,
    affected: Vec<NaiveDate>,
    date_i: usize,
    /// 当前日期已 resolved 的行, 待 remaining 拆分后追加。
    resolved: Option<Course>,
    phase: DestPhase,
}

/// 挂起的流程种类: answer 恢复后写回对应结果槽。
#[derive(Debug, Clone, PartialEq)]
enum Pending {
    None,
    Plain,
    Conflicts,
    Destinations,
}

/// OccurrenceSaveDialogs(:29-45): 决策属于挂起的不可变保存草稿, 不属于活表单。
#[derive(Debug, Clone)]
pub struct OccurrenceSaveDialogs {
    source: TextSource,
    pub question: Option<Question>,
    pending: Pending,
    dest: Option<DestState>,
    /// Some(Some(rows)) = 完成; Some(None) = 取消/中止。
    pub destinations_result: Option<Option<Vec<Course>>>,
    pub conflicts_result: Option<bool>,
    pub plain_answer: Option<Option<usize>>,
    /// require(occurrence_invalid_date) 抛错面对位: 错误文案。
    pub error: Option<String>,
}

fn iso(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

fn weekday(d: NaiveDate) -> i32 {
    d.weekday().number_from_monday() as i32
}

impl Default for OccurrenceSaveDialogs {
    fn default() -> Self {
        Self::new(TextSource::Resolved)
    }
}

impl OccurrenceSaveDialogs {
    pub fn new(source: TextSource) -> Self {
        Self {
            source,
            question: None,
            pending: Pending::None,
            dest: None,
            destinations_result: None,
            conflicts_result: None,
            plain_answer: None,
            error: None,
        }
    }

    fn text(&self, key: &str, args: &[String]) -> String {
        match self.source {
            TextSource::Keys => key.to_string(),
            TextSource::Resolved => {
                let mut s = resolve_string(key);
                for (i, arg) in args.iter().enumerate() {
                    let n = i + 1;
                    s = s
                        .replace(&format!("%{n}$s"), arg)
                        .replace(&format!("%{n}$d"), arg);
                }
                s
            }
        }
    }

    /// ask(:36-40): 挂起并暂存问题。
    fn ask(&mut self, title: String, message: String, choices: Vec<String>, destructive: bool) {
        self.question = Some(Question {
            title,
            message,
            choices,
            destructive,
        });
    }

    /// 通用 ask(删除确认/挪动确认): 调用方按 plain_answer 取结果。
    pub fn ask_plain(
        &mut self,
        title: &str,
        message: &str,
        choices: Vec<String>,
        destructive: bool,
    ) {
        self.pending = Pending::Plain;
        let resolved_title = self.text(title, &[]);
        self.ask(resolved_title, message.to_string(), choices, destructive);
    }

    /// destinations(:48-92): 只拆受调休决策影响的日期, 普通重复区间保持紧凑。
    /// 跑到首个挂起点暂停; 完成时写 destinations_result。
    pub fn start_destinations(
        &mut self,
        drafts: &[Course],
        table: &TimeTable,
        transfers: &[HolidayTransferEntry],
    ) {
        self.destinations_result = None;
        self.error = None;
        self.dest = Some(DestState {
            drafts: drafts.to_vec(),
            table: table.clone(),
            transfers: transfers.to_vec(),
            result: Vec::new(),
            draft_i: 0,
            remaining: Vec::new(),
            affected: Vec::new(),
            date_i: 0,
            resolved: None,
            phase: DestPhase::NextDraft,
        });
        self.pending = Pending::Destinations;
        self.run_destinations(None);
    }

    fn finish_destinations(&mut self, result: Option<Vec<Course>>) {
        self.dest = None;
        self.pending = Pending::None;
        self.destinations_result = Some(result);
    }

    /// answer(:41-45): 清问题并恢复挂起流程; 无问题时零动作。
    pub fn answer(&mut self, index: Option<usize>) {
        if self.question.take().is_none() {
            return;
        }
        match self.pending.clone() {
            Pending::None => {}
            Pending::Plain => {
                self.pending = Pending::None;
                self.plain_answer = Some(index);
            }
            Pending::Conflicts => {
                self.pending = Pending::None;
                self.conflicts_result = Some(index.is_some());
            }
            Pending::Destinations => self.run_destinations(Some(index)),
        }
    }

    /// invokeOnCancellation { question = null }: 取消挂起流程即关对话框。
    pub fn cancel(&mut self) {
        self.question = None;
        self.pending = Pending::None;
        self.dest = None;
    }

    fn run_destinations(&mut self, answer: Option<Option<usize>>) {
        let Some(mut st) = self.dest.take() else {
            return;
        };
        // 进入恢复: 按挂起阶段消费 answer 得到 resolved。
        if let Some(ans) = answer {
            match st.phase.clone() {
                DestPhase::AwaitDestination {
                    date,
                    incoming_source,
                } => {
                    match ans {
                        Some(0) => {
                            if semester_status(
                                &st.table.start_date,
                                st.table.max_week,
                                incoming_source,
                            ) != SemesterStatus::InRange
                            {
                                self.error = Some(self.text("occurrence_invalid_date", &[]));
                                self.finish_destinations(None);
                                return;
                            }
                            // 修复轮 1 P1: gate/消息/atDate 恒查原始草稿(基线 :54-57 谓词与 :69/:76/:82),
                            // remaining 只被拆分重赋值, 从不参与判定。
                            let draft = st.drafts[st.draft_i].clone();
                            st.resolved = Some(at_date(&draft, incoming_source, &st.table, false));
                        }
                        Some(1) => {
                            // 修复轮 1 P1: gate/消息/atDate 恒查原始草稿(基线 :54-57 谓词与 :69/:76/:82),
                            // remaining 只被拆分重赋值, 从不参与判定。
                            let draft = st.drafts[st.draft_i].clone();
                            let message = self.text(
                                "occurrence_overwritten_message",
                                &[draft.course_name.clone(), iso(date), iso(incoming_source)],
                            );
                            self.ask(
                                self.text("occurrence_overwritten_title", &[]),
                                message,
                                vec![self.text("occurrence_direct_anyway", &[])],
                                true,
                            );
                            st.phase = DestPhase::AwaitOverwritten { date };
                            self.dest = Some(st);
                            return;
                        }
                        _ => {
                            self.finish_destinations(None);
                            return;
                        }
                    }
                }
                DestPhase::AwaitOverwritten { date } => {
                    if ans.is_none() {
                        self.finish_destinations(None);
                        return;
                    }
                    // 修复轮 1 P1: gate/消息/atDate 恒查原始草稿(基线 :54-57 谓词与 :69/:76/:82),
                    // remaining 只被拆分重赋值, 从不参与判定。
                    let draft = st.drafts[st.draft_i].clone();
                    st.resolved = Some(at_date(&draft, date, &st.table, false));
                }
                DestPhase::AwaitTransfer { date, .. } => {
                    if ans.is_none() {
                        self.finish_destinations(None);
                        return;
                    }
                    // 修复轮 1 P1: gate/消息/atDate 恒查原始草稿(基线 :54-57 谓词与 :69/:76/:82),
                    // remaining 只被拆分重赋值, 从不参与判定。
                    let draft = st.drafts[st.draft_i].clone();
                    st.resolved = Some(at_date(&draft, date, &st.table, false));
                }
                _ => {}
            }
            // resolved 已定: 拆 remaining 并追加, 推进日期。
            let date = st.affected[st.date_i];
            let week = current_week(&st.table.start_date, date);
            let mut next: Vec<Course> = Vec::new();
            for row in &st.remaining {
                if row.in_week(week) {
                    next.extend(without(row, date, &st.table.start_date));
                } else {
                    next.push(row.clone());
                }
            }
            st.remaining = next;
            if let Some(r) = st.resolved.take() {
                st.result.push(r);
            }
            st.date_i += 1;
            st.phase = DestPhase::NextDate;
        }

        loop {
            match st.phase.clone() {
                DestPhase::NextDraft => {
                    if st.draft_i >= st.drafts.len() {
                        let result = std::mem::take(&mut st.result);
                        self.finish_destinations(Some(result));
                        return;
                    }
                    let draft = st.drafts[st.draft_i].clone();
                    if draft.fixed_date.is_some() {
                        st.result.push(draft);
                        st.draft_i += 1;
                        continue;
                    }
                    st.remaining = vec![draft];
                    let mut affected: Vec<NaiveDate> = st
                        .transfers
                        .iter()
                        .flat_map(|t| [t.source_date, t.target_date])
                        .collect();
                    affected.sort_unstable();
                    affected.dedup();
                    st.affected = affected;
                    st.date_i = 0;
                    st.phase = DestPhase::NextDate;
                }
                DestPhase::NextDate => {
                    if st.date_i >= st.affected.len() {
                        let rest = std::mem::take(&mut st.remaining);
                        st.result.extend(rest);
                        st.draft_i += 1;
                        st.phase = DestPhase::NextDraft;
                        continue;
                    }
                    let date = st.affected[st.date_i];
                    let week = current_week(&st.table.start_date, date);
                    // 修复轮 1 P1: gate/消息/atDate 恒查原始草稿(基线 :54-57 谓词与 :69/:76/:82),
                    // remaining 只被拆分重赋值, 从不参与判定。
                    let draft = st.drafts[st.draft_i].clone();
                    if semester_status(&st.table.start_date, st.table.max_week, date)
                        != SemesterStatus::InRange
                        || draft.day != weekday(date)
                        || !draft.in_week(week)
                    {
                        st.date_i += 1;
                        continue;
                    }
                    let incoming = st
                        .transfers
                        .iter()
                        .rev()
                        .find(|t| t.target_date == date)
                        .cloned();
                    let outgoing = st
                        .transfers
                        .iter()
                        .rev()
                        .find(|t| t.source_date == date)
                        .cloned();
                    if let Some(incoming) = incoming {
                        let message = self.text(
                            "occurrence_destination_message",
                            &[
                                draft.course_name.clone(),
                                iso(date),
                                iso(incoming.source_date),
                            ],
                        );
                        self.ask(
                            self.text("occurrence_destination_title", &[]),
                            message,
                            vec![
                                self.text("occurrence_follow_transfer", &[]),
                                self.text("occurrence_direct", &[]),
                            ],
                            false,
                        );
                        st.phase = DestPhase::AwaitDestination {
                            date,
                            incoming_source: incoming.source_date,
                        };
                        self.dest = Some(st);
                        self.pending = Pending::Destinations;
                        return;
                    }
                    // outgoing 必存在: 该日期在 affected 中且非 target 即 source。
                    let outgoing = outgoing.expect("affected date must be a transfer endpoint");
                    let message = self.text(
                        "occurrence_transfer_message",
                        &[
                            draft.course_name.clone(),
                            iso(date),
                            iso(outgoing.target_date),
                        ],
                    );
                    self.ask(
                        self.text("occurrence_transfer_title", &[]),
                        message,
                        vec![self.text("occurrence_continue", &[])],
                        false,
                    );
                    st.phase = DestPhase::AwaitTransfer {
                        date,
                        outgoing_target: outgoing.target_date,
                    };
                    self.dest = Some(st);
                    self.pending = Pending::Destinations;
                    return;
                }
                _ => unreachable!("resume phases consumed before loop"),
            }
        }
    }

    /// confirmConflicts(:94-95): 空明细直接 true; 否则挂起询问「仍然保存」。
    pub fn start_confirm_conflicts(&mut self, details: &[String]) {
        self.conflicts_result = None;
        if details.is_empty() {
            self.conflicts_result = Some(true);
            return;
        }
        self.pending = Pending::Conflicts;
        self.ask(
            self.text("conflict_detail_title", &[]),
            details.join("\n"),
            vec![self.text("conflict_detail_save_anyway", &[])],
            true,
        );
    }

    pub fn busy(&self) -> bool {
        self.question.is_some() || self.dest.is_some()
    }
}
