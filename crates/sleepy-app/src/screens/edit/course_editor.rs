//! 课程编辑批义务 1: AddCourseScreen CourseEditor 状态机直译(b356e2349 :280-1003)。
//! 表单态/编辑回填/落地守卫/同名 carry/改组色草稿/保存管线。
//! Compose remember(key) 重建折算为 new()/adopt() 重建实例; 协程保存折算阶段状态机。
//! 上游单点(只读消费): meeting_block / validation / course_occurrence / save_dialogs /
//! theme::course_color::group_source_color_hex。

use chrono::NaiveDate;
use sleepy_core::date_utils::date_of_week;
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::store::PrefsStore;
use sleepy_core::time_table::{
    edge_candidates, max_standard_node, EdgeCandidate, DEFAULT_TIME_JSON,
};

use crate::host::repo::Repo;
use crate::render::strings::{format_string, resolve_string};
use crate::screens::edit::color_picker::ColorPickerState;
use crate::screens::edit::course_occurrence::conflict_details;
use crate::screens::edit::meeting_block::{
    apply_group_color_draft, apply_saved_group_color_to_uncolored_rows, build_course_entity,
    find_same_name_course, group_slots_for_edit, toggle_week, week_span_of, weeks_from_range,
    MeetingBlockDraft,
};
use crate::screens::edit::save_dialogs::OccurrenceSaveDialogs;
use crate::screens::edit::validation::{
    effective_time_json, validate_course_draft, EdgeSlotEdit, PendingEdgeInsert, ValidationIssue,
};
use crate::screens::today::model::{current_day_name, current_day_names};
use crate::theme::course_color::{group_source_color_hex, has_custom_color_hex};

/// AddCourseScreen.kt:1922-1959: 最后编辑起止时间时重新派生分钟数。
pub fn sync_irregular_duration(block: &mut MeetingBlockDraft) {
    block.duration_text = irregular_minutes_between(&block.start_time, &block.end_time)
        .map(|minutes| minutes.to_string())
        .unwrap_or_default();
}

/// LocalTime.parse(trim), including optional seconds and 0..9 fractional digits.
/// Parse fields explicitly: chrono's general parser also accepts single digits
/// and leap seconds, which ISO_LOCAL_TIME with STRICT resolution rejects.
fn parse_irregular_time(value: &str) -> Option<chrono::NaiveTime> {
    let bytes = sleepy_core::format::kotlin_trim(value).as_bytes();
    if bytes.get(2) != Some(&b':') {
        return None;
    }
    let pair = |offset: usize| {
        let a = *bytes.get(offset)?;
        let b = *bytes.get(offset + 1)?;
        (a.is_ascii_digit() && b.is_ascii_digit())
            .then(|| u32::from(a - b'0') * 10 + u32::from(b - b'0'))
    };
    let (second, nano) = match bytes.len() {
        5 => (0, 0),
        8..=18 if bytes[5] == b':' => {
            let nano = if bytes.len() == 8 {
                0
            } else {
                if bytes[8] != b'.' || !bytes[9..].iter().all(u8::is_ascii_digit) {
                    return None;
                }
                let fraction = bytes[9..]
                    .iter()
                    .fold(0_u32, |value, digit| value * 10 + u32::from(digit - b'0'));
                fraction * 10_u32.pow((18 - bytes.len()) as u32)
            };
            (pair(6)?, nano)
        }
        _ => return None,
    };
    chrono::NaiveTime::from_hms_nano_opt(pair(0)?, pair(3)?, second, nano)
}

fn irregular_minutes_between(start: &str, end: &str) -> Option<i32> {
    use chrono::Timelike;
    let start = parse_irregular_time(start)?;
    let end = parse_irregular_time(end)?;
    Some((end.hour() * 60 + end.minute()) as i32 - (start.hour() * 60 + start.minute()) as i32)
}

/// NumberField(:2468-2483) 的回调语义。输入中的原文由控件保存，非法
/// 整数不改模型，空输入回调最小值。跨午夜清空两项，保留保存前校验。
pub fn set_irregular_duration(block: &mut MeetingBlockDraft, input: &str) {
    use chrono::{Duration, Timelike};

    let minutes = if input.is_empty() {
        1
    } else if let Some(value) = sleepy_core::format::kotlin_to_int(input) {
        value.clamp(1, 1440)
    } else {
        return;
    };
    block.duration_text = minutes.to_string();
    if let Some(start) = parse_irregular_time(&block.start_time) {
        let end = start + Duration::minutes(i64::from(minutes));
        // LocalTime.toString() 省略零秒，非零秒则保留。
        block.end_time = if end.second() == 0 && end.nanosecond() == 0 {
            end.format("%H:%M").to_string()
        } else {
            end.to_string()
        };
    }
    if irregular_minutes_between(&block.start_time, &block.end_time)
        .is_some_and(|diff| diff != minutes)
    {
        block.end_time.clear();
        block.duration_text.clear();
    }
}

/// InitialCourseSlot(:237): 从空格子点进来的单次课入口。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InitialCourseSlot {
    pub table_id: i64,
    pub week: i32,
    pub day: i32,
    pub node: i32,
    pub step: i32,
}

