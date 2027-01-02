//! 分段切换器(SegmentedSwitcher, 修复批 B02 / 总表 M-131、M-113 的组件部分)。
//!
//! 对照安卓 `ui/component/SegmentedSwitcher.kt`(基线 b356e2349)逐项移植:
//! 尺寸(`:262-264`)、圆角(`:219-220`)、插入几何(`:259-260`)、选中态取色
//! (`SelectionColors.kt:15-19`)、经典/玻璃两态分叉(`:219-270`)、指示器
//! 双层弹簧(经典 `SleepyThumbSpring`, `SleepyMotion.kt:24-27`;玻璃
//! `GlassControlMotionSpec.NativeSegmented`, `GlassControlMotion.kt:45-51`)、
//! 逐字符覆盖率插值上色(`segmentLabelColor`, `:534-569`)与徽标胶囊(`:452-466`)。
//!
//! 本批不接入任何页面;golden 组件场景(`tests/golden/scenes.json` 的
//! `component_segmented` 组)与 `tests/golden/targets.rs` 共用本模块的
//! `show_segmented_at` 真绘制面, 场景与单测都不复制一份绘制代码。
//!
//! 有意保留的差异(均有明确理由):
//! - 玻璃透镜的真实折射(`drawBackdrop` + `liquidGlass` 效果链、悬停抬升
//!   `lift`/`stretch` 形变)属于玻璃材质批次(`B07`)的采样与着色管线;本批
//!   按静止态 `lift = 0` 绘制(安卓静止态也是纯色块轨道, 无透镜叠加),只
//!   对齐尺寸、圆角、插入几何与颜色。指示器位移弹簧仍按玻璃规格移植。
//! - 圆角取整: epaint `CornerRadius` 只能取整数像素。经典态 14/12 与安卓同值;
//!   玻璃态 `RoundedCornerShape(50)` 按各形状自身尺寸的一半折成整数, 轨道 32
//!   高得 16, 滑块扣垂直内缩 4 后高 28 得 14, 均为精确胶囊。
//! - 字体只有 Regular/Medium/Bold 三档(桌面字体层 `theme/fonts.rs`),
//!   安卓选中态 `FontWeight.SemiBold` 在桌面取 Medium 档并另用 Medium 档与
//!   未选中态区分(与既有切换栏 `pages.rs::show_view_switcher` 同口径)。

use egui::epaint::CornerRadius;
use egui::{Color32, Id, Pos2, Rect, Response, Sense, Ui, Vec2};

use sleepy_glass::physics::{SpringDescription, SpringState};

use crate::render::strings::resolve_string;
use crate::theme::fonts::medium_family;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};

/// 一个分段选项:值 + 展示文案 + 可选徽标(如「实验」胶囊标签)。
/// 对位安卓 `SegmentOption<T>`(`SegmentedSwitcher.kt:109-113`)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentOption<T> {
    pub value: T,
    /// 支持资源键或已解析文案；每帧绘制时解析，模型不缓存当前语言。
    pub label: String,
    pub badge: Option<String>,
}

impl<T> SegmentOption<T> {
    pub fn new(value: T, label: impl Into<String>) -> Self {
        Self {
            value,
            label: label.into(),
            badge: None,
        }
    }

    pub fn with_badge(value: T, label: impl Into<String>, badge: impl Into<String>) -> Self {
        Self {
            value,
            label: label.into(),
            badge: Some(badge.into()),
        }
    }
}

// ==================== 尺寸/圆角/插入常量(SegmentedSwitcher.kt:219-270) ====================

/// 经典轨道高度 `Box.height(44.dp)`(`:264` 非玻璃分支)。
pub const CLASSIC_HEIGHT_DP: f32 = 44.0;
/// 经典轨道圆角 `RoundedCornerShape(14.dp)`(`:219`)。
pub const CLASSIC_TRACK_RADIUS_DP: f32 = 14.0;
/// 经典滑块圆角 `RoundedCornerShape(12.dp)`(`:220`)。
pub const CLASSIC_THUMB_RADIUS_DP: f32 = 12.0;
/// 经典水平内缩 `horizontalInset = if (glassActive) 0.dp else 4.dp`(`:259`)。
pub const CLASSIC_HORIZONTAL_INSET_DP: f32 = 4.0;
/// 经典垂直内缩 `verticalInset = if (glassActive) 2.dp else 4.dp`(`:221`)。
pub const CLASSIC_VERTICAL_INSET_DP: f32 = 4.0;
/// 玻璃态占位高缺省 `occupiedHeight ?: 48.dp`(`:264`)。
pub const GLASS_MIN_OCCUPIED_HEIGHT_DP: f32 = 48.0;
/// 玻璃态视觉高下限 `maxOf(32.dp, ...)`(`:255`)。
pub const GLASS_MIN_VISUAL_HEIGHT_DP: f32 = 32.0;
/// 玻璃态垂直内缩 `verticalInset = 2.dp`(`:221`)。
pub const GLASS_VERTICAL_INSET_DP: f32 = 2.0;
/// 玻璃态滑块额外内缩 `lensInset = if (glassActive) 2.dp else 0.dp`(`:260`)。
pub const GLASS_LENS_INSET_DP: f32 = 2.0;
/// 徽标胶囊圆角 `RoundedCornerShape(4.dp)`(`:459`)。
pub const BADGE_CORNER_RADIUS_DP: f32 = 4.0;
/// 文案与徽标间距 `Spacer(Modifier.width(4.dp))`(`:453`)。
pub const BADGE_GAP_DP: f32 = 4.0;
/// 徽标内边距 `padding(horizontal = 4.dp, vertical = 1.dp)`(`:464`)。
pub const BADGE_PADDING_H_DP: f32 = 4.0;
pub const BADGE_PADDING_V_DP: f32 = 1.0;
/// 徽标未选中底色 `unselectedContent.copy(alpha = 0.08f)`(`:462`)。
pub const BADGE_UNSELECTED_ALPHA: f32 = 0.08;
/// 徽标选中底色 `accent.copy(alpha = 0.14f)`(`:461`)。
pub const BADGE_SELECTED_ALPHA: f32 = 0.14;
/// 玻璃态轨道/滑块圆角都是 `RoundedCornerShape(50)`(`:219-220`), 即 50% 胶囊:
/// 轨道取轨道视觉高的一半, 滑块取扣掉垂直内缩后的一半。
pub const GLASS_PILL_PERCENT: f32 = 50.0;

