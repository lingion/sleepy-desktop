//! 课程详情弹层纯决策(screens-2)。直译冻结基线 b356e2349 CourseDetailSheet.kt:
//! - :86-97 聚簇查找(同日 + timeJson 归一 + findClusters.firstOrNull + >=2 课)
//! - :105-153 字段组装(标题/时间 chip/五行 DetailRow/编辑入口)
//! - :167-248 默认置顶选择区(链组 >=2 层才显示 / repId / 顿号拼名 / 再点清除)
//! - TodayScreen.kt:215-218 编辑入口先收弹层再路由
//!
//! 聚簇/链组/簇键全部消费 sleepy_core::conflict 单点(禁复制实现)。
//! core-6 UndoManager 未落地: 撤回只留只读注入接缝 [`DetailUndoSource`]
//! (参照 screens-1 topbar ScheduleUndoSource 模式), 本层绝不出现第二份撤销栈。
//! 删除守卫 = 宿主注入的待撤回删除快照判定, 删除动作本体在宿主编辑流。
//! Kotlin trim 一律 core::wakeup::compat::grammar::kotlin_trim。

use std::collections::HashMap;

use crate::render::strings::{format_string, resolve_string};
use sleepy_core::conflict::{chain_groups, conflict_cluster_key, find_clusters, ConflictCluster};
use sleepy_core::model::Course;
use sleepy_core::wakeup::compat::grammar::kotlin_trim;

use super::model::{node_string, short_node_string};

/// 弹层可见性(:86 course != null)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailVisibility {
    Hidden,
    Visible,
}

pub fn detail_visibility(has_course: bool) -> DetailVisibility {
    if has_course {
        DetailVisibility::Visible
    } else {
        DetailVisibility::Hidden
    }
}

/// DetailRow(:122-131) 键值行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailRow {
    pub key: String,
    pub value: String,
}

/// 编辑入口动作(:142-152 onEdit != null 才画按钮)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailAction {
    Edit,
}

/// 默认置顶选择区(:167-248)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultTopSection {
    /// 簇键 = ConflictLayoutEngine.conflictClusterKey(cluster)(引擎唯一真值)。
    pub cluster_key: String,
    pub rows: Vec<DefaultTopRow>,
}

/// 图层单选行(:201-247)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultTopRow {
    /// layerRepId = layer.first().id(:202)。
    pub rep_id: i64,
    /// 该图层全部课程名顿号分隔(:204), 空名 → "—"。
    pub label: String,
    /// savedRepId == layerRepId(:206); 未存 = 系统默认无勾选。
    pub selected: bool,
}

/// 详情弹层完整决策输出。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseDetailSheet {
    pub visible: bool,
    /// :108 courseName.ifBlank { 课程详情 }。
    pub title: String,
    /// :118-120 timeString != null 才画 chip。
    pub time_chip: Option<String>,
    /// :122-131 顺序固定: 课程/老师/地点/时间/备注(空白字段行不画)。
    pub rows: Vec<DetailRow>,
    /// :135-140 冲突簇 >=2 链组层才有的置顶区。
    pub default_top: Option<DefaultTopSection>,
    pub edit_action: Option<DetailAction>,
}

fn kotlin_is_blank(s: &str) -> bool {
    kotlin_trim(s).is_empty()
}

/// 聚簇查找(:91-97): 同日过滤 → timeJson 非 None 先 normalizeNode →
/// findClusters 首簇含本课且 >=2 课。
fn cluster_for(
    course: &Course,
    all_courses: &[Course],
    time_json: Option<&str>,
) -> Option<ConflictCluster> {
    let same_day: Vec<Course> = all_courses
        .iter()
        .filter(|c| c.day == course.day)
        .cloned()
        .collect();
    let prepared: Vec<Course> = match time_json {
        None => same_day,
        Some(tj) => same_day.iter().map(|c| c.normalize_node(tj)).collect(),
    };
    find_clusters(&prepared, time_json)
        .into_iter()
        .find(|cluster| {
            cluster.courses.iter().any(|c| c.id == course.id) && cluster.courses.len() >= 2
        })
}

/// 置顶区(:167-248): chainGroups <2 层直接不显示(v7.10.16p 无真重叠不弹)。
fn default_top_section(
    cluster: &ConflictCluster,
    saved: Option<&HashMap<String, i64>>,
) -> Option<DefaultTopSection> {
    let cluster_key = conflict_cluster_key(cluster);
    let layers = chain_groups(&cluster.courses);
    if layers.len() < 2 {
        return None;
    }
    let saved_rep_id = saved.and_then(|m| m.get(&cluster_key)).copied();
    let rows = layers
        .iter()
        .map(|layer| {
            let rep_id = layer[0].id;
            let label = layer
                .iter()
                .map(|c| {
                    if kotlin_is_blank(&c.course_name) {
                        "—"
                    } else {
                        c.course_name.as_str()
                    }
                })
                .collect::<Vec<_>>()
                .join("、");
            DefaultTopRow {
                rep_id,
                label,
                selected: saved_rep_id == Some(rep_id),
            }
        })
        .collect();
    Some(DefaultTopSection { cluster_key, rows })
}

