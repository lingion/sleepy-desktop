//! B00 路由接缝预埋: `MineRoute::About` 分支绘制体原样搬迁, 行为零变化。
//! 后续 C06a 落地时只改本文件, 不再触碰 main.rs。
use crate::ShellApp;
use sleepy_app::render::settings::{show_about_page, AboutUpdateUi};
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    // G10-004: 先消费上一帧发起的后台检查结果(有新版/已最新/失败), 再用
    // 落定后的 about_update_state 构造本帧 AboutUpdateUi。
    drain_about_update_check(app);
    // P2-4: 版本详情消费基线 about_version_detail 双槽模板,
    // 版本真源 = about.rs VERSION_NAME(工程版本 CARGO_PKG_VERSION)/VERSION_CODE(派生规则, 当前 100)。
    let version = resolve_string("about_version_detail")
        .replacen("%1$s", sleepy_app::screens::mine::about::VERSION_NAME, 1)
        .replacen(
            "%2$d",
            &sleepy_app::screens::mine::about::VERSION_CODE.to_string(),
            1,
        );
    // P2-3: 更新 banner(dismiss 按版本持久化) + 自动检查开关
    // (关闭 → clearCache), 基线 AboutScreen.kt:312/:434 生产接线。
    let mut update_ui = AboutUpdateUi {
        update_version: app
            .update_notice
            .update_available()
            .filter(|_| app.update_notice.visible())
            .map(|u| u.version.clone()),
        update_check_enabled: app.repo.prefs().is_update_check_enabled(),
        checking: matches!(
            app.about_update_state,
            sleepy_app::screens::mine::about::UpdateUiState::Checking
        ),
    };
    let about_action = sleepy_app::render::settings::with_settings_page_insets(
        ui,
        sleepy_app::render::settings::ABOUT_PAGE_MARGIN,
        |ui| show_about_page(ui, scheme, settings_style, &version, &mut update_ui),
    );
    app.handle_about_page_action(ui.ctx(), about_action);
    // G10-004 步骤4: 更新弹窗只在关于页画(本函数即关于页绘制入口),
    // 画在 show_about_page 之后, 盖在整页之上(egui::Modal 自带遮罩)。
    let theme = app.dialog_theme(ui.ctx());
    let dialog_outcome =
        sleepy_app::render::dialog_shell::with_dialog_theme(ui.ctx(), theme, || {
            sleepy_app::render::update_dialog::paint_update_dialog(
                ui.ctx(),
                scheme,
                &app.about_update_state,
            )
        });
    handle_update_dialog_outcome(app, ui.ctx(), dialog_outcome);
}

/// G10-004 步骤4: 更新弹窗出口接线。基线 AboutScreen.kt:606-617 回调, 桌面
/// 平台差异(文件头/update_dialog.rs 文件头同一处说明): 取消/挡板/Esc 统一
/// 回 Idle; 主按钮含义按当前真实状态决定——`UpdateAvailable` 态是"下载"
/// (桌面不能装 APK, 改为用系统浏览器打开 release 页, 随后回到 Idle);
/// `Failed` 态是"重试"(桌面未实现下载, 统一按重新检查处理, 不区分
/// `is_check_failure`)。
fn handle_update_dialog_outcome(
    app: &mut ShellApp,
    ctx: &egui::Context,
    outcome: sleepy_app::render::update_dialog::UpdateDialogOutcome,
) {
    use sleepy_app::render::update_dialog::UpdateDialogOutcome;
    use sleepy_app::screens::mine::about::UpdateUiState;
    match outcome {
        UpdateDialogOutcome::None => {}
        UpdateDialogOutcome::Dismiss => {
            app.about_update_state = UpdateUiState::Idle;
        }
        UpdateDialogOutcome::Primary => match &app.about_update_state {
            UpdateUiState::UpdateAvailable { version, .. } => {
                let target =
                    format!("https://github.com/lingion/sleepy-desktop/releases/tag/v{version}");
                let _ = (app.external_opener)(&target);
                app.about_update_state = UpdateUiState::Idle;
            }
            UpdateUiState::Failed { .. } => {
                start_about_update_check(app, ctx);
            }
            _ => {}
        },
    }
}

