//! G8 双指行高缩放: 会话态 + 手势规约(修复批 B2 单元 3)。
//! 基线: ScheduleScreen.kt:163-166(rowHeightScale/savedRowScale/scaleUncommitted =
//! |diff|>0.001f, remember(selectedTableId)), :296-299 onScaleCommit 落盘,
//! :736-744 scale_keep 钮; CourseTableView.kt:1525-1636 verticalResizeGesture
//! (两指纵向跨度比例 → rowHeightFromVerticalSpan, 锁阈 locksVerticalResize,
//! 横向占优只消费不缩放, 少于两指重置)。模型函数在 grid.rs 已冻结直译, 本模块只做
//! 会话状态与手势帧规约, 供宿主接真消费(此前两者均无消费方)。

use crate::screens::schedule::grid::{
    locks_vertical_resize, row_height_from_vertical_span, MAX_ROW_DP, MIN_ROW_DP,
    VERTICAL_DOMINANCE_RATIO, VERTICAL_GESTURE_THRESHOLD_DP,
};

/// 会话态(ScheduleScreen.kt:163-166): 表切换重置为偏好值(remember 键语义)。
#[derive(Debug, Clone, PartialEq)]
pub struct RowScaleSession {
    pub table_id: Option<i64>,
    pub scale: f32,
    pub saved: f32,
}

impl Default for RowScaleSession {
    fn default() -> Self {
        Self {
            table_id: None,
            scale: 1.0,
            saved: 1.0,
        }
    }
}

impl RowScaleSession {
    /// remember(selectedTableId) { mutableFloatStateOf(AppPrefs.getGridRowScale()) }:
    /// 键变重建, 两值同源; 未提交改动丢弃(基线语义)。
    pub fn sync_table(&mut self, table_id: Option<i64>, pref_scale: f32) {
        if self.table_id != table_id {
            self.table_id = table_id;
            self.scale = pref_scale;
            self.saved = pref_scale;
        }
    }

    /// scaleUncommitted = abs(rowHeightScale - savedRowScale) > 0.001f(:166)。
    pub fn uncommitted(&self) -> bool {
        (self.scale - self.saved).abs() > 0.001
    }

    /// onRowHeightScaleChange: nextRowHeight / baseRowHeight.coerceAtLeast(1f)(:1617-1619)。
    pub fn set_from_row_height(&mut self, next_row_dp: f32, base_row_dp: f32) {
        self.scale = next_row_dp / base_row_dp.max(1.0);
    }

    /// onScaleCommit(:296-299): 落盘 + saved 追平, 返回待写偏好的值。
    pub fn commit(&mut self) -> f32 {
        self.saved = self.scale;
        self.scale
    }
}

/// 手势事件规约: Start/Move/End(egui Event::Touch 的对位输入)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TouchEvent {
    Start { id: u64, x: f32, y: f32 },
    Move { id: u64, x: f32, y: f32 },
    End { id: u64 },
}

/// 单帧结果: row_dp = 新行高(锁定态才有); consume = 本帧手势归网格所有。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinchOutcome {
    pub row_dp: Option<f32>,
    pub consume: bool,
}

impl PinchOutcome {
    pub const IDLE: Self = Self {
        row_dp: None,
        consume: false,
    };
}

/// 手势会话(CourseTableView verticalResizeGesture pointerInput 局部变量组)。
#[derive(Debug, Default)]
pub struct PinchGesture {
    touches: Vec<(u64, f32, f32)>,
    start_vertical_span: Option<f32>,
    start_horizontal_span: f32,
    start_row_dp: f32,
    locked: bool,
}

impl PinchGesture {
    pub fn ingest(&mut self, ev: TouchEvent) {
        match ev {
            TouchEvent::Start { id, x, y } => {
                if let Some(t) = self.touches.iter_mut().find(|t| t.0 == id) {
                    *t = (id, x, y);
                } else {
                    self.touches.push((id, x, y));
                }
            }
            TouchEvent::Move { id, x, y } => {
                if let Some(t) = self.touches.iter_mut().find(|t| t.0 == id) {
                    *t = (id, x, y);
                }
            }
            TouchEvent::End { id } => {
                self.touches.retain(|t| t.0 != id);
            }
        }
        if self.touches.len() < 2 {
            self.reset();
        }
    }

    /// 基线 pressed.size < 2 → startVerticalSpan/anchor/locked 全清。
    pub fn reset(&mut self) {
        self.start_vertical_span = None;
        self.start_horizontal_span = 0.0;
        self.start_row_dp = 0.0;
        self.locked = false;
    }

    /// 每帧规约: 返回行高变化与消费标记。
    pub fn update(
        &mut self,
        current_row_dp: f32,
        _base_row_dp: f32,
        content_scale: f32,
    ) -> PinchOutcome {
        if self.touches.len() < 2 {
            return PinchOutcome::IDLE;
        }
        let (_, x0, y0) = self.touches[0];
        let (_, x1, y1) = self.touches[1];
        let vertical_span = (y0 - y1).abs();
        let horizontal_span = (x0 - x1).abs();
        if self.start_vertical_span.is_none() {
            self.start_vertical_span = Some(vertical_span.max(1.0));
            self.start_horizontal_span = horizontal_span;
            self.start_row_dp = current_row_dp;
        }
        if !self.locked
            && locks_vertical_resize(
                self.start_vertical_span.unwrap(),
                vertical_span,
                self.start_horizontal_span,
                horizontal_span,
            )
        {
            self.locked = true;
        }
        if self.locked {
            let safe = content_scale.clamp(0.7, 1.3);
            let next = row_height_from_vertical_span(
                self.start_row_dp,
                self.start_vertical_span.unwrap(),
                vertical_span,
                MIN_ROW_DP * safe,
                MAX_ROW_DP * safe,
            );
            return PinchOutcome {
                row_dp: Some(next),
                consume: true,
            };
        }
        // 双指明确横向展开/合拢: 不改高度, 但消费本次手势(:1622-1632)。
        let vertical_delta = (vertical_span - self.start_vertical_span.unwrap()).abs();
        let horizontal_delta = (horizontal_span - self.start_horizontal_span).abs();
        let horizontal_dominant = horizontal_delta >= VERTICAL_GESTURE_THRESHOLD_DP
            && horizontal_delta > vertical_delta * VERTICAL_DOMINANCE_RATIO;
        PinchOutcome {
            row_dp: None,
            consume: horizontal_dominant,
        }
    }
}

/// 行高 × 会话缩放(基线 manualRowHeightDp 消费口径, pages 侧同用)。
pub fn scaled_row_height_dp(base_row_dp: f32, scale_value: f32, content_scale: f32) -> f32 {
    let safe = content_scale.clamp(0.7, 1.3);
    crate::screens::schedule::grid::manual_row_height_dp(
        base_row_dp,
        scale_value,
        MIN_ROW_DP * safe,
        MAX_ROW_DP * safe,
    )
}
