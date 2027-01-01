//! B04 时间选择器组件（对照安卓 v1.1.0 b356e2349 `ui/component/DateTimePickers.kt:523-614`）。
//!
//! 本模块只做“时间输入字段 + 24 小时表盘弹窗”两件事，不接入任何页面：
//! - 字段：整框可点弹窗；经典态复用 `SleepyTheme.fieldColors` 的填充色块字段
//!   （surfaceContainerHighest、无指示线），`compact` 变体为 56dp 最小高度时间块
//!   （`:552-568`）；点击穿透靠 `enabled=false` 的 TextField 实现（`:544-546`）。
//! - 弹窗：`AlertDialog` 标题 `select_time`，正文 24 小时 `TimePicker` 表盘，
//!   确认按钮 `ok` 写回 `%02d:%02d`，取消按钮 `cancel`（`:597-612`）。
//! - 玻璃态（`UiStyle::LiquidGlass && glass_host_present`）的动作按钮改走原生
//!   玻璃动作组（`:577-612` + `DialogActionButtons.kt` + `GlassOverlayContent.kt`）：
//!   圆形药丸、`primary` 12% 底、内容色 `primary`、17sp 居中、高度 ≥48dp。
//!
//! 表盘几何取自 Material3 1.5.0 `TimePickerTokens`（本机 gradle 缓存字节码核对）：
//! 表盘 256dp、外圈半径 101dp、内圈半径 69dp、内外圈命中分界 74dp、选择手柄 48dp 圆、
//! 轨道 2dp、中心点 8dp；文字 16sp bodyLarge，数字离手柄中心 <24dp（被手柄盖住）用
//! `onPrimary`，否则 `onSurface`；表盘底 `surfaceContainerHighest`。
//!
//! 交互状态机与绘制分离：`TimePickerState` 是可单测的纯数据，绘制函数只消费它。
//!
//! 表盘上方的时/分色块（`TimePickerTokens` 的时间选择输入区域）：每块
//! 114×80dp、圆角 `CornerSmall`（8dp）、字体 `DisplayLarge`、两位补零；选中块
//! `primaryContainer`/`onPrimaryContainer`，未选中块 `surfaceContainerHighest`/
//! `onSurface`；中间冒号区 24dp 宽、`onSurface`。点时块/分块切换表盘编辑字段，
//! 不改时间值。色块到表盘间距 36dp，表盘到动作行间距 24dp。

use egui::{Pos2, Rect, Stroke};

use crate::render::strings::resolve_string;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_core::prefs::store::UiStyle;

/// 表盘直径（TimePickerTokens.ClockDialContainerSize 256dp）。
pub const DIAL_DIAMETER_DP: f32 = 256.0;
/// 选择手柄直径（ClockDialSelectorHandleContainerSize 48dp）。
pub const HANDLE_DIAMETER_DP: f32 = 48.0;
/// 外圈半径（Material3 TimePicker `OuterCircleToSizeRatio` = 101dp / 256dp）。
pub const OUTER_RADIUS_DP: f32 = 101.0;
/// 内圈半径（Material3 TimePicker `InnerCircleToSizeRatio` = 69dp / 256dp）。
pub const INNER_RADIUS_DP: f32 = 69.0;
/// 内外圈命中判定分界（Material3 TimePicker `MaxDistance` = 74dp）。
pub const RING_SPLIT_DP: f32 = 74.0;
/// 中心点直径（ClockDialSelectorCenterContainerSize 8dp）。
pub const CENTER_DOT_DP: f32 = 8.0;
/// 轨道宽度（ClockDialSelectorTrackContainerWidth 2dp）。
pub const TRACK_WIDTH_DP: f32 = 2.0;
/// 表盘数字字体档（ClockDialLabelTextFont bodyLarge 16sp）。
pub const DIAL_LABEL_TOKEN: TypeToken = TypeToken::BodyLarge;

/// 选择器初值解析：`value.substringBefore(":").toIntOrNull() ?: 8` 与
/// `value.substringAfter(":").toIntOrNull() ?: 0`（`DateTimePickers.kt:536-538`）。
pub fn parse_initial(value: &str) -> (u8, u8) {
    let before = value.split(':').next().unwrap_or("");
    let after = value.split(':').nth(1).unwrap_or("");
    // 严格对位安卓 `toIntOrNull() ?: 8/0`：不做范围过滤，越界由状态构造钳制。
    let hour = before.trim().parse::<u8>().ok().unwrap_or(8);
    let minute = after.trim().parse::<u8>().ok().unwrap_or(0);
    (hour, minute)
}

/// 确认写回格式 `%02d:%02d`（`:587-589`）。
pub fn confirm_text(hour: u8, minute: u8) -> String {
    format!("{hour:02}:{minute:02}")
}

/// 时间选择器状态：24 小时制、当前编辑中的时/分（`rememberTimePickerState`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimePickerState {
    pub hour: u8,
    pub minute: u8,
    /// 当前编辑的是时（true）还是分（false）。
    pub editing_hour: bool,
    /// 选小时时点一下/拖动松手后，安排在此刻（`egui` 上下文时间，毫秒）
    /// 自动切到选分钟；`None` 表示未安排。选分钟松手不安排（`:1924-1928`）。
    pub auto_switch_deadline_ms: Option<u64>,
}

impl TimePickerState {
    pub fn new(hour: u8, minute: u8) -> Self {
        Self {
            hour: hour.min(23),
            minute: minute.min(59),
            editing_hour: true,
            auto_switch_deadline_ms: None,
        }
    }

    /// 从字段文本构造（解析失败回落 8:00）。
    pub fn from_value(value: &str) -> Self {
        let (h, m) = parse_initial(value);
        Self::new(h, m)
    }

    /// 确认写回字符串。
    pub fn confirm_text(&self) -> String {
        confirm_text(self.hour, self.minute)
    }

    /// 点表盘某处：先落到 5 分钟刻度，再按 24 小时制映射到 00..23（内圈为下午）。
    pub fn tap_at(&mut self, center: Pos2, point: Pos2) {
        let (hour, minute) = dial_hour_minute(center, point, self.editing_hour);
        if self.editing_hour {
            self.hour = hour;
        } else {
            self.minute = minute;
        }
    }

