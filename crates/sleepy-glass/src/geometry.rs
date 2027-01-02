// FLClash 衍生玻璃控件几何契约(A 级直译,GPL-3.0)。
// 真源: Sleepy Android v1.1.0(基线 b356e2349),行号注释一律指基线 blob。
// 许可: FLClash = GPL-3.0; 本仓库同许可(参照树 agsl 头注 1-4 行的写法)。

//! 控件 dp 几何契约常量。长度单位 dp(文字字号 sp),与安卓源逐值。
//! Dock 排版常数在 physics::dock(FlClashDockPhysics 同一对象),此处再导出,
//! 保证单一真源。

/// 拖拽置灰: 被拖起课程的原占位卡在拖拽期间的纯不透明度。
/// 基线 Theme.kt:400(M3 SelectedDisabledContainerOpacity 档)。
/// 注意与 slider::DISABLED_ALPHA 数值相同但来源不同,禁止合并。
pub const DRAG_DIM: f32 = 0.38;

/// Dock 几何与背板(LiquidGlassPhysics.kt:374-408 + LiquidGlassNavigationBar.kt)。
pub mod dock {
    // FlClashDockPhysics 的排版子集,单一真源在 physics::dock。
    pub use crate::physics::dock::{
        BAR_HEIGHT, BAR_PADDING, EDGE_MARGIN, FLING_PROJECTION_SEC, FULL_WIDTH_COUNT, HIT_SLOP,
        ICON_SIZE, LABEL_GAP, LABEL_INSET, LABEL_LEADING, LABEL_SIZE, LENS_GROWTH, LENS_MAGNIFY,
        LIFT_RELEASE, LIFT_SNAP, MAX_ITEM_EXTENT, MAX_PRESS_GROWTH, MIN_LABEL_SIZE, MIN_LENS_WIDTH,
        OVERDRAG, PRESS_GROWTH, PULL_LIMIT, PULL_STRETCH, SHADOW_ROOM,
    };

    // 背板胶囊: radius=h/2,surfaceContainer 半透明底 + 1dp 边框 + 12dp 阴影。
    // LiquidGlassNavigationBar.kt:554-570
    pub const BACKING_SHADOW_DP: f32 = 12.0; // :555(乘 shadowStrength)
    pub const BACKING_SHADOW_AMBIENT_ALPHA_DARK: f32 = 0.25; // :558
    pub const BACKING_SHADOW_AMBIENT_ALPHA_LIGHT: f32 = 0.16; // :558
    pub const BACKING_SHADOW_SPOT_ALPHA_DARK: f32 = 0.35; // :559
    pub const BACKING_SHADOW_SPOT_ALPHA_LIGHT: f32 = 0.22; // :559
    pub const BACKING_ALPHA_DARK: f32 = 0.72; // :562
    pub const BACKING_ALPHA_LIGHT: f32 = 0.88; // :562
    pub const BACKING_BORDER_DP: f32 = 1.0; // :566
    pub const BACKING_BORDER_ALPHA_DARK: f32 = 0.12; // :567 白 alpha 0.12
    pub const BACKING_BORDER_COLOR_LIGHT: u32 = 0x1F000000; // :567

    // 浮起镜片描边: 1.1dp 主描边 + 0.67dp 发丝微暗边(alpha 随 lift)。
    // LiquidGlassNavigationBar.kt:842-851
    pub const LENS_STROKE_DP: f32 = 1.1; // :842
    pub const LENS_HAIRLINE_DP: f32 = 0.67; // :851
    pub const LENS_HAIRLINE_ALPHA_DARK: f32 = 0.15; // :845(乘 lift)
    pub const LENS_HAIRLINE_ALPHA_LIGHT: f32 = 0.08; // :845(乘 lift)
}

