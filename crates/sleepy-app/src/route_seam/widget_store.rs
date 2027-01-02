//! 悬浮小窗清单与各实例设置的保存和恢复。安卓由系统桌面记住小组件实例, 各项设置写自家
//! SharedPreferences; 桌面没有系统桌面代管, 整体存成主偏好里的一份 JSON。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use sleepy_app::screens::widgets::{create::build_create_request, settings};
use sleepy_app::widgets::forms::all_widget_variants;
use sleepy_app::widgets::today_nav::PrefValue;
use sleepy_core::prefs::store::PrefsStore;

use crate::ShellApp;

const KEY: &str = "desktop_float_widgets";

#[derive(Serialize, Deserialize)]
struct SavedInstance {
    widget_id: i32,
    receiver: String,
    binding: Option<i64>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct SavedFloatWidgets {
    instances: Vec<SavedInstance>,
    bindings: BTreeMap<i32, Option<i64>>,
    scroll: BTreeMap<String, bool>,
    compact: BTreeMap<String, bool>,
    wide: BTreeMap<String, String>,
    appearance: BTreeMap<String, PrefValue>,
    settings: BTreeMap<String, bool>,
}

/// 帧末与退出前调用: 内容与偏好里现有的一致就不写。没有小窗也没有自定义颜色时存空串。
pub(crate) fn save(app: &mut ShellApp) {
    let edits = &app.widget_edits;
    let saved = SavedFloatWidgets {
        instances: app
            .float_widgets
            .instances()
            .iter()
            .map(|instance| SavedInstance {
                widget_id: instance.widget_id,
                receiver: instance.request.receiver_name.to_owned(),
                binding: instance.request.binding_table_id,
            })
            .collect(),
        bindings: edits.bindings.iter().map(|(k, v)| (*k, *v)).collect(),
        scroll: edits.scroll.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        compact: edits.compact.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        wide: edits
            .wide
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
        appearance: edits.appearance.clone(),
        settings: app
            .float_widget_settings
            .iter()
            .map(|(k, v)| (k.clone(), *v))
            .collect(),
    };
    let json = if saved.instances.is_empty() && saved.appearance.is_empty() {
        String::new()
    } else {
        match serde_json::to_string(&saved) {
            Ok(json) => json,
            Err(e) => {
                eprintln!("悬浮小窗清单序列化失败: {e}");
                return;
            }
        }
    };
    let store = app.repo.prefs_mut().store_mut();
    if store.get_string(KEY, "") != json {
        store.put_string(KEY, &json);
    }
}

/// 启动时恢复。内容读不懂时按没有小窗处理, 不影响启动; 已不认识的小组件类型跳过。
pub(crate) fn restore(app: &mut ShellApp) {
    let raw = app.repo.prefs().store().get_string(KEY, "");
    if raw.is_empty() {
        return;
    }
    let saved = match serde_json::from_str::<SavedFloatWidgets>(&raw) {
        Ok(saved) => saved,
        Err(e) => {
            eprintln!("悬浮小窗清单读取失败: {e}");
            return;
        }
    };
    app.float_widget_settings = saved.settings.into_iter().collect();
    for instance in saved.instances {
        let Some(variant) = all_widget_variants()
            .iter()
            .find(|variant| variant.receiver_name == instance.receiver)
        else {
            continue;
        };
        let Some(mut request) = build_create_request(variant, instance.binding) else {
            continue;
        };
        request.settings = settings::read(&app.float_widget_settings, instance.widget_id);
        app.float_widgets.restore(instance.widget_id, request);
    }
    app.widget_edits.bindings = saved.bindings.into_iter().collect();
    app.widget_edits.scroll = saved.scroll.into_iter().collect();
    app.widget_edits.compact = saved.compact.into_iter().collect();
    app.widget_edits.wide = saved.wide.into_iter().collect();
    app.widget_edits.appearance = saved.appearance;
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleepy_app::widgets::cores::{compact_window, scroll};
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

    fn variant_named(receiver: &str) -> &'static sleepy_app::widgets::forms::WidgetVariantInfo {
        all_widget_variants()
            .iter()
            .find(|variant| variant.receiver_name == receiver)
            .expect("注册表里有这个小组件")
    }

    #[test]
    fn restart_restores_windows_and_settings() {
        let mut app = ShellApp::new(AppPrefs::new(JsonFilePrefs::in_memory()), None, None).unwrap();
        let first = app
            .float_widgets
            .register(build_create_request(variant_named("TodayWidgetReceiver"), Some(7)).unwrap());
        let second = app.float_widgets.register(
            build_create_request(variant_named("WeekListSmallWidgetReceiver"), Some(7)).unwrap(),
        );
        app.widget_edits.bindings.insert(second, None);
        scroll::write(&mut app.widget_edits.scroll, first, true);
        compact_window::write(&mut app.widget_edits.compact, second, true);
        app.widget_edits
            .appearance
            .insert("custom_test".into(), PrefValue::Int(3));
        let mut locked = settings::read(&app.float_widget_settings, first);
        locked.position_locked = true;
        settings::write(&mut app.float_widget_settings, first, &locked);
        save(&mut app);

        let store = app.repo.prefs().store().clone();
        let mut restarted = ShellApp::new(AppPrefs::new(store), None, None).unwrap();

        let listing = |app: &ShellApp| {
            app.float_widgets
                .instances()
                .iter()
                .map(|instance| {
                    (
                        instance.widget_id,
                        instance.request.receiver_name,
                        instance.request.binding_table_id,
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(listing(&restarted), listing(&app));
        assert_eq!(
            restarted
                .widget_edits
                .binding(&restarted.float_widgets.instances()[1]),
            None
        );
        assert_eq!(
            scroll::read(&restarted.widget_edits.scroll, first),
            Some(true)
        );
        assert_eq!(
            compact_window::read(&restarted.widget_edits.compact, second),
            Some(true)
        );
        assert_eq!(
            restarted.widget_edits.appearance,
            app.widget_edits.appearance
        );
        assert!(
            restarted.float_widgets.instances()[0]
                .request
                .settings
                .position_locked
        );
        let next = restarted
            .float_widgets
            .register(build_create_request(variant_named("TodayWidgetReceiver"), None).unwrap());
        assert_eq!(next, second + 1);
    }

    #[test]
    fn nothing_is_written_without_windows() {
        let mut app = ShellApp::new(AppPrefs::new(JsonFilePrefs::in_memory()), None, None).unwrap();
        save(&mut app);
        assert!(!app.repo.prefs().store().contains(KEY));

        let id = app
            .float_widgets
            .register(build_create_request(variant_named("TodayWidgetReceiver"), None).unwrap());
        save(&mut app);
        assert!(!app.repo.prefs().store().get_string(KEY, "").is_empty());

        assert!(app.float_widgets.remove(id));
        save(&mut app);
        assert_eq!(app.repo.prefs().store().get_string(KEY, ""), "");
    }
}
