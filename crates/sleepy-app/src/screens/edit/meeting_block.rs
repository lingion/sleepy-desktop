//! 课程编辑批: AddCourseScreen 表单态纯逻辑段直译(b356e2349)。
//! MeetingBlockDraft(:151-230) + groupSlotsForEdit(:1011) + findSameNameCourse(:1058)
//! + applyGroupColorDraft(:1153) + applySavedGroupColorToUncoloredRows(:1170)
//! + buildCourseEntity(:1185) + irregularOptionsSummary(:1317)
//! + weekSpanOf/toggleWeek/weeksFromRange/weekBoundsForSave(:2333-2353)。
//!   Compose mutableStateOf 折算为普通可变字段; 幽灵/折叠派生口径逐字保留。
//!   上游单点(只读消费): time_to_node/encode_selected_weeks/kotlin_trim/has_custom_color。

use sleepy_core::format::{kotlin_is_blank, kotlin_trim};
use sleepy_core::model::{course_color_mode, encode_selected_weeks, Course};
use sleepy_core::time_table::time_to_node;

use crate::render::strings::resolve_string;
use crate::screens::edit::course_occurrence::import_name_key;
use crate::screens::today::model::{localized_day, DAY_NAMES};
use crate::theme::course_color::has_custom_color;

/// MeetingBlockDraft(:151-230): 一张上课时段卡的编辑工作副本。
/// 可变状态字段直存; 派生字段(selected_weeks 种子/irregular_options_expanded)在构造时算。
#[derive(Debug, Clone, PartialEq)]
pub struct MeetingBlockDraft {
    pub id: i32,
    pub source_ids: Vec<i64>,
    pub days: Vec<i32>,
    pub start_node: i32,
    pub step: i32,
    pub start_time: String,
    pub end_time: String,
    pub duration_text: String,
    pub start_week: i32,
    pub end_week: i32,
    pub week_type: i32,
    pub selected_weeks: Vec<i32>,
    pub room: String,
    pub teacher: String,
    pub note: String,
    pub color: String,
    pub color_mode: i32,
    pub is_irregular_node: bool,
    pub selected_edge_node: i32,
    pub is_irregular_time: bool,
    pub irregular_options_expanded: bool,
    pub expanded: bool,
    pub fixed_date: Option<String>,
    pub initial_start_node: Option<i32>,
    pub initial_step: Option<i32>,
    pub initial_start_week: Option<i32>,
    pub initial_end_week: Option<i32>,
    pub blank_rows: Option<Vec<Course>>,
}

impl MeetingBlockDraft {
    /// 构造默认值对位基线: startWeek=1/endWeek=16/weekType=0/colorMode=GROUP/
    /// expanded=false; irregularOptionsExpanded = isIrregularNode||isIrregularTime。
    pub fn new(
        id: i32,
        days: Vec<i32>,
        start_node: i32,
        step: i32,
        start_time: &str,
        end_time: &str,
    ) -> Self {
        Self::builder(id, days, start_node, step, start_time, end_time).build()
    }

    /// 链式构造器: 默认值同 new, 各 setter 覆盖后 build 派生种子/折叠态。
    pub fn builder(
        id: i32,
        days: Vec<i32>,
        start_node: i32,
        step: i32,
        start_time: &str,
        end_time: &str,
    ) -> Self {
        Self {
            id,
            source_ids: Vec::new(),
            days,
            start_node,
            step,
            start_time: start_time.into(),
            end_time: end_time.into(),
            duration_text: String::new(),
            start_week: 1,
            end_week: 16,
            week_type: 0,
            selected_weeks: Vec::new(),
            room: String::new(),
            teacher: String::new(),
            note: String::new(),
            color: String::new(),
            color_mode: course_color_mode::GROUP,
            is_irregular_node: false,
            selected_edge_node: 0,
            is_irregular_time: false,
            irregular_options_expanded: false,
            expanded: false,
            fixed_date: None,
            initial_start_node: None,
            initial_step: None,
            initial_start_week: None,
            initial_end_week: None,
            blank_rows: None,
        }
    }