/// Toggle(GlassSwitch.kt)。
pub mod toggle {
    pub const TARGET_WIDTH: f32 = 68.0; // :163 热区 68x48
    pub const TARGET_HEIGHT: f32 = 48.0; // :163(Material 无障碍契约 >=48dp)
    pub const TRACK_WIDTH: f32 = 63.0; // :165 轨道 63x28 胶囊居中
    pub const TRACK_HEIGHT: f32 = 28.0; // :165
    pub const THUMB_WIDTH_REST: f32 = 37.0; // :150
    pub const THUMB_WIDTH_GROWTH: f32 = 21.0; // :150
    pub const THUMB_HEIGHT_REST: f32 = 24.0; // :151
    pub const THUMB_HEIGHT_GROWTH: f32 = 43.0 / 3.0; // :151
    pub const THUMB_HEIGHT_MIN_GROWTH: f32 = 13.0; // :152 下限 24+13*lift
    pub const TRAVEL_DP: f32 = 22.0; // :69-71 实测 22dp 行程
    pub const FOCUS_BORDER_DP: f32 = 2.0; // :167
    pub const STRETCH_FACTOR: f32 = 0.25; // :149 stretch = motion.stretch * .25

    /// thumb 尺寸(GlassSwitch.kt:150-152 + GlassControlMotion.kt:423-426):
    /// width = glassLensWidth(37 + 21*geometryLift, stretch)
    ///       = (37 + 21*lift) * (1 + stretch)
    /// height = glassLensHeight(24 + (43/3)*lift, stretch, min = 24 + 13*lift)
    ///        = max(min, (24 + (43/3)*lift) * (1 - stretch*JELLY_ASPECT))
    /// geometryLift 已由调用方钳到 [-.14, 1.14](GlassControlMotion.kt:93)。
    pub fn thumb_size(geometry_lift: f32, stretch: f32) -> (f32, f32) {
        let width = (THUMB_WIDTH_REST + THUMB_WIDTH_GROWTH * geometry_lift) * (1.0 + stretch);
        let base_height = THUMB_HEIGHT_REST + THUMB_HEIGHT_GROWTH * geometry_lift;
        let minimum = THUMB_HEIGHT_REST + THUMB_HEIGHT_MIN_GROWTH * geometry_lift;
        let height =
            minimum.max(base_height * (1.0 - stretch * crate::physics::dock::JELLY_ASPECT));
        (width, height)
    }
}

/// Slider(SliderVisuals.kt + 基线 GlassSlider.kt)。
pub mod slider {
    // GlassSliderThumbMetrics(SliderVisuals.kt:38-49)
    pub const THUMB_WIDTH: f32 = 37.0; // :39 SINGLE_WIDTH
    pub const THUMB_HEIGHT: f32 = 24.0; // :40 SINGLE_HEIGHT
    pub const RANGE_SCALE: f32 = 0.75; // :41
    pub const TRACK_HEIGHT: f32 = 8.0; // :42
    pub const TICK_DIAMETER: f32 = 2.0; // :43
    pub const TICK_OFFSET: f32 = 14.0; // :44
    pub const TOUCH_HEIGHT: f32 = 48.0; // :45
    pub const LIFT_SCALE: f32 = 1.55; // :46

    /// 共享 thumb 轮廓,range 把手仅整体缩小(:48-49)。
    pub fn thumb_width(range: bool) -> f32 {
        THUMB_WIDTH * if range { RANGE_SCALE } else { 1.0 }
    }
    pub fn thumb_height(range: bool) -> f32 {
        THUMB_HEIGHT * if range { RANGE_SCALE } else { 1.0 }
    }

    // 基线 GlassSlider.kt(b356e2349 blob)
    pub const DRAG_SLOP_DP: f32 = 10.0; // :69 START_SLOP_DP
    pub const GHOST_TRACK_HEIGHT: f32 = 16.0; // :179 range 幽灵轨
    pub const GHOST_TRACK_ALPHA: f32 = 0.25; // :181
    pub const GHOST_HANDLE_WIDTH: f32 = 4.0; // :184
    pub const GHOST_HANDLE_HEIGHT: f32 = 44.0; // :185
    pub const GHOST_HANDLE_ALPHA: f32 = 0.40; // :187
    pub const DISABLED_ALPHA: f32 = 0.38; // :272 禁用整条 alpha
}