/// 按 `RoundedCornerShape(percent)` 语义求圆角: 百分比作用于形状自身较短边。
pub fn pill_radius(height: f32) -> f32 {
    (height * GLASS_PILL_PERCENT / 100.0).max(0.0)
}

/// 材质分叉后的几何表(经典/玻璃各自一套)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentMetrics {
    pub glass: bool,
    /// 组件占位高(玻璃 = `maxOf(occupiedHeight, visualHeight)`;经典 = 44)。
    pub height: f32,
    /// 轨道视觉高(玻璃 = `visualHeight`, 与占位高不同;经典 = 占位高)。
    pub track_height: f32,
    pub track_radius: f32,
    pub thumb_radius: f32,
    pub horizontal_inset: f32,
    pub vertical_inset: f32,
    pub lens_inset: f32,
}

impl SegmentMetrics {
    pub fn classic() -> Self {
        Self {
            glass: false,
            height: CLASSIC_HEIGHT_DP,
            track_height: CLASSIC_HEIGHT_DP,
            track_radius: CLASSIC_TRACK_RADIUS_DP,
            thumb_radius: CLASSIC_THUMB_RADIUS_DP,
            horizontal_inset: CLASSIC_HORIZONTAL_INSET_DP,
            vertical_inset: CLASSIC_VERTICAL_INSET_DP,
            lens_inset: 0.0,
        }
    }

    /// 玻璃态: 占位高 = `maxOf(occupiedHeight, visualHeight)`(`:264`), 轨道
    /// 居中放 `visualHeight`(`:484` `trackHeight`)。
    /// `visualHeight = maxOf(32.dp, 文本高 + 2 * verticalInset)`(`:255`);常规
    /// 字号下 labellarge 行高 20, 得 24 → 取 32。`text_height` 传实测标签行高,
    /// 大字档或带徽标时轨道随之长高。
    pub fn glass(occupied_height: f32, text_height: f32) -> Self {
        let visual = (text_height + GLASS_VERTICAL_INSET_DP * 2.0).max(GLASS_MIN_VISUAL_HEIGHT_DP);
        let height = occupied_height.max(visual);
        // RoundedCornerShape(50) = 50% 胶囊: 轨道高的一半, 滑块扣内缩后的一半。
        let track_radius = pill_radius(visual);
        let thumb_radius = pill_radius((visual - GLASS_VERTICAL_INSET_DP * 2.0).max(0.0));
        Self {
            glass: true,
            height,
            track_height: visual,
            track_radius,
            thumb_radius,
            horizontal_inset: 0.0,
            vertical_inset: GLASS_VERTICAL_INSET_DP,
            lens_inset: GLASS_LENS_INSET_DP,
        }
    }

    /// 轨道矩形: 占位区内垂直居中放置 `track_height`(`:491` `(height - trackHeight) / 2`)。
    pub fn track_rect(&self, seat: Rect) -> Rect {
        Rect::from_min_size(
            Pos2::new(
                seat.min.x,
                seat.min.y + (seat.height() - self.track_height) / 2.0,
            ),
            Vec2::new(seat.width(), self.track_height),
        )
    }

    /// 轨道内可用区(扣两端水平内缩)。
    pub fn inner(&self, seat: Rect) -> Rect {
        let track = self.track_rect(seat);
        Rect::from_min_max(
            Pos2::new(
                track.min.x + self.horizontal_inset,
                track.min.y + self.vertical_inset,
            ),
            Pos2::new(
                track.max.x - self.horizontal_inset,
                track.max.y - self.vertical_inset,
            ),
        )
    }

    pub fn pitch(&self, seat: Rect, count: usize) -> f32 {
        if count == 0 {
            0.0
        } else {
            self.inner(seat).width() / count as f32
        }
    }

    /// 第 index 段的点击/标签域(内缩后按段均分)。
    pub fn segment_rect(&self, seat: Rect, count: usize, index: usize) -> Rect {
        let inner = self.inner(seat);
        let pitch = self.pitch(seat, count);
        Rect::from_min_size(
            Pos2::new(inner.min.x + index as f32 * pitch, inner.min.y),
            Vec2::new(pitch, inner.height()),
        )
    }

    /// 滑块矩形; `position` 为连续浮点段位(0..count-1 之间插值)。玻璃态滑块
    /// 两侧再内缩 `lens_inset`(`:379`)。
    pub fn thumb_rect(&self, seat: Rect, count: usize, position: f32) -> Rect {
        let inner = self.inner(seat);
        let pitch = self.pitch(seat, count);
        let width = (pitch - self.lens_inset * 2.0).max(0.0);
        Rect::from_min_size(
            Pos2::new(
                inner.min.x + position * pitch + (pitch - width) / 2.0,
                inner.min.y,
            ),
            Vec2::new(width, inner.height()),
        )
    }

    /// 圆角折成 epaint `CornerRadius`(整数像素, 四舍五入)。
    pub fn corner(radius_dp: f32) -> CornerRadius {
        CornerRadius::same(radius_dp.max(0.0).round().min(u8::MAX as f32) as u8)
    }

    /// 静止时压着哪一段(`roundToInt`, 与安卓拖拽释放/触觉判定同式)。
    pub fn settled_index(&self, position: f32, count: usize) -> usize {
        if count == 0 {
            return 0;
        }
        (position.round() as i64).clamp(0, count as i64 - 1) as usize
    }
}

// ==================== 指示器弹簧(经典 SleepyThumbSpring / 玻璃 NativeSegmented) ====================

/// `SleepyThumbSpring = spring(dampingRatio = Spring.DampingRatioNoBouncy,
/// stiffness = Spring.StiffnessHigh)`(`SleepyMotion.kt:24-27`):
/// 质量 1、临界阻尼比 1(不弹)、刚度 10000(`Spring.StiffnessHigh` 实测常量,
/// androidx animation-core `Spring.class`:`StiffnessHigh = 10000.0f`;
/// `StiffnessMedium = 1500.0f` 不是本条使用值)。
pub fn sleepy_thumb_spring() -> SpringDescription {
    SpringDescription::with_damping_ratio(1.0, 10000.0, 1.0).expect("常量弹簧参数恒合法")
}