    pub fn source_ids(mut self, v: Vec<i64>) -> Self {
        self.source_ids = v;
        self
    }
    pub fn start_week(mut self, v: i32) -> Self {
        self.start_week = v;
        self
    }
    pub fn end_week(mut self, v: i32) -> Self {
        self.end_week = v;
        self
    }
    pub fn week_type(mut self, v: i32) -> Self {
        self.week_type = v;
        self
    }
    pub fn selected_weeks(mut self, v: Vec<i32>) -> Self {
        self.selected_weeks = v;
        self
    }
    pub fn room(mut self, v: &str) -> Self {
        self.room = v.into();
        self
    }
    pub fn teacher(mut self, v: &str) -> Self {
        self.teacher = v.into();
        self
    }
    pub fn note(mut self, v: &str) -> Self {
        self.note = v.into();
        self
    }
    pub fn color(mut self, v: &str) -> Self {
        self.color = v.into();
        self
    }
    pub fn color_mode(mut self, v: i32) -> Self {
        self.color_mode = v;
        self
    }
    pub fn is_irregular_node(mut self, v: bool) -> Self {
        self.is_irregular_node = v;
        self
    }
    pub fn selected_edge_node(mut self, v: i32) -> Self {
        self.selected_edge_node = v;
        self
    }
    pub fn is_irregular_time(mut self, v: bool) -> Self {
        self.is_irregular_time = v;
        self
    }
    pub fn expanded(mut self, v: bool) -> Self {
        self.expanded = v;
        self
    }
    pub fn fixed_date(mut self, v: Option<String>) -> Self {
        self.fixed_date = v;
        self
    }
    pub fn initial_start_node(mut self, v: Option<i32>) -> Self {
        self.initial_start_node = v;
        self
    }
    pub fn initial_step(mut self, v: Option<i32>) -> Self {
        self.initial_step = v;
        self
    }
    pub fn initial_start_week(mut self, v: Option<i32>) -> Self {
        self.initial_start_week = v;
        self
    }
    pub fn initial_end_week(mut self, v: Option<i32>) -> Self {
        self.initial_end_week = v;
        self
    }

    /// 派生口径(:197-199/:211): 按周次且无显式选择 → 起止周种子;
    /// 非常规折叠栏 = 任一非常规项启用。
    pub fn build(mut self) -> Self {
        if self.selected_weeks.is_empty() && self.week_type == 3 {
            self.selected_weeks = (self.start_week..=self.end_week).collect();
        }
        self.irregular_options_expanded = self.is_irregular_node || self.is_irregular_time;
        self
    }
}

/// groupSlotsForEdit(:1011-1014): 按完整时段特征分组, 保序。
/// key = day|ownTime|startNode|step|startTime|endTime|startWeek|endWeek|type|selectedWeeks|room|teacher|fixedDate。
pub fn group_slots_for_edit(courses: &[Course]) -> Vec<Vec<Course>> {
    let mut order: Vec<String> = Vec::new();
    let mut buckets: std::collections::HashMap<String, Vec<Course>> =
        std::collections::HashMap::new();
    for c in courses {
        let key = format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            c.day,
            c.own_time,
            c.start_node,
            c.step,
            c.start_time,
            c.end_time,
            c.start_week,
            c.end_week,
            c.week_type,
            c.selected_weeks,
            c.room,
            c.teacher,
            c.fixed_date.clone().unwrap_or_default()
        );
        if !buckets.contains_key(&key) {
            order.push(key.clone());
        }
        buckets.entry(key).or_default().push(c.clone());
    }
    order
        .into_iter()
        .map(|k| buckets.remove(&k).unwrap())
        .collect()
}

/// findSameNameCourse(:1058-1062): 同名口径 = importNameKey; 取 id 最小行; 课名空白 → None。
pub fn find_same_name_course(existing: &[Course], course_name: &str) -> Option<Course> {
    if kotlin_is_blank(course_name) {
        return None;
    }
    let wanted = import_name_key(course_name);
    existing
        .iter()
        .filter(|c| import_name_key(&c.course_name) == wanted)
        .min_by_key(|c| c.id)
        .cloned()
}

/// applyGroupColorDraft(:1153-1162): 只动跟随组色的行; null 草稿原样返回。
pub fn apply_group_color_draft(drafts: &[Course], group_color_hex: Option<&str>) -> Vec<Course> {
    let Some(hex) = group_color_hex else {
        return drafts.to_vec();
    };
    drafts
        .iter()
        .map(|d| {
            if d.color_mode == course_color_mode::GROUP {
                Course {
                    color: hex.into(),
                    ..d.clone()
                }
            } else {
                d.clone()
            }
        })
        .collect()
}

