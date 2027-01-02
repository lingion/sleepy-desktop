//! 教务登录页液态玻璃控件标识/拖拽钳制契约锁。
//! 基线(b356e2349) JwImportGlassChrome.kt:106-212。

use sleepy_app::render::jw_glass::{
    clamp_jw_glass_drag_offset, GlassOffset, GlassSize, JwGlassControlId, JwGlassDragHostState,
    CAPTURE_BAR_CONTROL_IDS, SECOND_ROW_CONTROL_IDS, TOOLBAR_CONTROL_IDS, TOP_ROW_CONTROL_IDS,
};

#[test]
fn android_control_id_groups_match_kotlin_lists() {
    // :119-126 TOP_ROW_CONTROL_IDS 六值。
    assert_eq!(TOP_ROW_CONTROL_IDS.len(), 6);
    assert_eq!(TOP_ROW_CONTROL_IDS[0], JwGlassControlId::Back);
    assert_eq!(TOP_ROW_CONTROL_IDS[5], JwGlassControlId::Refresh);
    // :129 SECOND_ROW_CONTROL_IDS 两值。
    assert_eq!(
        SECOND_ROW_CONTROL_IDS,
        [
            JwGlassControlId::SchoolName,
            JwGlassControlId::ToggleCollapse
        ]
    );
    // :130 TOOLBAR_CONTROL_IDS = TOP + SECOND, 顺序与长度均对位。
    assert_eq!(TOOLBAR_CONTROL_IDS.len(), 8);
    assert_eq!(&TOOLBAR_CONTROL_IDS[..6], &TOP_ROW_CONTROL_IDS[..]);
    assert_eq!(&TOOLBAR_CONTROL_IDS[6..], &SECOND_ROW_CONTROL_IDS[..]);
    // :131 CAPTURE_BAR_CONTROL_IDS 两值。
    assert_eq!(
        CAPTURE_BAR_CONTROL_IDS,
        [JwGlassControlId::HintCard, JwGlassControlId::Capture]
    );
}

#[test]
fn android_clamp_returns_unchanged_when_container_is_zero_sized() {
    // :147-149 容器零尺寸时原样返回 offset, 不钳制。
    let offset = GlassOffset::new(123.0, -456.0);
    let result = clamp_jw_glass_drag_offset(
        offset,
        GlassOffset::new(10.0, 10.0),
        GlassSize::new(40, 40),
        GlassSize::new(0, 0),
        0.0,
        0.0,
        0.0,
        0.0,
    );
    assert_eq!(result, offset);
}

#[test]
fn android_clamp_returns_unchanged_when_control_is_zero_sized() {
    // :147-149 控件零尺寸时同样原样返回。
    let offset = GlassOffset::new(5.0, 5.0);
    let result = clamp_jw_glass_drag_offset(
        offset,
        GlassOffset::ZERO,
        GlassSize::new(0, 40),
        GlassSize::new(800, 600),
        0.0,
        0.0,
        0.0,
        0.0,
    );
    assert_eq!(result, offset);
}

#[test]
fn android_clamp_normal_range_clamps_both_axes() {
    // 正常区间内的双向钳制: 容器 800x600, 控件 100x50, 安全区全 0,
    // baseTopLeft=(0,0) → minX=0, maxX=700, minY=0, maxY=550。
    let result = clamp_jw_glass_drag_offset(
        GlassOffset::new(-50.0, 900.0),
        GlassOffset::ZERO,
        GlassSize::new(100, 50),
        GlassSize::new(800, 600),
        0.0,
        0.0,
        0.0,
        0.0,
    );
    assert_eq!(result, GlassOffset::new(0.0, 550.0));
}