    /// 拖动表盘某处（`onDrag`，`:3068-3073`）：小时仍就近取整到小时刻度（与点
    /// 一致，`RadiansPerHour` 本身就是最小粒度）；分钟不吸附 5 分钟刻度，按角度
    /// 就近取任意一分钟（`toMinute()` 以 1 分钟为最小粒度，`:1862-1865`）。
    pub fn drag_at(&mut self, center: Pos2, point: Pos2) {
        if self.editing_hour {
            let (hour, _) = dial_hour_minute(center, point, true);
            self.hour = hour;
        } else {
            self.minute = dial_minute_drag(center, point);
        }
    }

    /// 切换正在编辑的字段（点表盘外的时/分标签，或键盘切换）。
    pub fn toggle_field(&mut self) {
        self.editing_hour = !self.editing_hour;
    }

    /// 步进：向上/下调整当前字段一格（时 1、分 5），回绕。
    pub fn step(&mut self, delta: i8) {
        if self.editing_hour {
            self.hour = ((self.hour as i16 + delta as i16).rem_euclid(24)) as u8;
        } else {
            self.minute = ((self.minute as i16 + delta as i16 * 5).rem_euclid(60)) as u8;
        }
    }

    /// 选小时时点一下/拖动松手：安排 100ms 后自动切到选分钟
    /// （`autoSwitchToMinute` + `delay(100)`，`:1924-1928`、`:3071-3073`）。
    /// 选分钟松手不安排（安卓只在 `selection == Hour` 时触发）。
    pub fn schedule_auto_switch(&mut self, now_ms: u64) {
        if self.editing_hour {
            self.auto_switch_deadline_ms = Some(now_ms + AUTO_SWITCH_DELAY_MS);
        }
    }

    /// 每帧轮询：到点则切到选分钟并清空计时，返回 `None`；未到点返回还需
    /// 等待的毫秒数（供调用方 `request_repaint_after` 确保会被重绘唤醒）。
    pub fn poll_auto_switch(&mut self, now_ms: u64) -> Option<u64> {
        match self.auto_switch_deadline_ms {
            Some(deadline) if now_ms >= deadline => {
                self.editing_hour = false;
                self.auto_switch_deadline_ms = None;
                None
            }
            Some(deadline) => Some(deadline - now_ms),
            None => None,
        }
    }
}

/// 选小时松手后自动切到选分钟的延迟（`delay(100)`，`:1924-1925`）。
pub const AUTO_SWITCH_DELAY_MS: u64 = 100;

/// 表盘角度→时间：正上方为 12 点，顺时针递增；`editing_hour` 时内圈加 12。
/// 分钟落到 5 分钟刻度（Material TimePicker 的 snap 行为）。
pub fn dial_hour_minute(center: Pos2, point: Pos2, editing_hour: bool) -> (u8, u8) {
    let dx = point.x - center.x;
    let dy = point.y - center.y;
    let radius = (dx * dx + dy * dy).sqrt();
    let mut angle = dx.atan2(-dy).to_degrees();
    if angle < 0.0 {
        angle += 360.0;
    }
    if editing_hour {
        let inner = radius < RING_SPLIT_DP;
        let base = ((angle / 30.0).round() as i32).rem_euclid(12) as u8;
        let hour = if inner {
            (base + 12).rem_euclid(24)
        } else {
            base.rem_euclid(12)
        };
        (hour, 0)
    } else {
        let minute = ((((angle / 6.0 / 5.0).round() as i32) * 5).rem_euclid(60)) as u8;
        (0, minute)
    }
}

/// 拖动分钟表盘（`onDrag`，不吸附 5 分钟刻度）：角度就近取整到单个分钟
/// （对照 `toMinute()`：`minuteOffset = RadiansPerMinute/2`、
/// `totalOffset = minuteOffset + QuarterCircle`，`:1862-1865`，
/// 换算成角度制即“就近取整到 1 分钟”，与 `dial_hour_minute` 用同一套
/// 顺时针、正上方为 0 的角度定义）。
pub fn dial_minute_drag(center: Pos2, point: Pos2) -> u8 {
    let dx = point.x - center.x;
    let dy = point.y - center.y;
    let mut angle = dx.atan2(-dy).to_degrees();
    if angle < 0.0 {
        angle += 360.0;
    }
    ((angle / 6.0).round() as i32).rem_euclid(60) as u8
}

/// 表盘圆外接矩形（居中于父矩形中心）。
pub fn dial_rect(outer: Rect) -> Rect {
    Rect::from_center_size(
        outer.center(),
        egui::vec2(DIAL_DIAMETER_DP, DIAL_DIAMETER_DP),
    )
}

/// 当前时间在表盘上的手柄位置。
pub fn handle_pos(center: Pos2, state: &TimePickerState) -> Pos2 {
    let radius = if state.editing_hour && state.hour >= 12 {
        INNER_RADIUS_DP
    } else {
        OUTER_RADIUS_DP
    };
    let fraction = if state.editing_hour {
        let h = state.hour % 12;
        h as f32 / 12.0
    } else {
        state.minute as f32 / 60.0
    };
    let angle = fraction * std::f32::consts::TAU;
    Pos2::new(
        center.x + radius * angle.sin(),
        center.y - radius * angle.cos(),
    )
}

/// 时/分色块一块（`TimeSelector`）：选中态 `primaryContainer`/`onPrimaryContainer`，
/// 未选中态 `surfaceContainerHighest`/`onSurface`；两位补零、`DisplayLarge`。
/// 返回是否被点击。
fn time_header_block(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    value: u8,
    width: f32,
    height: f32,
    selected: bool,
) -> bool {
    let (fill, fg) = if selected {
        (scheme.primary_container, scheme.on_primary_container)
    } else {
        (scheme.surface_container_highest, scheme.on_surface)
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    ui.painter()
        .rect_filled(rect, corner_radius(ShapeToken::Small), fill);
    let galley = ui.painter().layout_no_wrap(
        format!("{value:02}"),
        text_format(TypeToken::DisplayLarge).font_id,
        fg,
    );
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, fg);
    response.clicked()
}

