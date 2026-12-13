//! render-1 义务5: widgets 五形态绘制接线纯逻辑锁。
//! 真源: widgets/forms.rs scroll_decision(滚动归属不变量本身) +
//! widgets/geometry.rs 四族 FIXED 窗口 + widgets/models.rs 渲染数据。
//! 只锁绘制层对滚动闸的消费: 网格族恒静止, 其余族仅显式开滚动且
//! 内容超出窗高且 FIXED 窗排不下才滚。

use sleepy_app::render::widgets_paint::{footer_label, form_body_mode, form_scrolls, BodyMode};
use sleepy_app::widgets::fixed_window::{Status, WindowResult};
use sleepy_app::widgets::forms::{WidgetFamily, WidgetScrollPolicy};

#[test]
fn footer_label_is_more_short_count_and_all_done_text() {
    // items: FixedWindowCore ALL_DONE 公共闸 → 状态行;
    // 溢出页脚 = strings.xml widget_footer_more_short(+%d)。
    let all_done = WindowResult {
        visible: Vec::new(),
        footer: false,
        hidden_ahead_courses: 0,
        status: Status::AllDone,
    };
    assert_eq!(footer_label(&all_done).as_deref(), Some("今日课程已结束"));
    let more = WindowResult {
        visible: Vec::new(),
        footer: true,
        hidden_ahead_courses: 3,
        status: Status::None,
    };
    assert_eq!(footer_label(&more).as_deref(), Some("+3"));
    let plain = WindowResult {
        visible: Vec::new(),
        footer: false,
        hidden_ahead_courses: 0,
        status: Status::None,
    };
    assert_eq!(footer_label(&plain), None);
}

#[test]
fn grid_families_never_scroll_even_with_overflow() {
    for family in [
        WidgetFamily::WeekGrid,
        WidgetFamily::WeekGridSmall,
        WidgetFamily::WeekGridVertical,
        WidgetFamily::WeekGridHorizontal,
    ] {
        assert!(
            !form_scrolls(family, WidgetScrollPolicy::Scroll, 400.0, 200.0, false),
            "grid family {family:?} must stay static"
        );
        assert_eq!(
            form_body_mode(family, WidgetScrollPolicy::Scroll, 400.0, 200.0, false),
            BodyMode::Clipped
        );
    }
}

#[test]
fn non_grid_families_scroll_only_when_all_three_gates_open() {
    // 显式滚动 + 内容超出窗高 + FIXED 窗排不下。
    assert!(form_scrolls(WidgetFamily::Today, WidgetScrollPolicy::Scroll, 400.0, 200.0, false));
    // 策略关: 不滚。
    assert!(!form_scrolls(WidgetFamily::Today, WidgetScrollPolicy::Fixed, 400.0, 200.0, false));
    // 内容未超出窗高: 不滚。
    assert!(!form_scrolls(WidgetFamily::Today, WidgetScrollPolicy::Scroll, 200.0, 200.0, false));
    // FIXED 窗排得下: 不滚。
    assert!(!form_scrolls(WidgetFamily::Today, WidgetScrollPolicy::Scroll, 400.0, 200.0, true));
    // 小档同族同样允许滚动。
    assert!(form_scrolls(
        WidgetFamily::WeekViewSmall,
        WidgetScrollPolicy::Scroll,
        400.0,
        200.0,
        false
    ));
    assert_eq!(
        form_body_mode(WidgetFamily::Today, WidgetScrollPolicy::Scroll, 400.0, 200.0, false),
        BodyMode::Scrolled
    );
}