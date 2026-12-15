//! app-closeout 义务 3: topOverrides/rotationSteps 会话态单点锁。
//! 基线对位(冻结 b356e2349):
//! - ScheduleScreen.kt:134-137 topOverrides remember + setTopOverride(null→删);
//! - :140 rotationSteps 同级持有; :452-455 onRotationStep(step<=0→删);
//! - :565-571 onDefaultTopChanged: 同簇轮换清除 + setTopOverride(双写会话);
//! - CourseTableView.kt:1200 topOverrides[key] ?: defaultTopMap[key];
//! - ConflictCard.kt:485-497 置顶感知基准序 + N>=3 && step>0 闸门 +
//!   applyLayerRotation 完整层序(整周期值等价还原, 评审 #4)。

use sleepy_app::screens::schedule::ScheduleOverrideSession;
use sleepy_core::model::Course;
use std::collections::HashMap;

fn course(id: i64, start_node: i32, step: i32) -> Course {
    Course {
        id,
        day: 1,
        start_node,
        step,
        start_week: 1,
        end_week: 20,
        group_id: format!("g{id}"),
        course_name: format!("课程{id}"),
        ..Course::default()
    }
}

#[test]
fn android_set_top_override_inserts_and_null_removes() {
    // ScheduleScreen.kt:135-137: null → map - key; 非空 → map + (key to id)。
    let mut s = ScheduleOverrideSession::default();
    s.set_top_override("1:1:2", Some(7));
    assert_eq!(Some(7), s.top_overrides.get("1:1:2").copied());
    s.set_top_override("1:1:2", Some(9));
    assert_eq!(Some(9), s.top_overrides.get("1:1:2").copied(), "改选覆盖");
    s.set_top_override("1:1:2", None);
    assert!(s.top_overrides.get("1:1:2").is_none(), "null 即删键");
}

#[test]
fn android_rotation_step_nonpositive_removes() {
    // ScheduleScreen.kt:452-455: step<=0 → 删键; >0 → 写入。
    let mut s = ScheduleOverrideSession::default();
    s.on_rotation_step("1:1:2", 2);
    assert_eq!(Some(2), s.rotation_steps.get("1:1:2").copied());
    s.on_rotation_step("1:1:2", 0);
    assert!(s.rotation_steps.get("1:1:2").is_none(), "step=0 删键");
    s.on_rotation_step("1:1:2", 3);
    s.on_rotation_step("1:1:2", -1);
    assert!(s.rotation_steps.get("1:1:2").is_none(), "step<0 删键");
}

#[test]
fn android_default_top_change_clears_rotation_and_sets_override() {
    // ScheduleScreen.kt:565-571(评审 #4): radio 显式选默认置顶 →
    // 同簇轮换让位(删键) + setTopOverride 同帧换层。
    let mut s = ScheduleOverrideSession::default();
    s.on_rotation_step("1:1:2", 2);
    s.on_rotation_step("2:3:1", 1);
    s.apply_default_top_change("1:1:2", Some(9));
    assert!(s.rotation_steps.get("1:1:2").is_none(), "同簇轮换清除");
    assert_eq!(
        Some(1),
        s.rotation_steps.get("2:3:1").copied(),
        "他簇轮换不动"
    );
    assert_eq!(Some(9), s.top_overrides.get("1:1:2").copied());
    // rep null(已选再点清除)同样清轮换 + 删 override。
    s.on_rotation_step("1:1:2", 1);
    s.apply_default_top_change("1:1:2", None);
    assert!(s.rotation_steps.get("1:1:2").is_none());
    assert!(s.top_overrides.get("1:1:2").is_none());
}

#[test]
fn android_effective_top_override_session_shadows_default() {
    // CourseTableView.kt:1200: topOverrides[key] ?: defaultTopMap[key]。
    let mut s = ScheduleOverrideSession::default();
    let mut defaults = HashMap::new();
    defaults.insert("1:1:2".to_string(), 5i64);
    assert_eq!(
        Some(5),
        s.effective_top_override("1:1:2", &defaults),
        "无会话态回落持久化"
    );
    s.set_top_override("1:1:2", Some(7));
    assert_eq!(
        Some(7),
        s.effective_top_override("1:1:2", &defaults),
        "会话态遮蔽持久化"
    );
    assert_eq!(
        None,
        s.effective_top_override("9:9:9", &defaults),
        "两域皆无 → None"
    );
}

/// 三层簇: 三课同节真重叠, 各占一层(链式分组每层一课)。
fn three_layers() -> Vec<Course> {
    vec![course(1, 1, 2), course(2, 1, 2), course(3, 1, 2)]
}

#[test]
fn android_rotation_layer_order_gates_below_three_layers() {
    // ConflictCard.kt:492: rotationActive = layerCount>=3 && step!=null && step>0。
    let two = vec![course(1, 1, 2), course(2, 1, 2)];
    assert_eq!(
        None,
        ScheduleOverrideSession::rotation_layer_order(&two, None, Some(1)),
        "两层簇恒走原 topOverride 通道"
    );
    let three = three_layers();
    assert_eq!(
        None,
        ScheduleOverrideSession::rotation_layer_order(&three, None, None),
        "step null 不轮换"
    );
    assert_eq!(
        None,
        ScheduleOverrideSession::rotation_layer_order(&three, None, Some(0)),
        "step=0 不轮换"
    );
}

#[test]
fn android_rotation_layer_order_rotates_aware_baseline() {
    // ConflictCard.kt:485-497: 基准序 = overrideAwareLayerOrder(置顶层恒首),
    // 轮换在其上循环左移。
    let three = three_layers();
    let baseline =
        sleepy_app::screens::schedule::conflict::override_aware_layer_order(&three, Some(3));
    assert_eq!(Some(3), baseline.first().copied(), "置顶层在基准首位");
    let rotated = ScheduleOverrideSession::rotation_layer_order(&three, Some(3), Some(1))
        .expect("三层 + step=1 必须产出完整轮换层序");
    let mut expect = baseline.clone();
    expect.rotate_left(1);
    assert_eq!(expect, rotated);
}

#[test]
fn android_rotation_full_cycle_restores_baseline_order() {
    // ConflictCard.kt:496-497(评审 #4): 步数≡0 mod N → 轮换序值等价基准序,
    // 用户置顶自动还原。
    let three = three_layers();
    let baseline =
        sleepy_app::screens::schedule::conflict::override_aware_layer_order(&three, Some(2));
    let rotated = ScheduleOverrideSession::rotation_layer_order(&three, Some(2), Some(3))
        .expect("step>0 产出层序(整周期仍走 override 通道)");
    assert_eq!(baseline, rotated, "整周期值等价还原");
}

#[test]
fn android_reset_clears_both_maps() {
    // ScheduleScreen remember 生命周期: 离开课表页两 map 一并重置;
    // 键域不含 tableId(ConflictLayoutEngine.kt:551-555), 切表不清。
    let mut s = ScheduleOverrideSession::default();
    s.set_top_override("1:1:2", Some(7));
    s.on_rotation_step("1:1:2", 2);
    s.reset();
    assert!(s.top_overrides.is_empty());
    assert!(s.rotation_steps.is_empty());
}