/// 详情弹层组装(:86-153), 未存置顶偏好版。
pub fn course_detail(
    course: &Course,
    time_string: Option<String>,
    all_courses: &[Course],
    time_json: Option<&str>,
    has_edit: bool,
) -> CourseDetailSheet {
    course_detail_with_saved(course, time_string, all_courses, time_json, has_edit, None)
}

/// 同上, 带已存置顶偏好(:184-186 conflictDefaultTopFlow 快照注入)。
pub fn course_detail_with_saved(
    course: &Course,
    time_string: Option<String>,
    all_courses: &[Course],
    time_json: Option<&str>,
    has_edit: bool,
    saved: Option<&HashMap<String, i64>>,
) -> CourseDetailSheet {
    let title = if kotlin_is_blank(&course.course_name) {
        resolve_string("course_detail_title")
    } else {
        course.course_name.clone()
    };
    let mut rows = Vec::new();
    rows.push(DetailRow {
        key: resolve_string("course_field_name"),
        value: if kotlin_is_blank(&course.course_name) {
            "—".into()
        } else {
            course.course_name.clone()
        },
    });
    if !kotlin_is_blank(&course.teacher) {
        rows.push(DetailRow {
            key: resolve_string("course_field_teacher"),
            value: course.teacher.clone(),
        }); // :272
    }
    if !kotlin_is_blank(&course.room) {
        rows.push(DetailRow {
            key: resolve_string("course_field_room"),
            value: course.room.clone(),
        }); // :273
    }
    rows.push(DetailRow {
        key: resolve_string("course_field_week"),
        // strings.xml:765 course_week_range "%1$s (%2$d-%3$d周)"
        value: format_string(
            "course_week_range",
            &[
                &short_node_string(course),
                &course.start_week.to_string(),
                &course.end_week.to_string(),
            ],
        ),
    });
    if !kotlin_is_blank(&course.note) {
        rows.push(DetailRow {
            key: resolve_string("course_field_note"),
            value: course.note.clone(),
        }); // :274
    }
    let default_top = cluster_for(course, all_courses, time_json)
        .as_ref()
        .and_then(|cluster| default_top_section(cluster, saved));
    CourseDetailSheet {
        visible: true,
        title,
        time_chip: time_string,
        rows,
        default_top,
        edit_action: if has_edit {
            Some(DetailAction::Edit)
        } else {
            None
        },
    }
}

/// 置顶行点击(:214-222): 已选再点 = 清除(rep null), 未存点选 = 写入 repId;
/// 回调优先(会话级 override), 无回调宿主退回持久化 — 路由选择归宿主, 这里只出变更值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultTopChange {
    pub cluster_key: String,
    pub rep_id: Option<i64>,
}

pub fn select_default_top(
    cluster_key: &str,
    layer_rep_id: i64,
    saved_rep_id: Option<i64>,
) -> DefaultTopChange {
    let rep = if saved_rep_id == Some(layer_rep_id) {
        None
    } else {
        Some(layer_rep_id)
    };
    DefaultTopChange {
        cluster_key: cluster_key.to_string(),
        rep_id: rep,
    }
}

/// 编辑入口决策(TodayScreen.kt:215-218): 先收弹层(selectedCourse=null)再路由课程。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditEntryDecision {
    pub dismiss: bool,
    pub route_course_id: Option<i64>,
}

pub fn edit_entry_decision(course_id: i64) -> EditEntryDecision {
    EditEntryDecision {
        dismiss: true,
        route_course_id: Some(course_id),
    }
}

// ==================== 撤回(core-6 接缝) ====================
// 修复轮 1(⚠️3): 原 delete_guard/DeleteState/DeleteGuard 已删除 —
// 基线全库检索无 pending 删除守卫实锚(CourseDetailSheet/TodayScreen 无删除入口;
// ScheduleViewModel.deleteCourse:833-838 直通 repo; ScheduleRepository.deleteCourse:737-744
// captureForUndo 后直删无守卫; AddCourseScreen:942-962 只有 showDeleteConfirm 确认弹窗),
// 属超规格发明, 按裁决移除。删除动作本体在宿主编辑流, 本层只留撤回接缝。

/// core-6 UndoManager 只读注入接缝(参照 screens-1 ScheduleUndoSource):
/// 撤销栈本体由 core-6 提供, 本层只消费可用性快照, 严禁第二份实现。
pub trait DetailUndoSource {
    fn has_undo(&self) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoAvailability {
    Available,
    Unavailable,
}

pub fn undo_availability(source: &impl DetailUndoSource) -> UndoAvailability {
    if source.has_undo() {
        UndoAvailability::Available
    } else {
        UndoAvailability::Unavailable
    }
}

/// 撤回删除动作凭据: 有可撤回栈才发出, 执行(回库/恢复)归 core-6 + 宿主。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UndoDeleteAction {
    pub course_id: i64,
}

pub fn undo_delete_action(
    source: &impl DetailUndoSource,
    course_id: i64,
) -> Option<UndoDeleteAction> {
    if source.has_undo() {
        Some(UndoDeleteAction { course_id })
    } else {
        None
    }
}

/// 详情时间 chip 的现成组装(宿主调用点: selectedCourse.nodeString, TodayScreen.kt:211)。
pub fn detail_time_string(course: &Course) -> String {
    node_string(course)
}