/// applySavedGroupColorToUncoloredRows(:1170-1182): 给「跟随组色却无颜色值」的行补已落库组色。
/// 自带颜色值/自动散色/自定义色行原样; null 整份原样。
pub fn apply_saved_group_color_to_uncolored_rows(
    drafts: &[Course],
    group_color_hex: Option<&str>,
) -> Vec<Course> {
    let Some(hex) = group_color_hex else {
        return drafts.to_vec();
    };
    drafts
        .iter()
        .map(|d| {
            let uncolored = d.color_mode == course_color_mode::GROUP && !has_custom_color(d);
            if uncolored {
                Course {
                    color: hex.into(),
                    ..d.clone()
                }
            } else {
                d.clone()
            }
        })
        .collect()
}

/// buildCourseEntity(:1185-1240): 卡片 → 落库行。alias/teacher/room/note trim;
/// 边缘卡 step 锁 1; ownTime 反算真实节点; AUTO 色留空; 按周次编码显式周集。
pub fn build_course_entity(
    table_id: i64,
    group_id: &str,
    course_name: &str,
    block: &MeetingBlockDraft,
    day: i32,
    alias: &str,
    time_json: &str,
) -> Course {
    let (start_week, end_week) = week_bounds_for_save(block);
    let final_color = match block.color_mode {
        course_color_mode::CUSTOM => if_blank(&block.color, "#FF6750A4"),
        course_color_mode::AUTO => String::new(),
        _ => if_blank(&block.color, "#FF6750A4"),
    };
    let raw_start_node = if block.is_irregular_node {
        block.selected_edge_node
    } else {
        block.start_node
    };
    let raw_step = if block.is_irregular_node {
        1
    } else {
        block.step
    };
    let (final_node, final_step) =
        if block.is_irregular_time && !block.is_irregular_node && !kotlin_is_blank(time_json) {
            time_to_node(
                kotlin_trim(&block.start_time),
                kotlin_trim(&block.end_time),
                time_json,
            )
            .unwrap_or((raw_start_node, raw_step))
        } else {
            (raw_start_node, raw_step)
        };
    Course {
        id: 0,
        group_id: group_id.into(),
        table_id,
        course_name: course_name.into(),
        alias: kotlin_trim(alias).into(),
        fixed_date: block.fixed_date.clone(),
        teacher: kotlin_trim(&block.teacher).into(),
        room: kotlin_trim(&block.room).into(),
        note: kotlin_trim(&block.note).into(),
        day,
        start_node: final_node,
        step: final_step,
        start_week,
        end_week,
        week_type: block.week_type,
        selected_weeks: if block.week_type == 3 {
            encode_selected_weeks(&block.selected_weeks)
        } else {
            String::new()
        },
        color: final_color,
        color_mode: block.color_mode,
        is_irregular_node: block.is_irregular_node,
        own_time: block.is_irregular_time,
        start_time: if block.is_irregular_time {
            kotlin_trim(&block.start_time).into()
        } else {
            String::new()
        },
        end_time: if block.is_irregular_time {
            kotlin_trim(&block.end_time).into()
        } else {
            String::new()
        },
        ..Course::default()
    }
}

fn if_blank(value: &str, fallback: &str) -> String {
    if kotlin_is_blank(value) {
        fallback.into()
    } else {
        value.into()
    }
}

/// irregularOptionsSummary(:1317-1339): 折叠态摘要, 参数皆已解析文案/值。
pub fn irregular_options_summary(
    is_irregular_node: bool,
    is_irregular_time: bool,
    start_time: &str,
    end_time: &str,
    node_switch_label: &str,
    edge_node_label: &str,
    time_switch_label: &str,
) -> String {
    let mut parts: Vec<String> = Vec::new();
    if is_irregular_node {
        parts.push(format!("{node_switch_label} · {edge_node_label}"));
    }
    if is_irregular_time {
        if !kotlin_is_blank(start_time) && !kotlin_is_blank(end_time) {
            parts.push(format!("{time_switch_label} · {start_time}–{end_time}"));
        } else {
            parts.push(time_switch_label.into());
        }
    }
    parts.join(" / ")
}

/// weekSpanOf(:2333-2338): 1..maxWeek 内选中周的最小/最大; 无有效周 → None。
pub fn week_span_of(weeks: &[i32], max_week: i32) -> Option<(i32, i32)> {
    let in_range: Vec<i32> = weeks
        .iter()
        .copied()
        .filter(|w| *w >= 1 && *w <= max_week)
        .collect();
    let lo = *in_range.iter().min()?;
    let hi = *in_range.iter().max()?;
    Some((lo, hi))
}