/// 时/分色块中间的冒号占位区（不可点）。
fn time_header_colon(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, width: f32, height: f32) {
    let (rect, _response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let galley = ui.painter().layout_no_wrap(
        ":".to_string(),
        text_format(TypeToken::DisplayLarge).font_id,
        scheme.on_surface,
    );
    ui.painter().galley(
        rect.center() - galley.size() / 2.0,
        galley,
        scheme.on_surface,
    );
}

/// 时/分色块宽（114dp）。
pub const TIME_HEADER_BLOCK_WIDTH_DP: f32 = 114.0;
/// 时/分色块高（80dp）。
pub const TIME_HEADER_BLOCK_HEIGHT_DP: f32 = 80.0;
/// 冒号区宽（24dp）。
pub const TIME_HEADER_COLON_WIDTH_DP: f32 = 24.0;

/// 画表盘上方的时/分色块行：点时块切到选小时，点分块切到选分钟，时间值不变。
pub fn paint_time_header(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut TimePickerState,
) {
    let total_w = TIME_HEADER_BLOCK_WIDTH_DP * 2.0 + TIME_HEADER_COLON_WIDTH_DP;
    let avail = ui.available_width();
    let pad = ((avail - total_w) / 2.0).max(0.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(pad);
        if time_header_block(
            ui,
            scheme,
            state.hour,
            TIME_HEADER_BLOCK_WIDTH_DP,
            TIME_HEADER_BLOCK_HEIGHT_DP,
            state.editing_hour,
        ) {
            state.editing_hour = true;
        }
        time_header_colon(
            ui,
            scheme,
            TIME_HEADER_COLON_WIDTH_DP,
            TIME_HEADER_BLOCK_HEIGHT_DP,
        );
        if time_header_block(
            ui,
            scheme,
            state.minute,
            TIME_HEADER_BLOCK_WIDTH_DP,
            TIME_HEADER_BLOCK_HEIGHT_DP,
            !state.editing_hour,
        ) {
            state.editing_hour = false;
        }
    });
}

/// 画 24 小时表盘（不含标题与按钮）。
pub fn paint_dial(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, state: &mut TimePickerState) {
    // 轮询自动切换（`:1924-1928`）：到点切到选分钟；未到点申请在剩余时间后
    // 重绘，保证即使用户不再交互计时也会被唤醒（`ctx.request_repaint_after`）。
    let now_ms = (ui.input(|i| i.time) * 1000.0) as u64;
    if let Some(remaining_ms) = state.poll_auto_switch(now_ms) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(remaining_ms.max(1)));
    }
    // 表盘水平居中：与上方时/分色块行同一条中线（安卓 `VerticalTimePicker` 是水平
    // 居中的 `Column`）。容器比表盘窄时 pad 夹到 0，不产生负边距。
    let avail = ui.available_width();
    let pad = ((avail - DIAL_DIAMETER_DP) / 2.0).max(0.0);
    let (rect, response) = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(pad);
            ui.allocate_exact_size(
                egui::vec2(DIAL_DIAMETER_DP, DIAL_DIAMETER_DP),
                egui::Sense::click_and_drag(),
            )
        })
        .inner;
    let center = rect.center();
    let painter = ui.painter();
    painter.circle_filled(
        center,
        DIAL_DIAMETER_DP / 2.0,
        scheme.surface_container_highest,
    );

    // 轨道 + 手柄 + 中心点。
    let handle = handle_pos(center, state);
    painter.line_segment(
        [center, handle],
        Stroke::new(TRACK_WIDTH_DP, scheme.primary),
    );
    painter.circle_filled(handle, HANDLE_DIAMETER_DP / 2.0, scheme.primary);
    painter.circle_filled(center, CENTER_DOT_DP / 2.0, scheme.primary);

    // 时字段：外圈 12 个数字 + 内圈 12 个下午数字；分字段：00/05/.../55。
    let selected_label = if state.editing_hour {
        state.hour
    } else {
        state.minute / 5 * 5
    };
    let labels: Vec<(String, Pos2, bool)> = if state.editing_hour {
        let mut out = Vec::with_capacity(24);
        for h in 0..12u8 {
            let pos = handle_pos(center, &TimePickerState::new(h, 0));
            out.push((format!("{h}"), pos, h == selected_label));
        }
        for h in 0..12u8 {
            let inner_angle = (h as f32 / 12.0) * std::f32::consts::TAU;
            let r = INNER_RADIUS_DP;
            let pos = Pos2::new(
                center.x + r * inner_angle.sin(),
                center.y - r * inner_angle.cos(),
            );
            out.push((format!("{}", h + 12), pos, (h + 12) == selected_label));
        }
        out
    } else {
        (0..12u8)
            .map(|step| {
                let m = step * 5;
                let pos = handle_pos(center, &TimePickerState::new(0, m));
                (format!("{m}"), pos, m == selected_label)
            })
            .collect()
    };
    for (text, pos, _selected) in labels {
        // 数字离手柄中心足够近（<24dp）即视为被手柄盖住，换用 on_primary 保持可读。
        let dist_to_handle = (pos - handle).length();
        let color = if dist_to_handle < 24.0 {
            scheme.on_primary
        } else {
            scheme.on_surface
        };
        let format = text_format(DIAL_LABEL_TOKEN);
        let galley = painter.layout_no_wrap(text, format.font_id.clone(), color);
        painter.galley(pos - galley.size() / 2.0, galley, color);
    }

    if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            state.tap_at(center, pos);
            state.schedule_auto_switch(now_ms);
        }
    }
    if response.dragged() {
        if let Some(pos) = response.interact_pointer_pos() {
            state.drag_at(center, pos);
        }
    }
    if response.drag_stopped() {
        state.schedule_auto_switch(now_ms);
    }
}

