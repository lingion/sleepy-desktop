//! 课表页(screens-1 批): 周网格/冲突样式/周视图/拖拽浮卡/节次头/顶栏。
//! 真源: task-screens-1-brief.md; 行号证据一律冻结基线 b356e2349 blob。

pub mod conflict;
pub mod float_drag;
pub mod grid;
pub mod header;
pub mod row_scale;
pub mod topbar;
pub mod week;

use std::collections::HashMap;

use sleepy_core::model::Course;

/// 会话级置顶/轮换态(app-closeout 义务 3): ScheduleScreen.kt:134-140 两
/// remember map 的宿主等价。簇键 → courseId(topOverrides)与簇键 → 步数
/// (rotationSteps)同级持有 — HorizontalPager 翻页/周切换不丢; 纯会话级
/// 不落盘, 离开课表页即重置。键域不含 week/tableId(ConflictLayoutEngine.kt:
/// :551-555 键域裁定), 切表不清, 由离页 remember 生命周期兜底。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScheduleOverrideSession {
    pub top_overrides: HashMap<String, i64>,
    pub rotation_steps: HashMap<String, i32>,
}

impl ScheduleOverrideSession {
    /// setTopOverride(ScheduleScreen.kt:135-137): null → 删键, 非空 → 写入。
    pub fn set_top_override(&mut self, key: &str, course_id: Option<i64>) {
        match course_id {
            None => {
                self.top_overrides.remove(key);
            }
            Some(id) => {
                self.top_overrides.insert(key.to_string(), id);
            }
        }
    }

    /// onRotationStep(ScheduleScreen.kt:452-455): step<=0 → 删键, >0 → 写入。
    pub fn on_rotation_step(&mut self, key: &str, step: i32) {
        if step <= 0 {
            self.rotation_steps.remove(key);
        } else {
            self.rotation_steps.insert(key.to_string(), step);
        }
    }

    /// onDefaultTopChanged 会话侧(ScheduleScreen.kt:565-571, 评审 #4):
    /// radio 显式选默认置顶 → 同簇轮换让位(删键) + setTopOverride 同帧换层;
    /// 持久化写穿由宿主另行执行(两条通道一次写齐)。
    pub fn apply_default_top_change(&mut self, key: &str, rep_id: Option<i64>) {
        self.rotation_steps.remove(key);
        self.set_top_override(key, rep_id);
    }

    /// topOverrideId 消费口径(CourseTableView.kt:1200):
    /// topOverrides[key] ?: defaultTopMap[key] — 会话态遮蔽持久化。
    pub fn effective_top_override(
        &self,
        key: &str,
        defaults: &HashMap<String, i64>,
    ) -> Option<i64> {
        self.top_overrides
            .get(key)
            .or_else(|| defaults.get(key))
            .copied()
    }

    /// rotationLayerOrder(ConflictCard.kt:485-497): 置顶感知基准序 +
    /// N>=3 && step>0 闸门, 命中则 applyLayerRotation 完整层序;
    /// 未命中 None(走原 topOverride 通道)。整周期步数产出值等价基准序
    /// (评审 #4 用户置顶自动还原)。
    pub fn rotation_layer_order(
        cluster_courses: &[sleepy_core::model::Course],
        top_override_id: Option<i64>,
        rotation_step: Option<i32>,
    ) -> Option<Vec<i64>> {
        let baseline = conflict::override_aware_layer_order(cluster_courses, top_override_id);
        let active = baseline.len() >= 3 && rotation_step.map(|s| s > 0).unwrap_or(false);
        if active {
            Some(conflict::apply_layer_rotation(
                &baseline,
                rotation_step.unwrap(),
            ))
        } else {
            None
        }
    }

    /// 离开课表页 remember 生命周期等价: 两 map 一并重置。
    pub fn reset(&mut self) {
        self.top_overrides.clear();
        self.rotation_steps.clear();
    }
}

// ---- app-closeout 义务 8b: 空格子加课选区(app-closeout 会话态同落点先例) ----