/// 按钮(GlassButtons.kt)。
pub mod buttons {
    // GlassControlLayout(:61-66)
    pub const TOUCH_TARGET: f32 = 48.0; // :62
    pub const ICON_DISC: f32 = 36.0; // :63
    pub const ICON_CLEARANCE: f32 = 6.0; // :64
    pub const CONTROL_GAP: f32 = 8.0; // :65
    pub const DENSE_CLEARANCE: f32 = 4.0; // :66

    // StandaloneGlassButtonDefaults(:75-83)
    pub const MIN_BODY_HEIGHT: f32 = 33.5; // :75(iOS 26.5 AX 静止实测)
    pub const CONTENT_PADDING_HORIZONTAL: f32 = 12.0; // :79
    pub const CONTENT_PADDING_VERTICAL: f32 = 6.0; // :79
    pub const TEXT_SIZE_SP: f32 = 16.0; // :83(.system(size:16),不继承 Material 行高)
                                        // 默认体 CircleShape(:102),无 dp 数值。
}

/// 弹窗/菜单载体(GlassOverlays.kt + GlassPopupMenu.kt)。
pub mod overlays {
    pub const ALERT_CORNER_RADIUS: f32 = 34.0; // GlassOverlays.kt:139
    pub const MENU_CORNER_RADIUS: f32 = 32.0; // :233
    pub const DATE_CORNER_RADIUS: f32 = 34.0; // :304

    // 整板按压弹簧(:146-149, date 同 :308-310)
    pub const PRESS_SCALE: f32 = 1.0125; // :146,308
    pub const PRESS_SPRING_DAMPING_RATIO: f32 = 0.565; // :147,309
    pub const PRESS_SPRING_STIFFNESS: f64 = 256.0; // :147,309
    pub const PRESS_SPRING_VISIBILITY_THRESHOLD: f64 = 0.00001; // :147,309

    /// Compose spring(dampingRatio, stiffness) 等价 SpringDescription,mass=1。
    pub fn press_spring() -> crate::physics::SpringDescription {
        crate::physics::SpringDescription::with_damping_ratio(
            1.0,
            PRESS_SPRING_STIFFNESS,
            PRESS_SPRING_DAMPING_RATIO as f64,
        )
        .expect("constant spring")
    }

    // GlassPopupMenu.kt:121-171
    pub const MENU_MIN_WIDTH: f32 = 112.0; // :153
    pub const MENU_MAX_WIDTH: f32 = 280.0; // :153
    pub const MENU_WINDOW_MARGIN: f32 = 16.0; // :121-122
    pub const MENU_VERTICAL_PADDING: f32 = 10.0; // :171
}

/// 设置分组卡与间距阶(基线 SettingsCards.kt / SettingsLayout.kt / Theme.kt)。
pub mod settings {
    pub const CARD_CORNER_RADIUS: f32 = 26.0; // SettingsCards.kt:123,241(玻璃档 FlClashGlassShape(26))
    pub const MIN_ROW_HEIGHT: f32 = 52.0; // SettingsLayout.kt:72
    pub const MIN_ROW_HEIGHT_WITH_DESCRIPTION: f32 = 68.0; // SettingsLayout.kt:469

    // SleepyTheme.Spacing(Theme.kt:408-415)
    pub const SPACING_XXS: f32 = 4.0;
    pub const SPACING_XS: f32 = 8.0;
    pub const SPACING_SM: f32 = 12.0;
    pub const SPACING_MD: f32 = 16.0;
    pub const SPACING_LG: f32 = 24.0;
    pub const SPACING_XL: f32 = 32.0;
}

/// FlClashGlassShape 的半径钳制(FlClashGlassShape.kt:14):
/// radius = (radiusDp * density).coerceIn(0, size.minDimension / 2),返回 px。
pub fn carrier_radius_px(radius_dp: f32, density: f32, width_px: f32, height_px: f32) -> f32 {
    (radius_dp * density).clamp(0.0, width_px.min(height_px) / 2.0)
}