/// 玻璃态指示器位移弹簧 `GlassControlMotionSpec.NativeSegmented` 的 `rise`
/// (`GlassControlMotion.kt:45-49`): mass=1, stiffness=635, ratio=1.0(单调上升)。
/// 该规格的 `fall = FlClashSprings.LiftSpring`(250ms 不弹, `springs::lift`)
/// 只驱动透镜抬起/落下, 本批静止态 lift=0 不涉及;换项位移一律走 `rise`。
pub fn glass_thumb_spring() -> SpringDescription {
    SpringDescription::with_damping_ratio(1.0, 635.0, 1.0).expect("常量弹簧参数恒合法")
}

/// 跨帧持久化的指示器动画状态。经典态只有一个浮点段位, 玻璃态同一个段位
/// 走另一条弹簧参数;`owner` 记住当前状态由哪一档建立, 材质切换时重建。
#[derive(Debug, Clone)]
pub struct ThumbAnim {
    pub spring: SpringState,
    pub glass: bool,
}

impl ThumbAnim {
    pub fn new(initial: f32, glass: bool) -> Self {
        Self {
            spring: SpringState::new(initial),
            glass,
        }
    }

    /// 推进一帧。`target` 为选中的浮点段位; 目标变化时用对应材质弹簧重新
    /// 追目标(与安卓 `Animatable.animateTo` 重设目标、玻璃 `synchronize` 同义)。
    pub fn tick(&mut self, target: f32, dt: f64, repaint: &mut bool) {
        let spring = if self.glass {
            glass_thumb_spring()
        } else {
            sleepy_thumb_spring()
        };
        if self.spring.target != target {
            self.spring.spring_to(target, spring);
        }
        self.spring.tick_delta(dt.clamp(0.0, 1.0 / 30.0));
        if self.spring.is_running {
            *repaint = true;
        }
    }

    pub fn position(&self) -> f32 {
        self.spring.value
    }
}

// ==================== 取色协议(SelectionColors.kt:15-19) ====================

/// 选中态取色四角色(`SelectionColors.kt:7-19`), 直接取 M3 角色, 禁派生第二套色板。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SegmentColors {
    /// `selectedContainer = secondaryContainer`(滑块底色)。
    pub selected_container: Color32,
    /// `selectedContent = onSecondaryContainer`(选中文案)。
    pub selected_content: Color32,
    /// `unselectedContent = onSurfaceVariant`(未选中文案)。
    pub unselected_content: Color32,
    /// `accent = primary`(选中徽标)。
    pub accent: Color32,
}

impl SegmentColors {
    pub fn from_scheme(scheme: &WakeUpColorScheme) -> Self {
        Self {
            selected_container: scheme.secondary_container,
            selected_content: scheme.on_secondary_container,
            unselected_content: scheme.on_surface_variant,
            accent: scheme.primary,
        }
    }
}

/// 轨道底色: 调用方未显式给 `containerColor` 时, 玻璃态 `surfaceContainerHigh`、
/// 经典态 `surfaceContainer`(`:370`)。
pub fn default_container_color(scheme: &WakeUpColorScheme, glass: bool) -> Color32 {
    if glass {
        scheme.surface_container_high
    } else {
        scheme.surface_container
    }
}

// ==================== 颜色插值: Oklab 空间(安卓 ui.graphics.lerp) ====================

/// Oklab 正向变换: sRGB(0..1, 已线性化) → (L, a, b)。
fn linear_to_oklab(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let l = 0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b;
    let l_ = l.cbrt();
    let m_ = m.cbrt();
    let s_ = s.cbrt();
    (
        0.210_454_26 * l_ + 0.793_617_8 * m_ - 0.004_072_047 * s_,
        1.977_998_5 * l_ - 2.428_592_2 * m_ + 0.450_593_7 * s_,
        0.025_904_037 * l_ + 0.782_771_77 * m_ - 0.808_675_77 * s_,
    )
}

