//! 管理页这一步新增契约: 空态内容中心对齐可用区域中心, 点行传回打开编辑页
//! 动作, 三行只画两条分隔线(分组同一张卡片)。

use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::widgets::management::ManagementAction;
use sleepy_app::screens::widgets::ui::show_management_rows;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_app::widgets::forms::all_widget_variants;
use sleepy_app::widgets::management::PlacedWidgetItem;

fn style() -> SettingsStyle {
    SettingsStyle::resolve(false, false)
}

fn base_input() -> RawInput {
    RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 3000.0),
        )),
        ..Default::default()
    }
}

fn items(n: usize) -> Vec<PlacedWidgetItem> {
    all_widget_variants()
        .iter()
        .take(n)
        .map(|variant| PlacedWidgetItem {
            widget_id: variant.receiver_name.len() as i32,
            variant: *variant,
            table_name: None,
        })
        .collect()
}

/// 空态内容(文案+按钮整体)中心应与可用区域中心对齐, 相差不超过 1。
/// egui 0.38 ScrollArea 使用有限的内容 max_rect(scroll_area.rs:864-878),
/// 本用例验证有限可用区域; 无限高度回退由下方带上方占位的用例单独覆盖。
#[test]
fn empty_state_content_center_matches_available_area_center() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();

    let mut expected_center: Option<egui::Pos2> = None;
    let mut out = ctx.run_ui(base_input(), |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let avail_w = ui.available_width();
                let avail_h = ui.available_height();
                assert!(avail_h.is_finite(), "普通滚动区应验证有限高度分支");
                let origin = ui.cursor().min;
                expected_center = Some(egui::pos2(
                    origin.x + avail_w * 0.5,
                    origin.y + avail_h.max(0.0) * 0.5,
                ));
                show_management_rows(ui, &scheme, Vec::new(), style());
            });
    });
    out.textures_delta.clear();
    let expected_center = expected_center.expect("应能算出可用区域中心");

    // 空态只画文案一条文字与按钮一个矩形(圆角 16, 非分隔线的圆角 0), 取它们
    // 并集包围盒的中心作为「空态内容中心」。
    let mut bounds: Option<egui::Rect> = None;
    for shape in &out.shapes {
        let r = match &shape.shape {
            Shape::Text(t) => Some(egui::Rect::from_min_size(t.pos, t.galley.size())),
            Shape::Rect(r) if r.corner_radius == egui::CornerRadius::same(16) => Some(r.rect),
            _ => None,
        };
        if let Some(r) = r {
            bounds = Some(match bounds {
                Some(b) => b.union(r),
                None => r,
            });
        }
    }
    let content_center = bounds.expect("空态应画出文案与按钮").center();

    assert!(
        (content_center.x - expected_center.x).abs() <= 1.0,
        "空态内容中心 x 应与可用区域中心对齐: {} vs {}",
        content_center.x,
        expected_center.x
    );
    assert!(
        (content_center.y - expected_center.y).abs() <= 1.0,
        "空态内容中心 y 应与可用区域中心对齐: {} vs {}",
        content_center.y,
        expected_center.y
    );
}

