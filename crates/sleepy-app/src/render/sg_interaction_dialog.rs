//! jw-sg-asset 第 2 步: `JwSgAssetInteraction.kt`(:93-170) 三种原生
//! `AlertDialog`(alert/prompt/singleSelection)的桌面绘制面。
//!
//! 本文件只画弹窗、消费一帧内的点击/输入并把动作回传给调用方;
//! 不持有 `SgInteraction` 状态机, 不接入登录流程(留给后续批次按
//! 断点 A/B 接线), 因此调用方自行决定何时据 `InteractionRequest`
//! 建起始编辑态、何时据动作更新/回灌 `sleepy_jw::parsers::sg_bridge
//! ::interaction::SgInteraction`。
//!
//! 安卓行号对照(JwSgAssetInteraction.kt, 冻结 b356e2349):
//! - :104-111 builder = `setTitle(request.title)` + 确认键文案
//!   `confirmText.ifBlank { android.R.string.ok }` + 取消键固定
//!   `android.R.string.cancel`(桌面取 strings 表 `ok`/`cancel` 键,
//!   与系统默认文案逐 locale 对齐, 见 `strings_locales.rs`);
//! - :113 `Kind.ALERT`: `setMessage(request.content).setView(error)`,
//!   `setTitle` 保留(标准标题区), 无输入控件;
//! - :114-123 `Kind.PROMPT`: `setMessage(request.tip)`(不是 content)
//!   + 自定义 view = 输入框(默认文本 `defaultText`, 光标置尾) + 下方
//!     错误文案, `setTitle` 同样保留;
//! - :125-145 `Kind.SELECTION`: `setCustomTitle(title)` 整体替换标准
//!   标题区(标题文字 + 错误文案都挪进这个自定义 view, 不再有
//!   `setMessage` 正文), 下方是原生单选列表
//!   `setSingleChoiceItems(items, selected ?: -1)`;
//! - :147-154 按钮可用性 `updateControls`: 正键 `!submitting &&
//!   (kind != SELECTION || selectedIndex != null)`, 负键恒可点;
//! - :130-136 点选项即清错误文案可见性(`error.visibility = GONE`),
//!   提交中禁止改选;
//! - :163-171 `submit`: ALERT → `true`; PROMPT → 当前输入框文本(控件
//!   缺失则静默不提交, 不是提交空串); SELECTION → 当前选中下标(越界
//!   或未选则不提交)。
//!
//! 测试策略: 本模块的全部样本(标题/正文/items/默认值)均为测试里手写
//! 的合成请求, 不对应任何真实抓包存档——只核验布局分支与动作编码,
//! 不含业务数据, 记档为合成。

use egui::{Color32, Frame, Margin, Modal};

use crate::render::import::DialogButton;
use crate::render::strings::resolve_string_locale;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_jw::parsers::sg_bridge::eval::RespondValue;
use sleepy_jw::parsers::sg_bridge::interaction::{InteractionRequest, Kind};

const DIALOG_MIN_WIDTH_DP: f32 = 280.0;
const DIALOG_MAX_WIDTH_DP: f32 = 560.0;
const DIALOG_PADDING_DP: f32 = 24.0;
const DIALOG_TITLE_BOTTOM_DP: f32 = 16.0;
/// 弹窗与窗口左右边缘的留白(线上截图走查反馈: 原实现直接取窗口宽度做夹取,
/// 贴满两边; 改为先扣掉这段留白再夹取 280~560, 口径与内边距一致同为 24dp)。
const DIALOG_OUTER_MARGIN_DP: f32 = DIALOG_PADDING_DP;

/// 编辑中的弹窗态(对位 `Active` 的显示面, :29-37 + :93-99)。调用方在
/// `handle_request`/`handle_acknowledged` 产出新请求或新错误时重建,
/// 帧内的文本/选中变化由本模块原地改写同一个值。
#[derive(Debug, Clone, PartialEq)]
pub struct SgDialogEditState {
    /// `Kind::Prompt` 专用, 初始 = `request.default_text`(:117 `setText` +
    /// `setSelection` 置尾, 桌面文本框天然光标在尾, 不单独处理)。
    pub input_text: String,
    /// `Kind::Selection` 专用, 初始 = `request.default_selected_index`
    /// 落在 `items` 范围内的值, 否则 `None`(对应 :126 `checkedItem ?: -1`)。
    pub selected_index: Option<i32>,
    /// :59-67 `handleAcknowledged` false 分支写入的服务端错误文案。
    pub error_text: String,
    pub error_visible: bool,
    /// :147-149 `!submitting` 之外的那一半由调用方据 ack 等待态维护。
    pub submitting: bool,
}