/// CarriedDraft(:244-249): 「在同名课程基础上修改」带进编辑页的草稿。
#[derive(Debug, Clone, Default)]
pub struct CarriedDraft {
    pub blocks: Vec<MeetingBlockDraft>,
    pub group_color_hex: Option<String>,
    pub edge_inserts: Vec<PendingEdgeInsert>,
    pub edge_edits: Vec<EdgeSlotEdit>,
}

/// freshBlockId(:1042-1043): 永远接着当前最大编号往下编。
pub fn fresh_block_id(blocks: &[MeetingBlockDraft]) -> i32 {
    blocks.iter().map(|b| b.id).max().unwrap_or(0) + 1
}

/// savedRowsOf(:1046-1047): 这张卡现在保存会写出的行(课表/课名/别名取固定值)。
pub fn saved_rows_of(block: &MeetingBlockDraft) -> Vec<Course> {
    let mut days = block.days.clone();
    days.sort_unstable();
    days.iter()
        .map(|&day| build_course_entity(0, "", "", block, day, "", ""))
        .collect()
}

/// isUntouchedBlankCard(:1050-1053): 刚建出来什么样现在还是什么样 → 不算填过。
pub fn is_untouched_blank_card(block: &MeetingBlockDraft) -> bool {
    let Some(blank) = &block.blank_rows else {
        return false;
    };
    saved_rows_of(block) == *blank
}

/// findTargetBlockIndex(:1021-1027): PK 命中 sourceIds; 无编辑课 → -1。
pub fn find_target_block_index(blocks: &[MeetingBlockDraft], editing: Option<&Course>) -> i32 {
    let Some(eg) = editing else { return -1 };
    blocks
        .iter()
        .position(|b| b.source_ids.contains(&eg.id))
        .map(|i| i as i32)
        .unwrap_or(-1)
}

/// landingBlockIndex(:1031-1039): 带草稿转进来落第一张带来的卡(按 id 身份),
/// 否则落点进来的那行所在卡。
pub fn landing_block_index(
    blocks: &[MeetingBlockDraft],
    carried: Option<&CarriedDraft>,
    editing: Option<&Course>,
) -> i32 {
    let Some(first) = carried.and_then(|c| c.blocks.first()) else {
        return find_target_block_index(blocks, editing);
    };
    blocks
        .iter()
        .position(|b| b.id == first.id)
        .map(|i| i as i32)
        .unwrap_or(-1)
}

/// initialMeetingBlock(:1106-1144): 新建首卡展开; 编辑回填卡折叠(跳转 effect 再展开)。
pub fn initial_meeting_block(course: Option<&Course>, id: i32) -> MeetingBlockDraft {
    let Some(c) = course else {
        return MeetingBlockDraft::builder(id, vec![1], 1, 2, "08:00", "09:40")
            .expanded(true)
            .build();
    };
    let start_time = if sleepy_core::format::kotlin_is_blank(&c.start_time) {
        "08:00"
    } else {
        &c.start_time
    };
    let end_time = if sleepy_core::format::kotlin_is_blank(&c.end_time) {
        "09:40"
    } else {
        &c.end_time
    };
    MeetingBlockDraft::builder(id, vec![c.day], c.start_node, c.step, start_time, end_time)
        .source_ids(vec![c.id])
        .is_irregular_time(c.own_time)
        .start_week(c.start_week)
        .end_week(c.end_week)
        .week_type(c.week_type)
        .selected_weeks(c.explicit_weeks().unwrap_or_default())
        .room(&c.room)
        .teacher(&c.teacher)
        .note(&c.note)
        .color(&c.color)
        .fixed_date(c.fixed_date.clone())
        .color_mode(c.color_mode)
        .initial_start_node(Some(c.start_node))
        .initial_step(Some(c.step))
        .initial_start_week(Some(c.start_week))
        .initial_end_week(Some(c.end_week))
        .build()
}

#[derive(Debug, Clone)]
enum Phase {
    Idle,
    AwaitDestinations,
    AwaitConflicts,
    Done,
}