/// 窄内容区按 24dp 内边距折行, 宽内容区保持中文单行; 文字块与按钮整体居中。
#[test]
fn empty_state_description_wraps_at_360_and_stays_centered_at_1200() {
    sleepy_app::render::strings::set_ui_locale("zh-CN");
    let message = sleepy_app::render::strings::resolve_string("widget_manage_empty_v2");

    for content_width in [360.0, 1200.0] {
        let ctx = Context::default();
        install_fonts(&ctx);
        let scheme = light_scheme();
        let content_rect =
            egui::Rect::from_min_size(egui::pos2(40.0, 32.0), egui::vec2(content_width, 600.0));
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(content_width + 80.0, 664.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
                assert!(
                    (ui.available_width() - content_width).abs() < 0.01,
                    "夹具必须使用指定的内容宽度 {content_width}"
                );
                show_management_rows(ui, &scheme, Vec::new(), style());
            });
        });
        out.textures_delta.clear();

        let text = out
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(text) if text.galley.job.text == message => Some(text),
                _ => None,
            })
            .expect("空态应画出中文说明文字");
        let button_rect = out
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Rect(rect)
                    if rect.corner_radius == egui::CornerRadius::same(16)
                        && rect.fill == scheme.secondary_container =>
                {
                    Some(rect.rect)
                }
                _ => None,
            })
            .expect("空态应画出按钮");

        if content_width == 360.0 {
            assert!(text.galley.rows.len() > 1, "360dp 内容宽度时说明应折行");
        } else {
            assert_eq!(
                text.galley.rows.len(),
                1,
                "1200dp 内容宽度时中文说明应为单行"
            );
        }
        assert_eq!(
            text.galley.job.halign,
            egui::Align::LEFT,
            "折行后各行应左对齐"
        );
        assert_eq!(text.galley.job.wrap.max_rows, usize::MAX, "说明不限行数");
        assert!(!text.galley.elided, "说明应完整显示");

        // 检查实际绘制边界, 不用裁剪矩形掩盖 galley 越界。
        let painted_bounds = text.visual_bounding_rect();
        let padded_rect = content_rect.shrink2(egui::vec2(24.0, 0.0));
        assert!(
            painted_bounds.left() >= padded_rect.left()
                && painted_bounds.right() <= padded_rect.right(),
            "{content_width}dp 内容宽度时说明绘制范围应在左右 24dp 内边距内: {painted_bounds:?}, 边界 {padded_rect:?}"
        );

        let text_bounds = text.galley.rect.translate(text.pos.to_vec2());
        assert!(
            (text_bounds.center().x - content_rect.center().x).abs() < 0.01,
            "{content_width}dp 内容宽度时文字块应按自身宽度水平居中"
        );
        assert!(
            (button_rect.top() - text_bounds.bottom() - 16.0).abs() < 0.01,
            "{content_width}dp 内容宽度时按钮顶边与文字底边应相距 16dp"
        );
        let block_bounds = text_bounds.union(button_rect);
        assert!(
            (block_bounds.center().y - content_rect.center().y).abs() < 0.01,
            "{content_width}dp 内容宽度时文字与按钮整体应垂直居中"
        );
    }
}

/// 点行应传回打开编辑页的动作(该行对应的 widgetId)。
#[test]
fn placed_row_click_returns_open_edit_action() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let rows = items(2);
    let target_id = rows[0].widget_id;

    let paint = |ui: &mut egui::Ui| -> ManagementAction {
        show_management_rows(ui, &scheme, rows.clone(), style())
    };

    let mut warm = ctx.run_ui(base_input(), |ui| {
        paint(ui);
    });
    warm.textures_delta.clear();

    let mut probe = ctx.run_ui(base_input(), |ui| {
        paint(ui);
    });
    probe.textures_delta.clear();

    // 行背板由外层分组卡片统一画, 行本身没有矩形, 用第一行标题文字的位置
    // 当点击落点(标题区域必在行内可点范围)。
    let title = sleepy_app::render::strings::resolve_string(rows[0].variant.display_name_res);
    let pos = probe
        .shapes
        .iter()
        .find_map(|c| match &c.shape {
            Shape::Text(t) if t.galley.job.text == title => Some(t.pos + t.galley.size() / 2.0),
            _ => None,
        })
        .expect("应能画出第一行标题文字");

    let press = RawInput {
        events: vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let mut mid = ctx.run_ui(press, |ui| {
        paint(ui);
    });
    mid.textures_delta.clear();

    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let mut action = ManagementAction::None;
    let mut out = ctx.run_ui(release, |ui| {
        action = paint(ui);
    });
    out.textures_delta.clear();

    assert_eq!(action, ManagementAction::OpenEdit(target_id));
}