/// 字段：`DateTimePickers.kt:523-614`。返回 true 表示需要打开弹窗。
pub fn paint_time_field(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    value: &str,
    label: &str,
    width: f32,
    compact: bool,
) -> bool {
    let response = if compact {
        let horizontal_padding = if width < 68.0 { 2.0 } else { 4.0 };
        let regular = text_format(TypeToken::BodyMedium);
        let measured = ui
            .painter()
            .layout_no_wrap(
                value.to_string(),
                regular.font_id.clone(),
                scheme.on_surface,
            )
            .size()
            .x;
        let token = if measured + horizontal_padding * 2.0 > width {
            TypeToken::BodySmall
        } else {
            TypeToken::BodyMedium
        };
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, 56.0), egui::Sense::click());
        ui.painter().rect_filled(
            rect,
            corner_radius(ShapeToken::Medium),
            scheme.surface_container_highest,
        );
        let inner = rect.shrink2(egui::vec2(horizontal_padding, 8.0));
        let painter = ui.painter();
        let label_galley = painter.layout_no_wrap(
            label.to_string(),
            text_format(TypeToken::LabelSmall).font_id,
            scheme.on_surface_variant,
        );
        painter.galley(
            Pos2::new(inner.center().x - label_galley.size().x / 2.0, inner.top()),
            label_galley,
            scheme.on_surface_variant,
        );
        let value_galley = painter.layout_no_wrap(
            value.to_string(),
            text_format(token).font_id,
            scheme.on_surface,
        );
        painter.galley(
            Pos2::new(
                inner.center().x - value_galley.size().x / 2.0,
                inner.bottom() - value_galley.size().y,
            ),
            value_galley,
            scheme.on_surface,
        );
        response
    } else {
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, 56.0), egui::Sense::click());
        ui.painter().rect_filled(
            rect,
            corner_radius(ShapeToken::Medium),
            scheme.surface_container_highest,
        );
        let painter = ui.painter();
        let label_galley = painter.layout_no_wrap(
            label.to_string(),
            text_format(TypeToken::BodySmall).font_id,
            scheme.on_surface_variant,
        );
        painter.galley(
            Pos2::new(rect.left() + 12.0, rect.top() + 8.0),
            label_galley,
            scheme.on_surface_variant,
        );
        let value_galley = painter.layout_no_wrap(
            value.to_string(),
            text_format(TypeToken::BodyMedium).font_id,
            scheme.on_surface,
        );
        painter.galley(
            Pos2::new(rect.left() + 12.0, rect.top() + 26.0),
            value_galley,
            scheme.on_surface,
        );
        response
    };
    response.clicked()
}

/// 动作按钮：经典态色块（primary/onPrimary、secondaryContainer/onSecondaryContainer、
/// large 16dp 圆角、48dp 高、labelLarge）；玻璃态原生动作（primary 12% 底、
/// primary 内容色、圆角胶囊、17sp、≥48dp 高）。返回 (确认, 取消)。
pub fn paint_dialog_actions(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    glass_host_present: bool,
) -> (bool, bool) {
    let glass = style == UiStyle::LiquidGlass && glass_host_present;
    if glass {
        let cancel = resolve_string("cancel");
        let ok = resolve_string("ok");
        let width = ui.available_width();
        let choice = crate::render::dialog_actions::show_glass_dialog_actions(
            ui,
            scheme,
            &crate::render::dialog_actions::DialogActionSpec {
                dismiss: Some(&cancel),
                third: None,
                confirm: &ok,
                destructive: false,
                third_destructive: false,
            },
            width,
            true,
        );
        return (
            choice == Some(crate::render::dialog_actions::DialogActionChoice::Confirm),
            choice == Some(crate::render::dialog_actions::DialogActionChoice::Dismiss),
        );
    }
    let ok = resolve_string("ok");
    let cancel = resolve_string("cancel");
    let mut confirmed = false;
    let mut cancelled = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let total = ui.available_width();
        let cell = ((total - 8.0) / 2.0).max(0.0);
        cancelled = block_button(ui, scheme, &cancel, cell, false);
        confirmed = block_button(ui, scheme, &ok, cell, true);
    });
    (confirmed, cancelled)
}

/// 经典态色块按钮（`DialogActionButtons.kt:280-292`）。
pub(crate) fn block_button(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    text: &str,
    width: f32,
    primary: bool,
) -> bool {
    let (fill, fg) = if primary {
        (scheme.primary, scheme.on_primary)
    } else {
        (scheme.secondary_container, scheme.on_secondary_container)
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 48.0), egui::Sense::click());
    ui.painter()
        .rect_filled(rect, corner_radius(ShapeToken::Large), fill);
    let galley = ui.painter().layout_no_wrap(
        text.to_string(),
        text_format(TypeToken::LabelLarge).font_id,
        fg,
    );
    ui.painter()
        .galley(rect.center() - galley.size() / 2.0, galley, fg);
    response.clicked()
}

/// 字段弹窗的完整玻璃入口。表盘内容、动作与遮罩只各绘制一次。
pub fn show_glass_time_picker(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    state: &mut TimePickerState,
    theme: crate::render::dialog_shell::DialogTheme,
    id: egui::Id,
) -> TimePickerOutcome {
    let (response, outcome) = crate::render::dialog_shell::themed_dialog(
        ctx,
        scheme,
        theme,
        id,
        &resolve_string("select_time"),
        |ui, _| {
            paint_time_header(ui, scheme, state);
            ui.add_space(36.0);
            paint_dial(ui, scheme, state);
            ui.add_space(24.0);
            state.confirm_text()
        },
        |ui, width, text| {
            let cancel = resolve_string("cancel");
            let ok = resolve_string("ok");
            match crate::render::dialog_actions::show_dialog_actions(
                ui,
                scheme,
                &crate::render::dialog_actions::DialogActionSpec {
                    dismiss: Some(&cancel),
                    third: None,
                    confirm: &ok,
                    destructive: false,
                    third_destructive: false,
                },
                width,
            ) {
                Some(crate::render::dialog_actions::DialogActionChoice::Confirm) => {
                    TimePickerOutcome::Confirm(text)
                }
                Some(_) => TimePickerOutcome::Cancel,
                None => TimePickerOutcome::None,
            }
        },
    );
    if outcome == TimePickerOutcome::None
        && crate::render::dialog_shell::dismiss_requested(&response)
    {
        TimePickerOutcome::Cancel
    } else {
        outcome
    }
}

/// 弹窗内容：表盘 + 动作行。返回三态：确认(写回字符串) / 取消 / 未关闭。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimePickerOutcome {
    Confirm(String),
    Cancel,
    None,
}

