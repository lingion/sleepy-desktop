//! 教务登录页液态玻璃长按拖拽手势纯判定契约锁。
//! 基线(b356e2349) JwImportGlassChrome.kt:220-311。

use sleepy_app::render::jw_glass::{
    evaluate_long_press_window, lift_scale_target, LongPressOutcome,
};

#[test]
fn android_released_before_timeout_cancels_long_press() {
    // :270-271 `!change.pressed` 在阈值时间内发生 → 取消。
    let outcome = evaluate_long_press_window(true, false);
    assert_eq!(outcome, LongPressOutcome::CancelledByRelease);
}

#[test]
fn android_slop_exceeded_before_timeout_cancels_long_press() {
    // :272-276 位移越过 touchSlop 在阈值时间内发生 → 取消。
    let outcome = evaluate_long_press_window(false, true);
    assert_eq!(outcome, LongPressOutcome::CancelledBySlop);
}

#[test]
fn android_release_checked_before_slop_when_both_happen() {
    // 安卓判定顺序: 先查 !change.pressed 再查越界距离(:270-271 先于 :272-276),
    // 两者都发生时取释放取消, 非越界取消, 防止日后调换判定顺序。
    let outcome = evaluate_long_press_window(true, true);
    assert_eq!(outcome, LongPressOutcome::CancelledByRelease);
}

#[test]
fn android_neither_release_nor_slop_triggers_long_press() {
    // :278 withTimeoutOrNull 自然超时(两者都未发生) → 触发长按。
    let outcome = evaluate_long_press_window(false, false);
    assert_eq!(outcome, LongPressOutcome::Triggered);
}

#[test]
fn android_lift_scale_target_matches_dragging_state() {
    // :232-236 `targetValue = if (dragging) 1.08f else 1f`。
    assert_eq!(lift_scale_target(true), 1.08);
    assert_eq!(lift_scale_target(false), 1.0);
}