/// QuickAddRange(QuickAddCourse.kt:37-39): day/startNode/endNode;
/// step = endNode - startNode + 1。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuickAddRange {
    pub day: i32,
    pub start_node: i32,
    pub end_node: i32,
}

impl QuickAddRange {
    pub fn step(&self) -> i32 {
        self.end_node - self.start_node + 1
    }
}

/// QuickAddCourseState(QuickAddCourse.kt:44-48): selection + dismiss。
/// capsuleBounds 由宿主绘制帧登记(胶囊矩形), outside_press 消费判定用。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QuickAddState {
    pub selection: Option<QuickAddRange>,
}

impl QuickAddState {
    pub fn select(&mut self, range: QuickAddRange) {
        self.selection = Some(range);
    }

    /// dismiss(): selection = null(:47)。
    pub fn dismiss(&mut self) {
        self.selection = None;
    }

    /// onConfirm(CourseTableView.kt:1374-1377): dismiss + 回传
    /// (day, startNode, step); 无选区 = 无动作。
    pub fn confirm(&mut self) -> Option<(i32, i32, i32)> {
        let sel = self.selection?;
        self.dismiss();
        Some((sel.day, sel.start_node, sel.step()))
    }

    /// dismissQuickAddOnOutsidePress(QuickAddCourse.kt:56-60): 选区存在
    /// 且按下不在胶囊内 → dismiss + 消费(同一下不得再起选区/开课)。
    /// 返回是否消费该按下。
    pub fn outside_press(&mut self, inside_capsule: bool) -> bool {
        if self.selection.is_some() && !inside_capsule {
            self.dismiss();
            true
        } else {
            false
        }
    }
}

/// 空格子轻点分型(CourseTableView.kt:1137-1140 B 契约):
/// 非浮动态轻点即选; 浮动态轻点无动作(长按通道才起);
/// 课程卡上层消费占格轻点(:1135-1136), 到不了空格层。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickAddTapAction {
    None,
    Select,
}

pub fn quick_add_tap_action(float_aware: bool, on_course_card: bool) -> QuickAddTapAction {
    if on_course_card || float_aware {
        QuickAddTapAction::None
    } else {
        QuickAddTapAction::Select
    }
}

/// remember(selectedTableId, selectedWeek)(ScheduleScreen.kt:168)键变
/// 重建等价: 键不同 → dismiss + 记新键; 同键选区存活。
pub fn sync_quick_add_session(
    state: &mut QuickAddState,
    key: &mut Option<(Option<i64>, i32)>,
    table_id: Option<i64>,
    week: i32,
) {
    let next = Some((table_id, week));
    if *key != next {
        state.dismiss();
        *key = next;
    }
}

/// 空格子长按判型(FloatOccurrence.kt:367-457 同判型, 常量与
/// host/float_gestures.rs 同源): 命中空格按下起等待; 越 slop(8dp) =
/// 滚动劫走全程静默; 静止按满 400ms = 起单节选区; 早松 = 无动作。
/// 桌面缝: 指针样本时间驱动(帧粒度), 与浮卡手势宿主同口径。
#[derive(Debug, Clone, Default)]
pub struct QuickAddPressTracker {
    waiting: Option<QuickAddPressWait>,
    stolen: bool,
}

#[derive(Debug, Clone, Copy)]
struct QuickAddPressWait {
    down: (f32, f32),
    down_ms: f64,
    cell: (i32, i32),
}

