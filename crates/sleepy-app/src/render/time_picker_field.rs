//! B04 时间选择器字段接线胶水（批次 3，对照 `render/time_picker.rs` 的
//! 组件本体与 `DateTimePickers.kt:523-614` `TimePickerField` 行为）。
//!
//! `time_picker.rs` 文件头自述“只做组件，不接入任何页面”；本文件把
//! 字段绘制 + 弹窗开合状态粘合起来给调用点直接用，调用点无需在各自
//! 的 Draft/Editor 结构体（`MeetingBlockDraft`、`OccurrenceEditor`、
//! `SmartPeriodConfig` 等，均不在本批可改文件范围内）里新增持久字段：
//! 弹窗是否打开、表盘编辑中状态全部落在 egui 按 `Id` 索引的帧间临时
//! 内存（`ui.memory()`），页面切换/重启即丢弃，不影响持久化模型，
//! 语义上与既有“新建槽位/编辑槽位”窗口（`editor.new_slot_target` 等）
//! 同属一类弹窗开合状态，只是载体换成了 egui 自带的临时内存。
//!
//! 课程接缝的 DialogTheme 作用域提供真实主题与宿主能力；玻璃主题走
//! 公共外壳，未提供主题的旧调用方继续保持原有经典入口。

use egui::{Color32, Id, Margin, Ui};

use crate::render::strings::resolve_string;
use crate::render::time_picker::{self, TimePickerOutcome, TimePickerState};
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_core::prefs::store::UiStyle;

/// 弹窗宽度与内边距：对位 M3 AlertDialog 默认量（与
/// `render/jw_catalog_notice.rs`、`render/import.rs` 的
/// `DIALOG_MIN_WIDTH_DP`/`DIALOG_MAX_WIDTH_DP`/`DIALOG_PADDING_DP`
/// 同一套算法，不另定数字），窗口窄时两侧留白按同样的 clamp 处理。
const DIALOG_MIN_WIDTH_DP: f32 = 280.0;
const DIALOG_MAX_WIDTH_DP: f32 = 560.0;
const DIALOG_PADDING_DP: f32 = 24.0;

/// 弹窗标题行（`select_time`，`AlertDialog` 标题槽）。
fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// 弹窗帧间临时内存：是否打开 + 当前编辑中的表盘状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct DialogMemory {
    open: bool,
    state: Option<TimePickerState>,
}

/// 字段 + 弹窗一体化绘制（`TimePickerField`，`:519-614`）：点字段开弹窗，
/// 弹窗「确定」写回 `value` 并关闭，「取消」只关闭、不改 `value`。
/// 返回 true 表示 `value` 在本帧被写回（供调用点触发联动校验/保存）。
///
/// - `id`：字段的稳定唯一标识（多实例场景如逐块编辑需带上块号）。
/// - `compact`：对应安卓 `compact` 参数（`:552-568` 窄宽时间块）。
pub fn time_field_with_dialog(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    id: Id,
    value: &mut String,
    label: &str,
    width: f32,
    compact: bool,
) -> bool {
    let open_now = time_picker::paint_time_field(ui, scheme, value, label, width, compact);
    time_dialog_for_field(ui, scheme, id, value, open_now)
}

