//! 教务登录页液态玻璃工具条折叠/展开弹簧编排与级联位移纯决策层 — 冻结
//! 基线 b356e2349: JwImportGlassChrome.kt:402-564(批三)。
//!
//! 本文件只做纯数据与纯函数决策层,不含任何 egui 绘制、不接鼠标事件、
//! 不做状态机帧推进(弹簧消费留给后续批次的 `SpringState` 接入层)。

/// JwImportGlassChrome.kt:416-417 `spring(dampingRatio = 0.68f, stiffness = 380f)`
/// 的阻尼比。与批四 `SpringDescription::with_damping_ratio` 配对使用。
pub const TOOLBAR_SPRING_DAMPING_RATIO: f32 = 0.68;

/// JwImportGlassChrome.kt:416-417 同一弹簧的刚度。
pub const TOOLBAR_SPRING_STIFFNESS: f32 = 380.0;

/// JwImportGlassChrome.kt:421 `rowHeight = 48.dp`。
pub const ROW_HEIGHT_DP: f32 = 48.0;

/// JwImportGlassChrome.kt:422 `rowGap = 8.dp`。
pub const ROW_GAP_DP: f32 = 8.0;

/// JwImportGlassChrome.kt:423 `itemGap = 8.dp`。
pub const ITEM_GAP_DP: f32 = 8.0;

/// JwImportGlassChrome.kt:425 `cascadeStepPx` 基数,此处以 dp 为单位保留
/// (桌面像素换算由调用方按自身 dp->px 比例处理,本层不涉及密度转换,
/// 对应安卓 `with(density) { 12.dp.toPx() }` 的 dp 字面值部分)。
pub const CASCADE_STEP_DP: f32 = 12.0;

/// JwImportGlassChrome.kt:480/492/505/518/523-530 五档级联倍数,逐一对位:
/// Address=4, EditUrl=3, Adapter=2, ToggleUa=1, Refresh=0(无平移)。
pub const CASCADE_MULTIPLIER_ADDRESS: f32 = 4.0;
pub const CASCADE_MULTIPLIER_EDIT_URL: f32 = 3.0;
pub const CASCADE_MULTIPLIER_ADAPTER: f32 = 2.0;
pub const CASCADE_MULTIPLIER_TOGGLE_UA: f32 = 1.0;
pub const CASCADE_MULTIPLIER_REFRESH: f32 = 0.0;

/// JwImportGlassChrome.kt:426 `clampedProgress = expandProgress.coerceIn(0f, 1f)`。
pub fn clamped_progress(expand_progress: f32) -> f32 {
    expand_progress.clamp(0.0, 1.0)
}

/// JwImportGlassChrome.kt:427
/// `totalHeight = rowHeight + (rowHeight + rowGap) * expandProgress.coerceAtLeast(0f)`。
///
/// 注意乘的是只钳下限、未钳上限的 `expandProgress`(弹簧超调时可能短暂大于 1,
/// 此处如实保留该行为,不额外钳制上限,对位安卓原文顶部注释"可能短暂小于
/// rowHeight"场景是指下限为 0 时的退化,而非本函数引入新夹取)。
pub fn total_height(expand_progress: f32) -> f32 {
    ROW_HEIGHT_DP + (ROW_HEIGHT_DP + ROW_GAP_DP) * expand_progress.max(0.0)
}

/// JwImportGlassChrome.kt:424 `rowPitchPx = (rowHeight + rowGap).toPx()`(dp 字面值)。
pub fn row_pitch_dp() -> f32 {
    ROW_HEIGHT_DP + ROW_GAP_DP
}

/// JwImportGlassChrome.kt:449 动作簇挂载门槛: `expandProgress > 0.01f`。
pub fn action_cluster_mounted(expand_progress: f32) -> bool {
    expand_progress > 0.01
}

/// JwImportGlassChrome.kt:450 `clusterAlpha = (expandProgress * 1.5f).coerceIn(0f, 1f)`。
pub fn cluster_alpha(expand_progress: f32) -> f32 {
    (expand_progress * 1.5).clamp(0.0, 1.0)
}

/// JwImportGlassChrome.kt:451
/// `clusterScaleX = (0.22f + 0.78f * expandProgress).coerceAtLeast(0.01f)`。
pub fn cluster_scale_x(expand_progress: f32) -> f32 {
    (0.22 + 0.78 * expand_progress).max(0.01)
}

/// JwImportGlassChrome.kt:452
/// `clusterScaleY = (0.72f + 0.28f * expandProgress).coerceAtLeast(0.01f)`。
pub fn cluster_scale_y(expand_progress: f32) -> f32 {
    (0.72 + 0.28 * expand_progress).max(0.01)
}

/// JwImportGlassChrome.kt:480/492/505/518 `translationX = (1f - expandProgress) * cascadeStepPx * N`。
///
/// `cascade_step_px` 由调用方按自身 dp->px 比例换算后传入(本层不做密度转换),
/// `multiplier` 取上方五个 `CASCADE_MULTIPLIER_*` 常量之一。
pub fn cascade_translation_x(expand_progress: f32, cascade_step_px: f32, multiplier: f32) -> f32 {
    (1.0 - expand_progress) * cascade_step_px * multiplier
}

/// JwImportGlassChrome.kt:409 `effectiveCollapsed = collapsed && !editingUrl`。
pub fn effective_collapsed(collapsed: bool, editing_url: bool) -> bool {
    collapsed && !editing_url
}

/// JwImportGlassChrome.kt:558 `onClick = { collapsed = !effectiveCollapsed }`。
///
/// 切换的是 `effectiveCollapsed` 取反后的新值赋给 `collapsed`,而非对
/// `collapsed` 自身取反——编辑态下 `effectiveCollapsed` 恒为 `false`,
/// 此时点击会把 `collapsed` 设为 `true`,而非保持/取反 `collapsed` 原值。
/// 返回新的 `collapsed` 值,调用方据此覆写状态。
pub fn toggle_collapsed(collapsed: bool, editing_url: bool) -> bool {
    !effective_collapsed(collapsed, editing_url)
}

/// JwImportGlassChrome.kt:560 `iconRotation = 180f * clampedProgress`。
pub fn toggle_icon_rotation_degrees(expand_progress: f32) -> f32 {
    180.0 * clamped_progress(expand_progress)
}

/// JwImportGlassChrome.kt:549
/// `padding(start = (rowHeight + itemGap) * (1f - clampedProgress))`。
pub fn school_name_start_padding_dp(expand_progress: f32) -> f32 {
    (ROW_HEIGHT_DP + ITEM_GAP_DP) * (1.0 - clamped_progress(expand_progress))
}
