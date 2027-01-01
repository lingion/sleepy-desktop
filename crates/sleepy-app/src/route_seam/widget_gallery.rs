//! B00 路由接缝预埋: `paint_widget_gallery` 原样搬迁到本文件, 行为零变化。
//! widget-gallery-cards 批续: 接上真实按压反馈与 2 秒创建冷却
//! (WidgetGalleryScreen.kt:169-239) — 失焦释放按压/回焦清冷却、逐帧冷却
//! 到期判定与重绘请求、创建小组件前先进冷却。
use crate::ShellApp;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::widgets::gallery::{
    build_gallery_rows, expire_cooldowns, on_focus_gained, on_focus_lost, pin_begin_at,
};
use sleepy_app::screens::widgets::ui::show_gallery_interactive;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_app::widgets::gallery::build_groups;

pub(crate) fn paint_widget_gallery(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    let groups = build_groups();
    let rows = build_gallery_rows(&groups, app.gallery_expanded.as_deref());

    // 口径同 switch_center 等既有测试里的 now_ms(ui.input(|i| i.time) 秒转
    // 毫秒), 不额外接系统时钟, 和 egui 输入时间同源, 测试里可控。
    let now_ms = (ui.input(|i| i.time) * 1000.0) as u64;
    match ui.input(|i| i.viewport().focused) {
        Some(false) => {
            if !app.gallery_interaction.saw_window_unfocused {
                on_focus_lost(&mut app.gallery_interaction);
            }
        }
        Some(true) => on_focus_gained(&mut app.gallery_interaction),
        None => {}
    }
    if let Some(remaining_ms) = expire_cooldowns(&mut app.gallery_interaction, now_ms) {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(remaining_ms));
    }

    if let Some(key) = show_gallery_interactive(
        ui,
        scheme,
        &groups,
        &rows,
        &mut app.gallery_interaction,
        settings_style,
    ) {
        if groups.iter().any(|g| g.key == key) {
            // ExpandGroup: 组 key → 展开/折叠(既有语义)。
            if app.gallery_expanded.as_deref() == Some(key.as_str()) {
                app.gallery_expanded = None;
            } else {
                app.gallery_expanded = Some(key);
            }
        } else if let Some(variant) = sleepy_app::widgets::forms::all_widget_variants()
            .iter()
            .find(|v| v.receiver_name == key)
        {
            // D5 CreateVariant: 唯一创建通路 — build_create_request →
            // pin_outcome → 实例注册(此前该分支被误当组 key 折叠, 生产零创建)。
            let binding = app.pipeline.selected_table_id();
            if let Some(request) =
                sleepy_app::screens::widgets::create::build_create_request(variant, binding)
            {
                // 只在真正创建时进冷却(:236 delay(2000) 挂在创建分支); 只展开
                // /收起组不触碰冷却。
                pin_begin_at(&mut app.gallery_interaction, variant.receiver_name, now_ms);
                let outcome =
                    sleepy_app::screens::widgets::create::pin_outcome(true, true, &request);
                if let sleepy_app::screens::widgets::create::PinOutcome::Requested(request) =
                    outcome
                {
                    let id = app.float_widgets.register(request.clone());
                    sleepy_app::screens::widgets::settings::write(
                        &mut app.float_widget_settings,
                        id,
                        &request.settings,
                    );
                }
            }
        }
    }
}