/// 弹窗开合与绘制部分(原 `time_field_with_dialog` 的后半段, 字段本体改由
/// `open_now` 从外部传入, 不再要求调用点一并画 `paint_time_field` 那种填充
/// 输入框)。供只想要"点一下开弹窗"而字段本体自己画(如
/// `settings::reminder_time_row` 的无填充文字行)的调用点复用, 不复刻一份
/// 弹窗开合状态管理。
///
/// - `id`：字段的稳定唯一标识, 与原函数一致语义。
/// - `open_now`：本帧字段本体是否被点击(调用点自己判定), true 时打开弹窗
///   并把当前 `value` 带入表盘编辑态, 其余与原逻辑一致。
///
/// 返回 true 表示 `value` 在本帧被写回。
pub fn time_dialog_for_field(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    id: Id,
    value: &mut String,
    open_now: bool,
) -> bool {
    let mut memory: DialogMemory = ui.memory(|m| m.data.get_temp(id)).unwrap_or_default();

    if open_now {
        memory.open = true;
        memory.state = Some(TimePickerState::from_value(value));
    }

    let mut changed = false;
    if memory.open {
        if let Some(theme) = crate::render::dialog_shell::current_dialog_theme(ui.ctx())
            .filter(|theme| theme.style == crate::shell::nav::UiStyle::LiquidGlass)
        {
            let mut state = memory
                .state
                .unwrap_or_else(|| TimePickerState::from_value(value));
            match time_picker::show_glass_time_picker(
                ui.ctx(),
                scheme,
                &mut state,
                theme,
                id.with("dialog"),
            ) {
                TimePickerOutcome::Confirm(text) => {
                    *value = text;
                    changed = true;
                    memory.open = false;
                }
                TimePickerOutcome::Cancel => memory.open = false,
                TimePickerOutcome::None => {}
            }
            crate::render::dialog_shell::set_self_closing_dialog_open(ui.ctx(), memory.open);
            memory.state = memory.open.then_some(state);
            ui.memory_mut(|memory_map| memory_map.data.insert_temp(id, memory));
            return changed;
        }
    }
    if memory.open {
        let mut state = memory
            .state
            .unwrap_or_else(|| TimePickerState::from_value(value));
        let mut keep_open = true;
        // `egui::Modal`：带背景挡板的居中弹窗；点挡板（弹窗外）视为取消，
        // `should_close()` 涵盖挡板点击与 Esc（对应 `onDismissRequest`，
        // 值不写回）；点弹窗内部命中挡板之外的区域不触发关闭。
        //
        // 内容宽度按视口宽度 clamp 到 280..560（`DIALOG_MIN/MAX_WIDTH_DP`），
        // 不用 egui 默认的 `Frame::popup`（会让按钮行按 `available_width`
        // 铺满整个窗口，宽窗口下弹窗等于撑满窗口，点"弹窗外"落空）；
        // 底色/圆角/内边距改用与 `jw_catalog_notice.rs`/`import.rs` 同款的
        // 显式 Frame。
        let dialog_width = ui
            .ctx()
            .viewport_rect()
            .width()
            .clamp(DIALOG_MIN_WIDTH_DP, DIALOG_MAX_WIDTH_DP);
        let content_width = dialog_width - 2.0 * DIALOG_PADDING_DP;
        let dialog_frame = egui::Frame::new()
            .fill(scheme.surface_container_high)
            .corner_radius(corner_radius(ShapeToken::ExtraLarge))
            .inner_margin(Margin::same(DIALOG_PADDING_DP as i8));
        let modal = egui::Modal::new(id.with("dialog"))
            .frame(dialog_frame)
            .show(ui.ctx(), |ui| {
                let mut outcome = TimePickerOutcome::None;
                ui.vertical(|ui| {
                    ui.set_width(content_width);
                    styled_label(
                        ui,
                        &resolve_string("select_time"),
                        TypeToken::HeadlineSmall,
                        scheme.on_surface,
                    );
                    ui.add_space(8.0);
                    outcome = time_picker::paint_time_dialog(
                        ui,
                        scheme,
                        &mut state,
                        UiStyle::Classic,
                        false,
                    );
                });
                outcome
            });
        match modal.inner {
            TimePickerOutcome::Confirm(text) => {
                *value = text;
                changed = true;
                keep_open = false;
            }
            TimePickerOutcome::Cancel => {
                keep_open = false;
            }
            TimePickerOutcome::None => {
                if modal.should_close() {
                    keep_open = false;
                }
            }
        }
        memory.open = keep_open;
        crate::render::dialog_shell::set_self_closing_dialog_open(ui.ctx(), memory.open);
        memory.state = if keep_open { Some(state) } else { None };
    } else {
        memory.state = None;
    }

    ui.memory_mut(|m| m.data.insert_temp(id, memory));
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Pos2, Rect};

    #[test]
    fn dialog_memory_default_is_closed() {
        let memory = DialogMemory::default();
        assert!(!memory.open);
        assert_eq!(memory.state, None);
    }

    /// 跑一帧：在无边距、不带标题栏、固定在原点的窗口里画字段+弹窗，
    /// 字段矩形左上角贴在 `(0,0)`（`Frame::NONE`、`fixed_pos(ZERO)`）。
    fn run_field_frame(
        ctx: &egui::Context,
        scheme: &WakeUpColorScheme,
        id: Id,
        value: &mut String,
        width: f32,
        input: egui::RawInput,
    ) -> egui::FullOutput {
        let mut out = ctx.run_pass(input, |ctx| {
            egui::Window::new("tp_field_test")
                .id(egui::Id::unique("tp_field_test"))
                .fixed_pos(Pos2::ZERO)
                .title_bar(false)
                .resizable(false)
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    time_field_with_dialog(ui, scheme, id, value, "label", width, false);
                });
        });
        // 丢弃前必须先清空未应用的纹理增量，否则 epaint Drop 会告警
        // （"Dropped TexturesDelta with N unapplied deltas"），CI 上会导致测试失败。
        out.textures_delta.clear();
        out
    }

    /// 默认测试视口：1000x800（宽窗口），用于暴露"弹窗按 `available_width`
    /// 铺满整个窗口"一类只在宽窗口下才出现的缺陷。
    fn screen_input(events: Vec<egui::Event>) -> egui::RawInput {
        screen_input_sized(1000.0, 800.0, events)
    }

    fn screen_input_sized(width: f32, height: f32, events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(width, height))),
            events,
            ..Default::default()
        }
    }

    /// 找弹窗容器矩形：对位 `time_field_with_dialog` 里 Modal 的
    /// `dialog_frame`，用其底色 `surface_container_high` 命中（与
    /// `time_picker.rs` 测试里的 `find_rect_by_fill` 同一手法）。
    fn find_dialog_rect(output: &egui::FullOutput, scheme: &WakeUpColorScheme) -> Option<Rect> {
        output.shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Rect(r) if r.fill == scheme.surface_container_high => Some(r.rect),
            _ => None,
        })
    }

    /// 移动/按下/抬起各一帧（宽 1000x800 视口），触发一次真实指针点击。
    fn click_at(
        ctx: &egui::Context,
        scheme: &WakeUpColorScheme,
        id: Id,
        value: &mut String,
        width: f32,
        pos: Pos2,
    ) {
        run_field_frame(
            ctx,
            scheme,
            id,
            value,
            width,
            screen_input(vec![egui::Event::PointerMoved(pos)]),
        );
        run_field_frame(
            ctx,
            scheme,
            id,
            value,
            width,
            screen_input(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::default(),
            }]),
        );
        run_field_frame(
            ctx,
            scheme,
            id,
            value,
            width,
            screen_input(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            }]),
        );
    }

    #[test]
    fn clicking_outside_modal_closes_without_writing_back() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let scheme = crate::theme::palette::light_scheme();
        let id = Id::unique("tp_field_outside_test");
        let mut value = "09:00".to_string();
        let width = 120.0;
        // 字段矩形贴在 (0,0)，宽 120、高 56，点字段中心打开弹窗。
        // 首帧是 sizing pass，字段控件还不可点击；连画两帧空输入让窗口尺寸落定。
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        click_at(
            &ctx,
            &scheme,
            id,
            &mut value,
            width,
            Pos2::new(width / 2.0, 28.0),
        );
        // 弹窗刚打开，也要走一次 sizing pass；再加一帧让弹窗内控件尺寸落定。
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        let opened = run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        let memory: DialogMemory = ctx
            .memory(|m| m.data.get_temp(id))
            .expect("打开弹窗后应有帧间内存");
        assert!(memory.open, "点字段后弹窗应处于打开状态");
        // 弹窗居中于 1000x800 视口（中心 500,400）；点离左上角 (10,790)
        // 肯定在弹窗矩形之外，先断言这一点，再当作「点弹窗外部」来点击。
        let outside = Pos2::new(10.0, 790.0);
        let dialog_rect =
            find_dialog_rect(&opened, &scheme).expect("弹窗已打开，应能找到弹窗底色矩形");
        assert!(
            !dialog_rect.contains(outside),
            "测试前提：(10,790) 必须在弹窗矩形 {dialog_rect:?} 之外"
        );
        click_at(&ctx, &scheme, id, &mut value, width, outside);
        let memory: DialogMemory = ctx.memory(|m| m.data.get_temp(id)).unwrap_or_default();
        assert!(!memory.open, "点弹窗外部应关闭弹窗");
        assert_eq!(value, "09:00", "点弹窗外部取消，值不写回");
    }

    #[test]
    fn clicking_inside_modal_does_not_close() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let scheme = crate::theme::palette::light_scheme();
        let id = Id::unique("tp_field_inside_test");
        let mut value = "09:00".to_string();
        let width = 120.0;
        // 首帧是 sizing pass，字段控件还不可点击；连画两帧空输入让窗口尺寸落定。
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        click_at(
            &ctx,
            &scheme,
            id,
            &mut value,
            width,
            Pos2::new(width / 2.0, 28.0),
        );
        // 弹窗刚打开，也要走一次 sizing pass；再加一帧让弹窗内控件尺寸落定。
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        let opened = run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        let memory: DialogMemory = ctx
            .memory(|m| m.data.get_temp(id))
            .expect("打开弹窗后应有帧间内存");
        assert!(memory.open);
        // 用弹窗矩形的中心当「点弹窗内部」的落点，不写死坐标（弹窗宽度
        // 现在按视口 clamp 到 280..560，不再是撑满窗口的旧布局）。
        let dialog_rect =
            find_dialog_rect(&opened, &scheme).expect("弹窗已打开，应能找到弹窗底色矩形");
        click_at(&ctx, &scheme, id, &mut value, width, dialog_rect.center());
        let memory: DialogMemory = ctx.memory(|m| m.data.get_temp(id)).unwrap_or_default();
        assert!(memory.open, "点弹窗内部不应关闭");
        assert_eq!(value, "09:00");
    }

    #[test]
    fn escape_closes_time_dialog_and_clears_open_mark() {
        let ctx = egui::Context::default();
        ctx.all_styles_mut(|s| s.animation_time = 0.0);
        let scheme = crate::theme::palette::light_scheme();
        let id = Id::unique("tp_field_escape_test");
        let mut value = "09:00".to_string();
        let width = 120.0;
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        click_at(
            &ctx,
            &scheme,
            id,
            &mut value,
            width,
            Pos2::new(width / 2.0, 28.0),
        );
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        run_field_frame(&ctx, &scheme, id, &mut value, width, screen_input(vec![]));
        assert!(
            crate::render::dialog_shell::self_closing_dialog_open(&ctx),
            "时间弹窗打开时应登记为自己处理 Esc"
        );
        run_field_frame(
            &ctx,
            &scheme,
            id,
            &mut value,
            width,
            screen_input(vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }]),
        );
        let memory: DialogMemory = ctx.memory(|m| m.data.get_temp(id)).unwrap_or_default();
        assert!(!memory.open, "Esc 应关闭时间弹窗");
        assert_eq!(value, "09:00", "Esc 取消，值不写回");
        assert!(
            !crate::render::dialog_shell::self_closing_dialog_open(&ctx),
            "弹窗关闭后应清除自己处理 Esc 的登记"
        );
    }

    #[test]
    fn dialog_width_clamps_to_max_and_fits_narrow_window() {
        // 宽窗口（1000）：弹窗宽度不超过 DIALOG_MAX_WIDTH_DP。
        let ctx_wide = egui::Context::default();
        ctx_wide.all_styles_mut(|s| s.animation_time = 0.0);
        let scheme = crate::theme::palette::light_scheme();
        let id_wide = Id::unique("tp_field_wide_test");
        let mut value_wide = "09:00".to_string();
        let width = 120.0;
        run_field_frame(
            &ctx_wide,
            &scheme,
            id_wide,
            &mut value_wide,
            width,
            screen_input_sized(1000.0, 800.0, vec![]),
        );
        run_field_frame(
            &ctx_wide,
            &scheme,
            id_wide,
            &mut value_wide,
            width,
            screen_input_sized(1000.0, 800.0, vec![]),
        );
        // 打开弹窗（字段中心在 (width/2, 28)）。
        let open_click = |ctx: &egui::Context, id: Id, value: &mut String| {
            for pressed in [None, Some(true), Some(false)] {
                let pos = Pos2::new(width / 2.0, 28.0);
                let event = match pressed {
                    None => egui::Event::PointerMoved(pos),
                    Some(pressed) => egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::default(),
                    },
                };
                run_field_frame(
                    ctx,
                    &scheme,
                    id,
                    value,
                    width,
                    screen_input_sized(1000.0, 800.0, vec![event]),
                );
            }
        };
        open_click(&ctx_wide, id_wide, &mut value_wide);
        run_field_frame(
            &ctx_wide,
            &scheme,
            id_wide,
            &mut value_wide,
            width,
            screen_input_sized(1000.0, 800.0, vec![]),
        );
        let wide_out = run_field_frame(
            &ctx_wide,
            &scheme,
            id_wide,
            &mut value_wide,
            width,
            screen_input_sized(1000.0, 800.0, vec![]),
        );
        let wide_rect = find_dialog_rect(&wide_out, &scheme).expect("宽窗口下应能找到弹窗底色矩形");
        assert!(
            wide_rect.width() <= DIALOG_MAX_WIDTH_DP + 1.0,
            "窗口宽 1000 时弹窗宽度不应超过 {DIALOG_MAX_WIDTH_DP}，实为 {}",
            wide_rect.width()
        );

        // 窄窗口（360）：弹窗不应超出窗口。
        let ctx_narrow = egui::Context::default();
        ctx_narrow.all_styles_mut(|s| s.animation_time = 0.0);
        let id_narrow = Id::unique("tp_field_narrow_test");
        let mut value_narrow = "09:00".to_string();
        run_field_frame(
            &ctx_narrow,
            &scheme,
            id_narrow,
            &mut value_narrow,
            width,
            screen_input_sized(360.0, 800.0, vec![]),
        );
        run_field_frame(
            &ctx_narrow,
            &scheme,
            id_narrow,
            &mut value_narrow,
            width,
            screen_input_sized(360.0, 800.0, vec![]),
        );
        for pressed in [None, Some(true), Some(false)] {
            let pos = Pos2::new(width / 2.0, 28.0);
            let event = match pressed {
                None => egui::Event::PointerMoved(pos),
                Some(pressed) => egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::default(),
                },
            };
            run_field_frame(
                &ctx_narrow,
                &scheme,
                id_narrow,
                &mut value_narrow,
                width,
                screen_input_sized(360.0, 800.0, vec![event]),
            );
        }
        run_field_frame(
            &ctx_narrow,
            &scheme,
            id_narrow,
            &mut value_narrow,
            width,
            screen_input_sized(360.0, 800.0, vec![]),
        );
        let narrow_out = run_field_frame(
            &ctx_narrow,
            &scheme,
            id_narrow,
            &mut value_narrow,
            width,
            screen_input_sized(360.0, 800.0, vec![]),
        );
        let narrow_rect =
            find_dialog_rect(&narrow_out, &scheme).expect("窄窗口下应能找到弹窗底色矩形");
        assert!(
            narrow_rect.width() <= 360.0 + 1.0,
            "窗口宽 360 时弹窗不应超出窗口，实为 {}",
            narrow_rect.width()
        );
    }
}
