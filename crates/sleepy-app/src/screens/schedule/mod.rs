//! 课表页(screens-1 批): 周网格/冲突样式/周视图/拖拽浮卡/节次头/顶栏。
//! 真源: task-screens-1-brief.md; 行号证据一律冻结基线 b356e2349 blob。

pub mod conflict;
pub mod float_drag;
pub mod grid;
pub mod header;
pub mod topbar;
pub mod week;

use std::collections::HashMap;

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
            Some(conflict::apply_layer_rotation(&baseline, rotation_step.unwrap()))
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