impl SgDialogEditState {
    /// 对位 `showNext`(:93-99)为一个新请求建起始态。
    pub fn initial(request: &InteractionRequest) -> Self {
        let selected = request
            .default_selected_index
            .filter(|index| (0..request.items.len() as i32).contains(index));
        Self {
            input_text: request.default_text.clone(),
            selected_index: selected,
            error_text: String::new(),
            error_visible: false,
            submitting: false,
        }
    }
}

/// 确认键携带的答案值(对位 `submit`:163-171 的编码面)。
#[derive(Debug, Clone, PartialEq)]
pub enum SgDialogAction {
    /// 本帧无点击。
    None,
    /// 正键点击且通过 :147-154 可用性闸(`submit` 内 `return` 的分支本层
    /// 直接不产出 `Confirmed`, 与安卓点了也不会真正提交一致)。
    Confirmed(RespondValue),
    /// 负键 / 对位宿主 `onCancel`/`onDismiss`(按钮、背景点击(`Modal`
    /// 挡板)与 Esc 键三条落点都已产出 `Cancelled`, 调用方按 `Cancelled`
    /// 统一处理, 不必再自行处理背景点击或返回键)。
    Cancelled,
}

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// M3 RadioButton 折算(同 `render::sheets::paint_radio` 的画法, 本文件
/// 独立持有避免跨模块暴露私有函数)。
fn paint_radio(ui: &mut egui::Ui, selected: bool, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
    let center = rect.center();
    ui.painter()
        .circle_stroke(center, 9.0, egui::Stroke::new(2.0, color));
    if selected {
        ui.painter().circle_filled(center, 5.0, color);
    }
}

/// 正键可用性(:147-149): 提交中恒禁用; 否则仅 `Selection` 要求已选中。
fn positive_enabled(request: &InteractionRequest, state: &SgDialogEditState) -> bool {
    !state.submitting && (request.kind != Kind::Selection || state.selected_index.is_some())
}

/// `import::dialog_action_buttons`(DialogActionButtons.kt:97-193)的本地变体:
/// 加一个确认键禁用态参数, 不改 `import` 里现有函数与其调用方的外观
/// (本弹窗是目前唯一需要禁用态按钮的调用方, 复制布局算法而不是在共享模块上
/// 加分支, 避免牵动其它弹窗)。
/// 安卓禁用态 token(Theme.kt 按钮禁用态口径): 文字 onSurface 38%、
/// 底色 onSurface 12%, 未选中时点确认不产生动作与改色前一致。
const DIALOG_BUTTON_DP_PER_CHAR: f32 = 14.0;
const DIALOG_BUTTON_H_PADDING_DP: f32 = 32.0;
const DIALOG_BUTTON_ROW_GAP_DP: f32 = 8.0;
const DIALOG_BUTTON_HEIGHT_DP: f32 = 48.0;
const CONFIRM_DISABLED_FILL_ALPHA: f32 = 0.12;
const CONFIRM_DISABLED_TEXT_ALPHA: f32 = 0.38;

fn with_alpha(color: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn dialog_button_required_width(label: &str) -> f32 {
    label.chars().count() as f32 * DIALOG_BUTTON_DP_PER_CHAR + DIALOG_BUTTON_H_PADDING_DP
}

fn dialog_action_buttons_with_confirm_enabled(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    third: &str,
    confirm: &str,
    available: f32,
    confirm_enabled: bool,
) -> Option<DialogButton> {
    let widths = [
        dialog_button_required_width(third),
        dialog_button_required_width(confirm),
    ];
    let total: f32 = widths.iter().sum();
    let horizontal = total + DIALOG_BUTTON_ROW_GAP_DP <= available;
    let (confirm_container, confirm_content) = if confirm_enabled {
        (scheme.primary, scheme.on_primary)
    } else {
        (
            with_alpha(scheme.on_surface, CONFIRM_DISABLED_FILL_ALPHA),
            with_alpha(scheme.on_surface, CONFIRM_DISABLED_TEXT_ALPHA),
        )
    };
    let specs = [
        (
            DialogButton::Third,
            third,
            scheme.secondary_container,
            scheme.on_secondary_container,
        ),
        (
            DialogButton::Confirm,
            confirm,
            confirm_container,
            confirm_content,
        ),
    ];
    let mut clicked = None;
    let mut block_button = |ui: &mut egui::Ui, index: usize, width: f32| {
        let (id, label, container, content) = specs[index];
        let enabled = id != DialogButton::Confirm || confirm_enabled;
        let mut format = text_format(TypeToken::LabelLarge);
        format.color = content;
        let job = egui::text::LayoutJob::single_section(label.to_string(), format);
        let mut button = egui::Button::new(egui::WidgetText::from(job))
            .fill(container)
            .stroke(egui::Stroke::NONE)
            .corner_radius(corner_radius(ShapeToken::Large))
            .min_size(egui::vec2(width, DIALOG_BUTTON_HEIGHT_DP));
        if !enabled {
            // 禁用的确认按钮已经用 with_alpha 按安卓禁用态口径(底色
            // onSurface 12%、文字 onSurface 38%)配好颜色; 不能再套
            // `add_enabled_ui`, 否则 egui 会对禁用 `Ui` 再叠一层变淡,
            // 画出来的颜色比安卓更淡。改用 `Sense::hover()` 让按钮不可
            // 点击也没有按下效果, 但填充色/文字色按上面算好的禁用色原样画。
            button = button.sense(egui::Sense::hover());
        }
        let response = ui.add_sized([width, DIALOG_BUTTON_HEIGHT_DP], button);
        if enabled && response.clicked() {
            clicked = Some(id);
        }
    };
    if horizontal {
        let row = available - DIALOG_BUTTON_ROW_GAP_DP;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = DIALOG_BUTTON_ROW_GAP_DP;
            for (index, width) in widths.iter().enumerate() {
                block_button(ui, index, row * width / total);
            }
        });
    } else {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = DIALOG_BUTTON_ROW_GAP_DP;
            for index in 0..specs.len() {
                block_button(ui, index, available);
            }
        });
    }
    clicked
}