/// Oklab 逆向变换: (L, a, b) → sRGB(0..1, 线性)。
fn oklab_to_linear(l: f32, a: f32, b: f32) -> (f32, f32, f32) {
    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;
    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;
    (
        4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3,
        -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_38 * s3,
        -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3,
    )
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// 与安卓 `animateColorAsState` 同义: 未预乘颜色转 Oklab 后, alpha 与 L/a/b 各自线性插值,
/// 结果取 8bit 分量。从全透明(按黑色算)出发时中途会偏暗, 这是安卓原有效果。
pub fn lerp_color(start: Color32, stop: Color32, fraction: f32) -> Color32 {
    let t = fraction.clamp(0.0, 1.0);
    if t <= 0.0 {
        return start;
    }
    if t >= 1.0 {
        return stop;
    }
    let (sa, ea) = (start.a() as f32 / 255.0, stop.a() as f32 / 255.0);
    let alpha = sa + (ea - sa) * t;
    if alpha <= 0.0 {
        return Color32::TRANSPARENT;
    }
    let to_oklab = |c: Color32| {
        let [r, g, b, _] = c.to_srgba_unmultiplied();
        linear_to_oklab(
            srgb_to_linear(r as f32 / 255.0),
            srgb_to_linear(g as f32 / 255.0),
            srgb_to_linear(b as f32 / 255.0),
        )
    };
    let (l0, a0, b0) = to_oklab(start);
    let (l1, a1, b1) = to_oklab(stop);
    let (r, g, b) = oklab_to_linear(l0 + (l1 - l0) * t, a0 + (a1 - a0) * t, b0 + (b1 - b0) * t);
    let to_u8 = |c: f32| (linear_to_srgb(c.clamp(0.0, 1.0)) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(to_u8(r), to_u8(g), to_u8(b), (alpha * 255.0).round() as u8)
}

/// 一段文字相对滑块矩形的横向重叠比例(0..1), 用于无字符矩形时的整段兜底切色。
pub fn segment_coverage(segment: Rect, thumb: Rect) -> f32 {
    let overlap = thumb.max.x.min(segment.max.x) - thumb.min.x.max(segment.min.x);
    let width = segment.width();
    if width <= 0.0 {
        0.0
    } else {
        (overlap / width).clamp(0.0, 1.0)
    }
}

/// 单个字符相对滑块矩形的横向覆盖率(`:552-566`): 字符自身区间与滑块区间求交,
/// 交集宽 / 字宽, 夹到 0..1。
pub fn char_coverage(char_left: f32, char_width: f32, thumb: Rect) -> f32 {
    if char_width <= 0.0 {
        return 0.0;
    }
    let overlap = (thumb.max.x.min(char_left + char_width) - thumb.min.x.max(char_left))
        .clamp(0.0, char_width);
    overlap / char_width
}

/// 逐字符覆盖率上色(`segmentLabelColor`, `:539-569`): 每个字符按自身与滑块的
/// 横向交集覆盖率, 在未选中色与选中色之间 Oklab 插值; 无字符矩形时退化为
/// 整词翻转(选中色 / 未选中色)。返回每个字符的最终颜色, 与 `text.chars()` 对齐。
pub fn segment_char_colors(
    text: &str,
    text_left: f32,
    char_rects: &[(f32, f32)],
    thumb: Rect,
    selected: bool,
    colors: &SegmentColors,
) -> Vec<Color32> {
    let fallback = if selected {
        colors.selected_content
    } else {
        colors.unselected_content
    };
    let chars: Vec<char> = text.chars().collect();
    if char_rects.len() != chars.len() {
        return vec![fallback; chars.len()];
    }
    chars
        .iter()
        .zip(char_rects.iter())
        .map(|(_, &(left, width))| {
            if width <= 0.0 {
                return fallback;
            }
            let coverage = char_coverage(text_left + left, width, thumb);
            if coverage <= 0.0 {
                colors.unselected_content
            } else {
                lerp_color(colors.unselected_content, colors.selected_content, coverage)
            }
        })
        .collect()
}

/// 徽标底色/文字色(`:457-464`): 选中取 `accent` 文字 + `accent.copy(0.14)`;
/// 未选中取 `unselectedContent` 文字 + 同色 `copy(0.08)`。
pub fn badge_colors(selected: bool, colors: &SegmentColors) -> (Color32, Color32) {
    if selected {
        (
            colors.accent,
            colors.accent.gamma_multiply(BADGE_SELECTED_ALPHA),
        )
    } else {
        (
            colors.unselected_content,
            colors
                .unselected_content
                .gamma_multiply(BADGE_UNSELECTED_ALPHA),
        )
    }
}

/// 字符矩形(相对整行左侧): 返回每个字符的 `(left, width)`, 取 epaint 字形
/// 前进宽度与行内位置, 去掉了 `advance <= 0` 的不可见字符(换行/零宽)。
pub fn char_rects_of(galley: &egui::Galley) -> Vec<(f32, f32)> {
    let mut out = Vec::with_capacity(galley.rows.iter().map(|r| r.glyphs.len()).sum());
    for row in &galley.rows {
        for glyph in &row.glyphs {
            out.push((row.pos.x + glyph.pos.x, glyph.advance_width));
        }
    }
    out
}

// ==================== 绘制入口 ====================

/// 画一个分段切换器并返回「本帧新选中的值」(无点击时 `None`)。
///
/// 组件不自撑满: 宽度取当前可用宽(`fillMaxWidth` 调用点), 调用方在标题行
/// 等精确测宽处用 [`show_segmented_at`] 显式给宽。
///
/// - `scheme`: M3 配色源(`SelectionColors.kt:15-19` 四角色);
/// - `glass`: 经典(false)/玻璃(true)两态材质分叉(`:219-270`);
/// - `id_salt`: 跨帧动画状态与点击命中区的 egui Id 来源,调用方须保证稳定
///   且页面内唯一;
/// - `occupied_height`: 仅玻璃态生效,`None` 取安卓默认 48dp(`:264`)。
pub fn show_segmented<T: Clone + PartialEq>(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    glass: bool,
    id_salt: impl std::hash::Hash,
    options: &[SegmentOption<T>],
    selected: &T,
) -> Option<T> {
    let width = ui.available_width();
    show_segmented_at(
        ui, scheme, glass, id_salt, options, selected, width, None, None,
    )
}

/// 同 [`show_segmented`],允许玻璃态显式传入占位高(对位 `occupiedHeight`)。
pub fn show_segmented_with_height<T: Clone + PartialEq>(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    glass: bool,
    id_salt: impl std::hash::Hash,
    options: &[SegmentOption<T>],
    selected: &T,
    occupied_height: Option<f32>,
) -> Option<T> {
    let width = ui.available_width();
    show_segmented_at(
        ui,
        scheme,
        glass,
        id_salt,
        options,
        selected,
        width,
        occupied_height,
        None,
    )
}

/// 完整入口: 显式给宽, 并允许调用方覆写轨道底色(`containerColor`, `:370`,
/// 嵌在 `surfaceContainer` 卡片里时传 `surfaceContainerHighest` 保对比)。
#[allow(clippy::too_many_arguments)]
pub fn show_segmented_at<T: Clone + PartialEq>(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    glass: bool,
    id_salt: impl std::hash::Hash,
    options: &[SegmentOption<T>],
    selected: &T,
    width: f32,
    occupied_height: Option<f32>,
    container_color: Option<Color32>,
) -> Option<T> {
    let count = options.len();
    if count == 0 {
        return None;
    }
    let selected_index = options
        .iter()
        .position(|o| o.value == *selected)
        .unwrap_or(0);

    // 量测标签行高: 玻璃态 visualHeight = max(32, 文本高 + 2 * verticalInset)。
    let label_probe = {
        let mut job = egui::text::LayoutJob::default();
        job.append("国", 0.0, text_format(TypeToken::LabelLarge));
        ui.painter().layout_job(job)
    };
    let text_height = label_probe.size().y;
    let metrics = if glass {
        SegmentMetrics::glass(
            occupied_height.unwrap_or(GLASS_MIN_OCCUPIED_HEIGHT_DP),
            text_height,
        )
    } else {
        SegmentMetrics::classic()
    };

    let id = Id::unique(("sleepy_segmented", id_salt.hash_u64()));
    let (seat, _bg_response) =
        ui.allocate_exact_size(Vec2::new(width, metrics.height), Sense::hover());
    if glass {
        // GlassGestureOwnership.kt:113-125: own the whole seat, including its insets.
        ui.interact(seat, id.with("gesture_owner"), Sense::drag());
    }

    // 跨帧弹簧: 首帧(Id 第一次出现)直接落到选中段, 不做首次动画
    // (对位安卓 `remember { Animatable(selectedIndex) }` 的首值即选中段)。
    // 材质切换时按新材质重建, 位置仍取当前值不跳变。
    let mut anim = ui.ctx().data_mut(|d| {
        let existing =
            d.get_temp_mut_or_insert_with(id, || ThumbAnim::new(selected_index as f32, glass));
        if existing.glass != glass {
            let pos = existing.position();
            *existing = ThumbAnim::new(pos, glass);
        }
        existing.clone()
    });
    let dt = ui.input(|i| i.stable_dt) as f64;
    let mut repaint = false;
    anim.tick(selected_index as f32, dt, &mut repaint);
    if repaint {
        ui.ctx().request_repaint();
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, anim.clone()));
    let thumb_position = anim.position();

    let colors = SegmentColors::from_scheme(scheme);
    let track = metrics.track_rect(seat);
    let track_fill = container_color.unwrap_or_else(|| default_container_color(scheme, glass));
    ui.painter().rect_filled(
        track,
        SegmentMetrics::corner(metrics.track_radius),
        track_fill,
    );

    let thumb_rect = metrics.thumb_rect(seat, count, thumb_position);
    ui.painter().rect_filled(
        thumb_rect,
        SegmentMetrics::corner(metrics.thumb_radius),
        colors.selected_container,
    );

    let mut newly_selected: Option<T> = None;
    for (index, option) in options.iter().enumerate() {
        let seg_rect = metrics.segment_rect(seat, count, index);
        let response: Response = ui.interact(
            seg_rect,
            segment_response_id(&id_salt, index),
            if glass {
                Sense::click_and_drag()
            } else {
                Sense::click()
            },
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::RadioButton, true, &option.label)
        });
        if response.clicked() && index != selected_index {
            newly_selected = Some(option.value.clone());
        }
        paint_segment_label(
            ui,
            &colors,
            option,
            index == selected_index,
            seg_rect,
            thumb_rect,
        );
    }

    newly_selected
}

