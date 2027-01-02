//! 右键菜单通用外壳（#235）：锚点定位、键盘焦点、点外关闭与结果回传。
//!
//! 外观复用 `choice_menu` 的选择菜单绘制（经典态与玻璃态各自的行样式与滚动体），
//! 本模块只提供状态与呈现入口，不接入任何页面。

use egui::{Key, Modifiers, Pos2, Rect};

use crate::render::choice_menu::{self, presentation_for, ChoiceOption, ChoicePresentation};
use crate::render::dialog_shell;
use crate::render::theme::with_alpha;
use crate::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::store::UiStyle;

const CLASSIC_WIDTH_DP: f32 = 200.0;
const GLASS_WIDTH_DP: f32 = 220.0;
const SCREEN_MARGIN_DP: f32 = 8.0;
const SCREEN_HEIGHT_MARGIN_DP: f32 = 16.0;
const FOCUS_CORNER_DP: u8 = 12;
const FOCUS_ALPHA: f32 = 0.10;

#[derive(Clone, Debug, PartialEq)]
pub struct ContextMenuState {
    pub options: Vec<ChoiceOption>,
    pub anchor: Pos2,
    focused: Option<usize>,
}

impl ContextMenuState {
    pub fn new(options: Vec<ChoiceOption>, anchor: Pos2) -> Self {
        Self {
            options,
            anchor,
            focused: None,
        }
    }

    pub fn new_from_keyboard(options: Vec<ChoiceOption>, anchor: Pos2) -> Self {
        let focused = (!options.is_empty()).then_some(0);
        Self {
            options,
            anchor,
            focused,
        }
    }

    pub fn focused(&self) -> Option<usize> {
        self.focused
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContextMenuOutcome {
    Open,
    Picked(String),
    Dismissed,
}

pub fn handle_keys(
    state: &mut ContextMenuState,
    input: &mut egui::InputState,
) -> ContextMenuOutcome {
    let count = state.options.len();
    if count == 0 {
        return ContextMenuOutcome::Dismissed;
    }
    if input.consume_key(Modifiers::NONE, Key::Escape) {
        return ContextMenuOutcome::Dismissed;
    }
    if input.consume_key(Modifiers::NONE, Key::ArrowDown) {
        state.focused = Some(match state.focused {
            Some(index) => (index + 1) % count,
            None => 0,
        });
    }
    if input.consume_key(Modifiers::NONE, Key::ArrowUp) {
        state.focused = Some(match state.focused {
            Some(index) => (index + count - 1) % count,
            None => count - 1,
        });
    }
    if input.consume_key(Modifiers::NONE, Key::Home) {
        state.focused = Some(0);
    }
    if input.consume_key(Modifiers::NONE, Key::End) {
        state.focused = Some(count - 1);
    }
    let enter = input.consume_key(Modifiers::NONE, Key::Enter);
    let space = input.consume_key(Modifiers::NONE, Key::Space);
    match state.focused {
        Some(index) if enter || space => state
            .options
            .get(index)
            .map_or(ContextMenuOutcome::Open, |option| {
                ContextMenuOutcome::Picked(option.id.clone())
            }),
        _ => ContextMenuOutcome::Open,
    }
}

pub fn menu_rect(anchor: Pos2, option_count: usize, screen: Rect, glass: bool) -> Rect {
    let width = if glass {
        GLASS_WIDTH_DP
    } else {
        CLASSIC_WIDTH_DP
    };
    let estimated = if glass {
        choice_menu::glass_menu_estimated_height(option_count)
    } else {
        choice_menu::material_menu_estimated_height(option_count)
    };
    let height = estimated
        .min(screen.height() - SCREEN_HEIGHT_MARGIN_DP)
        .max(0.0);
    let left = if anchor.x + width <= screen.max.x {
        anchor.x
    } else {
        anchor.x - width
    };
    let top = if anchor.y + height <= screen.max.y {
        anchor.y
    } else {
        anchor.y - height
    };
    let bounds = screen.shrink(SCREEN_MARGIN_DP);
    let x = left.clamp(bounds.min.x, (bounds.max.x - width).max(bounds.min.x));
    let y = top.clamp(bounds.min.y, (bounds.max.y - height).max(bounds.min.y));
    Rect::from_min_size(Pos2::new(x, y), egui::vec2(width, height))
}

pub fn show(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    state: &mut ContextMenuState,
) -> ContextMenuOutcome {
    let glass = presentation_for(style) == ChoicePresentation::Glass;
    let keyed = ctx.input_mut(|input| handle_keys(state, input));
    let outcome = if keyed == ContextMenuOutcome::Open {
        paint_menu(ctx, scheme, glass, state)
    } else {
        keyed
    };
    dialog_shell::set_self_closing_dialog_open(ctx, outcome == ContextMenuOutcome::Open);
    outcome
}

fn paint_menu(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    glass: bool,
    state: &mut ContextMenuState,
) -> ContextMenuOutcome {
    let screen = ctx.content_rect();
    let menu = menu_rect(state.anchor, state.options.len(), screen, glass);
    let overlay_id = egui::Id::unique("context_menu_shell");
    let pointer_moved = ctx.input(|input| input.pointer.delta() != egui::Vec2::ZERO);
    let focused = state.focused;
    let mut hovered_row = None;
    let mut picked = None;
    let mut dismissed = false;
    egui::Area::new(overlay_id)
        .order(egui::Order::Foreground)
        .fixed_pos(Pos2::ZERO)
        .movable(false)
        .show(ctx, |area_ui| {
            let catcher = area_ui.interact(
                screen,
                overlay_id.with("outside_catcher"),
                egui::Sense::click(),
            );
            let output = choice_menu::show_scrollable_menu(
                area_ui,
                scheme,
                overlay_id,
                menu,
                &state.options,
                "",
                glass,
                true,
            );
            let hover = area_ui.input(|input| input.pointer.hover_pos());
            hovered_row = hover
                .filter(|pos| menu.contains(*pos))
                .and_then(|pos| output.rows.iter().position(|row| row.contains(pos)));
            let pointer = area_ui.input(|input| input.pointer.interact_pos());
            picked = output.picked;
            let outside = pointer.is_none_or(|pos| !menu.contains(pos));
            dismissed =
                picked.is_none() && (catcher.clicked() || catcher.secondary_clicked()) && outside;
            if let Some(row) = focused
                .filter(|index| Some(*index) != hovered_row)
                .and_then(|index| output.rows.get(index))
            {
                area_ui.painter().with_clip_rect(menu).rect_filled(
                    *row,
                    egui::CornerRadius::same(FOCUS_CORNER_DP),
                    with_alpha(scheme.on_surface, FOCUS_ALPHA),
                );
            }
        });
    if pointer_moved {
        if let Some(index) = hovered_row {
            if state.focused != Some(index) {
                state.focused = Some(index);
                ctx.request_repaint();
            }
        }
    }
    match picked {
        Some(id) => ContextMenuOutcome::Picked(id),
        None if dismissed => ContextMenuOutcome::Dismissed,
        None => ContextMenuOutcome::Open,
    }
}