/// 三行放在同一张分组卡片里, 应只画两条分隔线(index>0 才画顶部分隔线)。
#[test]
fn three_rows_paint_two_separators_in_one_group_card() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let rows = items(3);
    assert_eq!(rows.len(), 3, "需要至少 3 个变体才能验证三行两条分隔线");

    let mut out = ctx.run_ui(base_input(), |ui| {
        show_management_rows(ui, &scheme, rows.clone(), style());
    });
    out.textures_delta.clear();

    // 分隔线矩形高度恒 1.0(ui.allocate_exact_size 的 1.0 高矩形, 只左右按
    // DIVIDER_INSET_DP 收缩, 纵向不收缩), 圆角 0; 与外层分组卡片背景矩形
    // (圆角 = group_corner_dp, 非 0)区分开。
    let separator_count = out
        .shapes
        .iter()
        .filter(|c| match &c.shape {
            Shape::Rect(r) => {
                r.corner_radius == egui::CornerRadius::ZERO && (r.rect.height() - 1.0).abs() < 0.1
            }
            _ => false,
        })
        .count();
    assert_eq!(separator_count, 2, "三行应只画两条分隔线");
}

/// 空态放进竖向滚动区、上方先占 100 高度(模拟滚动区内容起点不在视口顶部的
/// 真实场景): 内容中心应与「视口底 - 上方占用」这段剩余可见区的中心对齐,
/// 内容高度不应超出剩余可见区(更不应超出视口底)。
/// 口径与 show_management_empty_state 一致: clip_rect 是整个滚动视口, 不是
/// 从当前内容起点往下的剩余可见高度, 必须减去起点以上占用的部分。
/// 普通 ScrollArea 在 egui 0.38 给有限内容高度, 因此显式给子 Ui 无限的
/// max_rect, 同时继承有限 clip_rect, 确保实际进入无限高度回退分支。
#[test]
fn empty_state_in_scroll_area_with_content_above_fits_remaining_viewport() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();

    let mut expected_center: Option<egui::Pos2> = None;
    let mut origin_top = 0.0f32;
    let mut viewport_bottom = 0.0f32;
    let mut out = ctx.run_ui(base_input(), |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(100.0);
                let mut content_rect = ui.available_rect_before_wrap();
                content_rect.max.y = f32::INFINITY;
                ui.scope_builder(egui::UiBuilder::new().max_rect(content_rect), |ui| {
                    assert!(
                        !ui.available_height().is_finite(),
                        "夹具必须进入无限内容高度的回退分支"
                    );
                    let origin = ui.cursor().min;
                    origin_top = origin.y;
                    viewport_bottom = ui.clip_rect().bottom();
                    assert!(viewport_bottom.is_finite(), "可见视口底边必须有限");
                    let remaining_viewport = egui::Rect::from_min_max(
                        origin,
                        egui::pos2(origin.x + ui.available_width(), viewport_bottom),
                    );
                    expected_center = Some(remaining_viewport.center());
                    show_management_rows(ui, &scheme, Vec::new(), style());
                });
            });
    });
    out.textures_delta.clear();
    let expected_center = expected_center.expect("应能算出剩余可见区中心");

    // 空态只画文案一条文字与按钮一个矩形(圆角 16, 非分隔线的圆角 0), 取它们
    // 并集包围盒的中心作为「空态内容中心」, 与既有测试同一口径。
    let mut bounds: Option<egui::Rect> = None;
    for shape in &out.shapes {
        let r = match &shape.shape {
            Shape::Text(t) => Some(egui::Rect::from_min_size(t.pos, t.galley.size())),
            Shape::Rect(r) if r.corner_radius == egui::CornerRadius::same(16) => Some(r.rect),
            _ => None,
        };
        if let Some(r) = r {
            bounds = Some(match bounds {
                Some(b) => b.union(r),
                None => r,
            });
        }
    }
    let bounds = bounds.expect("空态应画出文案与按钮");
    let content_center = bounds.center();

    assert!(
        (content_center.x - expected_center.x).abs() <= 1.0,
        "空态内容中心 x 应与剩余可见区中心对齐: {} vs {}",
        content_center.x,
        expected_center.x
    );
    assert!(
        (content_center.y - expected_center.y).abs() <= 1.0,
        "空态内容中心 y 应与剩余可见区中心对齐: {} vs {}",
        content_center.y,
        expected_center.y
    );
    assert!(
        bounds.min.y >= origin_top - 1.0 && bounds.max.y <= viewport_bottom + 1.0,
        "空态内容高度不应超出剩余可见区(更不应超出视口底): 内容 {:?}, 起点 {origin_top}, 视口底 {viewport_bottom}",
        bounds
    );
}
