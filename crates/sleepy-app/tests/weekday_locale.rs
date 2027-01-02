//! 星期名跟随界面语言: 课程块摘要与移动确认的格位标签不得写死中文。

use sleepy_app::render::strings::{current_ui_locale, set_ui_locale};
use sleepy_app::screens::edit::float_occurrence::span_label;
use sleepy_app::screens::today::model::current_day_name;

/// 语言是线程局部状态; 断言失败时也要还原。
struct LocaleGuard(String);

impl Drop for LocaleGuard {
    fn drop(&mut self) {
        set_ui_locale(&self.0);
    }
}

#[test]
fn weekday_text_follows_the_ui_language() {
    let _guard = LocaleGuard(current_ui_locale());
    for (locale, tuesday) in [
        ("zh-CN", "周二"),
        ("zh-TW", "週二"),
        ("en", "Tue"),
        ("es", "Mar"),
        ("ja", "火"),
    ] {
        set_ui_locale(locale);
        assert_eq!(current_day_name(2), tuesday, "{locale}");
        let label = span_label(2, 4, 2);
        assert!(
            label.starts_with(&format!("{tuesday} ")),
            "{locale}: {label}"
        );
    }
    assert_eq!(current_day_name(0), "");
    assert_eq!(current_day_name(8), "");
}