/// CourseEditor 状态容器。
pub struct CourseEditor {
    pub editing_course: Option<Course>,
    pub carried: Option<CarriedDraft>,
    pub initial_slot: Option<InitialCourseSlot>,
    pub show_full_editor: bool,
    pub course_name: String,
    pub course_alias: String,
    pub start_week: i32,
    pub end_week: i32,
    pub blocks: Vec<MeetingBlockDraft>,
    pub validation_issues: Vec<ValidationIssue>,
    pub saving: bool,
    pub save_error: Option<String>,
    pub saved_group_color_hex: String,
    pub draft_group_color_hex: Option<String>,
    pub pending_group_color_hex: Option<String>,
    pub pending_edge_inserts: Vec<PendingEdgeInsert>,
    pub pending_edge_edits: Vec<EdgeSlotEdit>,
    pub auto_expanded_block_id: Option<i32>,
    pub backfills: i32,
    /// 打开编辑页落地时待滚动到的卡 id(安卓 :472-486
    /// `animateScrollToItem`); 渲染层画到这张卡且 id 匹配时滚一次就清空,
    /// 同一张卡只滚一次, 用户手动收起后新增时段不再滚。
    pub pending_scroll_block_id: Option<i32>,
    /// onSaved 终态信号。
    pub saved: bool,
    pub delete_confirm: bool,
    /// 修复轮 1 接线: 改组色调色盘(两段式第一段, 基线 :581-589)。
    pub group_picker: Option<ColorPickerState>,
    /// 每卡颜色调色盘(卡 id, 状态; 基线 ColorSection :2301-2311)。
    pub block_picker: Option<(i32, ColorPickerState)>,
    /// 非常规节次候选弹层目标卡(:632-646)。
    pub edge_pick_target: Option<i32>,
    /// 新建槽位弹窗(卡 id, 候选; :647-661)。
    pub new_slot_target: Option<(i32, EdgeCandidate)>,
    /// 已有槽位默认时间编辑弹窗(节点, 起始, 结束; :662-675)。
    pub slot_edit_target: Option<(i32, String, String)>,
    pub dialogs: OccurrenceSaveDialogs,
    /// 保存挂起前读齐的上下文。
    pending_save: Option<PendingSave>,
    phase: Phase,
}

#[derive(Debug, Clone)]
struct PendingSave {
    drafts: Vec<Course>,
    editing_group: Option<String>,
    table: TimeTable,
    base: TimeTable,
    draft_time_json: String,
    snapshot: Vec<Course>,
    transfers: Vec<sleepy_core::prefs::holiday::HolidayTransferEntry>,
}

impl CourseEditor {
    /// CourseEditor 进入(:299-378): remember(editingCourse?.id) 重建。
    pub fn new(
        editing_course: Option<Course>,
        initial_slot: Option<InitialCourseSlot>,
        carried: Option<CarriedDraft>,
        max_std: i32,
    ) -> Self {
        let carried_blocks = carried
            .as_ref()
            .map(|c| c.blocks.clone())
            .unwrap_or_default();
        let show_full_editor = initial_slot.is_none() || editing_course.is_some();
        let mut first =
            initial_meeting_block(editing_course.as_ref(), fresh_block_id(&carried_blocks));
        if editing_course.is_none() {
            if let Some(slot) = initial_slot {
                first.days = vec![slot.day];
                first.start_week = slot.week;
                first.end_week = slot.week;
                first.start_node = slot.node;
                first.step = slot.step;
                first.is_irregular_node = slot.node < 1 || slot.node > max_std;
                first.selected_edge_node = slot.node;
            } else {
                first.blank_rows = Some(saved_rows_of(&first));
            }
        }
        let mut blocks = vec![first];
        blocks.extend(carried_blocks);
        Self {
            course_name: editing_course
                .as_ref()
                .map(|c| c.course_name.clone())
                .unwrap_or_default(),
            course_alias: editing_course
                .as_ref()
                .map(|c| c.alias.clone())
                .unwrap_or_default(),
            start_week: editing_course
                .as_ref()
                .map(|c| c.start_week)
                .or(initial_slot.map(|s| s.week))
                .unwrap_or(1),
            end_week: editing_course
                .as_ref()
                .map(|c| c.end_week)
                .or(initial_slot.map(|s| s.week))
                .unwrap_or(16),
            editing_course,
            carried,
            initial_slot,
            show_full_editor,
            blocks,
            validation_issues: Vec::new(),
            saving: false,
            save_error: None,
            saved_group_color_hex: String::new(),
            draft_group_color_hex: None,
            pending_group_color_hex: None,
            pending_edge_inserts: Vec::new(),
            pending_edge_edits: Vec::new(),
            auto_expanded_block_id: None,
            backfills: 0,
            pending_scroll_block_id: None,
            saved: false,
            delete_confirm: false,
            group_picker: None,
            block_picker: None,
            edge_pick_target: None,
            new_slot_target: None,
            slot_edit_target: None,
            dialogs: OccurrenceSaveDialogs::default(),
            pending_save: None,
            phase: Phase::Idle,
        }
    }

    /// 组色源色值(:358): 有草稿显示草稿, 否则已落库组色。
    pub fn group_source_color_hex(&self) -> String {
        self.draft_group_color_hex
            .clone()
            .unwrap_or_else(|| self.saved_group_color_hex.clone())
    }