/// C06a: 关于页点击出口的用系统打开链接分派——仅决策"点哪打开哪",
/// 真实调用交给 `app.external_opener`(生产 `open_external`, 测试记录闭包)。
/// 基线:
/// - `OpenUpdatePage`: AboutScreen.kt:307-311 浏览器开
///   `https://github.com/lingion/sleepy-desktop/releases/tag/v{version}`,
///   版本取 `update_notice.update_available()`(镜像站只代理下载, 浏览器入口
///   一律走主站)。
/// - `Card("about_author_link")`: :589 作者卡固定字面量
///   `ABOUT_AUTHOR_GITHUB_URL`。
/// - `Card("about_source"|"about_privacy"|"about_license_title")`:
///   :670-712 三外链, 目标取 `about_external_links` 同名 key 的
///   `destination`(当前 `about_page_cards` 锁定的分组键是单一
///   `about_external_links`, 渲染侧尚未把三条外链拆成独立可点行——
///   本函数只负责按 key 找目标, 哪些 key 真正会被触发由渲染侧结构决定)。
///   其余 `Card(_)` 不是外链点击, 不在本函数处理。
pub(crate) fn open_action_target(
    app: &ShellApp,
    action: &sleepy_app::render::settings::AboutPageAction,
) -> Option<std::borrow::Cow<'static, str>> {
    use sleepy_app::render::settings::AboutPageAction;
    use sleepy_app::screens::mine::about::{about_external_links, ABOUT_AUTHOR_GITHUB_URL};
    match action {
        AboutPageAction::OpenUpdatePage => {
            let version = app.update_notice.update_available()?.version.clone();
            Some(std::borrow::Cow::Owned(format!(
                "https://github.com/lingion/sleepy-desktop/releases/tag/v{version}"
            )))
        }
        AboutPageAction::Card("about_author_link") => {
            Some(std::borrow::Cow::Borrowed(ABOUT_AUTHOR_GITHUB_URL))
        }
        AboutPageAction::Card(key) => about_external_links(false)
            .into_iter()
            .find(|link| link.key == *key)
            .map(|link| std::borrow::Cow::Borrowed(link.destination)),
        _ => None,
    }
}

/// 桌面诊断信息(FeedbackComposer.kt diagnostic() 对位, 基线 AboutScreen.kt:138-147):
/// 版本真源沿用 about.rs 常量; 桌面没有 Android Build/Configuration, 按口径
/// androidVersion/brand 填 `std::env::consts::OS`(拿不到系统版本号, 只填系统名),
/// model 填 `std::env::consts::ARCH`; resolution 取窗口逻辑尺寸 "宽x高";
/// locale 取当前界面语言代码; isDebug = `cfg!(debug_assertions)`。
fn desktop_diagnostic(ctx: &egui::Context) -> sleepy_app::screens::mine::about::Diagnostic {
    let rect = ctx.viewport_rect();
    sleepy_app::screens::mine::about::Diagnostic {
        version_name: sleepy_app::screens::mine::about::VERSION_NAME.to_owned(),
        version_code: sleepy_app::screens::mine::about::VERSION_CODE,
        android_version: std::env::consts::OS.to_owned(),
        brand: std::env::consts::OS.to_owned(),
        model: std::env::consts::ARCH.to_owned(),
        resolution: format!(
            "{}x{}",
            rect.width().round() as i64,
            rect.height().round() as i64
        ),
        locale: sleepy_app::render::strings::current_ui_locale(),
        is_debug: cfg!(debug_assertions),
    }
}

/// C06b: 反馈按钮/QQ 群卡接线。基线:
/// - `Card("about_feedback_github")`: AboutScreen.kt:134-152, `github_issue_url`
///   取固定 title/body/template, diag 取 `desktop_diagnostic`。
/// - `Card("about_feedback_email")`: :154-165, `mailto_uri` 取
///   `about_feedback_email_subject`/`about_feedback_email_body`; 打开失败
///   (桌面无默认邮件程序关联 mailto) 提示 `about_feedback_no_mail_app`。
/// - `Card("about_qq_group")`/`Card("about_qq_copy")`: :167-201, 两者动作相同
///   (整行点击与尾部复制按钮共用 joinQqGroup)——先复制群号到剪贴板
///   (`ctx.copy_text`), 再打开 `qq_web_fallback_uri`(桌面无手机 QQ 跳转协议,
///   直接走网页加群兜底); 成功提示 `about_qq_copied`, 失败提示
///   `about_qq_no_qq`。
fn dispatch_feedback_and_qq(
    app: &mut ShellApp,
    ctx: &egui::Context,
    action: &sleepy_app::render::settings::AboutPageAction,
) -> bool {
    use sleepy_app::render::settings::AboutPageAction;
    use sleepy_app::render::strings::resolve_string;
    use sleepy_app::screens::mine::about::{github_issue_url, mailto_uri, qq_web_fallback_uri};
    match action {
        AboutPageAction::Card("about_feedback_github") => {
            let diag = desktop_diagnostic(ctx);
            let target = github_issue_url(
                "[Sleepy] ",
                "请描述你遇到的问题或建议：",
                &diag,
                Some("bug_report.yml"),
            );
            let _ = (app.external_opener)(&target);
            true
        }
        AboutPageAction::Card("about_feedback_email") => {
            let diag = desktop_diagnostic(ctx);
            let subject = resolve_string("about_feedback_email_subject");
            let body = resolve_string("about_feedback_email_body");
            let target = mailto_uri(&subject, &body, &diag);
            if (app.external_opener)(&target).is_err() {
                app.show_about_toast(resolve_string("about_feedback_no_mail_app"));
            }
            true
        }
        AboutPageAction::Card("about_qq_group") | AboutPageAction::Card("about_qq_copy") => {
            let group_number = resolve_string("about_qq_group_number");
            ctx.copy_text(group_number.clone());
            let target = qq_web_fallback_uri(&group_number);
            if (app.external_opener)(&target).is_ok() {
                app.show_about_toast(resolve_string("about_qq_copied"));
            } else {
                app.show_about_toast(resolve_string("about_qq_no_qq"));
            }
            true
        }
        _ => false,
    }
}