/// toggleWeek(:2341-2342): 切换一周选中态, 返回新集合(升序去重), 不改入参。
pub fn toggle_week(selected: &[i32], week: i32) -> Vec<i32> {
    let mut out: Vec<i32> = selected.to_vec();
    if let Some(pos) = out.iter().position(|w| *w == week) {
        out.remove(pos);
    } else {
        out.push(week);
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// weeksFromRange(:2345-2346): 起止周区间夹进 1..maxWeek。
pub fn weeks_from_range(start: i32, end: i32, max_week: i32) -> Vec<i32> {
    (start.max(1)..=end.min(max_week)).collect()
}

/// weekBoundsForSave(:2349-2353): 按周次且有显式选择 → 选中周 min/max; 其余沿用起止周。
pub fn week_bounds_for_save(block: &MeetingBlockDraft) -> (i32, i32) {
    let picked = &block.selected_weeks;
    if block.week_type != 3 || picked.is_empty() {
        return (block.start_week, block.end_week);
    }
    (
        picked.iter().copied().min().unwrap_or(block.start_week),
        picked.iter().copied().max().unwrap_or(block.end_week),
    )
}

/// MeetingBlockSummary(:1679-1760): 卡头两行摘要, 收起/展开都显示。第一行日历
/// 摘要(星期/周次范围/单双周, "·" 连接), 第二行详情摘要(节次或非常规节次/时间,
/// 可选老师/地点, "·" 连接)。`effective_range` 对应安卓 `block.effectiveRange
/// (timeJson)`, 由调用方(渲染层持有 candidates)算好传入, 保持本函数纯逻辑。
pub fn meeting_block_summary(
    block: &MeetingBlockDraft,
    effective_range: Option<(&str, &str)>,
) -> (String, String) {
    let days_text = if block.days.is_empty() {
        resolve_string("select_at_least_one_day")
    } else {
        let mut sorted = block.days.clone();
        sorted.sort_unstable();
        sorted
            .iter()
            .map(|d| localized_day(*d, &DAY_NAMES))
            .collect::<Vec<_>>()
            .join(" / ")
    };
    let week_range_text = if block.start_week == block.end_week {
        resolve_string("slot_summary_week_single").replace("%1$d", &block.start_week.to_string())
    } else {
        resolve_string("slot_summary_week_range")
            .replace("%1$d", &block.start_week.to_string())
            .replace("%2$d", &block.end_week.to_string())
    };
    let week_type_text = match block.week_type {
        1 => resolve_string("week_odd"),
        2 => resolve_string("week_even"),
        3 => resolve_string("week_custom"),
        _ => resolve_string("week_every"),
    };
    let calendar_summary = [days_text, week_range_text, week_type_text].join(" · ");

    let timing_summary = if block.is_irregular_time {
        let start = if_blank(&block.start_time, "--:--");
        let end = if_blank(&block.end_time, "--:--");
        resolve_string("slot_summary_time_range")
            .replace("%1$s", &start)
            .replace("%2$s", &end)
    } else if block.is_irregular_node {
        let node_text = resolve_string("edge_node_label")
            .replace("%1$d", &block.selected_edge_node.to_string());
        match effective_range {
            Some((start, end)) => format!(
                "{node_text} · {}",
                resolve_string("slot_summary_time_range")
                    .replace("%1$s", start)
                    .replace("%2$s", end)
            ),
            None => node_text,
        }
    } else if block.step <= 1 {
        resolve_string("slot_summary_period_single").replace("%1$d", &block.start_node.to_string())
    } else {
        resolve_string("slot_summary_period_range")
            .replace("%1$d", &block.start_node.to_string())
            .replace("%2$d", &(block.start_node + block.step - 1).to_string())
            .replace("%3$d", &block.step.to_string())
    };
    let teacher_summary = if kotlin_is_blank(&block.teacher) {
        None
    } else {
        Some(resolve_string("slot_summary_teacher").replace("%1$s", kotlin_trim(&block.teacher)))
    };
    let room_summary = if kotlin_is_blank(&block.room) {
        None
    } else {
        Some(resolve_string("slot_summary_room").replace("%1$s", kotlin_trim(&block.room)))
    };
    let detail_summary = [Some(timing_summary), teacher_summary, room_summary]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    (calendar_summary, detail_summary)
}