impl QuickAddPressTracker {
    /// 喂一拍指针样本。cell = 按下拍命中的空格 (day, node)(课程卡命中/
    /// 占位行传 None = 不起等待)。返回超时拍应起的选区(单节)。
    pub fn on_sample(
        &mut self,
        pos: (f32, f32),
        time_ms: f64,
        pressed: bool,
        cell: Option<(i32, i32)>,
    ) -> Option<QuickAddRange> {
        const LONG_PRESS_TIMEOUT_MS: f64 = 400.0;
        const TOUCH_SLOP_DP: f32 = 8.0;
        if !pressed {
            self.waiting = None;
            self.stolen = false;
            return None;
        }
        if let Some(wait) = self.waiting {
            let dist = ((pos.0 - wait.down.0).powi(2) + (pos.1 - wait.down.1).powi(2)).sqrt();
            if dist > TOUCH_SLOP_DP {
                self.waiting = None;
                self.stolen = true;
                return None;
            }
            if time_ms - wait.down_ms >= LONG_PRESS_TIMEOUT_MS {
                self.waiting = None;
                return Some(QuickAddRange {
                    day: wait.cell.0,
                    start_node: wait.cell.1,
                    end_node: wait.cell.1,
                });
            }
            return None;
        }
        if !self.stolen {
            if let Some(cell) = cell {
                self.waiting = Some(QuickAddPressWait {
                    down: pos,
                    down_ms: time_ms,
                    cell,
                });
            }
        }
        None
    }
}

/// 冲突标记长按判型(第 2 步, 卡 noRippleCombinedClickable 同口径):
/// 命中标记起等待; 越 slop(8dp) = 本次手势放弃; 静止按满 400ms = 长按
/// (选中该课具体课次); 早松 = 轻点(层数>=3 轮换一步, 否则该层置顶)。
/// 与 QuickAddPressTracker 同结构, 常量各自本地定义(screens 层不依赖
/// host::float_gestures, 避免反向依赖)。
#[derive(Debug, Clone, Default)]
pub struct ConflictMarkPressTracker {
    waiting: Option<ConflictMarkPressWait>,
    stolen: bool,
}

#[derive(Debug, Clone)]
struct ConflictMarkPressWait {
    down: (f32, f32),
    down_ms: f64,
    target: ConflictTapTarget,
}

/// 标记/后层卡点击目标(义务 13 接缝: ConflictHit 落的层信息直传, 不在
/// 手势层重算聚簇)。course = 该命中对应的课程(Mark=被隐藏的课, BackCard=
/// 自身), 长按选具体课次(chooseOccurrence)直接消费, 不必反查课表全量课程。
#[derive(Debug, Clone, PartialEq)]
pub struct ConflictTapTarget {
    pub cluster_key: String,
    pub course_id: i64,
    pub course: Course,
    pub layer_count: i32,
    pub layer_rep_id: i64,
}

/// 按下判型产物: 轻点(切换)或长按(选具体课次)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPressOutcome {
    Tap,
    LongPress,
}

impl ConflictMarkPressTracker {
    /// 喂一拍指针样本。target 仅在按下拍供给命中的标记目标(None = 空档,
    /// 不起等待)。返回本拍应执行的判型产物。
    pub fn on_sample(
        &mut self,
        pos: (f32, f32),
        time_ms: f64,
        pressed: bool,
        target: Option<ConflictTapTarget>,
    ) -> Option<(ConflictPressOutcome, ConflictTapTarget)> {
        const LONG_PRESS_TIMEOUT_MS: f64 = 400.0;
        const TOUCH_SLOP_DP: f32 = 8.0;
        if !pressed {
            self.stolen = false;
            return self
                .waiting
                .take()
                .map(|w| (ConflictPressOutcome::Tap, w.target));
        }
        if let Some(wait) = self.waiting.clone() {
            let dist = ((pos.0 - wait.down.0).powi(2) + (pos.1 - wait.down.1).powi(2)).sqrt();
            if dist > TOUCH_SLOP_DP {
                self.waiting = None;
                self.stolen = true;
                return None;
            }
            if time_ms - wait.down_ms >= LONG_PRESS_TIMEOUT_MS {
                self.waiting = None;
                self.stolen = true;
                return Some((ConflictPressOutcome::LongPress, wait.target));
            }
            return None;
        }
        if !self.stolen {
            if let Some(target) = target {
                self.waiting = Some(ConflictMarkPressWait {
                    down: pos,
                    down_ms: time_ms,
                    target,
                });
            }
        }
        None
    }
}