    /// 编辑回填(:391-456): 同组课程按时段分组回填多卡。
    pub fn backfill<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        repo: &Repo<S, F>,
        table_id: i64,
        time_json: &str,
    ) {
        let Some(eg) = self.editing_course.clone() else {
            return;
        };
        if sleepy_core::format::kotlin_is_blank(&eg.group_id) {
            return;
        }
        let group_courses = repo.get_group_courses(table_id, &eg.group_id);
        if group_courses.is_empty() {
            return;
        }
        self.saved_group_color_hex = group_source_color_hex(&group_courses);
        let slots = group_slots_for_edit(&group_courses);
        let carried_blocks = self
            .carried
            .as_ref()
            .map(|c| c.blocks.clone())
            .unwrap_or_default();
        self.blocks.clear();
        let first_bid = fresh_block_id(&carried_blocks);
        let edge_nodes: Vec<i32> = sleepy_core::time_table::parse_time_slot_rows(time_json)
            .into_iter()
            .filter(|r| r.edge_class.is_some())
            .map(|r| r.node)
            .collect();
        // slots 在前: 耗尽后不再从区间取值, 自增次数与原手写 bid += 1 相同。
        for (courses, bid) in slots.into_iter().zip(first_bid..) {
            let first = &courses[0];
            let is_edge = edge_nodes.contains(&first.start_node);
            let mut days: Vec<i32> = courses.iter().map(|c| c.day).collect();
            days.sort_unstable();
            days.dedup();
            let start_time = if sleepy_core::format::kotlin_is_blank(&first.start_time) {
                "08:00"
            } else {
                &first.start_time
            };
            let end_time = if sleepy_core::format::kotlin_is_blank(&first.end_time) {
                "09:40"
            } else {
                &first.end_time
            };
            let mut b = MeetingBlockDraft::builder(
                bid,
                days,
                first.start_node,
                first.step,
                start_time,
                end_time,
            )
            .source_ids(courses.iter().map(|c| c.id).collect())
            .is_irregular_node(is_edge)
            .selected_edge_node(if is_edge { first.start_node } else { 0 })
            .is_irregular_time(first.own_time)
            .start_week(first.start_week)
            .end_week(first.end_week)
            .week_type(first.week_type)
            .selected_weeks(first.explicit_weeks().unwrap_or_default())
            .room(&first.room)
            .teacher(&first.teacher)
            .note(&first.note)
            .color(&first.color)
            .fixed_date(first.fixed_date.clone())
            .color_mode(first.color_mode)
            .initial_start_node(Some(first.start_node))
            .initial_step(Some(first.step))
            .initial_start_week(Some(first.start_week))
            .initial_end_week(Some(first.end_week))
            .build();
            if b.is_irregular_time {
                b.duration_text =
                    crate::screens::edit::validation::minutes_between(&b.start_time, &b.end_time)
                        .map(|m| m.to_string())
                        .unwrap_or_default();
            }
            self.blocks.push(b);
        }
        if !carried_blocks.is_empty() {
            self.auto_expanded_block_id = None;
            self.blocks.extend(carried_blocks);
        }
        self.backfills += 1;
        self.land();
    }

    /// 落地守卫(:472-484): 命中卡展开一次, 同卡不重复; 用户收起后新增时段不再撑开。
    /// land(:472-486): 算出落地卡下标, 命中新卡(用 id 守卫对象身份, 同安卓
    /// `autoExpandedBlock !== meetingBlocks[targetIdx]`)才展开并登记待滚动;
    /// 下标<0(新建课程, 无草稿/回填命中)不登记, 对齐安卓只在 targetIdx>=0 时滚。
    pub fn land(&mut self) {
        let idx = landing_block_index(
            &self.blocks,
            self.carried.as_ref(),
            self.editing_course.as_ref(),
        );
        if idx >= 0 {
            let target = &mut self.blocks[idx as usize];
            if self.auto_expanded_block_id != Some(target.id) {
                self.auto_expanded_block_id = Some(target.id);
                target.expanded = true;
                self.pending_scroll_block_id = Some(target.id);
            }
        }
    }

    /// 同名课程(:489-491): 仅新建模式查。
    pub fn same_name_course(&self, courses: &[Course]) -> Option<Course> {
        if self.editing_course.is_some() {
            return None;
        }
        find_same_name_course(courses, &self.course_name)
    }

    /// canSave(:493)。
    pub fn can_save(&self, courses: &[Course]) -> bool {
        !sleepy_core::format::kotlin_is_blank(&self.course_name)
            && !self.blocks.is_empty()
            && self.same_name_course(courses).is_none()
    }

    /// adoptExisting(:496-507): 填过的时段/组色草稿/暂存槽位带过去。
    pub fn carried_draft(&self) -> CarriedDraft {
        CarriedDraft {
            blocks: self
                .blocks
                .iter()
                .filter(|b| !is_untouched_blank_card(b))
                .cloned()
                .collect(),
            group_color_hex: self.draft_group_color_hex.clone(),
            edge_inserts: self.pending_edge_inserts.clone(),
            edge_edits: self.pending_edge_edits.clone(),
        }
    }

    /// 「在同名课程基础上修改」: 页面就地重建为那门课的编辑页(:261-275)。
    pub fn adopt(&self, existing: Course, max_std: i32) -> CourseEditor {
        let draft = self.carried_draft();
        let mut next = CourseEditor::new(
            Some(existing),
            self.initial_slot,
            Some(draft.clone()),
            max_std,
        );
        next.draft_group_color_hex = draft.group_color_hex.clone();
        next.pending_edge_inserts = draft.edge_inserts.clone();
        next.pending_edge_edits = draft.edge_edits.clone();
        next
    }

    /// 新增时段(:891-913): 沿用上一卡老师/地点; 新卡展开。
    pub fn add_slot(&mut self) {
        let previous = self.blocks.last();
        let room = previous.map(|b| b.room.clone()).unwrap_or_default();
        let teacher = previous.map(|b| b.teacher.clone()).unwrap_or_default();
        let mut b = MeetingBlockDraft::builder(
            fresh_block_id(&self.blocks),
            vec![2],
            3,
            2,
            "10:00",
            "11:40",
        )
        .start_week(1)
        .end_week(16)
        .week_type(0)
        .room(&room)
        .teacher(&teacher)
        .expanded(true)
        .build();
        b.blank_rows = Some(saved_rows_of(&b));
        self.blocks.push(b);
    }

    /// 应用到所有时段(:824-830)。
    pub fn apply_weeks_to_all_slots(&mut self) {
        for b in &mut self.blocks {
            b.start_week = self.start_week;
            b.end_week = self.end_week;
        }
    }

    /// 生效时间表(:315-323)。
    pub fn effective_time_json(&self, base: Option<&str>) -> String {
        effective_time_json(
            base.unwrap_or(DEFAULT_TIME_JSON),
            &self.pending_edge_inserts,
            &self.pending_edge_edits,
        )
    }

    pub fn edge_candidates(&self, base: Option<&str>) -> Vec<EdgeCandidate> {
        edge_candidates(&self.effective_time_json(base))
    }

    pub fn max_std(&self, base: Option<&str>) -> i32 {
        max_standard_node(&self.effective_time_json(base))
    }

    /// 卡头折叠开关(MeetingBlockEditor :1471-1473): 标题/箭头同一 toggle。
    pub fn toggle_block(&mut self, id: i32) {
        if let Some(b) = self.blocks.iter_mut().find(|b| b.id == id) {
            b.expanded = !b.expanded;
        }
    }

    /// 删除时段(:873): 只删卡, 不动其他卡展开态(删除叉与折叠开关互不串)。
    pub fn remove_block(&mut self, id: i32) {
        self.blocks.retain(|b| b.id != id);
    }

    /// canRemove(:865): 多于一张卡才有删除叉。
    pub fn can_remove(&self) -> bool {
        self.blocks.len() > 1
    }

    /// 简版表单摘要(:679-686): "$date · 周X · 第n-m节"; 异常回落空串。
    pub fn schedule_summary(&self, table: &TimeTable) -> String {
        let Some(block) = self.blocks.first() else {
            return String::new();
        };
        if block.days.len() != 1 {
            return String::new();
        }
        let day = block.days[0];
        let date = date_of_week(&table.start_date, block.start_week, day);
        let nodes = if block.step == 1 {
            block.start_node.to_string()
        } else {
            format!("{}-{}", block.start_node, block.start_node + block.step - 1)
        };
        let node_label = format_string("course_node_format", &[&nodes]);
        format!(
            "{} · {} · {}",
            date.format("%Y-%m-%d"),
            current_day_name(day),
            node_label
        )
    }

    /// 更多(:694): 简版 → 完整编辑页, 不提前保存。
    pub fn show_more(&mut self) {
        self.show_full_editor = true;
    }

    /// 改组色第一段(:581-589): 开调色盘, initialHex = 组色源 or 默认紫。
    pub fn open_group_picker(&mut self) {
        let source = self.group_source_color_hex();
        let initial = if sleepy_core::format::kotlin_is_blank(&source) {
            "#FF6750A4".to_string()
        } else {
            source
        };
        self.group_picker = Some(ColorPickerState::new(&initial));
    }

    /// 调色盘确认 → pendingGroupColorHex 暂存(:584-587), 返回选中色。
    pub fn confirm_picker(&mut self) -> String {
        let hex = self
            .group_picker
            .take()
            .map(|p| p.current_hex())
            .unwrap_or_default();
        self.pending_group_color_hex = Some(hex.clone());
        hex
    }

    pub fn cancel_picker(&mut self) {
        self.group_picker = None;
    }

    /// 每卡颜色调色盘(ColorSection :2301-2311)。
    pub fn open_block_picker(&mut self, block_id: i32) {
        let initial = self
            .blocks
            .iter()
            .find(|b| b.id == block_id)
            .map(|b| {
                if sleepy_core::format::kotlin_is_blank(&b.color) {
                    "#FF6750A4".to_string()
                } else {
                    b.color.clone()
                }
            })
            .unwrap_or_else(|| "#FF6750A4".into());
        self.block_picker = Some((block_id, ColorPickerState::new(&initial)));
    }

    pub fn confirm_block_picker(&mut self) {
        if let Some((id, picker)) = self.block_picker.take() {
            if let Some(b) = self.blocks.iter_mut().find(|b| b.id == id) {
                b.color = picker.current_hex();
                b.color_mode = sleepy_core::model::course_color_mode::CUSTOM;
            }
        }
    }

    pub fn cancel_block_picker(&mut self) {
        self.block_picker = None;
    }

    /// 每卡颜色开关(ColorSection :2238-2245): ON 首开落 AUTO, OFF 回 GROUP。
    pub fn set_block_color_mode(&mut self, block_id: i32, mode: i32) {
        if let Some(b) = self.blocks.iter_mut().find(|b| b.id == block_id) {
            b.color_mode = mode;
            if mode == sleepy_core::model::course_color_mode::AUTO {
                b.color = String::new();
            }
        }
    }

    /// weekType 切换(:1595-1601): 首次切按周次且无显式选择 → 起止周种子。
    pub fn set_week_type(&mut self, block_id: i32, week_type: i32, table_max_week: i32) {
        // 修复轮 2 P3: 周次域真源 = 课表 maxWeek(:328 coerceIn(1,30)), 非课程 end_week。
        let max_week = table_max_week.clamp(1, 30);
        let Some(b) = self.blocks.iter_mut().find(|b| b.id == block_id) else {
            return;
        };
        if week_type == 3 && b.selected_weeks.is_empty() {
            b.selected_weeks = weeks_from_range(b.start_week, b.end_week, max_week);
        }
        b.week_type = week_type;
    }

    /// 按周次多选(:1609-1613): toggle 后跨度随选中周更新。
    pub fn toggle_week_on_block(&mut self, block_id: i32, week: i32, table_max_week: i32) {
        // 修复轮 2 P3: weekSpanOf 域同用课表 maxWeek(:1612)。
        let max_week = table_max_week.clamp(1, 30);
        let Some(b) = self.blocks.iter_mut().find(|b| b.id == block_id) else {
            return;
        };
        b.selected_weeks = toggle_week(&b.selected_weeks, week);
        if let Some((lo, hi)) = week_span_of(&b.selected_weeks, max_week) {
            b.start_week = lo;
            b.end_week = hi;
        }
    }

    /// 非常规节次开关(:1827-1837): 开 → 候选弹层; 关 → 释放槽位并回收 owned 暂存。
    pub fn toggle_irregular_node(&mut self, block_id: i32, on: bool) {
        let Some(b) = self.blocks.iter_mut().find(|b| b.id == block_id) else {
            return;
        };
        if on {
            b.is_irregular_node = true;
            self.edge_pick_target = Some(block_id);
        } else {
            let released = b.selected_edge_node;
            b.is_irregular_node = false;
            b.selected_edge_node = 0;
            // :876-884 无他卡引用的 owned 暂存槽位回收。
            let referenced = self.blocks.iter().any(|o| {
                o.id != block_id && o.is_irregular_node && o.selected_edge_node == released
            });
            if !referenced {
                self.pending_edge_inserts
                    .retain(|ins| !(ins.owner_block_id == block_id && ins.node == released));
            }
        }
    }

    /// 候选弹层选已有槽位(:635-639)。
    pub fn pick_existing_edge(&mut self, node: i32) {
        if let Some(id) = self.edge_pick_target.take() {
            if let Some(b) = self.blocks.iter_mut().find(|b| b.id == id) {
                b.is_irregular_node = true;
                b.selected_edge_node = node;
            }
        }
    }

    /// 候选弹层选新建(:640-644) → NewEdgeSlotDialog。
    pub fn open_new_slot(&mut self, block_id: i32, candidate: EdgeCandidate) {
        self.edge_pick_target = None;
        self.new_slot_target = Some((block_id, candidate));
    }

    /// 新建槽位确认(:650-658): 暂存 insert 记归属 + 卡绑槽位。
    pub fn confirm_new_slot(&mut self, start: &str, end: &str) {
        let Some((id, candidate)) = self.new_slot_target.take() else {
            return;
        };
        self.pending_edge_inserts.push(PendingEdgeInsert {
            edge_class: candidate.edge_class(),
            node: candidate.node,
            start: start.into(),
            end: end.into(),
            owner_block_id: id,
        });
        if let Some(b) = self.blocks.iter_mut().find(|b| b.id == id) {
            b.is_irregular_node = true;
            b.selected_edge_node = candidate.node;
        }
    }

    pub fn cancel_new_slot(&mut self) {
        self.new_slot_target = None;
    }

    /// 已有槽位默认时间编辑确认(:667-671): 同节点旧编辑项覆盖。
    pub fn confirm_slot_edit(&mut self, node: i32, start: &str, end: &str) {
        self.pending_edge_edits.retain(|e| e.node != node);
        self.pending_edge_edits.push(EdgeSlotEdit {
            node,
            start: start.into(),
            end: end.into(),
        });
        self.slot_edit_target = None;
    }

    /// 非常规时间开关(:1890-1912): 开 → 预填生效时间+派生时长; 关 → 清空回落。
    pub fn toggle_irregular_time(&mut self, block_id: i32, on: bool, time_json: &str) {
        let Some(b) = self.blocks.iter_mut().find(|b| b.id == block_id) else {
            return;
        };
        if on {
            b.is_irregular_time = true;
            if sleepy_core::format::kotlin_is_blank(&b.start_time)
                || sleepy_core::format::kotlin_is_blank(&b.end_time)
            {
                let node = if b.is_irregular_node {
                    b.selected_edge_node
                } else {
                    b.start_node
                };
                let step = if b.is_irregular_node { 1 } else { b.step };
                if let Some((s, e)) = sleepy_core::time_table::effective_course_time(
                    false, "", "", node, step, time_json,
                ) {
                    b.start_time = s;
                    b.end_time = e;
                }
            }
            if sleepy_core::format::kotlin_is_blank(&b.duration_text) {
                b.duration_text =
                    crate::screens::edit::validation::minutes_between(&b.start_time, &b.end_time)
                        .map(|m| m.to_string())
                        .unwrap_or_default();
            }
        } else {
            b.is_irregular_time = false;
            b.start_time = String::new();
            b.end_time = String::new();
            b.duration_text = String::new();
        }
    }

    /// 改组色确认(:595-599): 只进草稿不写库。
    pub fn confirm_group_color(&mut self) {
        if let Some(hex) = self.pending_group_color_hex.take() {
            self.draft_group_color_hex = Some(hex);
        }
    }

    pub fn cancel_group_color(&mut self) {
        self.pending_group_color_hex = None;
    }

    /// 删除课程确认(:963-971): repo.deleteCourseGroup → onSaved。
    pub fn confirm_delete_course<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        repo: &mut Repo<S, F>,
        table_id: Option<i64>,
    ) {
        self.delete_confirm = false;
        if let (Some(tid), Some(eg)) = (table_id, self.editing_course.as_ref()) {
            repo.delete_course_group(tid, &eg.group_id);
        }
        self.saved = true;
    }

    /// performSave(:513-567): 校验 → 草稿装配(组色/固定日) → destinations/冲突审批 →
    /// saveCourseDraft 乐观并发。uuid 由调用方注入(纯逻辑层无随机源)。
    pub fn perform_save<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        repo: &mut Repo<S, F>,
        selected_table_id: Option<i64>,
        current_table: Option<&TimeTable>,
        new_group_id: &str,
        new_table_id: Option<i64>,
        today: NaiveDate,
    ) {
        if self.saving {
            return;
        }
        let time_json = self.effective_time_json(current_table.map(|t| t.time_json.as_str()));
        self.validation_issues = validate_course_draft(
            &self.course_name,
            &self.blocks,
            self.start_week,
            self.end_week,
            &time_json,
        );
        if !self.validation_issues.is_empty() {
            return;
        }
        let tid = selected_table_id;
        if let Some(slot) = self.initial_slot {
            if tid != Some(slot.table_id) {
                self.save_error = Some(resolve_string("occurrence_table_changed"));
                return;
            }
        }
        let group_id = self
            .editing_course
            .as_ref()
            .map(|c| c.group_id.clone())
            .unwrap_or_else(|| new_group_id.to_string());
        let draft_time_json = time_json.clone();
        // 编辑既有课且本次没改组色 → 补已落库组色(有自定义色值才补)。
        let saved_follow = if self.editing_course.is_some() && self.draft_group_color_hex.is_none()
        {
            let hex = self.saved_group_color_hex.clone();
            if has_custom_color_hex(&hex) {
                Some(hex)
            } else {
                None
            }
        } else {
            None
        };
        let mut raw: Vec<Course> = Vec::new();
        for block in &self.blocks {
            let mut days = block.days.clone();
            days.sort_unstable();
            for day in days {
                let row = build_course_entity(
                    tid.unwrap_or(0),
                    &group_id,
                    sleepy_core::format::kotlin_trim(&self.course_name),
                    block,
                    day,
                    sleepy_core::format::kotlin_trim(&self.course_alias),
                    &draft_time_json,
                );
                match current_table {
                    Some(table) if block.fixed_date.is_some() => {
                        if block.start_week != block.end_week || block.days.len() != 1 {
                            self.save_error = Some(resolve_string("occurrence_fixed_single_day"));
                            return;
                        }
                        let date = date_of_week(&table.start_date, block.start_week, day);
                        raw.push(Course {
                            fixed_date: Some(date.format("%Y-%m-%d").to_string()),
                            ..row
                        });
                    }
                    _ => raw.push(row),
                }
            }
        }
        let drafts = apply_saved_group_color_to_uncolored_rows(
            &apply_group_color_draft(&raw, self.draft_group_color_hex.as_deref()),
            saved_follow.as_deref(),
        );
        self.saving = true;
        self.save_error = None;
        // AddCourseScreen.kt:547 通过校验后才建表。
        let table_id = match tid.or(new_table_id) {
            Some(id) => id,
            None => match insert_empty_table(repo, today) {
                Ok(id) => {
                    repo.prefs_mut().set_current_table_id(id);
                    id
                }
                Err(error) => {
                    self.save_error = Some(error);
                    self.saving = false;
                    return;
                }
            },
        };
        // pipeline.effective_current_table 可能是建表前的旧缓存(delete 后未必同步清空), 只在其 id 与本次落库表一致时复用, 否则必须回查刚建的新表, 避免乐观锁对比到已删旧表(:853)。
        let Some(base) = current_table
            .filter(|t| t.id == table_id)
            .cloned()
            .or_else(|| repo.get_table(table_id))
        else {
            self.saving = false;
            return;
        };
        let table = TimeTable {
            time_json: draft_time_json.clone(),
            ..base.clone()
        };
        let transfers = repo.prefs_mut().get_holiday_transfers(table_id);
        let snapshot = repo.get_courses(table_id);
        let fixed_drafts: Vec<Course> = drafts
            .iter()
            .map(|d| Course {
                table_id,
                ..d.clone()
            })
            .collect();
        let editing_group = self.editing_course.as_ref().map(|c| c.group_id.clone());
        let pending = PendingSave {
            drafts: fixed_drafts.clone(),
            editing_group,
            table: table.clone(),
            base: base.clone(),
            draft_time_json,
            snapshot,
            transfers,
        };
        self.pending_save = Some(pending.clone());
        if pending.editing_group.is_none() {
            // 新建: 逐日期调休审批。
            self.dialogs
                .start_destinations(&pending.drafts, &pending.table, &pending.transfers);
            self.phase = Phase::AwaitDestinations;
            if self.dialogs.destinations_result.is_some() {
                self.answer(repo, None, today);
            }
        } else {
            // 组编辑保留既有调休语义, 直接冲突审批。
            self.enter_conflicts(pending.drafts, repo, today);
        }
    }

    fn enter_conflicts<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        resolved: Vec<Course>,
        repo: &mut Repo<S, F>,
        _today: NaiveDate,
    ) {
        let Some(mut pending) = self.pending_save.take() else {
            return;
        };
        pending.drafts = resolved;
        let existing: Vec<Course> = pending
            .snapshot
            .iter()
            .filter(|c| Some(&c.group_id) != pending.editing_group.as_ref())
            .cloned()
            .collect();
        let day_names = current_day_names();
        let day_refs: Vec<&str> = day_names.iter().map(String::as_str).collect();
        let details = conflict_details(
            &pending.drafts,
            &existing,
            &pending.table,
            &pending.transfers,
            &day_refs,
            &resolve_string("conflict_detail_line"),
        );
        self.dialogs.start_confirm_conflicts(&details);
        self.pending_save = Some(pending);
        self.phase = Phase::AwaitConflicts;
        if self.dialogs.conflicts_result == Some(true) {
            self.answer(repo, None, _today);
        }
    }

    /// 回答 destinations/冲突挂起点后推进; 落库仅一次 saveCourseDraft。
    pub fn answer<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        repo: &mut Repo<S, F>,
        index: Option<usize>,
        today: NaiveDate,
    ) {
        match std::mem::replace(&mut self.phase, Phase::Idle) {
            Phase::AwaitDestinations => {
                if self.dialogs.question.is_some() {
                    self.dialogs.answer(index);
                }
                match self.dialogs.destinations_result.clone() {
                    None => self.phase = Phase::AwaitDestinations,
                    Some(None) => {
                        self.saving = false;
                        self.phase = Phase::Done;
                    }
                    Some(Some(rows)) => self.enter_conflicts(rows, repo, today),
                }
            }
            Phase::AwaitConflicts => {
                if self.dialogs.question.is_some() {
                    self.dialogs.answer(index);
                }
                match self.dialogs.conflicts_result {
                    None => self.phase = Phase::AwaitConflicts,
                    Some(false) => {
                        self.saving = false;
                        self.phase = Phase::Done;
                    }
                    Some(true) => {
                        let Some(pending) = self.pending_save.take() else {
                            self.saving = false;
                            return;
                        };
                        let expected = pending.base.hydrated_with(
                            pending
                                .base
                                .period_table_id
                                .and_then(|id| repo.get_period(id))
                                .as_ref(),
                            today,
                        );
                        let saved = repo.save_course_draft(
                            &pending.drafts,
                            pending.editing_group.as_deref(),
                            &pending.snapshot,
                            &expected,
                            &pending.draft_time_json,
                            &pending.transfers,
                        );
                        if saved {
                            self.saved = true;
                        } else {
                            self.save_error = Some(resolve_string("occurrence_draft_stale"));
                        }
                        self.saving = false;
                        self.phase = Phase::Done;
                    }
                }
            }
            other => self.phase = other,
        }
    }
}

/// ScheduleViewModel.kt:536–552。手动建表和首次保存共用命名规则，调用方决定是否切表。
pub fn insert_empty_table<S: PrefsStore, F: Fn() -> i64 + Clone>(
    repo: &mut Repo<S, F>,
    today: NaiveDate,
) -> Result<i64, String> {
    let tables = repo.get_all_tables();
    let draft = crate::screens::manage::tables::new_table_draft(&tables, today);
    let template = crate::render::strings::resolve_string_locale(
        "default_table_with_num",
        &repo.prefs().get_language(),
    );
    let mut index = tables.len() + 1;
    let mut name = template.replace("%1$d", &index.to_string());
    while tables.iter().any(|table| table.name == name) {
        index += 1;
        name = template.replace("%1$d", &index.to_string());
    }
    repo.insert_table(TimeTable {
        name,
        start_date: draft.start_date,
        is_default: draft.is_default,
        ..TimeTable::default()
    })
}