pub fn paint_time_dialog(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut TimePickerState,
    style: UiStyle,
    glass_host_present: bool,
) -> TimePickerOutcome {
    let mut outcome = TimePickerOutcome::None;
    paint_time_header(ui, scheme, state);
    ui.add_space(36.0);
    paint_dial(ui, scheme, state);
    ui.add_space(24.0);
    if style == UiStyle::Classic {
        // 经典态按钮前再留 12dp（玻璃态走原生动作槽，不加这段）。
        ui.add_space(12.0);
    }
    let (confirmed, cancelled) = paint_dialog_actions(ui, scheme, style, glass_host_present);
    if confirmed {
        outcome = TimePickerOutcome::Confirm(state.confirm_text());
    } else if cancelled {
        outcome = TimePickerOutcome::Cancel;
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Color32;

    #[test]
    fn parse_initial_falls_back_to_8_00() {
        assert_eq!(parse_initial(""), (8, 0));
        assert_eq!(parse_initial("9"), (9, 0));
        assert_eq!(parse_initial("09:30"), (9, 30));
        assert_eq!(parse_initial("bad:99"), (8, 99));
        // 25 在 u8 范围内，安卓 toIntOrNull() 也解析成功，钳制交给状态构造。
        assert_eq!(parse_initial("25:00"), (25, 0));
        assert_eq!(TimePickerState::from_value("25:00").hour, 23);
        assert_eq!(parse_initial("23:59"), (23, 59));
        // 越界值解析为 u8 成功但构造钳制到上限（24/60 之类）。
        assert_eq!(TimePickerState::from_value("99:99").hour, 23);
        assert_eq!(TimePickerState::from_value("99:99").minute, 59);
        // 250 在 u8 范围内解析成功，构造钳制到 23；分 70 钳制到 59。
        assert_eq!(TimePickerState::from_value("250:70").hour, 23);
        assert_eq!(TimePickerState::from_value("250:70").minute, 59);
    }

    #[test]
    fn confirm_text_is_zero_padded() {
        assert_eq!(confirm_text(9, 5), "09:05");
        assert_eq!(confirm_text(0, 0), "00:00");
        assert_eq!(confirm_text(23, 59), "23:59");
    }

    #[test]
    fn dial_tap_maps_angle_to_24h_hour() {
        let center = Pos2::new(128.0, 128.0);
        // 正上方 = 0 点（外圈）。
        assert_eq!(dial_hour_minute(center, Pos2::new(128.0, 0.0), true).0, 0);
        // 正右 = 3 点。
        assert_eq!(dial_hour_minute(center, Pos2::new(256.0, 128.0), true).0, 3);
        // 正下 = 6 点。
        assert_eq!(dial_hour_minute(center, Pos2::new(128.0, 256.0), true).0, 6);
        // 正左 = 9 点。
        assert_eq!(dial_hour_minute(center, Pos2::new(0.0, 128.0), true).0, 9);
        // 内圈正上 = 12 点。
        assert_eq!(dial_hour_minute(center, Pos2::new(128.0, 70.0), true).0, 12);
        // 内圈正右 = 15 点。
        assert_eq!(
            dial_hour_minute(center, Pos2::new(190.0, 128.0), true).0,
            15
        );
    }

    #[test]
    fn dial_tap_snaps_minutes_to_five() {
        let center = Pos2::new(128.0, 128.0);
        // 正上方 = 00 分。
        assert_eq!(dial_hour_minute(center, Pos2::new(128.0, 0.0), false).1, 0);
        // 正右 = 15 分。
        assert_eq!(
            dial_hour_minute(center, Pos2::new(256.0, 128.0), false).1,
            15
        );
        // 正下 = 30 分。
        assert_eq!(
            dial_hour_minute(center, Pos2::new(128.0, 256.0), false).1,
            30
        );
        // 略偏 = 仍吸附到 5 分钟刻度。
        let m = dial_hour_minute(center, Pos2::new(250.0, 200.0), false).1;
        assert_eq!(m % 5, 0);
    }

    #[test]
    fn tap_at_updates_only_editing_field() {
        let center = Pos2::new(128.0, 128.0);
        let mut state = TimePickerState::new(0, 0);
        state.tap_at(center, Pos2::new(256.0, 128.0));
        assert_eq!(state.hour, 3);
        assert_eq!(state.minute, 0);
        state.toggle_field();
        state.tap_at(center, Pos2::new(128.0, 256.0));
        assert_eq!(state.minute, 30);
        assert_eq!(state.hour, 3);
    }

    #[test]
    fn step_wraps_hour_and_minute() {
        let mut state = TimePickerState::new(23, 55);
        state.step(1);
        assert_eq!(state.hour, 0);
        state.toggle_field();
        state.step(1);
        assert_eq!(state.minute, 0);
        state.step(-1);
        assert_eq!(state.minute, 55);
    }

    #[test]
    fn handle_position_matches_clock_angles() {
        let center = Pos2::new(128.0, 128.0);
        let zero = handle_pos(center, &TimePickerState::new(0, 0));
        assert!((zero.x - 128.0).abs() < 1e-3);
        assert!((zero.y - (128.0 - OUTER_RADIUS_DP)).abs() < 1e-3);
        let three = handle_pos(center, &TimePickerState::new(3, 0));
        assert!((three.x - (128.0 + OUTER_RADIUS_DP)).abs() < 1e-3);
        assert!((three.y - 128.0).abs() < 1e-3);
        let mut minute_state = TimePickerState::new(0, 0);
        minute_state.toggle_field();
        minute_state.minute = 15;
        let fifteen = handle_pos(center, &minute_state);
        assert!((fifteen.x - (128.0 + OUTER_RADIUS_DP)).abs() < 1e-3);
    }

    #[test]
    fn handle_position_hour_15_uses_inner_radius_right() {
        let center = Pos2::new(128.0, 128.0);
        // 小时 15（下午 3 点）在正右方，走内圈半径 69。
        let pos = handle_pos(center, &TimePickerState::new(15, 0));
        assert!((pos.x - (center.x + INNER_RADIUS_DP)).abs() < 1e-3);
        assert!((pos.y - center.y).abs() < 1e-3);
    }

    #[test]
    fn handle_position_hour_3_uses_outer_radius_right() {
        let center = Pos2::new(128.0, 128.0);
        // 小时 3（上午）在正右方，走外圈半径 101。
        let pos = handle_pos(center, &TimePickerState::new(3, 0));
        assert!((pos.x - (center.x + OUTER_RADIUS_DP)).abs() < 1e-3);
        assert!((pos.y - center.y).abs() < 1e-3);
    }

    #[test]
    fn ring_split_distance_73_is_inner_75_is_outer() {
        let center = Pos2::new(128.0, 128.0);
        // 正上方，距离 73 落内圈 -> 12 点；距离 75 落外圈 -> 0 点。
        assert_eq!(
            dial_hour_minute(center, Pos2::new(128.0, 128.0 - 73.0), true).0,
            12
        );
        assert_eq!(
            dial_hour_minute(center, Pos2::new(128.0, 128.0 - 75.0), true).0,
            0
        );
    }

    #[test]
    fn minute_angle_snaps_to_nearest_five() {
        let center = Pos2::new(128.0, 128.0);
        let point_at = |degrees: f32| {
            let rad = degrees.to_radians();
            Pos2::new(center.x + 100.0 * rad.sin(), center.y - 100.0 * rad.cos())
        };
        // 28 分 = 168 度，就近取到 30 分。
        assert_eq!(dial_hour_minute(center, point_at(28.0 * 6.0), false).1, 30);
        // 2 分 = 12 度，就近取到 0 分。
        assert_eq!(dial_hour_minute(center, point_at(2.0 * 6.0), false).1, 0);
        // 358 度，就近取到 0 分（对 60 取余）。
        assert_eq!(dial_hour_minute(center, point_at(358.0), false).1, 0);
    }

    #[test]
    fn handle_pos_round_trips_every_hour() {
        let center = Pos2::new(128.0, 128.0);
        for h in 0..24u8 {
            let state = TimePickerState::new(h, 0);
            let pos = handle_pos(center, &state);
            let (hour, _) = dial_hour_minute(center, pos, true);
            assert_eq!(hour, h, "hour {h} did not round-trip");
        }
    }

    #[test]
    fn handle_pos_round_trips_every_five_minute() {
        let center = Pos2::new(128.0, 128.0);
        for step in 0..12u8 {
            let m = step * 5;
            let mut state = TimePickerState::new(0, 0);
            state.toggle_field();
            state.minute = m;
            let pos = handle_pos(center, &state);
            let (_, minute) = dial_hour_minute(center, pos, false);
            assert_eq!(minute, m, "minute {m} did not round-trip");
        }
    }

    /// 关掉动画时长，避免 Window/Area 首帧淡入把 alpha 乘进矩形填充色，
    /// 导致按填充色精确匹配色块失败。
    fn no_animation_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        ctx
    }

    fn base_input() -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 400.0))),
            ..Default::default()
        }
    }

    /// 跑一帧：在不带标题栏的固定位置窗口里画时间头部，返回本帧输出。
    fn run_header_frame(
        ctx: &egui::Context,
        scheme: &WakeUpColorScheme,
        state: &mut TimePickerState,
        input: egui::RawInput,
    ) -> egui::FullOutput {
        let mut out = ctx.run_pass(input, |ctx| {
            egui::Window::new("tp_header_test")
                .id(egui::Id::unique("tp_header_test"))
                .fixed_pos(Pos2::ZERO)
                .title_bar(false)
                .resizable(false)
                .show(ctx, |ui| {
                    paint_time_header(ui, scheme, state);
                });
        });
        // 丢弃前必须先清空未应用的纹理增量，否则 epaint Drop 会告警
        // （"Dropped TexturesDelta with N unapplied deltas"），CI 上会导致测试失败。
        out.textures_delta.clear();
        out
    }

    fn find_rect_by_fill(output: &egui::FullOutput, fill: Color32) -> Option<Rect> {
        output.shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Rect(r) if r.fill == fill => Some(r.rect),
            _ => None,
        })
    }

    fn click_at(
        ctx: &egui::Context,
        scheme: &WakeUpColorScheme,
        state: &mut TimePickerState,
        pos: Pos2,
    ) {
        let base = base_input();
        // 移动一帧。
        run_header_frame(
            ctx,
            scheme,
            state,
            egui::RawInput {
                events: vec![egui::Event::PointerMoved(pos)],
                ..base.clone()
            },
        );
        // 按下一帧。
        run_header_frame(
            ctx,
            scheme,
            state,
            egui::RawInput {
                events: vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                }],
                ..base.clone()
            },
        );
        // 抬起一帧：触发 clicked()。
        run_header_frame(
            ctx,
            scheme,
            state,
            egui::RawInput {
                events: vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                }],
                ..base
            },
        );
    }

    #[test]
    fn time_header_blocks_sized_and_spaced_with_expected_colors() {
        let ctx = no_animation_ctx();
        let scheme = crate::theme::palette::light_scheme();
        let mut state = TimePickerState::new(9, 0); // editing_hour = true：时块选中。
        let base = base_input();
        // 帧1：Area/Window 首帧是 sizing pass，不断言；帧2 面积才落定。
        run_header_frame(&ctx, &scheme, &mut state, base.clone());
        let second = run_header_frame(&ctx, &scheme, &mut state, base);
        let hour_rect = find_rect_by_fill(&second, scheme.primary_container)
            .expect("选中(时)色块矩形，底色 primaryContainer");
        let minute_rect = find_rect_by_fill(&second, scheme.surface_container_highest)
            .expect("未选中(分)色块矩形，底色 surfaceContainerHighest");
        assert!((hour_rect.width() - TIME_HEADER_BLOCK_WIDTH_DP).abs() < 1e-3);
        assert!((hour_rect.height() - TIME_HEADER_BLOCK_HEIGHT_DP).abs() < 1e-3);
        assert!((minute_rect.width() - TIME_HEADER_BLOCK_WIDTH_DP).abs() < 1e-3);
        assert!((minute_rect.height() - TIME_HEADER_BLOCK_HEIGHT_DP).abs() < 1e-3);
        // 时块与分块之间的冒号占位区宽 24dp，即两块间距。
        assert!((minute_rect.left() - hour_rect.right() - TIME_HEADER_COLON_WIDTH_DP).abs() < 1e-3);
    }

    #[test]
    fn clicking_minute_block_then_hour_block_switches_editing_field() {
        let ctx = no_animation_ctx();
        let scheme = crate::theme::palette::light_scheme();
        let mut state = TimePickerState::new(9, 0);
        let base = base_input();
        run_header_frame(&ctx, &scheme, &mut state, base.clone());
        let second = run_header_frame(&ctx, &scheme, &mut state, base);
        let hour_rect =
            find_rect_by_fill(&second, scheme.primary_container).expect("选中(时)色块矩形");
        let minute_rect = find_rect_by_fill(&second, scheme.surface_container_highest)
            .expect("未选中(分)色块矩形");
        let minute_center = minute_rect.center();
        let hour_center = hour_rect.center();

        assert!(state.editing_hour);
        click_at(&ctx, &scheme, &mut state, minute_center);
        assert!(!state.editing_hour, "点分块应切到选分钟，时间值不变");
        assert_eq!(state.hour, 9);
        assert_eq!(state.minute, 0);

        click_at(&ctx, &scheme, &mut state, hour_center);
        assert!(state.editing_hour, "点时块应切回选小时，时间值不变");
        assert_eq!(state.hour, 9);
        assert_eq!(state.minute, 0);
    }

    /// 跑一帧：在不带标题栏、无边距的固定位置窗口里画表盘本体，表盘外接矩形
    /// 左上角贴在 `(0,0)`，中心固定在 `(128,128)`，与既有角度/半径测试同一套
    /// 坐标系。`time` 显式设置，供自动切换计时断言使用。
    fn run_dial_frame(
        ctx: &egui::Context,
        scheme: &WakeUpColorScheme,
        state: &mut TimePickerState,
        input: egui::RawInput,
    ) -> egui::FullOutput {
        let mut out = ctx.run_pass(input, |ctx| {
            egui::Window::new("tp_dial_test")
                .id(egui::Id::unique("tp_dial_test"))
                .fixed_pos(Pos2::ZERO)
                .title_bar(false)
                .resizable(false)
                // 固定宽度等于表盘直径：容器宽度即表盘宽度，水平居中 pad 为 0，
                // 维持既有角度/半径测试假设的 (128,128) 中心坐标系不变。
                .fixed_size(egui::vec2(DIAL_DIAMETER_DP, DIAL_DIAMETER_DP))
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    paint_dial(ui, scheme, state);
                });
        });
        out.textures_delta.clear();
        out
    }

    /// 跑一帧：固定宽度 `width` 的容器里，按真实布局顺序画时/分色块行 + 36dp
    /// 间距 + 表盘，供“表盘随容器变宽水平居中、与色块行同一中线”的断言使用。
    fn run_header_and_dial_frame(
        ctx: &egui::Context,
        scheme: &WakeUpColorScheme,
        state: &mut TimePickerState,
        input: egui::RawInput,
        width: f32,
    ) -> egui::FullOutput {
        let mut out = ctx.run_pass(input, |ctx| {
            egui::Window::new("tp_wide_dial_test")
                .id(egui::Id::unique("tp_wide_dial_test"))
                .fixed_pos(Pos2::ZERO)
                .title_bar(false)
                .resizable(false)
                .fixed_size(egui::vec2(width, 480.0))
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    paint_time_header(ui, scheme, state);
                    ui.add_space(36.0);
                    paint_dial(ui, scheme, state);
                });
        });
        out.textures_delta.clear();
        out
    }

    fn find_circle_by_radius(output: &egui::FullOutput, radius: f32) -> Option<Pos2> {
        output.shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Circle(circle) if (circle.radius - radius).abs() < 1e-3 => {
                Some(circle.center)
            }
            _ => None,
        })
    }

    fn dial_center() -> Pos2 {
        Pos2::new(128.0, 128.0)
    }

    fn point_at_degrees(degrees: f32, radius: f32) -> Pos2 {
        let rad = degrees.to_radians();
        let center = dial_center();
        Pos2::new(center.x + radius * rad.sin(), center.y - radius * rad.cos())
    }

    fn timed_input(time_s: f64, events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 400.0))),
            time: Some(time_s),
            events,
            ..Default::default()
        }
    }

    /// 点一下表盘某处：移动/按下/抬起各一帧，每帧时间显式为 `time_s`。
    fn tap_dial_at(
        ctx: &egui::Context,
        scheme: &WakeUpColorScheme,
        state: &mut TimePickerState,
        pos: Pos2,
        time_s: f64,
    ) {
        run_dial_frame(
            ctx,
            scheme,
            state,
            timed_input(time_s, vec![egui::Event::PointerMoved(pos)]),
        );
        run_dial_frame(
            ctx,
            scheme,
            state,
            timed_input(
                time_s,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                }],
            ),
        );
        run_dial_frame(
            ctx,
            scheme,
            state,
            timed_input(
                time_s,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                }],
            ),
        );
    }

    /// 从 `start` 拖到 `end`：按下、移动（持续按住，触发 `dragged()`）、抬起。
    fn drag_dial(
        ctx: &egui::Context,
        scheme: &WakeUpColorScheme,
        state: &mut TimePickerState,
        start: Pos2,
        end: Pos2,
        time_s: f64,
    ) {
        run_dial_frame(
            ctx,
            scheme,
            state,
            timed_input(time_s, vec![egui::Event::PointerMoved(start)]),
        );
        run_dial_frame(
            ctx,
            scheme,
            state,
            timed_input(
                time_s,
                vec![egui::Event::PointerButton {
                    pos: start,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                }],
            ),
        );
        run_dial_frame(
            ctx,
            scheme,
            state,
            timed_input(time_s, vec![egui::Event::PointerMoved(end)]),
        );
        run_dial_frame(
            ctx,
            scheme,
            state,
            timed_input(
                time_s,
                vec![egui::Event::PointerButton {
                    pos: end,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                }],
            ),
        );
    }

    #[test]
    fn tapping_hour_then_time_passing_switches_to_minute() {
        let ctx = no_animation_ctx();
        let scheme = crate::theme::palette::light_scheme();
        let mut state = TimePickerState::new(9, 0);
        assert!(state.editing_hour);
        // 首帧是 sizing pass，控件不可点击；连画两帧空输入让窗口尺寸落定。
        run_dial_frame(&ctx, &scheme, &mut state, timed_input(0.0, vec![]));
        run_dial_frame(&ctx, &scheme, &mut state, timed_input(0.0, vec![]));
        // 点外圈 3 点方向，松手安排 100ms 后自动切换（`schedule_auto_switch`）。
        tap_dial_at(
            &ctx,
            &scheme,
            &mut state,
            point_at_degrees(90.0, OUTER_RADIUS_DP),
            0.0,
        );
        assert!(state.editing_hour, "刚松手，100ms 还没到，仍选小时");
        // 再跑一帧，时间推进到 200ms（> 100ms），轮询应触发切换且不依赖新点击。
        run_dial_frame(&ctx, &scheme, &mut state, timed_input(0.2, vec![]));
        assert!(!state.editing_hour, "100ms 过后应自动切到选分钟");
    }

    #[test]
    fn dragging_to_minute_37_gives_37() {
        let ctx = no_animation_ctx();
        let scheme = crate::theme::palette::light_scheme();
        let mut state = TimePickerState::new(9, 0);
        state.toggle_field();
        assert!(!state.editing_hour);
        // 首帧是 sizing pass，控件不可点击；连画两帧空输入让窗口尺寸落定。
        run_dial_frame(&ctx, &scheme, &mut state, timed_input(0.0, vec![]));
        run_dial_frame(&ctx, &scheme, &mut state, timed_input(0.0, vec![]));
        let start = point_at_degrees(0.0, OUTER_RADIUS_DP);
        let end = point_at_degrees(37.0 * 6.0, OUTER_RADIUS_DP);
        drag_dial(&ctx, &scheme, &mut state, start, end, 0.0);
        assert_eq!(
            state.minute, 37,
            "拖动不吸附 5 分钟刻度，按角度就近取整分钟"
        );
    }

    #[test]
    fn tapping_near_minute_37_snaps_to_35() {
        let ctx = no_animation_ctx();
        let scheme = crate::theme::palette::light_scheme();
        let mut state = TimePickerState::new(9, 0);
        state.toggle_field();
        assert!(!state.editing_hour);
        // 首帧是 sizing pass，控件不可点击；连画两帧空输入让窗口尺寸落定。
        run_dial_frame(&ctx, &scheme, &mut state, timed_input(0.0, vec![]));
        run_dial_frame(&ctx, &scheme, &mut state, timed_input(0.0, vec![]));
        let pos = point_at_degrees(37.0 * 6.0, OUTER_RADIUS_DP);
        tap_dial_at(&ctx, &scheme, &mut state, pos, 0.0);
        assert_eq!(state.minute, 35, "点选分钟就近吸附到 5 的倍数");
    }

    #[test]
    fn dial_centers_on_same_midline_as_time_header_in_wide_container() {
        // 容器宽 480（> 表盘 256）：表盘应随可用宽度水平居中，和上方时/分
        // 色块行（本身已居中）落在同一条中线上，而不是贴在左边。
        let ctx = no_animation_ctx();
        let scheme = crate::theme::palette::light_scheme();
        let mut state = TimePickerState::new(9, 0);
        let width = 480.0;
        let base = timed_input(0.0, vec![]);
        // 首帧是 sizing pass；第二帧窗口尺寸落定，矩形/圆形位置才可信。
        run_header_and_dial_frame(&ctx, &scheme, &mut state, base.clone(), width);
        let second = run_header_and_dial_frame(&ctx, &scheme, &mut state, base, width);

        let hour_rect =
            find_rect_by_fill(&second, scheme.primary_container).expect("选中(时)色块矩形");
        let minute_rect = find_rect_by_fill(&second, scheme.surface_container_highest)
            .expect("未选中(分)色块矩形（也是表盘底色，取第一个即色块，因为色块行先画）");
        let header_midline = (hour_rect.left() + minute_rect.right()) / 2.0;

        let dial_center =
            find_circle_by_radius(&second, DIAL_DIAMETER_DP / 2.0).expect("表盘底色圆形");
        assert!(
            (dial_center.x - header_midline).abs() < 0.5,
            "表盘中心 x={} 应与色块行中线 x={} 对齐（<0.5dp）",
            dial_center.x,
            header_midline
        );
        // 容器更宽不应产生负边距：表盘左边缘不应超出容器左边界。
        assert!(dial_center.x - DIAL_DIAMETER_DP / 2.0 >= -0.5);
    }

    #[test]
    fn clicking_centered_dial_hour_in_wide_container_selects_correct_hour() {
        // 鼠标命中用的圆心必须跟着居中后的实际绘制位置走，不能按旧的左上角算。
        let ctx = no_animation_ctx();
        let scheme = crate::theme::palette::light_scheme();
        let mut state = TimePickerState::new(9, 0);
        let width = 480.0;
        let base = timed_input(0.0, vec![]);
        run_header_and_dial_frame(&ctx, &scheme, &mut state, base.clone(), width);
        let second = run_header_and_dial_frame(&ctx, &scheme, &mut state, base, width);
        let dial_center =
            find_circle_by_radius(&second, DIAL_DIAMETER_DP / 2.0).expect("表盘底色圆形");

        // 正右方外圈 = 3 点，位置随居中后的表盘圆心计算，而非固定 (128,128)。
        let pos = Pos2::new(dial_center.x + OUTER_RADIUS_DP, dial_center.y);
        let move_input = timed_input(0.0, vec![egui::Event::PointerMoved(pos)]);
        run_header_and_dial_frame(&ctx, &scheme, &mut state, move_input, width);
        let press_input = timed_input(
            0.0,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::default(),
            }],
        );
        run_header_and_dial_frame(&ctx, &scheme, &mut state, press_input, width);
        let release_input = timed_input(
            0.0,
            vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }],
        );
        run_header_and_dial_frame(&ctx, &scheme, &mut state, release_input, width);
        assert_eq!(state.hour, 3, "居中后点正右方外圈应选中 3 点");
    }
}
