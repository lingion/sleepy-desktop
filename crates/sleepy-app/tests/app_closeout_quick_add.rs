//! app-closeout 义务 8b: 空格子加课入口(InitialCourseSlot)消费面契约锁。
//! 基线(b356e2349):
//! - QuickAddCourse.kt:37-39 QuickAddRange(day, startNode, endNode), step = end-start+1;
//!   :44-48 QuickAddCourseState.selection/dismiss。
//! - CourseTableView.kt:198 floatAware = onOccurrenceMove != null;
//!   :1133-1141 空格子 B 契约: 非浮动态轻点即选, 浮动态轻点无动作、长按才选;
//!   课程卡上层消费占格轻点(:1135-1136 注释)。
//! - QuickAddCourse.kt:50-63 dismissQuickAddOnOutsidePress: 选区存在时外部按下
//!   = dismiss + 消费(同一下不得再起选区/开课)。
//! - CourseTableView.kt:1374-1377 onConfirm = dismiss + onQuickAdd(day, startNode, step);
//!   ScheduleScreen.kt:429 onQuickAdd → onAddAt(currentTable.id, page+1, day, node, step);
//!   SleepyNavHost.kt:299 initialSlot = if (key.week > 0) InitialCourseSlot(...)。
//! - ScheduleScreen.kt:168 remember(selectedTableId, selectedWeek) 重建选区态。
//! - FloatOccurrence.kt:367-457 长按等待段: 越 slop 滚动劫走全程静默,
//!   超时(400ms)才触发; 桌面缝与浮卡手势宿主同常量同判型。
//!   桌面缝: 选区态/触发判定/长按判型纯函数落 screens/schedule/mod.rs
//!   (义务 3 会话态同落点先例), 宿主消费(胶囊绘制/open_course_edit)锁在
//!   main.rs 头帧测试。

use sleepy_app::screens::schedule::{
    quick_add_tap_action, sync_quick_add_session, QuickAddPressTracker, QuickAddRange,
    QuickAddState, QuickAddTapAction,
};

#[test]
fn android_quick_add_range_step_is_end_minus_start_plus_one() {
    // QuickAddCourse.kt:38: val step get() = endNode - startNode + 1。
    assert_eq!(
        1,
        QuickAddRange {
            day: 2,
            start_node: 3,
            end_node: 3
        }
        .step()
    );
    assert_eq!(
        3,
        QuickAddRange {
            day: 2,
            start_node: 3,
            end_node: 5
        }
        .step()
    );
}

#[test]
fn android_quick_add_tap_selects_only_when_not_float_aware() {
    // CourseTableView.kt:1137-1140 B 契约: onClick 只在 !floatAware 起选区;
    // floatAware 时轻点 = 无动作(防误触), 长按通道才起。
    assert_eq!(
        QuickAddTapAction::Select,
        quick_add_tap_action(false, false),
        "非浮动态轻点空格 = 起选区",
    );
    assert_eq!(
        QuickAddTapAction::None,
        quick_add_tap_action(true, false),
        "浮动态轻点空格 = 无动作",
    );
}

#[test]
fn android_quick_add_tap_on_course_card_is_consumed_by_card_layer() {
    // CourseTableView.kt:1135-1136 注释: 课程卡上层消费占格轻点,
    // 空格子层收不到 → 无动作(两态同)。
    assert_eq!(QuickAddTapAction::None, quick_add_tap_action(false, true));
    assert_eq!(QuickAddTapAction::None, quick_add_tap_action(true, true));
}

#[test]
fn android_quick_add_confirm_yields_slot_inputs_and_dismisses() {
    // CourseTableView.kt:1374-1377: onConfirm = dismiss + onQuickAdd(day,
    // startNode, step); ScheduleScreen.kt:429 补 tableId/page+1。
    let mut state = QuickAddState::default();
    state.select(QuickAddRange {
        day: 4,
        start_node: 5,
        end_node: 7,
    });
    assert_eq!(
        Some((4, 5, 3)),
        state.confirm(),
        "确认回传 (day, startNode, step)"
    );
    assert_eq!(None, state.selection, "确认即 dismiss(:1375)");
    assert_eq!(None, state.confirm(), "无选区确认 = 无动作");
}