/// 真正执行打开: 取目标串后交给 `app.external_opener`; 失败只落决策层静默
/// (平台面归 CI/用户机, 与 `OpenUpdatePage` 注释"真实浏览器唤起平台面归 CI"
/// 同口径, 本层不弹 UI 提示)。反馈/QQ 三张卡走独立分支(诊断串拼装/剪贴板/
/// 成败提示), 其余沿用 `open_action_target` 的静态目标查表。
pub(crate) fn dispatch(
    app: &mut ShellApp,
    ctx: &egui::Context,
    action: &sleepy_app::render::settings::AboutPageAction,
) {
    use sleepy_app::render::settings::AboutPageAction;
    if matches!(action, AboutPageAction::Card("about_update")) {
        start_about_update_check(app, ctx);
        return;
    }
    if dispatch_feedback_and_qq(app, ctx, action) {
        return;
    }
    if let Some(target) = open_action_target(app, action) {
        let _ = (app.external_opener)(target.as_ref());
    }
}

/// G10-004: 获取更新按钮点击入口。基线 AboutScreen.kt:203-222 checkUpdate():
/// Checking 时重入直接 return(`check_update_guard`); 否则置 Checking 并起
/// 后台线程拉取, 线程发完结果必须 `ctx.request_repaint()`(帧泵不轮询,
/// 靠重绘请求触发 `drain_about_update_check` 消费)。与启动静默检查
/// (`start_update_check`/`update_check_rx`)各自独立管道, 不互相干扰。
fn start_about_update_check(app: &mut ShellApp, ctx: &egui::Context) {
    use sleepy_app::screens::mine::about::{check_update_guard, UpdateUiState};
    if !check_update_guard(&app.about_update_state) {
        return;
    }
    app.about_update_state = UpdateUiState::Checking;
    let current = sleepy_app::screens::mine::about::VERSION_NAME.to_owned();
    let fetcher = app.about_update_fetcher.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let result = fetcher(&current);
        let _ = tx.send(result);
        ctx.request_repaint();
    });
    app.about_update_rx = Some(rx);
}

/// 帧泵: 后台结果到达即落 `about_update_state`(基线 AboutScreen.kt:256-262
/// 已是最新→弹提示后立即回到 Idle; 其余结果留态待 UI 消费; 失败/线程断开
/// 统一归 `Failed{is_check_failure: true}`, message 用 `error_unknown`)。
pub(crate) fn drain_about_update_check(app: &mut ShellApp) {
    use sleepy_app::render::strings::resolve_string;
    use sleepy_app::screens::mine::about::UpdateUiState;
    let Some(rx) = &app.about_update_rx else {
        return;
    };
    let outcome = match rx.try_recv() {
        Ok(result) => Some(result),
        Err(std::sync::mpsc::TryRecvError::Empty) => None,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(None),
    };
    let Some(result) = outcome else {
        return;
    };
    app.about_update_rx = None;
    match result {
        Some(info) if info.is_update_available => {
            app.about_update_state = UpdateUiState::UpdateAvailable {
                version: info.version,
                changelog: info.changelog,
                url: info.download_url,
            };
        }
        Some(info) => {
            // AboutScreen.kt:256-262: NoUpdate(版本) 只为触发提示, 不停留,
            // 弹完 about_update_latest 立即回到 Idle。
            app.show_about_toast(resolve_string("about_update_latest").replacen(
                "%1$s",
                &info.version,
                1,
            ));
            app.about_update_state = UpdateUiState::Idle;
        }
        None => {
            app.about_update_state = UpdateUiState::Failed {
                message: resolve_string("error_unknown"),
                version: String::new(),
                changelog: String::new(),
                url: String::new(),
                is_check_failure: true,
            };
        }
    }
}