/// Stable control identity for hosts that need the actual painted segment response.
pub fn segment_response_id(id_salt: impl std::hash::Hash, index: usize) -> Id {
    Id::unique(("sleepy_segmented", id_salt.hash_u64())).with(index)
}

/// 画一段的文字与可选徽标: 文字按逐字符覆盖率在未选中/选中色之间插值
/// (`:539-569`), 徽标按选中态取 `accent` 或 `unselectedContent`(`:457-464`),
/// 整组(文字 + 4dp 间距 + 徽标)在段内水平居中、垂直居中(`:427-477`)。
#[allow(clippy::too_many_arguments)]
fn paint_segment_label(
    ui: &mut Ui,
    colors: &SegmentColors,
    option: &SegmentOption<impl Clone + PartialEq>,
    selected_now: bool,
    seg_rect: Rect,
    thumb_rect: Rect,
) {
    let label = resolve_string(&option.label);
    let weight = if selected_now {
        medium_family()
    } else {
        egui::FontFamily::Proportional
    };

    let mut label_job = egui::text::LayoutJob::default();
    label_job.wrap.max_width = seg_rect.width().max(0.0);
    let mut label_format = text_format(TypeToken::LabelLarge);
    label_format.font_id.family = weight.clone();
    label_format.color = if selected_now {
        colors.selected_content
    } else {
        colors.unselected_content
    };
    label_job.append(&label, 0.0, label_format.clone());
    let label_galley = ui.painter().layout_job(label_job);

    let badge_galley = option.badge.as_ref().map(|text| {
        let text = resolve_string(text);
        let mut badge_job = egui::text::LayoutJob::default();
        let mut badge_format = text_format(TypeToken::LabelSmall);
        badge_format.font_id.family = weight.clone();
        badge_format.color = Color32::WHITE;
        badge_job.append(&text, 0.0, badge_format);
        ui.painter().layout_job(badge_job)
    });

    let label_w = label_galley.size().x;
    let badge_total_w = badge_galley
        .as_ref()
        .map(|g| BADGE_GAP_DP + g.size().x + BADGE_PADDING_H_DP * 2.0)
        .unwrap_or(0.0);
    let used_w = label_w + badge_total_w;
    let start_x = seg_rect.center().x - used_w / 2.0;
    let label_pos = Pos2::new(start_x, seg_rect.center().y - label_galley.size().y / 2.0);

    // 逐字符覆盖率上色: 每个字符按自身与滑块的横向交集 Oklab 插值, 逐字以
    // 各自颜色落盘(位置取整行 galley 的字形前进位置, 与安卓 `segmentLabelColor`
    // 逐字符着色同义)。
    let rects = char_rects_of(&label_galley);
    let char_colors = segment_char_colors(
        &label,
        label_pos.x,
        &rects,
        thumb_rect,
        selected_now,
        colors,
    );
    paint_char_colored_label(
        ui,
        label_pos,
        &label_galley,
        &label,
        &char_colors,
        &label_format,
    );

    if let Some(badge_galley) = badge_galley {
        let (badge_text, badge_fill) = badge_colors(selected_now, colors);
        let badge_w = badge_galley.size().x + BADGE_PADDING_H_DP * 2.0;
        let badge_h = badge_galley.size().y + BADGE_PADDING_V_DP * 2.0;
        let badge_rect = Rect::from_min_size(
            Pos2::new(
                start_x + label_w + BADGE_GAP_DP,
                seg_rect.center().y - badge_h / 2.0,
            ),
            Vec2::new(badge_w, badge_h),
        );
        ui.painter().rect_filled(
            badge_rect,
            SegmentMetrics::corner(BADGE_CORNER_RADIUS_DP),
            badge_fill,
        );
        ui.painter().galley_with_override_text_color(
            Pos2::new(
                badge_rect.min.x + BADGE_PADDING_H_DP,
                badge_rect.min.y + BADGE_PADDING_V_DP,
            ),
            badge_galley,
            badge_text,
        );
    }
}

/// 逐字着色落盘: 用整行 galley 的字形前进位置逐个定位, 每个字符单独 layout
/// 后按自己的颜色绘制。单字 layout 的中文标签无 kerning 差异; 与安卓按整行
/// 字符 bounding box 着色同义(同一字符色覆盖该字符全部笔画)。
fn paint_char_colored_label(
    ui: &mut Ui,
    label_pos: Pos2,
    galley: &egui::Galley,
    text: &str,
    colors: &[Color32],
    base_format: &egui::TextFormat,
) {
    // 整行字形位置(逐行拼接), 与 text.chars() 一一对应。
    let positions: Vec<Pos2> = galley
        .rows
        .iter()
        .flat_map(|row| {
            let row_x = row.pos.x;
            let row_y = row.pos.y;
            row.glyphs
                .iter()
                .map(move |glyph| Pos2::new(row_x + glyph.pos.x, row_y))
        })
        .collect();
    for ((char_index, ch), rel) in text.chars().enumerate().zip(positions) {
        let color = colors.get(char_index).copied().unwrap_or(base_format.color);
        let mut job = egui::text::LayoutJob::default();
        let mut fmt = base_format.clone();
        fmt.color = color;
        job.append(&ch.to_string(), 0.0, fmt);
        let char_galley = ui.painter().layout_job(job);
        ui.painter().galley(
            Pos2::new(label_pos.x + rel.x, label_pos.y + rel.y),
            char_galley,
            color,
        );
    }
}