#[test]
fn android_quick_add_outside_press_dismisses_and_consumes() {
    // QuickAddCourse.kt:56-60: selection != null 且按下不在胶囊内 →
    // dismiss + down.consume()(同一下不得再起选区)。胶囊内按下不消费。
    let mut state = QuickAddState::default();
    state.select(QuickAddRange {
        day: 1,
        start_node: 2,
        end_node: 2,
    });
    assert!(state.outside_press(false), "外部按下消费");
    assert_eq!(None, state.selection, "外部按下 dismiss");
    state.select(QuickAddRange {
        day: 1,
        start_node: 2,
        end_node: 2,
    });
    assert!(!state.outside_press(true), "胶囊内按下不消费");
    assert!(state.selection.is_some(), "胶囊内按下选区存活");
    state.dismiss();
    assert!(!state.outside_press(false), "无选区外部按下不消费");
}

#[test]
fn android_quick_add_session_key_change_rebuilds_state() {
    // ScheduleScreen.kt:168 remember(selectedTableId, selectedWeek):
    // 键变 → 重建(选区丢弃); 同键存活。
    let mut state = QuickAddState::default();
    let mut key: Option<(Option<i64>, i32)> = None;
    sync_quick_add_session(&mut state, &mut key, Some(1), 3);
    state.select(QuickAddRange {
        day: 1,
        start_node: 1,
        end_node: 1,
    });
    sync_quick_add_session(&mut state, &mut key, Some(1), 3);
    assert!(state.selection.is_some(), "同键选区存活");
    sync_quick_add_session(&mut state, &mut key, Some(1), 4);
    assert_eq!(None, state.selection, "切周 remember 键变 → 选区重建");
    state.select(QuickAddRange {
        day: 1,
        start_node: 1,
        end_node: 1,
    });
    sync_quick_add_session(&mut state, &mut key, Some(2), 4);
    assert_eq!(None, state.selection, "切表 remember 键变 → 选区重建");
}

#[test]
fn android_quick_add_long_press_waits_timeout_and_slop_steals() {
    // FloatOccurrence.kt:367-457 判型常量对位(float_gestures.rs 同源):
    // 按下起等待; 越 slop(8dp) = 滚动劫走全程静默; 400ms 超时 = 起选区;
    // 早松 = 无动作(floatAware B 契约)。
    let cell = (2, 3);
    let mut tracker = QuickAddPressTracker::default();
    // 早松: 无选区。
    assert_eq!(None, tracker.on_sample((10.0, 10.0), 0.0, true, Some(cell)));
    assert_eq!(None, tracker.on_sample((10.0, 10.0), 100.0, false, None));
    // 越 slop: 劫走后超时也不触发。
    assert_eq!(
        None,
        tracker.on_sample((10.0, 10.0), 200.0, true, Some(cell))
    );
    assert_eq!(None, tracker.on_sample((30.0, 10.0), 300.0, true, None));
    assert_eq!(None, tracker.on_sample((30.0, 10.0), 900.0, true, None));
    assert_eq!(None, tracker.on_sample((30.0, 10.0), 950.0, false, None));
    // 静止按满 400ms: 起选区(单节 step=1)。
    assert_eq!(
        None,
        tracker.on_sample((10.0, 10.0), 1000.0, true, Some(cell))
    );
    assert_eq!(None, tracker.on_sample((10.0, 10.0), 1399.0, true, None));
    assert_eq!(
        Some(QuickAddRange {
            day: 2,
            start_node: 3,
            end_node: 3
        }),
        tracker.on_sample((10.0, 10.0), 1400.0, true, None),
        "长按超时起选区",
    );
    // 空格未命中(占位行/卡上层): 按下不起等待。
    assert_eq!(None, tracker.on_sample((10.0, 10.0), 2000.0, false, None));
    assert_eq!(None, tracker.on_sample((10.0, 10.0), 2100.0, true, None));
    assert_eq!(None, tracker.on_sample((10.0, 10.0), 2600.0, true, None));
}