/// 绘制弹窗一帧并消费本帧点击/输入, 原地改写 `state`, 返回终态动作。
///
/// - `alert`/`prompt`/`singleSelection` 三分支齐全(对位 :113-145);
/// - 标题/按钮文案/默认值/校验/默认选中项均照安卓(见模块头行号表);
/// - 不做取消时的回传值编码(那是 `SgInteraction::cancel_session` 的
///   职责), 本函数的 `Cancelled` 只代表"用户点了取消键"这个动作本身。
pub fn show_sg_interaction_dialog(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    request: &InteractionRequest,
    state: &mut SgDialogEditState,
    locale: &str,
) -> SgDialogAction {
    let mut action = SgDialogAction::None;
    let window_width = ctx.viewport_rect().width();
    // 先扣掉左右各 DIALOG_OUTER_MARGIN_DP 的外边距再夹取 280~560, 避免弹窗贴满
    // 窗口两边; 窗口本身比 280 还窄时(扣完边距夹到 280 会超宽)再夹回窗口宽度,
    // 保证不越界。
    let dialog_width = (window_width - 2.0 * DIALOG_OUTER_MARGIN_DP)
        .clamp(DIALOG_MIN_WIDTH_DP, DIALOG_MAX_WIDTH_DP)
        .min(window_width);
    let content_width = dialog_width - 2.0 * DIALOG_PADDING_DP;
    let frame = Frame::new()
        .fill(scheme.surface_container_high)
        .corner_radius(corner_radius(ShapeToken::ExtraLarge))
        .inner_margin(Margin::same(DIALOG_PADDING_DP as i8));
    let modal_response = Modal::new(egui::Id::unique("sg_interaction_dialog"))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_width(content_width);
            ui.spacing_mut().item_spacing.y = 0.0;

            if request.kind == Kind::Selection {
                // :125-145 setCustomTitle: 标题文字 + 错误文案
                // 一并挪进自定义标题区, 不再画标准标题/正文。
                styled_label(
                    ui,
                    &request.title,
                    TypeToken::HeadlineSmall,
                    scheme.on_surface,
                );
                if state.error_visible {
                    ui.add_space(8.0);
                    styled_label(
                        ui,
                        &state.error_text,
                        TypeToken::BodyMedium,
                        scheme.on_surface_variant,
                    );
                }
            } else {
                styled_label(
                    ui,
                    &request.title,
                    TypeToken::HeadlineSmall,
                    scheme.on_surface,
                );
                ui.add_space(DIALOG_TITLE_BOTTOM_DP);
                let message = if request.kind == Kind::Prompt {
                    &request.tip
                } else {
                    &request.content
                };
                styled_label(
                    ui,
                    message,
                    TypeToken::BodyMedium,
                    scheme.on_surface_variant,
                );
            }
            ui.add_space(20.0);

            match request.kind {
                Kind::Alert => {
                    if state.error_visible {
                        styled_label(
                            ui,
                            &state.error_text,
                            TypeToken::BodyMedium,
                            scheme.on_surface_variant,
                        );
                        ui.add_space(20.0);
                    }
                }
                Kind::Prompt => {
                    ui.add_enabled_ui(!state.submitting, |ui| {
                        // :117 `setText` + `setSelection` 置尾: 安卓此处是
                        // 系统原生 EditText(无底色, 只有一条底线, 未聚焦细线
                        // `on_surface_variant`、聚焦粗线 `primary`), 不是
                        // egui 默认的小号实心输入框。首帧请求焦点, 让 egui
                        // `cursor_at_end`(TextEdit 默认行为)把光标置于默认
                        // 文本末尾, 对位 `setSelection(text.length())`。
                        let input_id = ui.scope_id().with("sg_prompt_input");
                        let had_state = egui::TextEdit::load_state(ui.ctx(), input_id).is_some();
                        let focused = ui.memory(|mem| mem.has_focus(input_id));
                        let (line_width, line_color) = if focused {
                            (2.0, scheme.primary)
                        } else {
                            (1.0, scheme.on_surface_variant)
                        };
                        // 光标颜色跟随主题 primary(egui 默认是蓝色), 只改这一处
                        // 输入框局部的 visuals, 不影响弹窗其它控件。
                        ui.visuals_mut().text_cursor.stroke.color = scheme.primary;
                        let output = egui::TextEdit::singleline(&mut state.input_text)
                            .id(input_id)
                            .desired_width(content_width)
                            .min_size(egui::vec2(0.0, 48.0))
                            .font(text_format(TypeToken::BodyLarge).font_id)
                            .text_color(scheme.on_surface)
                            .background_color(Color32::TRANSPARENT)
                            .frame(Frame::NONE)
                            .margin(Margin::ZERO)
                            .show(ui);
                        if !had_state {
                            output.response.request_focus();
                        }
                        let rect = output.response.rect;
                        ui.painter().line_segment(
                            [rect.left_bottom(), rect.right_bottom()],
                            egui::Stroke::new(line_width, line_color),
                        );
                    });
                    if state.error_visible {
                        ui.add_space(8.0);
                        styled_label(
                            ui,
                            &state.error_text,
                            TypeToken::BodyMedium,
                            scheme.on_surface_variant,
                        );
                    }
                    ui.add_space(20.0);
                }
                Kind::Selection => {
                    ui.vertical(|ui| {
                        // 对齐安卓系统单选列表(AlertDialog 原生
                        // `setSingleChoiceItems`): 行间距 0, 每行最小
                        // 高度 48dp, 整行(含单选圈右侧到内容区边缘的
                        // 空白)都可点击, 不只是文字宽度。
                        ui.spacing_mut().item_spacing.y = 0.0;
                        const SELECTION_ROW_MIN_HEIGHT_DP: f32 = 48.0;
                        for (index, item) in request.items.iter().enumerate() {
                            let index = index as i32;
                            let is_selected = state.selected_index == Some(index);
                            // 适配器选择框等多行条目(名称\n网址):
                            // 行高按行数增高, 单行条目仍是固定 48dp
                            // (对位安卓系统单选列表默认行高, 多行时
                            // 该行自然撑高, 此处用字号行高折算)。
                            let line_count = item.matches('\n').count() + 1;
                            let row_height = if line_count <= 1 {
                                SELECTION_ROW_MIN_HEIGHT_DP
                            } else {
                                (crate::theme::type_scale::line_height(TypeToken::BodyMedium)
                                    * line_count as f32)
                                    .max(SELECTION_ROW_MIN_HEIGHT_DP)
                            };
                            let (row_rect, _) = ui.allocate_exact_size(
                                egui::vec2(content_width, row_height),
                                egui::Sense::hover(),
                            );
                            let mut row_ui = ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(row_rect)
                                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                            );
                            row_ui.spacing_mut().item_spacing.x = 8.0;
                            let radio_color = if is_selected {
                                scheme.primary
                            } else {
                                scheme.on_surface_variant
                            };
                            paint_radio(&mut row_ui, is_selected, radio_color);
                            if line_count <= 1 {
                                styled_label(
                                    &mut row_ui,
                                    item,
                                    TypeToken::BodyMedium,
                                    scheme.on_surface,
                                );
                            } else {
                                row_ui.vertical(|ui| {
                                    for line in item.split('\n') {
                                        styled_label(
                                            ui,
                                            line,
                                            TypeToken::BodyMedium,
                                            scheme.on_surface,
                                        );
                                    }
                                });
                            }
                            if !state.submitting {
                                let interact = ui.interact(
                                    row_rect,
                                    ui.scope_id().with(("sg_interaction_item", index)),
                                    egui::Sense::click(),
                                );
                                if interact.clicked() {
                                    // :130-136 click_item: 改选即清错误。
                                    state.selected_index = Some(index);
                                    state.error_visible = false;
                                }
                            }
                        }
                    });
                    ui.add_space(20.0);
                }
            }

            let confirm_text = if request.confirm_text.trim().is_empty() {
                resolve_string_locale("ok", locale)
            } else {
                request.confirm_text.clone()
            };
            let cancel_text = resolve_string_locale("cancel", locale);
            let can_confirm = positive_enabled(request, state);
            {
                if let Some(clicked) = dialog_action_buttons_with_confirm_enabled(
                    ui,
                    scheme,
                    &cancel_text,
                    &confirm_text,
                    content_width,
                    can_confirm,
                ) {
                    match clicked {
                        DialogButton::Third => action = SgDialogAction::Cancelled,
                        DialogButton::Confirm if can_confirm => {
                            let answer = match request.kind {
                                Kind::Alert => RespondValue::Bool(true),
                                Kind::Prompt => RespondValue::Text(state.input_text.clone()),
                                Kind::Selection => RespondValue::Int(
                                    state.selected_index.expect("can_confirm 已核验已选中") as i64,
                                ),
                            };
                            action = SgDialogAction::Confirmed(answer);
                        }
                        DialogButton::Confirm => {}
                    }
                }
            }
        });
    if modal_response.should_close() && action == SgDialogAction::None {
        action = SgDialogAction::Cancelled;
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Key, Modifiers, PointerButton, RawInput, Shape};

    fn scheme() -> WakeUpColorScheme {
        crate::theme::palette::light_scheme()
    }

    fn app_ctx() -> Context {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        // Area 淡入动画按 `animation_time` 把颜色乘透明度(egui 0.38.0
        // containers/area.rs :696-711): 第一帧是量尺寸帧不出图形, 第二帧起
        // 若动画时长不为 0 颜色仍会被打折, 按原色找矩形/线段会落空。这里把
        // 动画时长钉为 0, 第二帧起颜色即是原色, 不改弹窗生产代码。
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        ctx
    }

    fn base_input() -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 400.0),
            )),
            ..Default::default()
        }
    }

    fn label_center(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
        output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == label => Some(t.pos + t.galley.size() / 2.0),
                _ => None,
            })
            .unwrap_or_else(|| panic!("弹窗应画出「{label}」文案"))
    }

    fn click_at(pos: egui::Pos2) -> RawInput {
        RawInput {
            events: vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::default(),
                },
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::default(),
                },
            ],
            ..base_input()
        }
    }

    /// 合成样本: 本测试模块里手写的请求/选项均为测试夹具, 不对应任何
    /// 真实抓包存档, 只核验分支与编码, 不含业务数据。
    fn alert_request() -> InteractionRequest {
        InteractionRequest {
            session_id: "s1".to_string(),
            id: 1,
            kind: Kind::Alert,
            title: "标题".to_string(),
            content: "正文内容".to_string(),
            confirm_text: String::new(),
            tip: String::new(),
            default_text: String::new(),
            items: Vec::new(),
            default_selected_index: None,
        }
    }

    fn prompt_request() -> InteractionRequest {
        InteractionRequest {
            session_id: "s1".to_string(),
            id: 2,
            kind: Kind::Prompt,
            title: "输入标题".to_string(),
            content: String::new(),
            confirm_text: "提交".to_string(),
            tip: "请输入学号".to_string(),
            default_text: "2021001".to_string(),
            items: Vec::new(),
            default_selected_index: None,
        }
    }

    fn selection_request() -> InteractionRequest {
        InteractionRequest {
            session_id: "s1".to_string(),
            id: 3,
            kind: Kind::Selection,
            title: "选择校区".to_string(),
            content: String::new(),
            confirm_text: String::new(),
            tip: String::new(),
            default_text: String::new(),
            items: vec!["九龙湖校区".to_string(), "丁家桥校区".to_string()],
            default_selected_index: Some(0),
        }
    }

    #[test]
    fn alert_first_frame_without_click_produces_no_action() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = alert_request();
        let mut state = SgDialogEditState::initial(&request);
        let mut out = ctx.run_ui(base_input(), |ui| {
            let action =
                show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
            assert_eq!(action, SgDialogAction::None);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn alert_confirm_click_submits_true() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = alert_request();
        let mut state = SgDialogEditState::initial(&request);

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame1.textures_delta.clear();
        let confirm_center = label_center(&frame1, "确定");

        let mut action = SgDialogAction::None;
        let mut frame2 = ctx.run_ui(click_at(confirm_center), |ui| {
            action = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame2.textures_delta.clear();
        assert_eq!(action, SgDialogAction::Confirmed(RespondValue::Bool(true)));
    }

    #[test]
    fn alert_cancel_click_produces_cancelled() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = alert_request();
        let mut state = SgDialogEditState::initial(&request);

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame1.textures_delta.clear();
        let cancel_center = label_center(&frame1, "取消");

        let mut action = SgDialogAction::None;
        let mut frame2 = ctx.run_ui(click_at(cancel_center), |ui| {
            action = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame2.textures_delta.clear();
        assert_eq!(action, SgDialogAction::Cancelled);
    }

    #[test]
    fn prompt_uses_tip_as_message_and_default_text_as_initial_input() {
        let request = prompt_request();
        let state = SgDialogEditState::initial(&request);
        assert_eq!(state.input_text, "2021001");
        let ctx = app_ctx();
        let scheme = scheme();
        let mut state = state;
        // 与其余点击类用例一致先跑一帧热身(Area 首帧无记忆尺寸, 文案帧
        // 以第二帧为准), 热身帧的纹理增量在断言前先行清空, 避免中途
        // panic 时因 unwind 丢弃未清空的 TexturesDelta 触发二次 panic
        // 升级为 abort, 掩盖断言本身的失败信息。
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut out = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        out.textures_delta.clear();
        let message_shown = out.shapes.iter().any(|c| {
            matches!(
                &c.shape,
                Shape::Text(t) if t.galley.job.text == request.tip
            )
        });
        assert!(message_shown, "prompt 应显示 tip 而不是 content");
    }

    #[test]
    fn prompt_confirm_submits_edited_text() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = prompt_request();
        let mut state = SgDialogEditState::initial(&request);
        state.input_text = "2022002".to_string();

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame1.textures_delta.clear();
        let confirm_center = label_center(&frame1, "提交");

        let mut action = SgDialogAction::None;
        let mut frame2 = ctx.run_ui(click_at(confirm_center), |ui| {
            action = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame2.textures_delta.clear();
        assert_eq!(
            action,
            SgDialogAction::Confirmed(RespondValue::Text("2022002".to_string()))
        );
    }

    #[test]
    fn selection_initial_state_honors_default_selected_index() {
        let request = selection_request();
        let state = SgDialogEditState::initial(&request);
        assert_eq!(state.selected_index, Some(0));
    }

    #[test]
    fn selection_default_selected_index_out_of_range_is_dropped() {
        let mut request = selection_request();
        request.default_selected_index = Some(9);
        let state = SgDialogEditState::initial(&request);
        assert_eq!(
            state.selected_index, None,
            "越界默认选中按安卓 checkedItem=-1 对位丢弃"
        );
    }

    #[test]
    fn selection_positive_disabled_without_selection() {
        let mut request = selection_request();
        request.default_selected_index = None;
        let state = SgDialogEditState::initial(&request);
        assert!(!positive_enabled(&request, &state));
    }

    #[test]
    fn selection_item_click_then_confirm_submits_chosen_index() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut request = selection_request();
        request.default_selected_index = None;
        let mut state = SgDialogEditState::initial(&request);
        assert_eq!(state.selected_index, None);

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame1.textures_delta.clear();
        let item_center = label_center(&frame1, "丁家桥校区");

        let mut frame2 = ctx.run_ui(click_at(item_center), |ui| {
            let action =
                show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
            assert_eq!(action, SgDialogAction::None, "点选项本帧不应提交");
        });
        frame2.textures_delta.clear();
        assert_eq!(
            state.selected_index,
            Some(1),
            ":130-136 click_item 应写入选中下标"
        );

        let mut frame3 = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame3.textures_delta.clear();
        let confirm_center = label_center(&frame3, "确定");

        let mut action = SgDialogAction::None;
        let mut frame4 = ctx.run_ui(click_at(confirm_center), |ui| {
            action = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame4.textures_delta.clear();
        assert_eq!(action, SgDialogAction::Confirmed(RespondValue::Int(1)));
    }

    /// jw-sg-asset 第 4 步: 适配器选择框复用本函数, 条目为"名称\n网址"
    /// 两行文案, 行高应随内容增高(不卡死在单行 48dp), 两行各自仍是
    /// 独立可读的文本(各自一次 `label_center` 命中)。
    #[test]
    fn selection_two_line_items_grow_row_height_beyond_single_line() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut request = selection_request();
        request.items = vec![
            "东北大学金智教育教务适配\nhttp://jwxt.neu.edu.cn/".to_string(),
            "东北大学研究生金智教育教务适配\nhttps://yjs.neu.edu.cn/".to_string(),
        ];
        request.default_selected_index = None;
        let mut state = SgDialogEditState::initial(&request);

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut out = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        out.textures_delta.clear();

        // 四行文案各自作为独立 Label 画出, 均应能单独命中。
        let first_name_y = label_center(&out, "东北大学金智教育教务适配").y;
        let first_url_y = label_center(&out, "http://jwxt.neu.edu.cn/").y;
        let second_name_y = label_center(&out, "东北大学研究生金智教育教务适配").y;
        assert!(
            first_url_y > first_name_y,
            "同一候选内, 网址行应排在名称行下方"
        );
        assert!(
            second_name_y - first_name_y >= 47.5,
            "两行条目的行高应不小于单行最小高度 48dp, 实得 {}",
            second_name_y - first_name_y
        );
    }

    #[test]
    fn submitting_disables_positive_even_for_alert() {
        let request = alert_request();
        let mut state = SgDialogEditState::initial(&request);
        state.submitting = true;
        assert!(!positive_enabled(&request, &state));
    }

    fn input_with_width(width: f32) -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(width, 400.0),
            )),
            ..Default::default()
        }
    }

    fn frame_rect(output: &egui::FullOutput, fill: Color32) -> egui::Rect {
        output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Rect(r) if r.fill == fill => Some(r.rect),
                _ => None,
            })
            .unwrap_or_else(|| panic!("应画出填充色为 {fill:?} 的矩形"))
    }

    fn underline_stroke(output: &egui::FullOutput) -> egui::Stroke {
        output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::LineSegment { stroke, .. } => Some(*stroke),
                _ => None,
            })
            .unwrap_or_else(|| panic!("应画出输入框底线"))
    }

    #[test]
    fn dialog_leaves_24dp_margin_on_each_side_at_window_width_412() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = alert_request();
        let mut state = SgDialogEditState::initial(&request);
        let input = input_with_width(412.0);

        let mut primed = ctx.run_ui(input.clone(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut out = ctx.run_ui(input, |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        out.textures_delta.clear();
        let rect = frame_rect(&out, scheme.surface_container_high);
        assert!(
            (rect.min.x - 24.0).abs() < 0.5,
            "左边距应为 24dp, 实得 {}",
            rect.min.x
        );
        assert!(
            (412.0 - rect.max.x - 24.0).abs() < 0.5,
            "右边距应为 24dp, 实得 {}",
            412.0 - rect.max.x
        );
    }

    #[test]
    fn bottom_whitespace_is_24dp_not_doubled() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = alert_request();
        let mut state = SgDialogEditState::initial(&request);

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut out = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        out.textures_delta.clear();
        let frame = frame_rect(&out, scheme.surface_container_high);
        let confirm = frame_rect(&out, scheme.primary);
        let gap = frame.max.y - confirm.max.y;
        assert!(
            (gap - DIALOG_PADDING_DP).abs() < 0.5,
            "底部留白应为 24dp(外框内边距一次, 不应再叠加一次), 实得 {gap}"
        );
    }

    #[test]
    fn selection_without_choice_confirm_click_produces_no_action_and_disabled_style() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut request = selection_request();
        request.default_selected_index = None;
        let mut state = SgDialogEditState::initial(&request);
        assert_eq!(state.selected_index, None);

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame1.textures_delta.clear();

        let disabled_fill = with_alpha(scheme.on_surface, CONFIRM_DISABLED_FILL_ALPHA);
        let confirm_rect = frame_rect(&frame1, disabled_fill);
        let confirm_center = confirm_rect.center();

        let mut action = SgDialogAction::None;
        let mut frame2 = ctx.run_ui(click_at(confirm_center), |ui| {
            action = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame2.textures_delta.clear();
        assert_eq!(
            action,
            SgDialogAction::None,
            "未选中时点击禁用态确认键不应产生动作"
        );
    }

    #[test]
    fn prompt_input_underline_color_follows_focus() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = prompt_request();
        let mut state = SgDialogEditState::initial(&request);

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        // 首帧是 Area 的量尺寸帧, 不出图形, 不能拿来断言未聚焦态; 首帧内已
        // request_focus, 第二帧起输入框才真正聚焦, 底线应是粗 primary。
        let mut focused = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        focused.textures_delta.clear();
        let focused_stroke = underline_stroke(&focused);
        assert_eq!(focused_stroke.width, 2.0, "聚焦底线应为 2 宽");
        assert_eq!(
            focused_stroke.color, scheme.primary,
            "聚焦底线色应为 primary"
        );

        // 让输入框失去焦点(找不到生产代码同名 id 时退而取当前聚焦 id),
        // 再跑一帧, 底线应变回细 on_surface_variant。
        let input_id = ctx
            .memory(|mem| mem.focused())
            .expect("聚焦帧后应有一个控件处于聚焦状态");
        ctx.memory_mut(|mem| mem.surrender_focus(input_id));
        let mut unfocused_frame = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        unfocused_frame.textures_delta.clear();
        let unfocused_stroke = underline_stroke(&unfocused_frame);
        assert_eq!(unfocused_stroke.width, 1.0, "未聚焦底线应为 1 宽");
        assert_eq!(
            unfocused_stroke.color, scheme.on_surface_variant,
            "未聚焦底线色应为 on_surface_variant"
        );
    }

    #[test]
    fn selection_row_height_is_at_least_48dp() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = selection_request();
        let mut state = SgDialogEditState::initial(&request);

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut out = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        out.textures_delta.clear();
        let first_y = label_center(&out, &request.items[0]).y;
        let second_y = label_center(&out, &request.items[1]).y;
        assert!(
            second_y - first_y >= 47.5,
            "单选行高(行间距 0)应不小于 48dp, 实得 {}",
            second_y - first_y
        );
    }

    #[test]
    fn clicking_far_right_blank_of_selection_row_selects_it() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = selection_request();
        let mut state = SgDialogEditState::initial(&request);
        assert_eq!(state.selected_index, Some(0));

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame1.textures_delta.clear();

        let dialog_frame = frame_rect(&frame1, scheme.surface_container_high);
        let second_item_y = label_center(&frame1, &request.items[1]).y;
        // 行最右侧, 文字之外的空白处(内容区右边缘内侧 2dp, 离文字还有一段距离)。
        let far_right = egui::pos2(dialog_frame.max.x - DIALOG_PADDING_DP - 2.0, second_item_y);

        let mut frame2 = ctx.run_ui(click_at(far_right), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame2.textures_delta.clear();
        assert_eq!(
            state.selected_index,
            Some(1),
            "点击整行最右侧空白处也应选中该行, 不止文字宽度可点"
        );
    }

    fn esc_key_input() -> RawInput {
        RawInput {
            events: vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::default(),
            }],
            ..base_input()
        }
    }

    /// 对位安卓 `setOnCancelListener`/`setOnDismissListener`: 点弹窗外
    /// (`Modal` 挡板)应取消, 和点「取消」同一落点。先空画两帧等 `Area`
    /// 首帧量尺寸、淡入到位, 第三帧才落点击。
    #[test]
    fn clicking_outside_dialog_cancels() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = alert_request();
        let mut state = SgDialogEditState::initial(&request);

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame1.textures_delta.clear();

        let mut action = SgDialogAction::None;
        // 窗口左上角(5,5), 必然落在挡板矩形内、弹窗矩形外。
        let mut frame2 = ctx.run_ui(click_at(egui::pos2(5.0, 5.0)), |ui| {
            action = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame2.textures_delta.clear();
        assert_eq!(action, SgDialogAction::Cancelled, "点弹窗外(挡板)应取消");
    }

    /// 对位安卓返回键收尾: `Modal::should_close` 在最上层弹窗且无弹出层
    /// 打开时消费 Esc, 产出 `Cancelled`。
    #[test]
    fn pressing_escape_cancels() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = alert_request();
        let mut state = SgDialogEditState::initial(&request);

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame1.textures_delta.clear();

        let mut action = SgDialogAction::None;
        let mut frame2 = ctx.run_ui(esc_key_input(), |ui| {
            action = show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
        });
        frame2.textures_delta.clear();
        assert_eq!(action, SgDialogAction::Cancelled, "按 Esc 应取消");
    }

    /// `Modal` 挡板是 `Order::Foreground` 且 `Sense::click_and_drag`,
    /// 点弹窗外时挡板本身应吃掉这次点击, 背后(`Order::Middle`)同一个
    /// 位置的按钮不应一并收到点击(不应穿透)。
    #[test]
    fn clicking_outside_dialog_does_not_click_through_to_background_button() {
        let ctx = app_ctx();
        let scheme = scheme();
        let request = alert_request();
        let mut state = SgDialogEditState::initial(&request);
        let clicked = std::cell::Cell::new(false);

        let mut run_frame = |input: RawInput| {
            let mut out = ctx.run_ui(input, |ui| {
                egui::Area::new(egui::Id::unique("sg_interaction_dialog_bg_button"))
                    .order(egui::Order::Middle)
                    .fixed_pos(egui::pos2(0.0, 0.0))
                    .show(ui.ctx(), |ui| {
                        if ui
                            .add_sized(egui::vec2(600.0, 400.0), egui::Button::new("背后按钮"))
                            .clicked()
                        {
                            clicked.set(true);
                        }
                    });
                let _ =
                    show_sg_interaction_dialog(ui.ctx(), &scheme, &request, &mut state, "zh-CN");
            });
            out.textures_delta.clear();
        };

        run_frame(base_input());
        run_frame(base_input());
        // 窗口左上角(5,5), 落在挡板与背后按钮矩形内、弹窗矩形外。
        run_frame(click_at(egui::pos2(5.0, 5.0)));

        assert!(!clicked.get(), "弹窗打开时点外部不应让背后按钮一并响应点击");
    }
}