#[test]
fn android_clamp_oversize_container_takes_lower_bound_via_coerce_at_least() {
    // :154-159 容器小于"控件+安全区"时上限 coerceAtLeast(下限), 退化为单点钳制。
    // 容器宽 50, 控件宽 100, safeStart=10, safeEnd=10, baseTopLeft.x=0:
    // minX = 10 - 0 = 10; 原始 maxX = 50 - 10 - 100 - 0 = -60, coerceAtLeast(10) = 10。
    let result = clamp_jw_glass_drag_offset(
        GlassOffset::new(999.0, 0.0),
        GlassOffset::ZERO,
        GlassSize::new(100, 20),
        GlassSize::new(50, 20),
        0.0,
        0.0,
        10.0,
        10.0,
    );
    assert_eq!(result.x, 10.0);
}

#[test]
fn android_drag_host_bring_to_front_takes_then_increments() {
    // :184-187 先取后加一: 连续两次 bringToFront 得到 1f, 2f(nextZ 初值 1f)。
    let mut host = JwGlassDragHostState::new();
    host.bring_to_front(JwGlassControlId::Back);
    assert_eq!(host.z_order_of(JwGlassControlId::Back), 1.0);
    host.bring_to_front(JwGlassControlId::Address);
    assert_eq!(host.z_order_of(JwGlassControlId::Address), 2.0);
    // 再次置顶 Back, 取第三个值。
    host.bring_to_front(JwGlassControlId::Back);
    assert_eq!(host.z_order_of(JwGlassControlId::Back), 3.0);
}

#[test]
fn android_drag_host_max_z_order_of_empty_set_is_zero() {
    // :182 maxZOrderOf 空集合 maxOfOrNull 返回 null, ?:0f。
    let host = JwGlassDragHostState::new();
    assert_eq!(host.max_z_order_of(&[]), 0.0);
    // 未置顶过的控件集合同样全 0。
    assert_eq!(
        host.max_z_order_of(&[JwGlassControlId::Back, JwGlassControlId::Address]),
        0.0
    );
}

#[test]
fn android_drag_host_max_z_order_of_picks_the_largest_member() {
    let mut host = JwGlassDragHostState::new();
    host.bring_to_front(JwGlassControlId::Back);
    host.bring_to_front(JwGlassControlId::Address);
    assert_eq!(
        host.max_z_order_of(&[JwGlassControlId::Back, JwGlassControlId::Address]),
        2.0
    );
}

#[test]
fn android_drag_host_offset_and_dragging_default_and_roundtrip() {
    let mut host = JwGlassDragHostState::new();
    // 默认 offsetOf 为 Offset.Zero, isDragging 默认 false。
    assert_eq!(host.offset_of(JwGlassControlId::Capture), GlassOffset::ZERO);
    assert!(!host.is_dragging(JwGlassControlId::Capture));
    host.set_offset(JwGlassControlId::Capture, GlassOffset::new(3.0, 4.0));
    host.set_dragging(JwGlassControlId::Capture, true);
    assert_eq!(
        host.offset_of(JwGlassControlId::Capture),
        GlassOffset::new(3.0, 4.0)
    );
    assert!(host.is_dragging(JwGlassControlId::Capture));
}

#[test]
fn android_drag_host_clamp_offset_delegates_to_pure_function() {
    // clampOffset 转调同一纯函数, 行为与自身字段一致。
    let mut host = JwGlassDragHostState::new();
    host.container_size = GlassSize::new(800, 600);
    host.safe_top = 20.0;
    host.safe_bottom = 20.0;
    host.safe_start = 10.0;
    host.safe_end = 10.0;
    let direct = clamp_jw_glass_drag_offset(
        GlassOffset::new(-999.0, 999.0),
        GlassOffset::ZERO,
        GlassSize::new(100, 50),
        host.container_size,
        host.safe_top,
        host.safe_bottom,
        host.safe_start,
        host.safe_end,
    );
    let via_host = host.clamp_offset(
        GlassOffset::new(-999.0, 999.0),
        GlassOffset::ZERO,
        GlassSize::new(100, 50),
    );
    assert_eq!(direct, via_host);
}
