//! C05a: `Subpage::SchoolSelect` 真实实现, 教务直连选校页接线
//! (B00 占位移交实现, 行为见 `sleepy_app::render::school_select`)。
use crate::ShellApp;
use crate::Subpage;
use sleepy_app::jw_login::open_request::{decide_school_select_outcome, SchoolSelectOutcome};
use sleepy_app::render::school_select::{show_school_select_with_glass, SchoolSelectGlass};
use sleepy_app::screens::import::school_select::{
    catalog_with_cities, SchoolSelectAction, SchoolSelectStage, SchoolSelectState,
};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    ui_style: sleepy_app::shell::nav::UiStyle,
    dark: bool,
) {
    if app.school_select_state.is_none() {
        // ShellApp 同步装载内置目录；空结果意味着加载已经结束。
        // 更新来源入口仍需接线：校验前设置 CheckingUpdateSource，通过后才可置 Ready。
        app.school_select_state = Some(SchoolSelectState {
            stage: if app.catalog.is_empty() {
                SchoolSelectStage::Failed(
                    sleepy_app::render::school_select::catalog_load_error_text().to_owned(),
                )
            } else {
                SchoolSelectStage::Ready
            },
            ..Default::default()
        });
    }
    let recent_keys = app.repo.prefs_mut().get_recent_jw_school_keys();
    let catalog = catalog_with_cities(&app.catalog);
    let glass = SchoolSelectGlass {
        theme: sleepy_app::theme::mode::ThemeResolution {
            scheme: *scheme,
            dark,
            ui_style: sleepy_core::prefs::store::UiStyle::LiquidGlass,
        },
        tier: app.glass_tier,
    };
    let action = {
        let Some(state) = app.school_select_state.as_mut() else {
            return;
        };
        show_school_select_with_glass(
            ui,
            scheme,
            settings_style,
            state,
            &catalog,
            &recent_keys,
            Some(&glass),
        )
    };
    // `onSchoolSelected`(JwImportActivity.kt:1089-1098): 可导入 + 非未核实
    // 才进 WebViewLogin, 否则弹 catalogNotice 同文案提示、不跳转——判定与
    // 文案分流经 `jw_login::open_request::decide_school_select_outcome`
    // (纯函数, 数据源同一份 schools.json 目录, School::can_import/
    // is_unverified 已落地, 不需要新增字段)。「仍要尝试」二次确认通道由
    // `paint_jw_catalog_notice`(jw-outcomes 批)在弹窗侧接通, 这里只需把
    // `may_try` 与 `school` 一并存进通知态供其消费。
    if let Some(SchoolSelectAction::SchoolSelected(school)) = action {
        match decide_school_select_outcome(&school) {
            SchoolSelectOutcome::Open(config) => {
                app.repo
                    .prefs_mut()
                    .record_recent_jw_school(&school.stable_key());
                app.import_school = Some(school.clone());
                app.pending_login_open = Some(crate::PendingLoginOpen { config, school });
                app.school_select_state = None;
                app.close_subpage();
                app.push_subpage(Subpage::JwWebViewLogin);
            }
            SchoolSelectOutcome::Blocked {
                message_key,
                may_try,
            } => {
                app.jw_catalog_notice = Some(crate::JwCatalogNotice {
                    school_name: school.name.clone(),
                    message_key,
                    may_try,
                    school,
                });
            }
        }
    }
    // catalogNotice 弹窗是本页(选校页)之上的覆盖层, 未通过准入时停在
    // 本页原地, 所以绘制点也落在本页(对位 :1325 `catalogNotice?.let` 与
    // `SelectSchool` 同一个 Compose 作用域下)。
    app.paint_jw_catalog_notice(ui, scheme, ui_style, dark);
}
