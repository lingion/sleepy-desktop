//! 课表金像夹具取安卓出厂默认值。
//!
//! 安卓 v1.1.0 AppPrefs.kt 的缺省: :123 DEFAULT_GRID_LONG_BREAK_SPACING = false
//! (午休加宽关), :1040-1041 isGridUseAlias 缺省 false(网格不显示别名),
//! :751-752 getGridScale 缺省 1.0, :929-930 getGridCornerRatio 缺省 1.0。
//!
//! 不变量: 课表夹具环境永远等于空偏好经 prefs_bridge::schedule_page_env 装配的出厂
//! 默认: 午休加宽与别名都关, 缩放、圆角比、密度、字体缩放、行高会话缩放都是 1.0。
//! 夹具换成别的环境(例如两个开关都开的 SchedulePageEnv::default())即变红。

#[path = "../../../tests/golden/targets.rs"]
#[allow(
    dead_code,
    reason = "#[path] 引入整张金像目标表, 本测试只用 schedule_fixture_env"
)]
mod targets;

use sleepy_app::host::prefs_bridge::schedule_page_env;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

#[test]
fn schedule_fixture_env_is_android_factory_default() {
    let env = targets::schedule_fixture_env();
    assert!(!env.long_break_spacing, "午休加宽应关: {env:?}");
    assert!(!env.use_alias, "网格别名应关: {env:?}");
    for (name, v) in [
        ("scale", env.scale),
        ("corner_ratio", env.corner_ratio),
        ("density", env.density),
        ("font_scale", env.font_scale),
        ("row_height_scale", env.row_height_scale),
    ] {
        assert_eq!(v, 1.0, "{name} 应为 1.0: {env:?}");
    }
    let factory = schedule_page_env(&AppPrefs::new(JsonFilePrefs::in_memory()), 1.0, 1.0);
    assert_eq!(env, factory, "夹具环境应等于空偏好出厂默认");
}
