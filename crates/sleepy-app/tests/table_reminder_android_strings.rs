//! 由固定安卓提交的真实 XML 保留的五语文案，防止标题或失败反馈退回裸键。
use sleepy_app::render::strings::resolve_string_locale;

#[test]
fn reminder_page_strings_match_the_pinned_android_resources() {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/table_reminder_android_strings.json")).unwrap();
    assert_eq!(
        fixture["android_ref"],
        "b356e2349f2faa35fb760a9d76a66e573ba207dc"
    );
    let strings = fixture["strings"].as_array().unwrap();
    assert_eq!(strings.len(), 35);
    for entry in strings {
        let locale = entry["locale"].as_str().unwrap();
        let key = entry["key"].as_str().unwrap();
        let expected = entry["value"].as_str().unwrap();
        assert_eq!(
            resolve_string_locale(key, locale),
            expected,
            "{locale}: {key}"
        );
    }
}