/// 把任意 `Hash` 值收口成一个 `u64`,供 egui `Id` 复合构造使用
/// (`Id::unique` 本身也只要求 `Hash`,这里只是避免在调用方裸写哈希代码)。
trait HashU64 {
    fn hash_u64(&self) -> u64;
}

impl<H: std::hash::Hash> HashU64 for H {
    fn hash_u64(&self) -> u64 {
        use std::hash::Hasher;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.hash(&mut hasher);
        hasher.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, RawInput};

    fn scheme() -> WakeUpColorScheme {
        crate::theme::palette::light_scheme()
    }

    fn dark() -> WakeUpColorScheme {
        crate::theme::palette::dark_scheme()
    }

    fn app_ctx() -> Context {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        ctx
    }

    fn opts() -> Vec<SegmentOption<&'static str>> {
        vec![
            SegmentOption::new("room", "教室"),
            SegmentOption::new("teacher", "教师"),
            SegmentOption::new("none", "无"),
        ]
    }

    fn base_input() -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 200.0),
            )),
            ..Default::default()
        }
    }

    // ---- 几何 (SegmentedSwitcher.kt:219-270) ----

    #[test]
    fn classic_metrics_match_android_constants() {
        let m = SegmentMetrics::classic();
        assert_eq!(m.height, 44.0, "经典轨道高 44dp");
        assert_eq!(m.track_height, 44.0);
        assert_eq!(m.track_radius, 14.0, "轨道圆角 14dp");
        assert_eq!(m.thumb_radius, 12.0, "滑块圆角 12dp");
        assert_eq!(m.horizontal_inset, 4.0, "水平内缩 4dp");
        assert_eq!(m.vertical_inset, 4.0, "垂直内缩 4dp");
        assert_eq!(m.lens_inset, 0.0, "经典态无 lensInset");
    }

    #[test]
    fn glass_metrics_use_occupied_height_but_visual_track_height() {
        // 占位高 48 缺省, 视觉高 32(文本 20 + 2*2 = 24 → 取 32), 轨道居中。
        let m = SegmentMetrics::glass(48.0, 20.0);
        assert_eq!(
            m.height, 48.0,
            "占位高 = maxOf(occupiedHeight, visualHeight)"
        );
        assert_eq!(m.track_height, 32.0, "视觉高 = maxOf(32, 文本高+2*内缩)");
        assert_eq!(
            m.track_radius, 16.0,
            "RoundedCornerShape(50) = 轨道视觉高的一半"
        );
        assert_eq!(m.thumb_radius, 14.0, "滑块扣垂直内缩 2dp 后的一半");
        assert_eq!(m.horizontal_inset, 0.0, "玻璃态水平内缩 0");
        assert_eq!(m.vertical_inset, 2.0, "玻璃态垂直内缩 2dp");
        assert_eq!(m.lens_inset, 2.0, "玻璃态滑块额外内缩 2dp");
        // 轨道在占位区内垂直居中。
        let seat = Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 48.0));
        let track = m.track_rect(seat);
        assert_eq!(track.min.y, 8.0);
        assert_eq!(track.height(), 32.0);
    }

    #[test]
    fn glass_visual_height_grows_with_large_text() {
        // 大字档: 文本高 40 → 视觉高 44 > 32, 轨道随之长高。
        let m = SegmentMetrics::glass(48.0, 40.0);
        assert_eq!(m.track_height, 44.0);
        assert_eq!(m.height, 48.0, "占位高仍 max(48, 44) = 48");
        assert_eq!(m.track_radius, 22.0);
        assert_eq!(m.thumb_radius, 20.0);
    }

    #[test]
    fn glass_occupied_height_below_visual_uses_visual() {
        let m = SegmentMetrics::glass(20.0, 20.0);
        assert_eq!(m.height, 32.0, "占位高不足 32 时取 32");
        assert_eq!(m.track_height, 32.0);
    }

    #[test]
    fn thumb_rect_centers_in_its_segment_pitch() {
        let m = SegmentMetrics::classic();
        let seat = Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 44.0));
        let thumb = m.thumb_rect(seat, 3, 1.0);
        let seg = m.segment_rect(seat, 3, 1);
        assert!((thumb.center().x - seg.center().x).abs() < 0.01);
    }

    #[test]
    fn glass_thumb_inset_by_lens_inset() {
        let m = SegmentMetrics::glass(48.0, 20.0);
        let seat = Rect::from_min_size(Pos2::ZERO, Vec2::new(300.0, 48.0));
        let inner = m.inner(seat);
        let pitch = inner.width() / 3.0;
        let thumb = m.thumb_rect(seat, 3, 0.0);
        assert!((thumb.width() - (pitch - 4.0)).abs() < 0.01);
        assert!((thumb.min.x - (inner.min.x + 2.0)).abs() < 0.01);
        assert!((thumb.height() - (m.track_height - 4.0)).abs() < 0.01);
    }

    #[test]
    fn settled_index_rounds_and_clamps() {
        let m = SegmentMetrics::classic();
        assert_eq!(m.settled_index(0.49, 3), 0);
        assert_eq!(m.settled_index(0.51, 3), 1);
        assert_eq!(m.settled_index(-1.0, 3), 0);
        assert_eq!(m.settled_index(9.0, 3), 2);
        assert_eq!(m.settled_index(1.0, 0), 0);
    }

    // ---- 颜色 (SelectionColors.kt:15-19 + Oklab 插值) ----

    #[test]
    fn colors_come_from_m3_roles_without_derivation() {
        let s = scheme();
        let c = SegmentColors::from_scheme(&s);
        assert_eq!(c.selected_container, s.secondary_container);
        assert_eq!(c.selected_content, s.on_secondary_container);
        assert_eq!(c.unselected_content, s.on_surface_variant);
        assert_eq!(c.accent, s.primary);
    }

    #[test]
    fn container_color_branches_by_style() {
        let s = scheme();
        assert_eq!(default_container_color(&s, false), s.surface_container);
        assert_eq!(default_container_color(&s, true), s.surface_container_high);
    }

    #[test]
    fn lerp_color_endpoints_exact_and_midpoint_not_gamma_linear() {
        let a = Color32::from_rgb(0, 0, 0);
        let b = Color32::from_rgb(200, 100, 50);
        assert_eq!(lerp_color(a, b, 0.0), a);
        assert_eq!(lerp_color(a, b, 1.0), b);
        let mid = lerp_color(a, b, 0.5);
        // Oklab 插值中点不是逐通道算术平均; 但应落在两色之间, 各分量单调。
        assert!(mid.r() > 0 && mid.r() < 200);
        assert!(mid.g() > 0 && mid.g() < 100);
        assert!(mid.b() > 0 && mid.b() < 50);
        // 与朴素 sRGB 平均不同(证明走的是 Oklab 而非逐通道线性)。
        assert_ne!(mid, Color32::from_rgb(100, 50, 25));
    }

    #[test]
    fn lerp_color_white_to_black_midpoint_is_mid_luminance() {
        // Oklab 中 L 在 0..1 线性, 黑白中点 L=0.5 → 亮度约 0.35 sRGB。
        let mid = lerp_color(
            Color32::from_rgb(0, 0, 0),
            Color32::from_rgb(255, 255, 255),
            0.5,
        );
        let v = mid.r() as f32;
        // Oklab 的 L 在 0..1 线性: 黑白中点 L=0.5, 还原 sRGB 约 0.388 → 99。
        assert!((v - 99.0).abs() < 3.0, "黑白 Oklab 中点约 99, 实测 {v}");
    }

    #[test]
    fn lerp_color_respects_alpha() {
        let a = Color32::from_rgba_unmultiplied(255, 0, 0, 255);
        let b = Color32::from_rgba_unmultiplied(255, 0, 0, 0);
        let mid = lerp_color(a, b, 0.5);
        assert!(
            (mid.a() as i32 - 128).abs() <= 1,
            "alpha 约半, 实测 {}",
            mid.a()
        );
    }

    #[test]
    fn lerp_color_translucent_matches_android_and_is_continuous() {
        let stop = Color32::from_rgba_unmultiplied(243, 237, 247, 166);
        let mid = lerp_color(Color32::TRANSPARENT, stop, 0.5);
        let [r, g, b, a] = mid.to_srgba_unmultiplied();
        assert!((a as i32 - 83).abs() <= 1, "alpha 约 83, 实测 {a}");
        for (name, got, want) in [("r", r, 94), ("g", g, 92), ("b", b, 96)] {
            assert!(
                (got as i32 - want).abs() <= 4,
                "{name} 约 {want}, 实测 {got}"
            );
        }
        let near = lerp_color(Color32::TRANSPARENT, stop, 0.999);
        for (name, got, want) in [
            ("r", near.r(), stop.r()),
            ("g", near.g(), stop.g()),
            ("b", near.b(), stop.b()),
            ("a", near.a(), stop.a()),
        ] {
            assert!(
                (got as i32 - want as i32).abs() <= 2,
                "接近终点 {name} 应约 {want}, 实测 {got}"
            );
        }
    }

    // ---- 逐字符覆盖率 (SegmentedSwitcher.kt:539-569) ----

    #[test]
    fn char_coverage_bounds() {
        let thumb = Rect::from_min_max(Pos2::new(50.0, 0.0), Pos2::new(150.0, 10.0));
        assert_eq!(char_coverage(0.0, 10.0, thumb), 0.0, "无交集");
        assert_eq!(char_coverage(60.0, 10.0, thumb), 1.0, "完全覆盖");
        let half = char_coverage(145.0, 10.0, thumb);
        assert!((half - 0.5).abs() < 1e-4, "半覆盖, 实测 {half}");
        assert_eq!(char_coverage(0.0, 0.0, thumb), 0.0, "零宽字符");
    }

    #[test]
    fn segment_char_colors_match_chars_and_interpolate() {
        let colors = SegmentColors::from_scheme(&scheme());
        let thumb = Rect::from_min_max(Pos2::new(40.0, 0.0), Pos2::new(60.0, 10.0));
        // 三个字符: 第一个全在滑块外(0..10), 第二个半覆盖(35..45 与 40..60 交 5),
        // 第三个全在滑块内(50..60 完全落在 40..60)。
        let rects = [(0.0, 10.0), (35.0, 10.0), (50.0, 10.0)];
        let out = segment_char_colors("abc", 0.0, &rects, thumb, false, &colors);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0], colors.unselected_content, "无交集 → 未选中色");
        assert_eq!(out[2], colors.selected_content, "全覆盖 → 选中色");
        assert_ne!(out[1], colors.unselected_content, "半覆盖已开始插值");
        assert_ne!(out[1], colors.selected_content);
    }

    #[test]
    fn segment_char_colors_fallback_when_rects_mismatch() {
        let colors = SegmentColors::from_scheme(&scheme());
        let thumb = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(100.0, 10.0));
        // 字符矩形数量与字符数不符(布局未就绪) → 整词翻转。
        let out = segment_char_colors("abc", 0.0, &[], thumb, true, &colors);
        assert_eq!(out, vec![colors.selected_content; 3]);
        let out2 = segment_char_colors("abc", 0.0, &[], thumb, false, &colors);
        assert_eq!(out2, vec![colors.unselected_content; 3]);
    }

    #[test]
    fn segment_coverage_is_one_when_thumb_fully_covers_segment() {
        let seg = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(100.0, 44.0));
        let thumb = Rect::from_min_size(Pos2::new(-10.0, 0.0), Vec2::new(200.0, 44.0));
        assert_eq!(segment_coverage(seg, thumb), 1.0);
    }

    #[test]
    fn segment_coverage_is_zero_when_disjoint() {
        let seg = Rect::from_min_size(Pos2::new(0.0, 0.0), Vec2::new(100.0, 44.0));
        let thumb = Rect::from_min_size(Pos2::new(200.0, 0.0), Vec2::new(50.0, 44.0));
        assert_eq!(segment_coverage(seg, thumb), 0.0);
    }

    #[test]
    fn badge_colors_follow_selected_state() {
        let colors = SegmentColors::from_scheme(&scheme());
        let (sel_text, sel_fill) = badge_colors(true, &colors);
        assert_eq!(sel_text, colors.accent, "选中徽标文字 = accent");
        let (unsel_text, unsel_fill) = badge_colors(false, &colors);
        assert_eq!(unsel_text, colors.unselected_content);
        assert_ne!(sel_fill, unsel_fill);
    }

    // ---- 弹簧 (SleepyMotion.kt:24-27 / GlassControlMotion.kt:45-51) ----

    #[test]
    fn sleepy_thumb_spring_is_stiffness_high_no_bounce() {
        // Compose Spring.StiffnessHigh = 10000, DampingRatioNoBouncy = 1.0, mass 1。
        let s = sleepy_thumb_spring();
        assert_eq!(s.mass, 1.0);
        assert_eq!(s.stiffness, 10000.0);
        assert_eq!(s.damping, 200.0, "damping = 2 * sqrt(mass * stiffness)");
    }

    #[test]
    fn glass_thumb_spring_matches_native_segmented_rise() {
        // GlassControlMotionSpec.NativeSegmented.rise: mass 1, k=635, ratio 1.0。
        let s = glass_thumb_spring();
        assert_eq!(s.mass, 1.0);
        assert_eq!(s.stiffness, 635.0);
        assert!((s.damping - 2.0 * 635.0_f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn sleepy_thumb_spring_does_not_overshoot_target() {
        let spring = sleepy_thumb_spring();
        let mut state = SpringState::new(0.0);
        state.spring_to(1.0, spring);
        let mut max_value = 0.0_f32;
        for _ in 0..480 {
            state.tick_delta(1.0 / 120.0);
            max_value = max_value.max(state.value);
        }
        assert!(
            max_value <= 1.0 + 1e-3,
            "临界阻尼弹簧不应越过目标值, 实测峰值 {max_value}"
        );
        assert!((state.value - 1.0).abs() < 1e-3, "最终应收敛到目标值");
    }

    #[test]
    fn thumb_anim_tracks_target_and_settles() {
        let mut anim = ThumbAnim::new(0.0, false);
        let mut repaint = false;
        anim.tick(2.0, 1.0 / 120.0, &mut repaint);
        assert!(repaint, "目标变化后应请求重绘");
        for _ in 0..480 {
            anim.tick(2.0, 1.0 / 120.0, &mut repaint);
        }
        assert!((anim.position() - 2.0).abs() < 1e-3, "应收敛到目标段位");
        assert!(!anim.spring.is_running, "收敛后弹簧应停止");
    }

    #[test]
    fn thumb_anim_glass_uses_glass_spring() {
        let mut anim = ThumbAnim::new(0.0, true);
        let mut repaint = false;
        anim.tick(1.0, 1.0 / 120.0, &mut repaint);
        // 玻璃弹簧 k=635 明显慢于经典 k=10000, 首帧位移远小于目标。
        assert!(anim.position() > 0.0 && anim.position() < 1.0);
    }

    // ---- 首帧默认选中 + 点击写回 ----

    #[test]
    fn segmented_first_frame_defaults_to_selected_value() {
        let ctx = app_ctx();
        let scheme = scheme();
        let options = opts();
        let mut clicked: Option<&str> = None;
        let mut out = ctx.run_ui(base_input(), |ui| {
            clicked = show_segmented(ui, &scheme, false, "test_seg_default", &options, &"room");
        });
        out.textures_delta.clear();
        assert_eq!(clicked, None, "首帧不应有点击产生的新选中值");
    }

    #[test]
    fn segmented_click_writes_back_new_selection() {
        let ctx = app_ctx();
        let scheme = scheme();
        let options = opts();

        let mut teacher_center = None;
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let track_rect = ui.available_rect_before_wrap();
            let _ = show_segmented(ui, &scheme, false, "test_seg_click", &options, &"room");
            let metrics = SegmentMetrics::classic();
            let seat = Rect::from_min_size(
                track_rect.min,
                Vec2::new(track_rect.width(), metrics.height),
            );
            teacher_center = Some(metrics.segment_rect(seat, options.len(), 1).center());
        });
        frame1.textures_delta.clear();
        let teacher_center = teacher_center.expect("已算出教师段中心");

        let click_input = RawInput {
            events: vec![
                egui::Event::PointerMoved(teacher_center),
                egui::Event::PointerButton {
                    pos: teacher_center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
                egui::Event::PointerButton {
                    pos: teacher_center,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base_input()
        };
        let mut clicked: Option<&str> = None;
        let mut frame2 = ctx.run_ui(click_input, |ui| {
            clicked = show_segmented(ui, &scheme, false, "test_seg_click", &options, &"room");
        });
        frame2.textures_delta.clear();
        assert_eq!(clicked, Some("teacher"), "点击教师段应回传新选中值");
    }

    #[test]
    fn glass_variant_does_not_panic_and_returns_none_without_click() {
        let ctx = app_ctx();
        let scheme = scheme();
        let options = opts();
        let mut clicked: Option<&str> = None;
        let mut out = ctx.run_ui(base_input(), |ui| {
            clicked = show_segmented(ui, &scheme, true, "test_seg_glass", &options, &"teacher");
        });
        out.textures_delta.clear();
        assert_eq!(clicked, None);
    }

    #[test]
    fn glass_click_hits_segment_by_geometry() {
        let ctx = app_ctx();
        let scheme = scheme();
        let options = opts();
        let mut center = None;
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let track_rect = ui.available_rect_before_wrap();
            let _ = show_segmented(ui, &scheme, true, "test_seg_glass_click", &options, &"room");
            let metrics = SegmentMetrics::glass(48.0, 20.0);
            let seat = Rect::from_min_size(
                track_rect.min,
                Vec2::new(track_rect.width(), metrics.height),
            );
            center = Some(metrics.segment_rect(seat, options.len(), 2).center());
        });
        frame1.textures_delta.clear();
        let center = center.expect("第三段中心");
        let click_input = RawInput {
            events: vec![
                egui::Event::PointerMoved(center),
                egui::Event::PointerButton {
                    pos: center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
                egui::Event::PointerButton {
                    pos: center,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            ..base_input()
        };
        let mut clicked: Option<&str> = None;
        let mut frame2 = ctx.run_ui(click_input, |ui| {
            clicked = show_segmented(ui, &scheme, true, "test_seg_glass_click", &options, &"room");
        });
        frame2.textures_delta.clear();
        assert_eq!(clicked, Some("none"));
    }

    #[test]
    fn dark_scheme_renders_without_panic() {
        let ctx = app_ctx();
        let s = dark();
        let options = opts();
        let mut clicked: Option<&str> = None;
        let mut out = ctx.run_ui(base_input(), |ui| {
            clicked = show_segmented(ui, &s, false, "test_seg_dark", &options, &"teacher");
        });
        out.textures_delta.clear();
        assert_eq!(clicked, None);
    }
}
