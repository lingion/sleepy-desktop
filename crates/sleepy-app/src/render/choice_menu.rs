//! B05 通用下拉选择器组件（对照安卓 v1.1.0 b356e2349 `ui/component/liquidglass/`
//! 下的 `SingleChoiceDropdown.kt`、`GlassLanguageMenu.kt`、`GlassPopupMenu.kt`、
//! `LanguageMenuMotion.kt` 与 Material3 1.5.0-rc01 官方 `Menu.kt`、
//! `MenuDefaults.kt`、`ExposedDropdownMenu.kt`）。
//!
//! 本模块实现 `SingleChoiceDropdown` 的两种呈现，不接入任何页面：
//! - 经典态 `MaterialSingleChoiceDropdown`（`SingleChoiceDropdown.kt:90-263`）：
//!   `FilledTonalButton` 字段（medium 56dp 高）+ `DropdownMenuPopup`
//!   （`exposedDropdownSize(matchAnchorWidth = true)`）+ `DropdownMenuGroup` +
//!   `SelectableDropdownMenuItem`；会话语义「先回调选中，等弹层销毁一帧后再回调关闭」。
//! - 玻璃态 `GlassChoiceMenu`（`GlassLanguageMenu.kt:73-170`）：源卡片 morph 到菜单，
//!   连续弹簧（开 `damping .75 / stiffness 323`，关 `.8 / 164`）驱动单一进度，
//!   菜单 250dp 宽、`FlClashGlassShape(26)` 圆角、每行 42dp 最小高、选中行左侧 17dp 对勾。
//!
//! 尺寸、颜色、圆角、展开位置、选中态全部取自安卓源码与 Material3 官方 token，
//! 逐条出处见各常量注释。交互状态机与绘制分离：`ChoiceSession` 是可单测的纯数据，
//! 绘制函数只消费它。

use egui::{Color32, Pos2, Rect};

use crate::render::icons;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_core::prefs::store::UiStyle;

// ---------------------------------------------------------------------------
// 共享取值
// ---------------------------------------------------------------------------

/// 标题与字段之间的竖向间隔 8dp（`SingleChoiceDropdown.kt:147` `spacedBy(8.dp)`）。
pub const TITLE_SPACING_DP: f32 = 8.0;
/// 标题字档 titleSmall（`:149` `MaterialTheme.typography.titleSmall`）。
pub const TITLE_TOKEN: TypeToken = TypeToken::TitleSmall;
/// 字段显示色 `onSurface`（`:149` `MaterialTheme.colorScheme.onSurface`）。
pub const TITLE_COLOR_IS_ON_SURFACE: bool = true;
/// 菜单横向最小宽 112dp、最大宽 280dp（`Menu.kt:2389-2391` 与
/// `GlassPopupMenu.kt:153` `widthIn(min = 112.dp, max = 280.dp)`）。
pub const MENU_MIN_WIDTH_DP: f32 = 112.0;
pub const MENU_MAX_WIDTH_DP: f32 = 280.0;

// ---------------------------------------------------------------------------
// 经典态（Material3 1.5.0-rc01）取值
// ---------------------------------------------------------------------------

/// 字段高度 56dp（`ButtonDefaults.MediumContainerHeight` = 56.dp；
/// `SingleChoiceDropdown.kt:146` 取用）。
pub const FIELD_HEIGHT_DP: f32 = 56.0;
/// 字段内容内边距：56 < `LargeContainerHeight`(96) 且不小于 `MediumContainerHeight`(56)，
/// 走 `getMediumContentPadding(hasLeadingIcon = false, hasTrailingIcon = true)`：
/// 水平 24dp、垂直 16dp（`Button.kt:980-985`、`:1658-1662`）。
pub const FIELD_PADDING_H_DP: f32 = 24.0;
pub const FIELD_PADDING_V_DP: f32 = 16.0;
/// 文本与尾部图标间距（`ButtonDefaults.iconSpacingFor(56)` → `IconSpacing` 8dp，
/// `Button.kt:1620-1630`）。
pub const FIELD_ICON_SPACING_DP: f32 = 8.0;
/// 尾部图标边长（`ButtonDefaults.iconSizeFor(56)` → `MediumIconSize` 24dp，
/// `Button.kt:1601-1611`、`ButtonMediumTokens.kt:36-37`）。
pub const FIELD_ICON_SIZE_DP: f32 = 24.0;
/// 字段字档 titleMedium（`ButtonDefaults.textStyleFor(56)` → `typography.titleMedium`，
/// `Button.kt:1640-1648`）。
pub const FIELD_TEXT_TOKEN: TypeToken = TypeToken::TitleMedium;
/// 经典字段形状：M3 默认按钮形状（`ButtonSmallTokens.ContainerShapeRound` = `CornerFull`
/// 胶囊）；`SleepyShapes` 只覆写 extraSmall/small/medium/large（`Theme.kt:340-347`），
/// full 不受覆写，仍为完整胶囊。
pub const FIELD_CAPSULE: bool = true;
/// 禁用态内容不透明度 0.38、容器不透明度 0.12（M3 disabled content alpha 与
/// `FilledTonalButtonTokens.DisabledContainerOpacity`）。
pub const DISABLED_ALPHA: f32 = 0.38;
pub const DISABLED_CONTAINER_ALPHA: f32 = 0.12;
/// 菜单容器圆角 4dp（`MenuTokens.ContainerShape = ShapeKeyTokens.CornerExtraSmall`
/// = `CornerValueExtraSmall` 4dp）。
pub const MENU_CORNER_DP: f32 = 4.0;
/// 菜单阴影高度 3dp（`MenuTokens.ContainerElevation = ElevationTokens.Level2`）。
pub const MENU_SHADOW_DP: f32 = 3.0;
/// 菜单纵向内边距 8dp（`Menu.kt:2384` `DropdownMenuVerticalPadding = 8.dp`）。
pub const MENU_VERTICAL_PADDING_DP: f32 = 8.0;
/// 菜单垂直外边距 48dp、水平外边距 8dp（`Menu.kt:2324-2326` / `:2372-2373`，
/// `ExposedDropdownMenuPositionProvider` 的 `verticalMargin` 与
/// `DropdownMenuPositionProvider` 的水平候选约束）。
pub const MENU_VERTICAL_MARGIN_DP: f32 = 48.0;
pub const MENU_HORIZONTAL_MARGIN_DP: f32 = 8.0;
/// 菜单项最小高 44dp（`SegmentedMenuTokens.Item`）。
pub const ITEM_MIN_HEIGHT_DP: f32 = 44.0;
/// 菜单项外层水平内边距 4dp（`Menu.kt:2381` `DropdownMenuSelectableItemPadding`
/// = `PaddingValues(horizontal = 4.dp)`）。
pub const ITEM_OUTER_PADDING_H_DP: f32 = 4.0;
/// 菜单项内容内边距：水平 `DropdownMenuItemHorizontalPadding` 12dp、垂直
/// `SelectableItemVerticalPadding` 12dp（`MenuDefaults.DropdownMenuSelectableItemContentPadding`）。
pub const ITEM_PADDING_H_DP: f32 = 12.0;
pub const ITEM_PADDING_V_DP: f32 = 12.0;
/// 菜单分组内容内边距：水平 0、垂直 `DropdownMenuGroupVerticalPadding` 2dp
/// （`MenuDefaults.DropdownMenuGroupContentPadding`）。
pub const GROUP_PADDING_V_DP: f32 = 2.0;
/// 单组菜单分组形状 `MenuDefaults.groupShape(0, 1)` = `SegmentedMenuTokens.ContainerShape`
/// = `CornerLarge` 16dp（`MenuDefaults.kt:948-956`）。
pub const GROUP_CORNER_DP: f32 = 16.0;
/// 菜单项字档 labelLarge（`Menu.kt:2054` `ProvideTextStyle(typography.labelLarge)`）。
pub const ITEM_TEXT_TOKEN: TypeToken = TypeToken::LabelLarge;
/// 选中项容器色 `tertiaryContainer`、内容色 `onTertiaryContainer`
/// （`StandardMenuTokens.ItemSelectedContainerColor` / `ItemSelectedLabelTextColor`）；
/// 未选中项容器色 `surfaceContainerLow`（`StandardMenuTokens.ContainerColor`）。
/// 选中项圆角 12dp、未选中项圆角 4dp（`SegmentedMenuTokens.ItemSelectedShape =
/// CornerMedium`、`ItemShape = CornerExtraSmall`）；首项上圆角 / 末项下圆角为 12dp，
/// 相邻内侧 4dp（`MenuDefaults.leadingItemShape` / `trailingItemShape`）。
pub const ITEM_SELECTED_CORNER_DP: f32 = 12.0;
pub const ITEM_UNSELECTED_CORNER_DP: f32 = 4.0;
pub const ITEM_EDGE_CORNER_DP: f32 = 12.0;
pub const ITEM_INNER_CORNER_DP: f32 = 4.0;
/// 菜单进出场：开 `scale 1.0`、关 `scale 0.8`；alpha 开 1、关 0
/// （`Menu.kt:2402-2405`）。
pub const MENU_OPEN_SCALE: f32 = 1.0;
pub const MENU_CLOSED_SCALE: f32 = 0.8;

// ---------------------------------------------------------------------------
// 玻璃态（liquidglass）取值
// ---------------------------------------------------------------------------

/// 菜单宽 250dp（`GlassLanguageMenu.kt:328` `minOf(250.dp, 可用宽)`）。
pub const GLASS_MENU_WIDTH_DP: f32 = 250.0;
/// 菜单圆角 26dp（`GlassLanguageMenu.kt:461` `clip(FlClashGlassShape(26f))`）。
pub const GLASS_MENU_CORNER_DP: f32 = 26.0;
/// 菜单纵向内边距 10dp（`:469` `padding(10.dp)`）。
pub const GLASS_MENU_PADDING_DP: f32 = 10.0;
/// 每行最小高 42dp（`:470` `heightIn(min = 42.dp)`）。
pub const GLASS_ROW_MIN_HEIGHT_DP: f32 = 42.0;
/// 每行内边距 start 3 / end 12 / top 8 / bottom 8（`:479`）。
pub const GLASS_ROW_START_DP: f32 = 3.0;
pub const GLASS_ROW_END_DP: f32 = 12.0;
pub const GLASS_ROW_VERTICAL_DP: f32 = 8.0;
/// 对勾槽宽 30dp（`:482` `Box(Modifier.width(30.dp))`）。
pub const GLASS_CHECK_SLOT_DP: f32 = 30.0;
/// 对勾边长 17dp（`:484` `Icon(... Modifier.size(17.dp))`）。
pub const GLASS_CHECK_SIZE_DP: f32 = 17.0;
/// 行文字 17sp / 行高 20sp（`:486` `bodyLarge.copy(fontSize = 17.sp, lineHeight = 20.sp)`）。
pub const GLASS_ROW_FONT_SIZE: f32 = 17.0;
pub const GLASS_ROW_LINE_HEIGHT: f32 = 20.0;
/// 悬停底色 `onSurface` 8% 透明、形状 CircleShape（`:473-476`）。
pub const GLASS_HOVER_ALPHA: f32 = 0.08;
/// 窗口安全边距 16dp（`:320-321` `margin = 16.dp`）。
pub const GLASS_WINDOW_MARGIN_DP: f32 = 16.0;
/// 源卡片：标题空时最小高 `GlassControlLayout.touchTarget`（48dp），
/// 有标题时最小高 `154/3` dp ≈ 51.33（`:270-271`）。
pub const GLASS_CARD_MIN_COMPACT_DP: f32 = 48.0;
pub const GLASS_CARD_MIN_TITLED_DP: f32 = 154.0 / 3.0;
/// 源卡片内边距：标题空 横 12 / 纵 10；有标题 横 16 / 纵 16（`:273`）。
pub const GLASS_CARD_PAD_COMPACT_H_DP: f32 = 12.0;
pub const GLASS_CARD_PAD_COMPACT_V_DP: f32 = 10.0;
pub const GLASS_CARD_PAD_TITLED_H_DP: f32 = 16.0;
pub const GLASS_CARD_PAD_TITLED_V_DP: f32 = 16.0;
/// 源卡片标题行高 50/3 sp ≈ 16.67（`:276` `lineHeight = (50f / 3f).sp`），字档 titleSmall。
pub const GLASS_CARD_TITLE_LINE_HEIGHT: f32 = 50.0 / 3.0;
/// 源卡片值行高 58/3 sp ≈ 19.33（`:283`），字档 bodyLarge。
pub const GLASS_CARD_VALUE_LINE_HEIGHT: f32 = 58.0 / 3.0;
/// 源卡片标题右侧间隔 12dp（`:276` `Modifier.padding(end = 12.dp)`）。
pub const GLASS_CARD_TITLE_END_DP: f32 = 12.0;
/// 源卡片值行与箭头间距 4dp（`:281` `spacedBy(4.dp, Alignment.End)`），
/// 箭头 `Icons.Outlined.ExpandMore` 边长 16dp（`:284`）。
pub const GLASS_CARD_VALUE_GAP_DP: f32 = 4.0;
pub const GLASS_CARD_CHEVRON_DP: f32 = 16.0;
/// 源卡片圆角 16dp（`:508` `LanguageCardCornerDp = 16f`）。
pub const GLASS_CARD_CORNER_DP: f32 = 16.0;
/// 源卡片标题与值行间距 8dp（`:274` `Arrangement.spacedBy(8.dp)`）。
pub const GLASS_CARD_ROW_SPACING_DP: f32 = 8.0;
/// 开/关弹簧（`LanguageMenuMotion.kt:208-209`）。
pub const GLASS_OPEN_STIFFNESS: f64 = 323.0;
pub const GLASS_OPEN_DAMPING: f64 = 0.75;
pub const GLASS_CLOSE_STIFFNESS: f64 = 164.0;
pub const GLASS_CLOSE_DAMPING: f64 = 0.8;
/// 进入/退出可移除阈值（`GlassPopupMenu.kt:56-58` `progress <= 1/255 && velocity <= 0`）。
pub const GLASS_EXIT_EPSILON: f64 = 1.0 / 255.0;
/// 垂直位移曲线终点 850ms（`LanguageMenuMotion.kt:337` 结尾零值）。
pub const GLASS_MOTION_END_SECONDS: f64 = 0.85;
/// 菜单内层 glass 材质的静态替代色：非玻璃宿主时 `GlassLanguageMenu.kt:452`
/// 用 `surfaceContainerHigh` 兜底（`if (glass) Modifier else Modifier.background(colors.surfaceContainerHigh)`）。
pub const GLASS_MENU_FALLBACK_IS_SURFACE_CONTAINER_HIGH: bool = true;

// ---------------------------------------------------------------------------
// 选择行与呈现选择
// ---------------------------------------------------------------------------

/// 选择行：id 与展示文本（安卓 `List<Pair<String, String>>`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceOption {
    pub id: String,
    pub label: String,
}

impl ChoiceOption {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
        }
    }
}

/// 该次选择走哪条呈现（`SingleChoiceDropdown.kt:58-77`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoicePresentation {
    /// `LocalUiStyle == LiquidGlass` → `GlassChoiceMenu`。
    Glass,
    /// 其余 → `MaterialSingleChoiceDropdown`。
    Material,
}

pub fn presentation_for(style: UiStyle) -> ChoicePresentation {
    match style {
        UiStyle::LiquidGlass => ChoicePresentation::Glass,
        UiStyle::Classic => ChoicePresentation::Material,
    }
}

/// 字段显示标签：`selectedLabel ?: options.firstOrNull { it.first == selectedId }?.second ?: selectedId`
/// （`SingleChoiceDropdown.kt:145`，玻璃分支 `GlassLanguageMenu.kt:90`）。
pub fn resolve_label(
    options: &[ChoiceOption],
    selected_id: &str,
    selected_label: Option<&str>,
) -> String {
    if let Some(label) = selected_label {
        return label.to_string();
    }
    if let Some(option) = options.iter().find(|option| option.id == selected_id) {
        return option.label.clone();
    }
    selected_id.to_string()
}

/// 能否打开：`enabled && options.isNotEmpty()`（`SingleChoiceDropdown.kt:104`）。
pub fn can_open(enabled: bool, option_count: usize) -> bool {
    enabled && option_count > 0
}

/// 弹层被确认的选项：`code?.takeIf(acceptsChoice)`，
/// `acceptsChoice = enabled && options.any { it.first == id }`（`GlassLanguageMenu.kt:90`、`:205-213`）。
pub fn accepted_pick(
    enabled: bool,
    options: &[ChoiceOption],
    picked: Option<&str>,
) -> Option<String> {
    let picked = picked?;
    if !enabled {
        return None;
    }
    options
        .iter()
        .any(|option| option.id == picked)
        .then(|| picked.to_string())
}

// ---------------------------------------------------------------------------
// 会话状态机（经典与玻璃共用「先选中、后关闭」语义）
// ---------------------------------------------------------------------------

/// 弹层会话阶段。经典分支以 `MaterialChoiceSession` 的 `closing` 表示
/// （`SingleChoiceDropdown.kt:80-86`），玻璃分支以 `LanguageMenuSession.closing`
/// 表示（`GlassLanguageMenu.kt:203-215`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoicePhase {
    /// 尚未打开。
    Idle,
    /// 已打开，等待选择或关闭。
    Open,
    /// 已进入关闭流程（经典：`expanded = false` 等待弹层销毁；玻璃：反向 morph）。
    Closing,
}

/// 一次选择会话：记录阶段、已选 id、是否已排队完成回调。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChoiceSession {
    pub phase: ChoicePhase,
    /// 本次会话选中的 id（取消为 None）。
    pub picked_id: Option<String>,
    /// `completeAfterDisposal` 的幂等标记（经典 `completionQueued`）。
    pub completion_queued: bool,
    /// 弹层是否已进入组合（经典 `popupComposed`；玻璃在动画结束后直接 `complete`）。
    pub popup_composed: bool,
}

impl ChoiceSession {
    pub fn idle() -> Self {
        Self {
            phase: ChoicePhase::Idle,
            picked_id: None,
            completion_queued: false,
            popup_composed: false,
        }
    }

    pub fn is_open(&self) -> bool {
        self.phase == ChoicePhase::Open
    }

    pub fn is_closing(&self) -> bool {
        self.phase == ChoicePhase::Closing
    }

    /// 当前应高亮的选项：`active?.pickedId ?: selectedId`
    /// （`SingleChoiceDropdown.kt:241`、`GlassLanguageMenu.kt:477`）。
    pub fn highlight_id<'a>(&'a self, selected_id: &'a str) -> &'a str {
        self.picked_id.as_deref().unwrap_or(selected_id)
    }

    /// `open()`：`currentlyEnabled && session == null` 才新建会话并展开
    /// （`SingleChoiceDropdown.kt:133-139`、`GlassLanguageMenu.kt:110-112`）。
    pub fn open(&mut self, enabled: bool, option_count: usize) -> bool {
        if !can_open(enabled, option_count) || self.phase != ChoicePhase::Idle {
            return false;
        }
        self.phase = ChoicePhase::Open;
        self.picked_id = None;
        self.completion_queued = false;
        self.popup_composed = false;
        true
    }

    /// `close(pickedId)`：幂等；记录选中并立即返回该 id 作为「先回调选中」的载荷
    /// （`SingleChoiceDropdown.kt:123-131`、`GlassLanguageMenu.kt:206-215`）。
    /// 调用方在 `finish` 之后才收到 `onDismissed`。
    pub fn close(&mut self, picked_id: Option<&str>) -> Option<String> {
        if self.phase != ChoicePhase::Open {
            return None;
        }
        self.picked_id = picked_id.map(|s| s.to_string());
        self.phase = ChoicePhase::Closing;
        self.picked_id.clone()
    }

    /// `completeAfterDisposal`：幂等排队；返回 true 表示本次应完成
    /// （`SingleChoiceDropdown.kt:108-121`）。弹层销毁后的 `dismissed` 载荷即 `picked_id`。
    pub fn complete_after_disposal(&mut self) -> bool {
        if self.completion_queued || self.phase != ChoicePhase::Closing {
            return false;
        }
        self.completion_queued = true;
        true
    }

    /// 弹层销毁后的收尾：回到 Idle，返回给 `onDismissed` 的 id。
    pub fn finish(&mut self) -> Option<String> {
        let picked = self.picked_id.clone();
        *self = Self::idle();
        picked
    }

    /// 选项点击时的守卫（`SingleChoiceDropdown.kt:244-248`）：回调必须绑定创建它的
    /// 会话（`session === active`）、未进入关闭、仍可用且 id 仍在选项里。
    pub fn pick(&mut self, id: &str, enabled: bool, options: &[ChoiceOption]) -> Option<String> {
        if self.phase != ChoicePhase::Open {
            return None;
        }
        if !can_open(enabled, options.len()) {
            return None;
        }
        if !options.iter().any(|option| option.id == id) {
            return None;
        }
        self.close(Some(id))
    }

    /// `LaunchedEffect(canOpen) { if (!canOpen) close(null) }`（`:141-143`）：
    /// 可用性在打开期间变假时自动取消关闭。
    pub fn on_availability_changed(
        &mut self,
        enabled: bool,
        option_count: usize,
    ) -> Option<String> {
        if !can_open(enabled, option_count) && self.phase == ChoicePhase::Open {
            return self.close(None);
        }
        None
    }
}

// ---------------------------------------------------------------------------
// 展开位置（经典 ExposedDropdownMenuPositionProvider 与玻璃 LanguagePopup）
// ---------------------------------------------------------------------------

/// 视口：`window` 为窗口逻辑尺寸，`inset_*` 为安全区（`WindowInsets.safeDrawing`，桌面为 0）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChoiceViewport {
    pub width: f32,
    pub height: f32,
    pub inset_top: f32,
    pub inset_bottom: f32,
    pub inset_left: f32,
    pub inset_right: f32,
}

impl ChoiceViewport {
    pub fn new(width: f32, height: f32) -> Self {
        Self {
            width,
            height,
            inset_top: 0.0,
            inset_bottom: 0.0,
            inset_left: 0.0,
            inset_right: 0.0,
        }
    }
}

/// 展开结果：菜单位置与变换原点（0..1）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChoicePlacement {
    pub rect: Rect,
    pub origin: (f32, f32),
}

/// 经典态菜单宽：`exposedDropdownSize(matchAnchorWidth = true)` 等于锚点宽，
/// 并受 `Menu.kt:2389-2391` `widthIn(min = 112.dp, max = 280.dp)` 约束。
pub fn material_menu_width(anchor_width: f32) -> f32 {
    anchor_width.clamp(MENU_MIN_WIDTH_DP, MENU_MAX_WIDTH_DP)
}

/// 经典态菜单估算高：`DropdownMenuVerticalPadding` 8 × 2 加上分组纵向内边距 2 × 2，
/// 再加上选项数 × 最小项高 44（`Menu.kt:2384`、`MenuDefaults.DropdownMenuGroupContentPadding`、
/// `SegmentedMenuTokens.Item`）。
pub fn material_menu_estimated_height(option_count: usize) -> f32 {
    MENU_VERTICAL_PADDING_DP * 2.0
        + GROUP_PADDING_V_DP * 2.0
        + ITEM_MIN_HEIGHT_DP * option_count as f32
}

/// 经典态菜单定位（`ExposedDropdownMenu.kt:799-906` `ExposedDropdownMenuPositionProvider`）：
/// - 水平候选 `[左对齐锚点左缘, 右对齐锚点右缘, (锚点中心 < 窗口宽/2 ? 贴左 : 贴右)]`，
///   取第一个落在窗口内的候选，否则取最后一个。
/// - 垂直候选 `[锚点下方, 锚点上方, (锚点中心 < 窗口高/2 ? 贴顶边距 : 贴底边距)]`；
///   最后候选若菜单高 ≥ 窗口高 - 2×verticalMargin 则垂直居中，否则夹在
///   `[verticalMargin, 窗口高 - verticalMargin - 菜单高]`。
/// - 变换原点按 `calculateTransformOrigin`（`Menu.kt:2216-2242`）。
pub fn place_material_menu(
    anchor: Rect,
    menu_size: egui::Vec2,
    viewport: ChoiceViewport,
) -> ChoicePlacement {
    let window_w = viewport.width;
    let window_h = viewport.height + viewport.inset_top;
    let margin = MENU_VERTICAL_MARGIN_DP;
    let x_candidates = [
        anchor.min.x,
        anchor.max.x - menu_size.x,
        if anchor.center().x < window_w / 2.0 {
            0.0
        } else {
            window_w - menu_size.x
        },
    ];
    let mut x = x_candidates[2];
    for (index, candidate) in x_candidates.iter().enumerate() {
        let last = index == x_candidates.len() - 1;
        if last || (*candidate >= 0.0 && *candidate + menu_size.x <= window_w) {
            x = *candidate;
            break;
        }
    }
    let y_candidates = [
        anchor.max.y,
        anchor.min.y - menu_size.y,
        if anchor.center().y < window_h / 2.0 {
            margin
        } else {
            window_h - menu_size.y - margin
        },
    ];
    let mut y = y_candidates[2];
    for (index, candidate) in y_candidates.iter().enumerate() {
        let last = index == y_candidates.len() - 1;
        let mut value = *candidate;
        if last {
            value = if menu_size.y >= window_h - 2.0 * margin {
                (window_h - menu_size.y) / 2.0
            } else {
                value.clamp(margin, (window_h - margin - menu_size.y).max(margin))
            };
        }
        if last || (value >= 0.0 && value + menu_size.y <= window_h) {
            y = value;
            break;
        }
    }
    let rect = Rect::from_min_size(Pos2::new(x, y), menu_size);
    let origin = material_transform_origin(anchor, rect);
    ChoicePlacement { rect, origin }
}

/// `calculateTransformOrigin(anchorBounds, menuBounds)`（`Menu.kt:2216-2242`）。
pub fn material_transform_origin(anchor: Rect, menu: Rect) -> (f32, f32) {
    let pivot_x = if menu.min.x >= anchor.max.x {
        0.0
    } else if menu.max.x <= anchor.min.x {
        1.0
    } else if menu.width() == 0.0 {
        0.0
    } else {
        let center = (anchor.min.x.max(menu.min.x) + anchor.max.x.min(menu.max.x)) / 2.0;
        (center - menu.min.x) / menu.width()
    };
    let pivot_y = if menu.min.y >= anchor.max.y {
        0.0
    } else if menu.max.y <= anchor.min.y {
        1.0
    } else if menu.height() == 0.0 {
        0.0
    } else {
        let center = (anchor.min.y.max(menu.min.y) + anchor.max.y.min(menu.max.y)) / 2.0;
        (center - menu.min.y) / menu.height()
    };
    (pivot_x, pivot_y)
}

/// 玻璃态菜单定位（`GlassLanguageMenu.kt:317-339`）：
/// - 左右界 `left = safe.left + 16`、`right = window.width - safe.right - 16`，
///   菜单宽 `min(250, max(1, right - left))`。
/// - `menuX = (anchor.center.x - menu.width/2).clamp(left, max(left, right - menu.width))`。
/// - `menuY = anchor.top.clamp(top, max(top, bottom - menu.height))`，菜单顶与锚点顶对齐，
///   放不下时夹在可视区内（始终从锚点上方开始向下展开，不翻到上方）。
pub fn glass_menu_rect(anchor: Rect, menu_height: f32, viewport: ChoiceViewport) -> Rect {
    let margin = GLASS_WINDOW_MARGIN_DP;
    let left = viewport.inset_left + margin;
    let right = viewport.width - viewport.inset_right - margin;
    let top = viewport.inset_top + margin;
    let bottom = viewport.height - viewport.inset_bottom - margin;
    let width = GLASS_MENU_WIDTH_DP.min((right - left).max(1.0));
    let menu_x = (anchor.center().x - width / 2.0).clamp(left, (right - width).max(left));
    let menu_y = anchor.min.y.clamp(top, (bottom - menu_height).max(top));
    Rect::from_min_size(Pos2::new(menu_x, menu_y), egui::vec2(width, menu_height))
}

/// 玻璃态菜单最大可视高（`GlassLanguageMenu.kt:330` `maxHeight = bottom - top`）。
pub fn glass_menu_max_height(viewport: ChoiceViewport) -> f32 {
    let margin = GLASS_WINDOW_MARGIN_DP;
    (viewport.height - viewport.inset_bottom - margin - viewport.inset_top - margin).max(1.0)
}

/// 玻璃态菜单估算高：上下内边距 20dp + 每行 42dp（`GlassLanguageMenu.kt:334`
/// `20.dp + 42.dp * options.size`）。
pub fn glass_menu_estimated_height(option_count: usize) -> f32 {
    GLASS_MENU_PADDING_DP * 2.0 + GLASS_ROW_MIN_HEIGHT_DP * option_count as f32
}

// ---------------------------------------------------------------------------
// 玻璃态连续弹簧进度与垂直路径（LanguageMenuMotion.kt:95-214）
// ---------------------------------------------------------------------------

/// 二阶阻尼弹簧：`x'' = -k (x - target) - c x'`，`c = 2 * damping * sqrt(k)`，
/// 与 Android `SpringDescription.withDampingRatio(mass = 1, stiffness, ratio)` 同式
/// （`LanguageMenuMotion.kt:208-209`）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChoiceSpring {
    pub value: f64,
    pub velocity: f64,
    pub target: f64,
    pub stiffness: f64,
    pub damping_ratio: f64,
    /// 静止阈值（`SpringState(rest = .0001)`，`GlassPopupMenu.kt:92`）。
    pub rest: f64,
}

impl ChoiceSpring {
    pub fn new(stiffness: f64, damping_ratio: f64) -> Self {
        Self {
            value: 0.0,
            velocity: 0.0,
            target: 0.0,
            stiffness,
            damping_ratio,
            rest: 0.0001,
        }
    }

    pub fn open_spring() -> Self {
        Self::new(GLASS_OPEN_STIFFNESS, GLASS_OPEN_DAMPING)
    }

    pub fn close_spring() -> Self {
        Self::new(GLASS_CLOSE_STIFFNESS, GLASS_CLOSE_DAMPING)
    }

    pub fn spring_to(&mut self, target: f64, stiffness: f64, damping_ratio: f64) {
        self.target = target;
        self.stiffness = stiffness;
        self.damping_ratio = damping_ratio;
    }

    pub fn jump_to(&mut self, value: f64) {
        self.value = value;
        self.velocity = 0.0;
    }

    pub fn is_running(&self) -> bool {
        (self.value - self.target).abs() > self.rest || self.velocity.abs() > self.rest
    }

    /// 按真实秒推进（`progress.tickDelta((now - previous) / 1e9 / durationScale)`，
    /// `LanguageMenuMotion.kt:149-153`）。用解析解（分欠阻尼、临界、过阻尼）保证跨帧精确。
    pub fn tick(&mut self, seconds: f64) {
        if !seconds.is_finite() || seconds <= 0.0 {
            return;
        }
        let k = self.stiffness.max(0.0);
        let c = 2.0 * self.damping_ratio * k.sqrt();
        let x0 = self.value - self.target;
        let v0 = self.velocity;
        if k <= 0.0 {
            self.value += v0 * seconds;
            return;
        }
        let discriminant = c * c - 4.0 * k;
        let (x, v) = if discriminant.abs() < 1e-9 {
            let omega = c / 2.0;
            let decay = (-omega * seconds).exp();
            (
                (x0 + (v0 + omega * x0) * seconds) * decay,
                (v0 - omega * (v0 + omega * x0) * seconds) * decay,
            )
        } else if discriminant > 0.0 {
            let root = discriminant.sqrt();
            let r1 = (-c + root) / 2.0;
            let r2 = (-c - root) / 2.0;
            let c1 = (v0 - r2 * x0) / (r1 - r2);
            let c2 = x0 - c1;
            let e1 = (r1 * seconds).exp();
            let e2 = (r2 * seconds).exp();
            (c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
        } else {
            let alpha = -c / 2.0;
            let omega_d = (k - (c * c) / 4.0).max(0.0).sqrt();
            let a = x0;
            let b = (v0 - alpha * a) / omega_d.max(1e-9);
            let decay = (alpha * seconds).exp();
            let cos = (omega_d * seconds).cos();
            let sin = (omega_d * seconds).sin();
            (
                decay * (a * cos + b * sin),
                decay * (alpha * (a * cos + b * sin) + omega_d * (-a * sin + b * cos)),
            )
        };
        self.value = self.target + x;
        self.velocity = v;
    }

    /// 推进直到静止，返回经过的秒数（`durationScale <= 0` 时直接跳到位，
    /// 对应 `LanguageMenuMotion.finish()`）。
    pub fn settle(&mut self, duration_scale: f64) -> f64 {
        if duration_scale <= 0.0 {
            self.jump_to(self.target);
            return 0.0;
        }
        let step = 1.0 / 240.0;
        let mut elapsed = 0.0;
        while self.is_running() && elapsed < 8.0 {
            self.tick(step);
            elapsed += step;
        }
        self.value = self.target;
        self.velocity = 0.0;
        elapsed
    }
}

/// 打开阶段菜单纵向路径（`LanguageMenuMotion.kt:245-287` `OpenMenuY`，
/// 单位 = 锚点高比例，时间轴秒）。
pub const GLASS_OPEN_MENU_Y: &[f64] = &[
    0.000000000,
    0.006493507,
    0.031298004,
    0.122028066,
    0.047928204,
    0.269918720,
    0.064658704,
    0.422381112,
    0.081388004,
    0.541254812,
    0.098184804,
    0.605767464,
    0.114692204,
    0.613391184,
    0.147950604,
    0.502503299,
    0.164708004,
    0.414810019,
    0.181298804,
    0.323736906,
    0.197970004,
    0.238429025,
    0.214634904,
    0.164305762,
    0.231281004,
    0.103735957,
    0.247953004,
    0.055858869,
    0.264607304,
    0.022662991,
    0.281296604,
    -0.000868851,
    0.297928604,
    -0.015779281,
    0.314583204,
    -0.024096767,
    0.331287604,
    -0.027621448,
    0.347943004,
    -0.027855073,
    0.364606704,
    -0.025990054,
    0.381237104,
    -0.022932138,
    0.397952304,
    -0.019339252,
    0.414640004,
    -0.015665349,
    0.431255104,
    -0.012203319,
    0.447905304,
    -0.009123719,
    0.464588404,
    -0.006507585,
    0.481257904,
    -0.004373534,
    0.497979404,
    -0.002699142,
    0.514585504,
    -0.002801277,
    0.531315104,
    -0.001945907,
    0.547900404,
    -0.001259947,
    0.564643604,
    -0.000731832,
    0.581269904,
    -0.000342290,
    0.597914804,
    -0.000069105,
    0.614580504,
    0.000110244,
    0.631269704,
    0.000216845,
    0.647911804,
    0.000269375,
    0.664610004,
    0.000283625,
    0.681249304,
    0.000272416,
    0.698107304,
    0.000245756,
    0.850000000,
    0.000000000,
];

/// 关闭阶段菜单纵向路径（`LanguageMenuMotion.kt:289-333` `CloseMenuY`）。
pub const GLASS_CLOSE_MENU_Y: &[f64] = &[
    0.000000000,
    0.000000000,
    0.007361226,
    0.067330354,
    0.024005726,
    0.433287987,
    0.040689026,
    0.754730780,
    0.057595526,
    0.922927265,
    0.074038326,
    0.962994718,
    0.090951726,
    0.911774501,
    0.107759426,
    0.802722373,
    0.124008226,
    0.679082403,
    0.140706026,
    0.537709563,
    0.157661426,
    0.417289882,
    0.174036626,
    0.315254237,
    0.191136126,
    0.233032119,
    0.207333726,
    0.169355140,
    0.224010326,
    0.121615167,
    0.240711926,
    0.086764851,
    0.257383226,
    0.061857013,
    0.274051726,
    0.044323537,
    0.290733426,
    0.032080121,
    0.307329626,
    0.023525825,
    0.323998726,
    0.017486721,
    0.340673226,
    0.013136832,
    0.357361126,
    0.009916701,
    0.373996426,
    0.007460394,
    0.390645626,
    0.005535862,
    0.407317626,
    0.003999088,
    0.424031226,
    0.002761163,
    0.440676826,
    0.001765778,
    0.457318326,
    0.000974536,
    0.474038926,
    0.000358493,
    0.490638926,
    -0.000106814,
    0.507307426,
    -0.000443658,
    0.523965626,
    -0.000672813,
    0.540747526,
    -0.000813812,
    0.557332726,
    -0.000884658,
    0.573992826,
    -0.000901497,
    0.590769926,
    -0.000878411,
    0.607291026,
    -0.000827445,
    0.623951126,
    -0.000758418,
    0.640716826,
    -0.000689854,
    0.657315426,
    -0.000596038,
    0.673937426,
    -0.000513293,
    0.690614726,
    -0.000434227,
    0.850000000,
    0.000000000,
];

/// 关闭阶段源卡片纵向路径（`LanguageMenuMotion.kt:335-383` `CloseAnchorY`）。
pub const GLASS_CLOSE_ANCHOR_Y: &[f64] = &[
    0.000000000,
    0.000000000,
    0.007361226,
    -0.000833996,
    0.024005726,
    -0.008777476,
    0.040689026,
    -0.026187755,
    0.057595526,
    -0.054716926,
    0.074038326,
    -0.094907931,
    0.090951726,
    -0.145778908,
    0.107759426,
    -0.205113114,
    0.124008226,
    -0.259675995,
    0.140706026,
    -0.297237256,
    0.157661426,
    -0.317913143,
    0.174036626,
    -0.323307269,
    0.191136126,
    -0.315935664,
    0.207333726,
    -0.298714527,
    0.224010326,
    -0.274567373,
    0.240711926,
    -0.246162689,
    0.257383226,
    -0.215764772,
    0.274051726,
    -0.185175235,
    0.290733426,
    -0.155736004,
    0.307329626,
    -0.128371926,
    0.323998726,
    -0.103653546,
    0.340673226,
    -0.081866783,
    0.357361126,
    -0.063080859,
    0.373996426,
    -0.047208927,
    0.390645626,
    -0.034059734,
    0.407317626,
    -0.023378471,
    0.424031226,
    -0.014878769,
    0.440676826,
    -0.008266053,
    0.457318326,
    -0.003253186,
    0.474038926,
    0.000428070,
    0.490638926,
    0.003021399,
    0.507307426,
    0.004742802,
    0.523965626,
    0.005779346,
    0.540747526,
    0.006290460,
    0.557332726,
    0.006409576,
    0.573992826,
    0.006246267,
    0.590769926,
    0.005889007,
    0.607291026,
    0.005408197,
    0.623951126,
    0.004858181,
    0.640716826,
    0.004280408,
    0.657315426,
    0.003705133,
    0.673937426,
    0.003153869,
    0.690614726,
    0.002640883,
    0.850000000,
    0.000000000,
];

/// C1 插值采样非均匀原生样本（`LanguageMenuMotion.interpolatePath`，`:218-243`）：
/// 端点斜率为零（`i == 0` 与最后一段），段内用首末点斜率的三次 Hermite。
pub fn sample_glass_path(points: &[f64], time: f64, velocity: bool) -> f64 {
    if points.len() < 4 {
        return if velocity {
            0.0
        } else {
            points.get(1).copied().unwrap_or(0.0)
        };
    }
    if !time.is_finite() {
        return if velocity { 0.0 } else { points[1] };
    }
    if time <= points[0] {
        return if velocity { 0.0 } else { points[1] };
    }
    let last = points.len() - 2;
    if time >= points[last] {
        return if velocity { 0.0 } else { points[last + 1] };
    }
    let mut i = 0;
    while i + 2 < last && points[i + 2] <= time {
        i += 2;
    }
    let t0 = points[i];
    let t1 = points[i + 2];
    let y0 = points[i + 1];
    let y1 = points[i + 3];
    let before = i.saturating_sub(2);
    let after = (i + 4).min(last);
    let m0 = if i == 0 {
        0.0
    } else {
        (points[i + 3] - points[before + 1]) / (points[i + 2] - points[before])
    };
    // 相邻段斜率；最后一段没有右邻点，按端点零斜率处理。
    let m1 = if i + 2 == last || after == i + 2 {
        0.0
    } else {
        (points[after + 1] - points[i + 1]) / (points[after] - points[i])
    };
    let dt = (t1 - t0).max(1e-9);
    let s = ((time - t0) / dt).clamp(0.0, 1.0);
    let s2 = s * s;
    let s3 = s2 * s;
    if velocity {
        let ds = 6.0 * s2 - 6.0 * s;
        let dm0 = 3.0 * s2 - 4.0 * s + 1.0;
        let dm1 = 3.0 * s2 - 2.0 * s;
        (ds * y0 + ds * y1 + dm0 * m0 * dt + dm1 * m1 * dt) / dt
    } else {
        let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
        let h10 = s3 - 2.0 * s2 + s;
        let h01 = -2.0 * s3 + 3.0 * s2;
        let h11 = s3 - s2;
        h00 * y0 + h10 * m0 * dt + h01 * y1 + h11 * m1 * dt
    }
}

/// `LanguageMenuMotion` 的完整可测子集：单一弹簧进度 + 时间轴残余修正。
/// 安卓里 `progress` 与 `elapsed` 同时驱动几何（`:95-214`），此处同构。
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceMotion {
    pub progress: ChoiceSpring,
    pub closing: bool,
    pub elapsed: f64,
    menu_correction: f64,
    menu_velocity_correction: f64,
    anchor_correction: f64,
    anchor_velocity_correction: f64,
}

impl Default for ChoiceMotion {
    fn default() -> Self {
        Self::new()
    }
}

impl ChoiceMotion {
    /// `init { progress.springTo(1f, OpenSpring) }`（`:104`）。
    pub fn new() -> Self {
        let mut progress = ChoiceSpring::new(0.0, 0.0);
        progress.jump_to(0.0);
        progress.spring_to(1.0, GLASS_OPEN_STIFFNESS, GLASS_OPEN_DAMPING);
        Self {
            progress,
            closing: false,
            elapsed: 0.0,
            menu_correction: 0.0,
            menu_velocity_correction: 0.0,
            anchor_correction: 0.0,
            anchor_velocity_correction: 0.0,
        }
    }

    /// 已到达静止终值的运动（用于静态截图与 `durationScale <= 0`）。
    pub fn settled(open: bool) -> Self {
        let mut motion = Self::new();
        if !open {
            motion.close();
        }
        motion.finish();
        motion
    }

    fn path_end(&self) -> f64 {
        if self.closing {
            GLASS_CLOSE_MENU_Y[GLASS_CLOSE_MENU_Y.len() - 2]
                .max(GLASS_CLOSE_ANCHOR_Y[GLASS_CLOSE_ANCHOR_Y.len() - 2])
        } else {
            GLASS_OPEN_MENU_Y[GLASS_OPEN_MENU_Y.len() - 2]
        }
    }

    pub fn is_running(&self) -> bool {
        self.progress.is_running() || self.elapsed < self.path_end()
    }

    /// `canRemove: Boolean get() = closing && !isRunning`（`:113`）。
    pub fn can_remove(&self) -> bool {
        self.closing && !self.is_running()
    }

    /// Popup output ends at the optical epsilon, independently of morph paths.
    pub fn popup_can_remove(&self) -> bool {
        self.closing
            && (!self.progress.is_running()
                || glass_menu_exit_output_gone(self.progress.value, self.progress.velocity))
    }

    /// `alpha: Float get() = progress.value.coerceIn(0f, 1f)`（`:116`）。
    pub fn alpha(&self) -> f32 {
        self.progress.value.clamp(0.0, 1.0) as f32
    }

    /// `anchorContentAlpha`（`:117`）：`((1 - p) / 0.65).clamp(0, 1)`。
    pub fn anchor_content_alpha(&self) -> f32 {
        ((1.0 - self.progress.value) / 0.65).clamp(0.0, 1.0) as f32
    }

    /// `sourceMaterialAlpha`（`:119`）：关闭时 `1 - anchorContentAlpha`，否则 1。
    pub fn source_material_alpha(&self) -> f32 {
        if self.closing {
            1.0 - self.anchor_content_alpha()
        } else {
            1.0
        }
    }

    fn correction(value: f64, velocity: f64, elapsed: f64) -> f64 {
        (value * (1.0 + 20.0 * elapsed) + velocity * elapsed) * (-20.0 * elapsed).exp()
    }

    fn residual(&self, menu: bool) -> f64 {
        if !self.closing && !menu {
            return 0.0;
        }
        let curve = if !self.closing {
            GLASS_OPEN_MENU_Y
        } else if menu {
            GLASS_CLOSE_MENU_Y
        } else {
            GLASS_CLOSE_ANCHOR_Y
        };
        let base = sample_glass_path(curve, self.elapsed, false);
        if !self.closing {
            base
        } else {
            base + Self::correction(
                if menu {
                    self.menu_correction
                } else {
                    self.anchor_correction
                },
                if menu {
                    self.menu_velocity_correction
                } else {
                    self.anchor_velocity_correction
                },
                self.elapsed,
            )
        }
    }

    fn residual_velocity(&self, menu: bool) -> f64 {
        if !self.closing && !menu {
            return 0.0;
        }
        let curve = if !self.closing {
            GLASS_OPEN_MENU_Y
        } else if menu {
            GLASS_CLOSE_MENU_Y
        } else {
            GLASS_CLOSE_ANCHOR_Y
        };
        sample_glass_path(curve, self.elapsed, true)
    }

    /// `close()`（`:134-147`）：记下当前残余位移与速度，切到关闭曲线并重设弹簧。
    pub fn close(&mut self) {
        if self.closing {
            return;
        }
        let current_menu = self.residual(true);
        let current_anchor = self.residual(false);
        let menu_velocity = self.residual_velocity(true);
        let anchor_velocity = self.residual_velocity(false);
        self.closing = true;
        self.elapsed = 0.0;
        self.menu_correction = current_menu - sample_glass_path(GLASS_CLOSE_MENU_Y, 0.0, false);
        self.anchor_correction =
            current_anchor - sample_glass_path(GLASS_CLOSE_ANCHOR_Y, 0.0, false);
        self.menu_velocity_correction =
            menu_velocity - sample_glass_path(GLASS_CLOSE_MENU_Y, 0.0, true);
        self.anchor_velocity_correction =
            anchor_velocity - sample_glass_path(GLASS_CLOSE_ANCHOR_Y, 0.0, true);
        self.progress
            .spring_to(0.0, GLASS_CLOSE_STIFFNESS, GLASS_CLOSE_DAMPING);
    }

    /// `tick(seconds)`（`:149-153`）。
    pub fn tick(&mut self, seconds: f64) {
        if !seconds.is_finite() || seconds <= 0.0 {
            return;
        }
        self.elapsed += seconds;
        self.progress.tick(seconds);
    }

    /// `finish()`（`:155-161`）：跳到终值并清空残余。
    pub fn finish(&mut self) {
        self.progress.jump_to(if self.closing { 0.0 } else { 1.0 });
        self.elapsed = self.path_end();
        self.menu_correction = 0.0;
        self.menu_velocity_correction = 0.0;
        self.anchor_correction = 0.0;
        self.anchor_velocity_correction = 0.0;
    }
}

/// `LanguageMenuGeometry`（`LanguageMenuMotion.kt:384-400`）：材质矩形、内容矩形、
/// 源卡片矩形与卡片内容缩放。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChoiceMorphGeometry {
    /// 材质轮廓（菜单玻璃底）。
    pub material: Rect,
    /// 内容矩形（被裁到材质轮廓内）。
    pub content: Rect,
    /// 变形中的源卡片矩形。
    pub anchor: Rect,
    /// 源卡片内容缩放（`anchorWidth / anchor.width`）。
    pub anchor_content_scale: f32,
}

impl ChoiceMorphGeometry {
    /// `carrier: Rect`（`:392-400`）：两者并集向外取整。
    pub fn carrier(&self) -> Rect {
        Rect::from_min_max(
            Pos2::new(
                self.anchor.min.x.min(self.material.min.x).floor(),
                self.anchor.min.y.min(self.material.min.y).floor(),
            ),
            Pos2::new(
                self.anchor.max.x.max(self.material.max.x).ceil(),
                self.anchor.max.y.max(self.material.max.y).ceil(),
            ),
        )
    }
}

/// `LanguageMenuMotion.geometry(anchor, menu)`（`:164-192`）。
pub fn glass_morph_geometry(
    anchor: Rect,
    menu: Rect,
    motion: &ChoiceMotion,
) -> ChoiceMorphGeometry {
    let p = motion.progress.value;
    let small_menu = anchor.height() as f64 / 2.0;
    let width = (small_menu + (menu.width() as f64 - small_menu) * p).max(1.0);
    let material_height =
        (width * (1.0 + (menu.height() as f64 / menu.width().max(1.0) as f64 - 1.0) * p)).max(1.0);
    let content_scale = width / menu.width().max(1.0) as f64;
    let content_height = menu.height() as f64 * content_scale;
    let cx = anchor.center().x as f64 + (menu.center().x as f64 - anchor.center().x as f64) * p;
    let small_top = anchor.center().y as f64 - small_menu / 2.0;
    let y = small_top
        + (menu.min.y as f64 - small_top) * p
        + motion.residual(true) * anchor.height() as f64;
    let anchor_height = (anchor.height() as f64 * (1.0 - 0.75 * p)).max(1.0);
    let anchor_aspect = anchor.width() as f64 / anchor.height().max(1.0) as f64
        + (1.0 - anchor.width() as f64 / anchor.height().max(1.0) as f64) * p;
    let anchor_width = (anchor_height * anchor_aspect).max(1.0);
    let anchor_y = anchor.min.y as f64
        + anchor.height() as f64 * (41.25 / GLASS_CARD_MIN_TITLED_DP as f64) * p
        + motion.residual(false) * anchor.height() as f64;
    let anchor_rect = Rect::from_min_max(
        Pos2::new(
            (anchor.center().x as f64 - anchor_width / 2.0) as f32,
            anchor_y as f32,
        ),
        Pos2::new(
            (anchor.center().x as f64 + anchor_width / 2.0) as f32,
            (anchor_y + anchor_height) as f32,
        ),
    );
    ChoiceMorphGeometry {
        material: Rect::from_min_max(
            Pos2::new((cx - width / 2.0) as f32, y as f32),
            Pos2::new((cx + width / 2.0) as f32, (y + material_height) as f32),
        ),
        content: Rect::from_min_max(
            Pos2::new((cx - width / 2.0) as f32, y as f32),
            Pos2::new((cx + width / 2.0) as f32, (y + content_height) as f32),
        ),
        anchor: anchor_rect,
        anchor_content_scale: (anchor_width / anchor.width().max(1.0) as f64) as f32,
    }
}

/// `sourceReadyForHandoff`（`:194-206`）：关闭时源卡片是否已恢复为原尺寸。
/// 返回是否已可交还源卡片（`anchorContentAlpha >= 254/255`、
/// `sourceMaterialAlpha <= 1/255`、卡片绘制矩形四边误差均 ≤ `one_pixel`）。
pub fn glass_source_ready_for_handoff(
    anchor: Rect,
    menu: Rect,
    motion: &ChoiceMotion,
    one_pixel: f32,
) -> bool {
    if !motion.closing || !one_pixel.is_finite() || one_pixel <= 0.0 {
        return false;
    }
    if motion.anchor_content_alpha() < 254.0 / 255.0 || motion.source_material_alpha() > 1.0 / 255.0
    {
        return false;
    }
    let geometry = glass_morph_geometry(anchor, menu, motion);
    let half_w = anchor.width() * geometry.anchor_content_scale / 2.0;
    let half_h = anchor.height() * geometry.anchor_content_scale / 2.0;
    let painted = Rect::from_center_size(
        geometry.anchor.center(),
        egui::vec2(half_w * 2.0, half_h * 2.0),
    );
    [
        (painted.min.x - anchor.min.x).abs(),
        (painted.min.y - anchor.min.y).abs(),
        (painted.max.x - anchor.max.x).abs(),
        (painted.max.y - anchor.max.y).abs(),
    ]
    .iter()
    .all(|error| *error <= one_pixel)
}

/// `glassMenuExitOutputGone(progress, velocity)`（`GlassPopupMenu.kt:56-58`）。
pub fn glass_menu_exit_output_gone(progress: f64, velocity: f64) -> bool {
    progress.is_finite()
        && velocity.is_finite()
        && progress <= GLASS_EXIT_EPSILON
        && velocity <= 0.0
}

/// `GlassPopupMenu` 图层参数：`scale = .1 + .9 * progress`、`alpha = progress`
/// （`GlassPopupMenu.kt:158-164`）。
pub fn glass_popup_layer(progress: f64) -> (f32, f32) {
    let clamped = progress.clamp(0.0, 1.0);
    let scale = 0.1 + 0.9 * progress.max(0.0);
    (scale as f32, clamped as f32)
}

/// `TransformOrigin`（`GlassPopupMenu.kt:140-145`）：水平取锚点中心在菜单内的比例；
/// 垂直在锚点下方为 0，上方为 1，否则取锚点中心在菜单内的比例。
pub fn glass_popup_origin(anchor: Rect, menu: Rect) -> (f32, f32) {
    let x = ((anchor.center().x - menu.min.x) / menu.width().max(1.0)).clamp(0.0, 1.0);
    let y = if menu.min.y >= anchor.max.y {
        0.0
    } else if menu.max.y <= anchor.min.y {
        1.0
    } else {
        ((anchor.center().y - menu.min.y) / menu.height().max(1.0)).clamp(0.0, 1.0)
    };
    (x, y)
}

// ---------------------------------------------------------------------------
// 颜色辅助
// ---------------------------------------------------------------------------

fn with_alpha(color: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

/// 经典态字段颜色 `(容器色, 内容色)`：启用 `secondaryContainer / onSecondaryContainer`；
/// 禁用 `onSurface 12% / onSurface 38%`（`FilledTonalButtonTokens`）。
pub fn material_field_colors(scheme: &WakeUpColorScheme, enabled: bool) -> (Color32, Color32) {
    if enabled {
        (scheme.secondary_container, scheme.on_secondary_container)
    } else {
        (
            with_alpha(scheme.on_surface, DISABLED_CONTAINER_ALPHA),
            with_alpha(scheme.on_surface, DISABLED_ALPHA),
        )
    }
}

/// 经典态菜单容器色 `surfaceContainer`（`MenuTokens.ContainerColor`）。
pub fn material_menu_container(scheme: &WakeUpColorScheme) -> Color32 {
    scheme.surface_container
}

/// 经典态菜单分组容器色 `surfaceContainerLow`（`SegmentedMenuTokens.ContainerColor`）。
pub fn material_group_container(scheme: &WakeUpColorScheme) -> Color32 {
    scheme.surface_container_low
}

/// 经典态菜单项颜色 `(容器色, 文本色)`：选中 `tertiaryContainer / onTertiaryContainer`，
/// 未选中 `surfaceContainerLow / onSurface`；禁用时文本 `onSurface 38%`、容器保持未选色
/// （`StandardMenuTokens`、`MenuDefaults.selectableItemColors`）。
pub fn material_item_colors(
    scheme: &WakeUpColorScheme,
    selected: bool,
    enabled: bool,
) -> (Color32, Color32) {
    if !enabled {
        return (
            scheme.surface_container_low,
            with_alpha(scheme.on_surface, DISABLED_ALPHA),
        );
    }
    if selected {
        (scheme.tertiary_container, scheme.on_tertiary_container)
    } else {
        (scheme.surface_container_low, scheme.on_surface)
    }
}

/// 经典态菜单项四角圆角（`MenuDefaults.itemShape` / `MenuItemShapes`）。
/// 返回 `[top_left, top_right, bottom_right, bottom_left]`：
/// - 选中：四角统一 `ItemSelectedShape` 12dp；
/// - 未选中且多选：首项上 12 下 4，末项上 4 下 12，中间 4dp；
/// - 未选中且单选：四角 4dp。
pub fn material_item_corners(selected: bool, index: usize, count: usize) -> [f32; 4] {
    if selected {
        return [ITEM_SELECTED_CORNER_DP; 4];
    }
    if count <= 1 {
        return [ITEM_UNSELECTED_CORNER_DP; 4];
    }
    if index == 0 {
        [
            ITEM_EDGE_CORNER_DP,
            ITEM_EDGE_CORNER_DP,
            ITEM_INNER_CORNER_DP,
            ITEM_INNER_CORNER_DP,
        ]
    } else if index == count - 1 {
        [
            ITEM_INNER_CORNER_DP,
            ITEM_INNER_CORNER_DP,
            ITEM_EDGE_CORNER_DP,
            ITEM_EDGE_CORNER_DP,
        ]
    } else {
        [ITEM_UNSELECTED_CORNER_DP; 4]
    }
}

/// 玻璃态源卡片容器色：标题空 `surfaceContainerHighest`，有标题 `surfaceContainer`
/// （`GlassLanguageMenu.kt:273`）。
pub fn glass_card_container(scheme: &WakeUpColorScheme, title_empty: bool) -> Color32 {
    if title_empty {
        scheme.surface_container_highest
    } else {
        scheme.surface_container
    }
}

/// 玻璃态菜单静态底色：非玻璃宿主用 `surfaceContainerHigh` 兜底
/// （`GlassLanguageMenu.kt:452`）；真实玻璃材质由宿主提供，静态截图用兜底色。
pub fn glass_menu_container(scheme: &WakeUpColorScheme) -> Color32 {
    scheme.surface_container_high
}

/// 玻璃态菜单行文字色 `onSurface`（`GlassLanguageMenu.kt:486`），源卡片值色
/// `onSurfaceVariant`（`:284`），对勾色 `onSurface`（`:485`）。
pub fn glass_row_text_color(scheme: &WakeUpColorScheme) -> Color32 {
    scheme.on_surface
}

pub fn glass_card_value_color(scheme: &WakeUpColorScheme) -> Color32 {
    scheme.on_surface_variant
}

pub fn glass_check_color(scheme: &WakeUpColorScheme) -> Color32 {
    scheme.on_surface
}

/// 玻璃态行悬停底色：`onSurface` 8% 透明（`:473`）。
pub fn glass_hover_color(scheme: &WakeUpColorScheme) -> Color32 {
    with_alpha(scheme.on_surface, GLASS_HOVER_ALPHA)
}

// ---------------------------------------------------------------------------
// 文本与图标绘制辅助
// ---------------------------------------------------------------------------

/// 单行文本绘制：`halign` 为 0 左对齐、0.5 居中、1 右对齐（相对于 `rect` 横向）。
/// 返回文本实际占用的矩形（用于命中与单测）。
fn paint_single_line(
    painter: &egui::Painter,
    rect: Rect,
    text: &str,
    format: egui::TextFormat,
    align: f32,
) -> Rect {
    let color = format.color;
    let mut job = egui::text::LayoutJob::single_section(text.to_string(), format);
    job.wrap.max_width = rect.width().max(0.0);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = painter.layout_job(job);
    let pos = Pos2::new(
        rect.min.x + (rect.width() - galley.size().x) * align,
        rect.center().y - galley.size().y / 2.0,
    );
    let size = galley.size();
    painter.galley(pos, galley, color);
    Rect::from_min_size(pos, size)
}

fn paint_rotated_icon(
    painter: &egui::Painter,
    icon: &icons::Icon,
    rect: Rect,
    tint: Color32,
    rotated: bool,
) {
    if !rotated {
        icons::paint_icon(painter, icon, rect, tint);
        return;
    }
    let mut mesh = icons::icon_mesh(icon, rect, tint);
    let center = rect.center();
    for vertex in &mut mesh.vertices {
        let v = vertex.pos - center;
        vertex.pos = center + egui::vec2(-v.x, -v.y);
    }
    painter.add(egui::Shape::mesh(mesh));
}

// ---------------------------------------------------------------------------
// 经典态绘制：字段
// ---------------------------------------------------------------------------

/// 标题布局：返回标题占用的矩形（`title` 为空时返回零高矩形）。
fn paint_title(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, title: &str) -> Rect {
    if title.is_empty() {
        return Rect::from_min_size(ui.cursor().min, egui::vec2(0.0, 0.0));
    }
    let width = ui.available_width().max(0.0);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, crate::theme::type_scale::line_height(TITLE_TOKEN)),
        egui::Sense::hover(),
    );
    let mut format = text_format(TITLE_TOKEN);
    format.color = if TITLE_COLOR_IS_ON_SURFACE {
        scheme.on_surface
    } else {
        scheme.on_surface_variant
    };
    paint_single_line(ui.painter(), rect, title, format, 0.0);
    rect
}

/// 字段内文本与图标的矩形：文本靠左、尾部图标靠右，间距 8dp，水平内边距 24dp。
/// 返回 `(文本矩形, 图标矩形)`。
pub fn material_field_slots(rect: Rect) -> (Rect, Rect) {
    let inner = rect.shrink2(egui::vec2(FIELD_PADDING_H_DP, FIELD_PADDING_V_DP));
    let icon = Rect::from_min_size(
        Pos2::new(
            inner.max.x - FIELD_ICON_SIZE_DP,
            inner.center().y - FIELD_ICON_SIZE_DP / 2.0,
        ),
        egui::vec2(FIELD_ICON_SIZE_DP, FIELD_ICON_SIZE_DP),
    );
    let text = Rect::from_min_max(
        inner.min,
        Pos2::new(icon.min.x - FIELD_ICON_SPACING_DP, inner.max.y),
    );
    (text, icon)
}

/// 经典字段整体绘制（标题 + `FilledTonalButton`）。返回字段矩形与点击响应。
/// 不含弹层；展开时尾部图标旋转 180°（`ExposedDropdownMenu.kt:462-464`）。
pub fn paint_material_field(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    title: &str,
    label: &str,
    enabled: bool,
    expanded: bool,
) -> (Rect, egui::Response) {
    paint_title(ui, scheme, title);
    if !title.is_empty() {
        ui.add_space(TITLE_SPACING_DP);
    }
    let width = ui.available_width().max(0.0);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, FIELD_HEIGHT_DP), sense);
    let (container, content) = material_field_colors(scheme, enabled);
    let radius = if FIELD_CAPSULE {
        rect.height() / 2.0
    } else {
        MENU_CORNER_DP
    };
    ui.painter().rect_filled(rect, radius, container);
    let (text_rect, icon_rect) = material_field_slots(rect);
    paint_rotated_icon(
        ui.painter(),
        &icons::ARROW_DROP_DOWN_FILLED,
        icon_rect,
        content,
        expanded,
    );
    let mut format = text_format(FIELD_TEXT_TOKEN);
    format.color = content;
    paint_single_line(ui.painter(), text_rect, label, format, 0.0);
    (rect, response)
}

// ---------------------------------------------------------------------------
// 经典态绘制：菜单
// ---------------------------------------------------------------------------

fn corner_radius_of(corners: [f32; 4]) -> egui::CornerRadius {
    egui::CornerRadius {
        nw: corners[0].round().clamp(0.0, 255.0) as u8,
        ne: corners[1].round().clamp(0.0, 255.0) as u8,
        se: corners[2].round().clamp(0.0, 255.0) as u8,
        sw: corners[3].round().clamp(0.0, 255.0) as u8,
    }
}

/// 经典菜单单个选项绘制（不消费点击，供静态帧与单测使用）。
pub fn paint_material_item(
    ui: &egui::Ui,
    scheme: &WakeUpColorScheme,
    rect: Rect,
    text: &str,
    selected: bool,
    enabled: bool,
    corners: [f32; 4],
) {
    let (container, content) = material_item_colors(scheme, selected, enabled);
    ui.painter()
        .rect_filled(rect, corner_radius_of(corners), container);
    let inner = rect.shrink2(egui::vec2(ITEM_PADDING_H_DP, ITEM_PADDING_V_DP));
    let mut format = text_format(ITEM_TEXT_TOKEN);
    format.color = content;
    paint_single_line(ui.painter(), inner, text, format, 0.0);
}

/// 经典菜单布局：只算矩形，不绘制。返回菜单外框与逐项矩形。
/// 外层容器纵向内边距 8dp；单组 16dp 圆角、组内纵向 2dp；
/// 选项外层水平内边距 4dp、每项最小高 44dp。
pub fn material_menu_layout(rect: Rect, option_count: usize) -> (Rect, Vec<Rect>) {
    let menu = rect;
    let group = Rect::from_min_max(
        Pos2::new(menu.min.x, menu.min.y + MENU_VERTICAL_PADDING_DP),
        Pos2::new(menu.max.x, menu.max.y - MENU_VERTICAL_PADDING_DP),
    );
    let mut items = Vec::with_capacity(option_count);
    let mut y = group.min.y + GROUP_PADDING_V_DP;
    for _ in 0..option_count {
        items.push(Rect::from_min_max(
            Pos2::new(menu.min.x + ITEM_OUTER_PADDING_H_DP, y),
            Pos2::new(menu.max.x - ITEM_OUTER_PADDING_H_DP, y + ITEM_MIN_HEIGHT_DP),
        ));
        y += ITEM_MIN_HEIGHT_DP;
    }
    (group, items)
}

/// 经典菜单整体绘制：返回菜单外框矩形与每项矩形（供点击命中与单测）。
/// `rect` 由调用方按 `place_material_menu` 定位，宽 = `material_menu_width`。
pub fn paint_material_menu(
    ui: &egui::Ui,
    scheme: &WakeUpColorScheme,
    rect: Rect,
    options: &[ChoiceOption],
    selected_id: &str,
    enabled: bool,
) -> Vec<Rect> {
    let painter = ui.painter();
    painter.rect_filled(rect, MENU_CORNER_DP, material_menu_container(scheme));
    let (group_rect, item_rects) = material_menu_layout(rect, options.len());
    painter.rect_filled(
        group_rect,
        GROUP_CORNER_DP,
        material_group_container(scheme),
    );
    for (index, (item_rect, option)) in item_rects.iter().zip(options.iter()).enumerate() {
        let corners = material_item_corners(option.id == selected_id, index, options.len());
        paint_material_item(
            ui,
            scheme,
            *item_rect,
            &option.label,
            option.id == selected_id,
            enabled,
            corners,
        );
    }
    item_rects
}

// ---------------------------------------------------------------------------
// 玻璃态绘制：源卡片
// ---------------------------------------------------------------------------

/// 玻璃源卡片布局：返回卡片外框矩形、标题矩形、值行矩形与箭头矩形。
/// 对应 `ChoiceCardContent`（`GlassLanguageMenu.kt:266-288`）：
/// - 标题空：最小高 48dp，内边距 横 12 / 纵 10，值行占满宽度；
/// - 有标题：最小高 154/3 dp，内边距 横 16 / 纵 16，标题行高 50/3 sp，
///   标题右侧间隔 12dp，值行最大宽 180dp，标题与值行间距 8dp；
/// - 值行与箭头间距 4dp，箭头 16dp；值文本靠右（`Arrangement.spacedBy(4.dp, Alignment.End)`）。
pub fn glass_card_layout(rect: Rect, title_empty: bool) -> (Rect, Option<Rect>, Rect, Rect) {
    let (pad_h, pad_v) = if title_empty {
        (GLASS_CARD_PAD_COMPACT_H_DP, GLASS_CARD_PAD_COMPACT_V_DP)
    } else {
        (GLASS_CARD_PAD_TITLED_H_DP, GLASS_CARD_PAD_TITLED_V_DP)
    };
    let inner = rect.shrink2(egui::vec2(pad_h, pad_v));
    if title_empty {
        let chevron = Rect::from_min_size(
            Pos2::new(
                inner.max.x - GLASS_CARD_CHEVRON_DP,
                inner.center().y - GLASS_CARD_CHEVRON_DP / 2.0,
            ),
            egui::vec2(GLASS_CARD_CHEVRON_DP, GLASS_CARD_CHEVRON_DP),
        );
        let value_row = Rect::from_min_max(
            inner.min,
            Pos2::new(chevron.min.x - GLASS_CARD_VALUE_GAP_DP, inner.max.y),
        );
        return (rect, None, value_row, chevron);
    }
    let title_rect = Rect::from_min_size(
        inner.min,
        egui::vec2(
            (inner.width() - GLASS_CARD_TITLE_END_DP).max(0.0),
            GLASS_CARD_TITLE_LINE_HEIGHT,
        ),
    );
    let value_row_max_width = inner.width().min(180.0);
    let value_top = inner.min.y + GLASS_CARD_TITLE_LINE_HEIGHT + GLASS_CARD_ROW_SPACING_DP;
    let value_bottom = (inner.max.y).max(value_top + GLASS_CARD_VALUE_LINE_HEIGHT);
    let value_left = inner.max.x - value_row_max_width;
    let chevron = Rect::from_min_size(
        Pos2::new(
            inner.max.x - GLASS_CARD_CHEVRON_DP,
            (value_top + value_bottom) / 2.0 - GLASS_CARD_CHEVRON_DP / 2.0,
        ),
        egui::vec2(GLASS_CARD_CHEVRON_DP, GLASS_CARD_CHEVRON_DP),
    );
    let value_row = Rect::from_min_max(
        Pos2::new(value_left, value_top),
        Pos2::new(chevron.min.x - GLASS_CARD_VALUE_GAP_DP, value_bottom),
    );
    (rect, Some(title_rect), value_row, chevron)
}

/// 玻璃源卡片高度：`heightIn(min = ...)` 与内容高度的较大者
/// （`GlassLanguageMenu.kt:270-271`、`:273-284`）。
pub fn glass_card_height(title_empty: bool) -> f32 {
    if title_empty {
        GLASS_CARD_MIN_COMPACT_DP
            .max(GLASS_CARD_PAD_COMPACT_V_DP * 2.0 + GLASS_CARD_VALUE_LINE_HEIGHT)
    } else {
        GLASS_CARD_MIN_TITLED_DP.max(
            GLASS_CARD_PAD_TITLED_V_DP * 2.0
                + GLASS_CARD_TITLE_LINE_HEIGHT
                + GLASS_CARD_ROW_SPACING_DP
                + GLASS_CARD_VALUE_LINE_HEIGHT,
        )
    }
}

/// 玻璃源卡片绘制。`alpha` 为卡片整体不透明度（打开动画期间 `anchorContentAlpha` 降到 0）。
/// 返回卡片矩形。
pub fn paint_glass_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    rect: Rect,
    title: &str,
    label: &str,
    alpha: f32,
) -> Rect {
    let title_empty = title.is_empty();
    let (_, title_rect, value_row, chevron) = glass_card_layout(rect, title_empty);
    let painter = ui.painter();
    let container = with_alpha(glass_card_container(scheme, title_empty), alpha);
    painter.rect_filled(rect, GLASS_CARD_CORNER_DP, container);
    if let Some(title_rect) = title_rect {
        let mut format = text_format(TITLE_TOKEN);
        format.color = with_alpha(scheme.on_surface, alpha);
        format.line_height = Some(GLASS_CARD_TITLE_LINE_HEIGHT);
        paint_single_line(painter, title_rect, title, format, 0.0);
    }
    let value_color = with_alpha(glass_card_value_color(scheme), alpha);
    let mut format = text_format(TypeToken::BodyLarge);
    format.color = value_color;
    format.line_height = Some(GLASS_CARD_VALUE_LINE_HEIGHT);
    paint_single_line(painter, value_row, label, format, 1.0);
    paint_rotated_icon(
        painter,
        &icons::EXPAND_MORE_OUTLINED,
        chevron,
        value_color,
        false,
    );
    rect
}

/// 玻璃源卡片整体：分配高度、绘制、返回卡片矩形与点击响应。
/// 安卓里卡片在会话打开期间不可点击（`enabled && options.isNotEmpty() && session == null`）。
pub fn paint_glass_field(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    title: &str,
    label: &str,
    enabled: bool,
    session_open: bool,
) -> (Rect, egui::Response) {
    paint_glass_field_with_alpha(ui, scheme, title, label, enabled, session_open, 1.0)
}

/// 玻璃源卡片整体，透明度只影响绘制，不改变尺寸与点击响应。
pub fn paint_glass_field_with_alpha(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    title: &str,
    label: &str,
    enabled: bool,
    session_open: bool,
    alpha: f32,
) -> (Rect, egui::Response) {
    let width = ui.available_width().max(0.0);
    let height = glass_card_height(title.is_empty());
    let clickable = enabled && !session_open;
    let sense = if clickable {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), sense);
    paint_glass_card(ui, scheme, rect, title, label, alpha);
    (rect, response)
}

// ---------------------------------------------------------------------------
// 玻璃态绘制：菜单
// ---------------------------------------------------------------------------

/// 玻璃菜单布局：返回菜单内每行的矩形（按选项顺序）。行高最小 42dp，
/// 菜单纵向内边距 10dp，行内边距 start 3 / end 12 / 上下 8；行宽撑满菜单内宽。
pub fn glass_menu_layout(menu: Rect, option_count: usize) -> Vec<Rect> {
    let inner = menu.shrink2(egui::vec2(GLASS_MENU_PADDING_DP, GLASS_MENU_PADDING_DP));
    let mut rows = Vec::with_capacity(option_count);
    let mut y = inner.min.y;
    for _ in 0..option_count {
        rows.push(Rect::from_min_max(
            Pos2::new(inner.min.x, y),
            Pos2::new(inner.max.x, y + GLASS_ROW_MIN_HEIGHT_DP),
        ));
        y += GLASS_ROW_MIN_HEIGHT_DP;
    }
    rows
}

/// 单行内容槽位：`(对勾槽矩形, 文字矩形)`。对勾槽宽 30dp，对勾 17dp 居中；
/// 文字位于槽右侧，垂直居中。
pub fn glass_row_slots(row: Rect) -> (Rect, Rect) {
    let inner = Rect::from_min_max(
        Pos2::new(
            row.min.x + GLASS_ROW_START_DP,
            row.min.y + GLASS_ROW_VERTICAL_DP,
        ),
        Pos2::new(
            row.max.x - GLASS_ROW_END_DP,
            row.max.y - GLASS_ROW_VERTICAL_DP,
        ),
    );
    let check_slot = Rect::from_min_size(
        Pos2::new(inner.min.x, inner.center().y - GLASS_CHECK_SLOT_DP / 2.0),
        egui::vec2(GLASS_CHECK_SLOT_DP, GLASS_CHECK_SLOT_DP),
    );
    let text = Rect::from_min_max(Pos2::new(check_slot.max.x, inner.min.y), inner.max);
    (check_slot, text)
}

/// 玻璃菜单绘制（静态、无动画）：`rect` 为菜单外框，选中项由 `selected_id` 决定，
/// `hovered` 为悬停行索引（可选）。返回每行命中矩形，行矩形与 `glass_menu_layout` 一致。
pub fn paint_glass_menu(
    ui: &egui::Ui,
    scheme: &WakeUpColorScheme,
    rect: Rect,
    options: &[ChoiceOption],
    selected_id: &str,
    hovered: Option<usize>,
) -> Vec<Rect> {
    let painter = ui.painter().with_clip_rect(rect);
    paint_menu_carrier(ui, scheme, rect);
    let rows = glass_menu_layout(rect, options.len());
    for (index, (row, option)) in rows.iter().zip(options.iter()).enumerate() {
        if hovered == Some(index) {
            painter.rect_filled(*row, row.height() / 2.0, glass_hover_color(scheme));
        }
        let (check_slot, text_rect) = glass_row_slots(*row);
        if option.id == selected_id {
            let check = Rect::from_center_size(
                check_slot.center(),
                egui::vec2(GLASS_CHECK_SIZE_DP, GLASS_CHECK_SIZE_DP),
            );
            paint_rotated_icon(
                &painter,
                &icons::CHECK_OUTLINED,
                check,
                glass_check_color(scheme),
                false,
            );
        }
        let mut format = text_format(TypeToken::BodyLarge);
        format.font_id.size = GLASS_ROW_FONT_SIZE;
        format.line_height = Some(GLASS_ROW_LINE_HEIGHT);
        format.color = glass_row_text_color(scheme);
        paint_single_line(&painter, text_rect, &option.label, format, 0.0);
    }
    rows
}

/// 玻璃菜单命中测试：返回被点击的行索引（`hit` 落在某行内且该行可用时）。
pub fn glass_menu_hit(
    menu: Rect,
    option_count: usize,
    point: Pos2,
    enabled: bool,
) -> Option<usize> {
    if !enabled || !menu.contains(point) {
        return None;
    }
    glass_menu_layout(menu, option_count)
        .iter()
        .position(|row| row.contains(point))
}

// ---------------------------------------------------------------------------
// 高层入口（组件级绘制，便于 golden 场景与未来页面复用）
// ---------------------------------------------------------------------------

/// 经典态组件绘制结果：字段矩形、点击响应、若展开则为菜单位置与选项矩形的元组。
pub struct MaterialDropdownResult {
    pub field_rect: Rect,
    pub field_response: egui::Response,
    pub menu: Option<MaterialMenuResult>,
}

pub struct MaterialMenuResult {
    pub rect: Rect,
    pub origin: (f32, f32),
    pub items: Vec<Rect>,
}

/// 经典态一次性绘制（标题 + 字段 + 可选展开菜单）。不消费点击结果，
/// 交互由调用方根据 `field_response.clicked()` 与 `items` 自行处理。
/// 展开菜单用 `place_material_menu` 在 `viewport` 内定位，宽按锚点宽夹在 112..280dp。
pub fn paint_material_dropdown(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    viewport: ChoiceViewport,
    title: &str,
    label: &str,
    options: &[ChoiceOption],
    selected_id: &str,
    enabled: bool,
    expanded: bool,
) -> MaterialDropdownResult {
    let (field_rect, field_response) = paint_material_field(
        ui,
        scheme,
        title,
        label,
        enabled && !options.is_empty(),
        expanded,
    );
    let menu = if expanded {
        let width = material_menu_width(field_rect.width());
        let height = material_menu_estimated_height(options.len());
        let placement = place_material_menu(field_rect, egui::vec2(width, height), viewport);
        let items = paint_material_menu(ui, scheme, placement.rect, options, selected_id, enabled);
        Some(MaterialMenuResult {
            rect: placement.rect,
            origin: placement.origin,
            items,
        })
    } else {
        None
    };
    MaterialDropdownResult {
        field_rect,
        field_response,
        menu,
    }
}

/// 玻璃态组件绘制结果。
pub struct GlassDropdownResult {
    pub card_rect: Rect,
    pub card_response: egui::Response,
    pub menu: Option<GlassMenuResult>,
}

pub struct GlassMenuResult {
    pub rect: Rect,
    pub rows: Vec<Rect>,
}

/// 玻璃态一次性绘制（源卡片 + 可选菜单）。菜单按锚点中心居中、顶部对齐锚点顶部，
/// 宽 250dp，高 `glass_menu_estimated_height`，在 `viewport` 内夹取。
/// `motion` 决定菜单可见性/进度：`None` 表示静止展开画到终态（供静态截图）；
/// 若传入运动，则进度为 0 时不画菜单。
pub fn paint_glass_dropdown(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    viewport: ChoiceViewport,
    title: &str,
    label: &str,
    options: &[ChoiceOption],
    selected_id: &str,
    enabled: bool,
    motion: Option<&ChoiceMotion>,
) -> GlassDropdownResult {
    let open = motion
        .map(|m| !m.closing || m.alpha() > 0.0)
        .unwrap_or(false);
    let source_alpha = match motion {
        Some(m) if m.alpha() <= 0.0 => 1.0,
        Some(m) => m.anchor_content_alpha(),
        None => 0.0,
    };
    let (card_rect, card_response) =
        paint_glass_field_with_alpha(ui, scheme, title, label, enabled, open, source_alpha);
    match motion {
        Some(m) if m.alpha() <= 0.0 => GlassDropdownResult {
            card_rect,
            card_response,
            menu: None,
        },
        _ => {
            let menu_height =
                glass_menu_estimated_height(options.len()).min(glass_menu_max_height(viewport));
            let menu_rect = glass_menu_rect(card_rect, menu_height, viewport);
            let alpha = motion.map(|m| m.alpha()).unwrap_or(1.0);
            let rows = paint_glass_menu_with_alpha(
                ui,
                scheme,
                menu_rect,
                options,
                selected_id,
                None,
                alpha,
            );
            GlassDropdownResult {
                card_rect,
                card_response,
                menu: Some(GlassMenuResult {
                    rect: menu_rect,
                    rows,
                }),
            }
        }
    }
}

/// 与 `paint_glass_menu` 相同，但支持整体不透明度（打开动画期间 `alpha = progress`）。
pub fn paint_glass_menu_with_alpha(
    ui: &egui::Ui,
    scheme: &WakeUpColorScheme,
    rect: Rect,
    options: &[ChoiceOption],
    selected_id: &str,
    hovered: Option<usize>,
    alpha: f32,
) -> Vec<Rect> {
    if alpha >= 1.0 {
        return paint_glass_menu(ui, scheme, rect, options, selected_id, hovered);
    }
    let alpha = alpha.clamp(0.0, 1.0);
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(
        rect,
        GLASS_MENU_CORNER_DP,
        with_alpha(glass_menu_container(scheme), alpha),
    );
    let rows = glass_menu_layout(rect, options.len());
    for (index, (row, option)) in rows.iter().zip(options.iter()).enumerate() {
        if hovered == Some(index) {
            painter.rect_filled(
                *row,
                row.height() / 2.0,
                crate::render::theme::multiply_alpha(glass_hover_color(scheme), alpha),
            );
        }
        let (check_slot, text_rect) = glass_row_slots(*row);
        if option.id == selected_id {
            let check = Rect::from_center_size(
                check_slot.center(),
                egui::vec2(GLASS_CHECK_SIZE_DP, GLASS_CHECK_SIZE_DP),
            );
            paint_rotated_icon(
                &painter,
                &icons::CHECK_OUTLINED,
                check,
                with_alpha(glass_check_color(scheme), alpha),
                false,
            );
        }
        let mut format = text_format(TypeToken::BodyLarge);
        format.font_id.size = GLASS_ROW_FONT_SIZE;
        format.line_height = Some(GLASS_ROW_LINE_HEIGHT);
        format.color = with_alpha(glass_row_text_color(scheme), alpha);
        paint_single_line(&painter, text_rect, &option.label, format, 0.0);
    }
    rows
}

pub struct ScrollableMenuOutput {
    pub picked: Option<String>,
    pub rows: Vec<Rect>,
    /// Actual content displacement, including rubber-band overscroll.
    pub scroll_offset: f32,
}

/// The same spring layer is used by live settings and screenshot states.
pub fn show_animated_glass_menu(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    id: egui::Id,
    anchor: Rect,
    rect: Rect,
    options: &[ChoiceOption],
    selected_id: &str,
    progress: f64,
    enabled: bool,
) -> ScrollableMenuOutput {
    let (scale, alpha) = glass_popup_layer(progress);
    let (origin_x, origin_y) = glass_popup_origin(anchor, rect);
    let origin = rect.min + rect.size() * egui::vec2(origin_x, origin_y);
    let transform = egui::emath::TSTransform::new(origin.to_vec2() * (1.0 - scale), scale);
    ui.with_visual_transform(transform, |ui| {
        ui.multiply_opacity(alpha);
        show_scrollable_menu(
            ui,
            scheme,
            id,
            rect,
            options,
            selected_id,
            true,
            // with_visual_transform changes paint positions, not hit testing.
            // This also covers spring overshoot, where alpha is already one.
            enabled && alpha >= 254.0 / 255.0 && (scale - 1.0).abs() <= f32::EPSILON,
        )
    })
    .inner
}

fn paint_menu_carrier(ui: &egui::Ui, scheme: &WakeUpColorScheme, rect: Rect) {
    let scene = super::settings::settings_backdrop(ui);
    let shape = super::settings::settings_material_shape(
        ui,
        scheme,
        rect,
        [GLASS_MENU_CORNER_DP; 4],
        sleepy_glass::control::GlassControl {
            role: sleepy_glass::control::GlassMaterialRole::Menu,
            ..Default::default()
        },
        scene,
    );
    ui.painter().with_clip_rect(rect).add(shape);
}

/// Shared live menu body. ScrollArea owns clipping and hit testing together.
pub fn show_scrollable_menu(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    id: egui::Id,
    rect: Rect,
    options: &[ChoiceOption],
    selected_id: &str,
    glass: bool,
    enabled: bool,
) -> ScrollableMenuOutput {
    if glass {
        paint_glass_menu(ui, scheme, rect, &[], selected_id, None);
    } else {
        paint_material_menu(ui, scheme, rect, &[], selected_id, enabled);
    }
    let padding = if glass {
        GLASS_MENU_PADDING_DP
    } else {
        MENU_VERTICAL_PADDING_DP + GROUP_PADDING_V_DP
    };
    let inner = rect.shrink2(egui::vec2(
        if glass {
            GLASS_MENU_PADDING_DP
        } else {
            ITEM_OUTER_PADDING_H_DP
        },
        padding,
    ));
    let mut picked = None;
    let mut rows = Vec::new();
    let output = ui
        .scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(inner));
            ui.set_width(inner.width());
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical()
                .id_salt(id)
                .auto_shrink([false, false])
                .max_height(inner.height())
                .show(ui, |ui| {
                    for (index, option) in options.iter().enumerate() {
                        let height = if glass {
                            GLASS_ROW_MIN_HEIGHT_DP
                        } else {
                            ITEM_MIN_HEIGHT_DP
                        };
                        let (row, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), height),
                            egui::Sense::hover(),
                        );
                        let response = ui.interact(
                            row,
                            id.with(("item", option.id.as_str())),
                            if enabled {
                                egui::Sense::click()
                            } else {
                                egui::Sense::hover()
                            },
                        );
                        rows.push(row);
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::Role::RadioButton,
                                enabled,
                                option.id == selected_id,
                                &option.label,
                            )
                        });
                        if glass {
                            paint_live_glass_row(
                                ui,
                                scheme,
                                row,
                                option,
                                option.id == selected_id,
                                enabled
                                    && (response.hovered() || response.is_pointer_button_down_on()),
                            );
                        } else {
                            paint_material_item(
                                ui,
                                scheme,
                                row,
                                &option.label,
                                option.id == selected_id,
                                enabled,
                                material_item_corners(
                                    option.id == selected_id,
                                    index,
                                    options.len(),
                                ),
                            );
                        }
                        if enabled && menu_row_clicked(ui, row, &response) {
                            picked = Some(option.id.clone());
                        }
                    }
                })
        })
        .inner;
    ScrollableMenuOutput {
        picked,
        rows,
        scroll_offset: output.state.unclamped_offset().y,
    }
}

fn menu_row_clicked(ui: &egui::Ui, row: Rect, response: &egui::Response) -> bool {
    // egui 的命中半径会接受近边界松手，安卓在指针越出可见行时取消点击。
    response.clicked()
        && ui.input(|input| {
            !input.pointer.primary_released()
                || response
                    .interact_pointer_pos()
                    .or_else(|| input.pointer.interact_pos())
                    .is_some_and(|pos| row.intersect(ui.clip_rect()).contains(pos))
        })
}

fn paint_live_glass_row(
    ui: &egui::Ui,
    scheme: &WakeUpColorScheme,
    row: Rect,
    option: &ChoiceOption,
    selected: bool,
    active: bool,
) {
    let painter = ui.painter();
    if active {
        painter.rect_filled(row, row.height() / 2.0, glass_hover_color(scheme));
    }
    let (check_slot, text_rect) = glass_row_slots(row);
    if selected {
        let check = Rect::from_center_size(
            check_slot.center(),
            egui::vec2(GLASS_CHECK_SIZE_DP, GLASS_CHECK_SIZE_DP),
        );
        paint_rotated_icon(
            painter,
            &icons::CHECK_OUTLINED,
            check,
            glass_check_color(scheme),
            false,
        );
    }
    let mut format = text_format(TypeToken::BodyLarge);
    format.font_id.size = GLASS_ROW_FONT_SIZE;
    format.line_height = Some(GLASS_ROW_LINE_HEIGHT);
    format.color = glass_row_text_color(scheme);
    paint_single_line(painter, text_rect, &option.label, format, 0.0);
}

// ---------------------------------------------------------------------------
// 单元测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> Vec<ChoiceOption> {
        vec![
            ChoiceOption::new("a", "第一张课表"),
            ChoiceOption::new("b", "第二张课表"),
            ChoiceOption::new("c", "第三张课表"),
        ]
    }

    fn scheme() -> WakeUpColorScheme {
        crate::theme::palette::light_scheme()
    }

    #[test]
    fn resolve_label_prefers_selected_label_then_option_then_id() {
        let opts = options();
        assert_eq!(resolve_label(&opts, "b", Some("自定义")), "自定义");
        assert_eq!(resolve_label(&opts, "b", None), "第二张课表");
        assert_eq!(resolve_label(&opts, "missing", None), "missing");
        assert_eq!(resolve_label(&[], "", None), "");
    }

    #[test]
    fn presentation_maps_ui_style() {
        assert_eq!(
            presentation_for(UiStyle::LiquidGlass),
            ChoicePresentation::Glass
        );
        assert_eq!(
            presentation_for(UiStyle::Classic),
            ChoicePresentation::Material
        );
    }

    #[test]
    fn can_open_requires_enabled_and_non_empty() {
        assert!(can_open(true, 1));
        assert!(!can_open(true, 0));
        assert!(!can_open(false, 3));
    }

    #[test]
    fn accepted_pick_filters_disabled_and_unknown_ids() {
        let opts = options();
        assert_eq!(accepted_pick(true, &opts, Some("b")).as_deref(), Some("b"));
        assert_eq!(accepted_pick(false, &opts, Some("b")), None);
        assert_eq!(accepted_pick(true, &opts, Some("zz")), None);
        assert_eq!(accepted_pick(true, &opts, None), None);
    }

    #[test]
    fn session_open_pick_then_finish_orders_select_before_dismiss() {
        let opts = options();
        let mut session = ChoiceSession::idle();
        assert!(session.open(true, opts.len()));
        assert!(session.is_open());
        // 重复打开被拒（session 非空）。
        assert!(!session.open(true, opts.len()));
        // 点击：先回调选中（close 返回 id），此时尚未完成。
        let picked = session.pick("c", true, &opts);
        assert_eq!(picked.as_deref(), Some("c"));
        assert!(session.is_closing());
        assert!(!session.completion_queued);
        // 弹层销毁一帧后才排队完成，且只排一次。
        assert!(session.complete_after_disposal());
        assert!(!session.complete_after_disposal());
        assert_eq!(session.finish().as_deref(), Some("c"));
        assert_eq!(session.phase, ChoicePhase::Idle);
        // 关闭后不可再点。
        assert_eq!(session.pick("a", true, &opts), None);
    }

    #[test]
    fn session_close_without_pick_is_idempotent() {
        let opts = options();
        let mut session = ChoiceSession::idle();
        assert!(session.open(true, opts.len()));
        assert_eq!(session.close(None), None);
        // 第二次关闭不改变已记录的选中。
        assert_eq!(session.close(Some("a")), None);
        assert_eq!(session.finish(), None);
    }

    #[test]
    fn session_rejects_unknown_id_and_disabled_pick() {
        let opts = options();
        let mut session = ChoiceSession::idle();
        assert!(session.open(true, opts.len()));
        assert_eq!(session.pick("zz", true, &opts), None);
        assert_eq!(session.pick("a", false, &opts), None);
        assert!(session.is_open());
        // 可用性变假时自动取消（无选中）。
        assert_eq!(session.on_availability_changed(false, opts.len()), None);
        assert!(session.is_closing());
        assert_eq!(session.finish(), None);
    }

    #[test]
    fn session_highlight_prefers_picked_id() {
        let opts = options();
        let mut session = ChoiceSession::idle();
        assert!(session.open(true, opts.len()));
        assert_eq!(session.highlight_id("a"), "a");
        let _ = session.close(Some("b"));
        assert_eq!(session.highlight_id("a"), "b");
    }

    #[test]
    fn material_menu_width_matches_anchor_clamped() {
        assert_eq!(material_menu_width(60.0), MENU_MIN_WIDTH_DP);
        assert_eq!(material_menu_width(160.0), 160.0);
        assert_eq!(material_menu_width(400.0), MENU_MAX_WIDTH_DP);
    }

    #[test]
    fn material_menu_height_is_padding_plus_items() {
        // 8*2 + 2*2 + 44*3 = 152
        assert_eq!(material_menu_estimated_height(3), 152.0);
        assert_eq!(material_menu_estimated_height(0), 20.0);
    }

    #[test]
    fn material_menu_drops_below_when_space_allows() {
        let anchor = Rect::from_min_size(Pos2::new(40.0, 200.0), egui::vec2(200.0, 56.0));
        let viewport = ChoiceViewport::new(412.0, 800.0);
        let placement = place_material_menu(anchor, egui::vec2(200.0, 152.0), viewport);
        assert_eq!(placement.rect.min.x, 40.0);
        assert_eq!(placement.rect.min.y, 256.0);
        // 菜单与锚点同列，x 取交集中心 0.5；菜单在锚点下方，y = 0。
        assert_eq!(placement.origin, (0.5, 0.0));
    }

    #[test]
    fn material_menu_flips_above_when_below_overflows() {
        let anchor = Rect::from_min_size(Pos2::new(40.0, 700.0), egui::vec2(200.0, 56.0));
        let viewport = ChoiceViewport::new(412.0, 800.0);
        let placement = place_material_menu(anchor, egui::vec2(200.0, 152.0), viewport);
        assert_eq!(placement.rect.min.y, 700.0 - 152.0);
        assert_eq!(placement.origin, (0.5, 1.0));
    }

    #[test]
    fn material_menu_falls_back_to_window_edge_with_margin() {
        let viewport = ChoiceViewport::new(412.0, 800.0);
        // 锚点在上半区、上下都放不下 → 贴顶边距 48。
        let anchor = Rect::from_min_size(Pos2::new(40.0, 300.0), egui::vec2(200.0, 56.0));
        let placement = place_material_menu(anchor, egui::vec2(200.0, 700.0), viewport);
        assert_eq!(placement.rect.min.y, 48.0);
        // 锚点在下半区、上下都放不下 → 贴底边距 800 - 700 - 48 = 52。
        let anchor = Rect::from_min_size(Pos2::new(40.0, 400.0), egui::vec2(200.0, 56.0));
        let placement = place_material_menu(anchor, egui::vec2(200.0, 700.0), viewport);
        assert_eq!(placement.rect.min.y, 52.0);
        // 菜单高 ≥ 窗口高 - 96 → 垂直居中：(800 - 760) / 2 = 20。
        let anchor = Rect::from_min_size(Pos2::new(40.0, 300.0), egui::vec2(200.0, 56.0));
        let placement = place_material_menu(anchor, egui::vec2(200.0, 760.0), viewport);
        assert_eq!(placement.rect.min.y, 20.0);
    }

    #[test]
    fn material_menu_right_anchor_alignment() {
        let viewport = ChoiceViewport::new(412.0, 800.0);
        // 左对齐 310 + 112 = 422 > 412 溢出，右对齐锚点右缘 410 - 112 = 298。
        let anchor = Rect::from_min_size(Pos2::new(310.0, 200.0), egui::vec2(100.0, 56.0));
        let placement = place_material_menu(anchor, egui::vec2(112.0, 100.0), viewport);
        assert_eq!(placement.rect.min.x, 298.0);
    }

    #[test]
    fn transform_origin_handles_left_and_right() {
        let anchor = Rect::from_min_size(Pos2::new(100.0, 100.0), egui::vec2(200.0, 56.0));
        // 菜单与锚点同列：x = 交集中心 0.5；下方 y = 0，上方 y = 1。
        let below = Rect::from_min_size(Pos2::new(100.0, 156.0), egui::vec2(200.0, 100.0));
        assert_eq!(material_transform_origin(anchor, below), (0.5, 0.0));
        let above = Rect::from_min_size(Pos2::new(100.0, 0.0), egui::vec2(200.0, 100.0));
        assert_eq!(material_transform_origin(anchor, above), (0.5, 1.0));
        // 菜单完全在锚点右侧 / 左侧：x 分别为 0 / 1。
        let right = Rect::from_min_size(Pos2::new(300.0, 156.0), egui::vec2(100.0, 100.0));
        assert_eq!(material_transform_origin(anchor, right), (0.0, 0.0));
        let left = Rect::from_min_size(Pos2::new(0.0, 156.0), egui::vec2(100.0, 100.0));
        assert_eq!(material_transform_origin(anchor, left), (1.0, 0.0));
        // 交叠：x = 0.5，y = (交集中心 138 - 菜单顶 120) / 100 = 0.18。
        let overlapping = Rect::from_min_size(Pos2::new(0.0, 120.0), egui::vec2(400.0, 100.0));
        let (x, y) = material_transform_origin(anchor, overlapping);
        assert!((x - 0.5).abs() < 1e-6, "x={x}");
        assert!((y - 0.18).abs() < 1e-6, "y={y}");
    }

    #[test]
    fn item_corners_follow_menu_defaults() {
        assert_eq!(material_item_corners(true, 1, 3), [12.0; 4]);
        assert_eq!(material_item_corners(false, 0, 3), [12.0, 12.0, 4.0, 4.0]);
        assert_eq!(material_item_corners(false, 2, 3), [4.0, 4.0, 12.0, 12.0]);
        assert_eq!(material_item_corners(false, 1, 3), [4.0; 4]);
        assert_eq!(material_item_corners(false, 0, 1), [4.0; 4]);
    }

    #[test]
    fn field_colors_follow_filled_tonal_tokens() {
        let s = scheme();
        let (container, content) = material_field_colors(&s, true);
        assert_eq!(container, s.secondary_container);
        assert_eq!(content, s.on_secondary_container);
        let (container, content) = material_field_colors(&s, false);
        // Color32 存储预乘通道。按 12% 和 38% 构造完整的期望颜色。
        let [r, g, b, _] = s.on_surface.to_array();
        assert_eq!(container, Color32::from_rgba_unmultiplied(r, g, b, 31));
        assert_eq!(content, Color32::from_rgba_unmultiplied(r, g, b, 97));
    }

    #[test]
    fn item_colors_follow_selected_and_disabled() {
        let s = scheme();
        assert_eq!(
            material_item_colors(&s, true, true),
            (s.tertiary_container, s.on_tertiary_container)
        );
        assert_eq!(
            material_item_colors(&s, false, true),
            (s.surface_container_low, s.on_surface)
        );
        let (container, content) = material_item_colors(&s, true, false);
        assert_eq!(container, s.surface_container_low);
        assert_eq!(content.a(), (DISABLED_ALPHA * 255.0).round() as u8);
    }

    #[test]
    fn material_menu_layout_keeps_padding_and_item_height() {
        let rect = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(200.0, 152.0));
        let (group, items) = material_menu_layout(rect, 3);
        assert_eq!(group.min.y, 8.0);
        assert_eq!(group.max.y, 144.0);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].min.x, 4.0);
        assert_eq!(items[0].max.x, 196.0);
        assert_eq!(items[0].min.y, 10.0);
        assert_eq!(items[0].height(), 44.0);
        assert_eq!(items[2].max.y, 10.0 + 132.0);
        assert!(items[2].max.y <= group.max.y);
    }

    #[test]
    fn glass_menu_rect_centers_on_anchor_and_clamps() {
        let anchor = Rect::from_min_size(Pos2::new(100.0, 300.0), egui::vec2(200.0, 56.0));
        let viewport = ChoiceViewport::new(412.0, 800.0);
        let rect = glass_menu_rect(anchor, 146.0, viewport);
        assert_eq!(rect.width(), 250.0);
        // 居中：200 - 125 = 75；左右界 16..396，放得下。
        assert_eq!(rect.min.x, 75.0);
        assert_eq!(rect.min.y, 300.0);
        // 靠右锚点：x 被夹到 396 - 250 = 146。
        let anchor = Rect::from_min_size(Pos2::new(340.0, 100.0), egui::vec2(60.0, 56.0));
        let rect = glass_menu_rect(anchor, 146.0, viewport);
        assert_eq!(rect.min.x, 146.0);
        // 靠底：y 被夹到 800 - 16 - 146 = 638。
        let anchor = Rect::from_min_size(Pos2::new(100.0, 700.0), egui::vec2(200.0, 56.0));
        let rect = glass_menu_rect(anchor, 146.0, viewport);
        assert_eq!(rect.min.y, 638.0);
    }

    #[test]
    fn glass_menu_rect_uses_available_width_and_max_height() {
        let viewport = ChoiceViewport::new(200.0, 400.0);
        let anchor = Rect::from_min_size(Pos2::new(40.0, 100.0), egui::vec2(120.0, 56.0));
        let rect = glass_menu_rect(anchor, 100.0, viewport);
        assert_eq!(rect.width(), 168.0);
        assert_eq!(glass_menu_max_height(viewport), 368.0);
        assert_eq!(glass_menu_estimated_height(3), 146.0);
    }

    #[test]
    fn glass_row_layout_matches_android_paddings() {
        let menu = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(250.0, 146.0));
        let rows = glass_menu_layout(menu, 3);
        assert_eq!(rows[0].min, Pos2::new(10.0, 10.0));
        assert_eq!(rows[0].height(), 42.0);
        assert_eq!(rows[2].max.y, 10.0 + 126.0);
        let (slot, text) = glass_row_slots(rows[0]);
        assert_eq!(slot.width(), 30.0);
        assert_eq!(slot.min.x, 13.0);
        assert_eq!(text.min.x, 43.0);
        // 右缘 = 菜单右 250 - 菜单内边距 10 - 行右内边距 12 = 228。
        assert_eq!(text.max.x, 228.0);
    }

    #[test]
    fn glass_hit_test_returns_row() {
        let menu = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(250.0, 146.0));
        assert_eq!(
            glass_menu_hit(menu, 3, Pos2::new(100.0, 20.0), true),
            Some(0)
        );
        assert_eq!(
            glass_menu_hit(menu, 3, Pos2::new(100.0, 100.0), true),
            Some(2)
        );
        assert_eq!(glass_menu_hit(menu, 3, Pos2::new(100.0, 200.0), true), None);
        assert_eq!(glass_menu_hit(menu, 3, Pos2::new(100.0, 20.0), false), None);
    }

    #[test]
    fn glass_card_height_uses_min_and_content() {
        // 无标题：10*2 + 19.333 = 39.33 < 48 → 48。
        assert_eq!(glass_card_height(true), 48.0);
        // 有标题：16*2 + 16.667 + 8 + 19.333 = 76 > 51.33 → 76。
        assert!((glass_card_height(false) - 76.0).abs() < 1e-3);
    }

    #[test]
    fn glass_card_layout_slots() {
        let card = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(300.0, 76.0));
        let (_, title, value, chevron) = glass_card_layout(card, false);
        let title = title.expect("titled layout has a title rect");
        assert_eq!(title.min, Pos2::new(16.0, 16.0));
        assert!((title.width() - (268.0 - 12.0)).abs() < 1e-3);
        assert_eq!(chevron.max.x, 284.0);
        assert_eq!(value.max.x, 284.0 - 16.0 - 4.0);
        // 值行最大宽 180，减去箭头 16 与间距 4 后文本宽 160。
        assert!((value.width() - 160.0).abs() < 1e-3);
        let compact = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::vec2(300.0, 48.0));
        let (_, none, value, chevron) = glass_card_layout(compact, true);
        assert!(none.is_none());
        assert_eq!(value.min, Pos2::new(12.0, 10.0));
        assert_eq!(chevron.max.x, 288.0);
    }

    #[test]
    fn spring_converges_to_target() {
        let mut spring = ChoiceSpring::open_spring();
        spring.target = 1.0;
        let mut elapsed = 0.0;
        while spring.is_running() && elapsed < 3.0 {
            spring.tick(1.0 / 120.0);
            elapsed += 1.0 / 120.0;
        }
        assert!(!spring.is_running(), "spring should settle within 3s");
        assert!((spring.value - 1.0).abs() < 0.01);
        // 静止时 step 不改值。
        let before = spring.value;
        spring.tick(0.0);
        assert_eq!(spring.value, before);
    }

    #[test]
    fn spring_settle_zero_scale_jumps() {
        let mut spring = ChoiceSpring::close_spring();
        spring.jump_to(1.0);
        spring.target = 0.0;
        let elapsed = spring.settle(0.0);
        assert_eq!(elapsed, 0.0);
        assert_eq!(spring.value, 0.0);
    }

    #[test]
    fn exit_output_gone_matches_threshold() {
        assert!(glass_menu_exit_output_gone(0.0, 0.0));
        assert!(glass_menu_exit_output_gone(1.0 / 255.0, -0.1));
        assert!(!glass_menu_exit_output_gone(2.0 / 255.0, -0.1));
        assert!(!glass_menu_exit_output_gone(0.0, 0.1));
        assert!(!glass_menu_exit_output_gone(f64::NAN, 0.0));
    }

    #[test]
    fn popup_layer_scale_and_alpha() {
        assert_eq!(glass_popup_layer(0.0), (0.1, 0.0));
        assert_eq!(glass_popup_layer(1.0), (1.0, 1.0));
        let (scale, alpha) = glass_popup_layer(0.5);
        assert!((scale - 0.55).abs() < 1e-6);
        assert!((alpha - 0.5).abs() < 1e-6);
        assert_eq!(glass_popup_layer(-1.0), (0.1, 0.0));
    }

    #[test]
    fn popup_origin_uses_anchor_center() {
        let anchor = Rect::from_min_size(Pos2::new(100.0, 100.0), egui::vec2(200.0, 56.0));
        let below = Rect::from_min_size(Pos2::new(100.0, 156.0), egui::vec2(200.0, 100.0));
        assert_eq!(glass_popup_origin(anchor, below), (0.5, 0.0));
        let above = Rect::from_min_size(Pos2::new(100.0, 0.0), egui::vec2(200.0, 100.0));
        assert_eq!(glass_popup_origin(anchor, above), (0.5, 1.0));
    }

    #[test]
    fn sample_glass_path_hits_endpoints() {
        let open = GLASS_OPEN_MENU_Y;
        assert_eq!(sample_glass_path(open, 0.0, false), 0.006493507);
        assert_eq!(sample_glass_path(open, 5.0, false), 0.0);
        assert_eq!(sample_glass_path(open, 0.0, true), 0.0);
        // 曲线中途确实抬起。
        let peak = sample_glass_path(open, 0.09, false);
        assert!(peak > 0.5, "peak={peak}");
        let close = GLASS_CLOSE_MENU_Y;
        let peak = sample_glass_path(close, 0.07, false);
        assert!(peak > 0.9, "peak={peak}");
    }

    #[test]
    fn motion_open_reaches_full_and_closes_to_zero() {
        let mut motion = ChoiceMotion::new();
        let mut elapsed = 0.0;
        while motion.is_running() && elapsed < 4.0 {
            motion.tick(1.0 / 120.0);
            elapsed += 1.0 / 120.0;
        }
        assert!(!motion.is_running());
        assert!((motion.alpha() - 1.0).abs() < 0.01);
        assert!(motion.anchor_content_alpha() < 0.01);
        motion.close();
        assert!(motion.closing);
        let mut elapsed = 0.0;
        while motion.is_running() && elapsed < 4.0 {
            motion.tick(1.0 / 120.0);
            elapsed += 1.0 / 120.0;
        }
        assert!(motion.can_remove());
        assert!(motion.alpha() < 0.01);
        assert!(motion.anchor_content_alpha() > 0.99);
    }

    #[test]
    fn motion_settled_matches_open_and_closed() {
        let open = ChoiceMotion::settled(true);
        assert_eq!(open.alpha(), 1.0);
        assert!(!open.is_running());
        let closed = ChoiceMotion::settled(false);
        assert_eq!(closed.alpha(), 0.0);
        assert!(closed.can_remove());
    }

    #[test]
    fn morph_geometry_collapses_to_menu_at_full_progress() {
        let anchor = Rect::from_min_size(Pos2::new(100.0, 300.0), egui::vec2(200.0, 56.0));
        let menu = Rect::from_min_size(Pos2::new(75.0, 300.0), egui::vec2(250.0, 146.0));
        let motion = ChoiceMotion::settled(true);
        let geometry = glass_morph_geometry(anchor, menu, &motion);
        assert!((geometry.material.width() - 250.0).abs() < 1e-3);
        assert!((geometry.material.height() - 146.0).abs() < 1e-3);
        assert!((geometry.material.min.y - 300.0).abs() < 1e-3);
        assert!((geometry.content.height() - 146.0).abs() < 1e-3);
        // 进度 1 时源卡片缩到 14/200 = 0.07（< 0.2）。
        assert!(geometry.anchor_content_scale < 0.2);
        // 进度 0：宽度 = 锚点高一半 28，材质高 28 × (1 + (146/250 - 1) × 0) = 28。
        let motion = ChoiceMotion::new();
        let geometry = glass_morph_geometry(anchor, menu, &motion);
        assert!((geometry.material.width() - 28.0).abs() < 1e-3);
        assert!((geometry.material.height() - 28.0).abs() < 1e-3);
        // 进度 0 时源卡片保持原尺寸（缩放 1.0）；打开到 1 时缩到约 0.07。
        assert!((geometry.anchor_content_scale - 1.0).abs() < 1e-3);
        let opened = ChoiceMotion::settled(true);
        let opened_geometry = glass_morph_geometry(anchor, menu, &opened);
        assert!(opened_geometry.anchor_content_scale < 0.2);
        // carrier 覆盖两者并向外取整。
        let carrier = geometry.carrier();
        assert!(carrier.contains_rect(geometry.material));
        assert!(carrier.contains_rect(geometry.anchor));
    }

    #[test]
    fn source_ready_for_handoff_only_when_closed() {
        let anchor = Rect::from_min_size(Pos2::new(100.0, 300.0), egui::vec2(200.0, 56.0));
        let menu = Rect::from_min_size(Pos2::new(75.0, 300.0), egui::vec2(250.0, 146.0));
        let open = ChoiceMotion::settled(true);
        assert!(!glass_source_ready_for_handoff(anchor, menu, &open, 1.0));
        let closed = ChoiceMotion::settled(false);
        assert!(glass_source_ready_for_handoff(anchor, menu, &closed, 1.0));
    }

    #[test]
    fn glass_dropdown_static_paints_menu_at_estimated_height() {
        let ctx = egui::Context::default();
        let s = scheme();
        let opts = options();
        let mut captured = None;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(480.0, 760.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            ui.add_space(64.0);
            let result = paint_glass_dropdown(
                ui,
                &s,
                ChoiceViewport::new(480.0, 760.0),
                "选择课表",
                "第二张课表",
                &opts,
                "b",
                true,
                None,
            );
            captured = Some((
                result.card_rect,
                result.card_response.rect,
                result.menu.map(|m| (m.rect, m.rows)),
            ));
        });
        output.textures_delta.clear();
        let (card_rect, response_rect, menu) = captured.expect("glass dropdown ran");
        assert_eq!(card_rect, response_rect);
        assert!((card_rect.height() - 76.0).abs() < 1e-3);
        let (menu_rect, rows) = menu.expect("static glass dropdown draws its menu");
        assert_eq!(menu_rect.width(), 250.0);
        assert_eq!(rows.len(), 3);
        assert_eq!(menu_rect.min.y, card_rect.min.y);
    }

    #[test]
    fn glass_dropdown_open_hides_source_title_without_resizing_card() {
        let ctx = egui::Context::default();
        let s = scheme();
        let opts = [ChoiceOption::new("one", "Menu row")];
        let mut card_sizes = Vec::new();
        for open in [false, true] {
            let motion = ChoiceMotion::settled(open);
            let mut card_rect = Rect::NOTHING;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(480.0, 760.0))),
                    ..Default::default()
                },
                |ui| {
                    let result = paint_glass_dropdown(
                        ui,
                        &s,
                        ChoiceViewport::new(480.0, 760.0),
                        "Source title",
                        "Selected value",
                        &opts,
                        "one",
                        true,
                        Some(&motion),
                    );
                    card_rect = result.card_rect;
                },
            );
            output.textures_delta.clear();
            card_sizes.push(card_rect.size());
            if open {
                let title_alpha = output.shapes.iter().find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == "Source title" => text
                        .galley
                        .job
                        .sections
                        .first()
                        .map(|section| section.format.color.a()),
                    _ => None,
                });
                assert_eq!(title_alpha, Some(0));
                let menu_alpha = output.shapes.iter().find_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) if text.galley.job.text == "Menu row" => text
                        .galley
                        .job
                        .sections
                        .first()
                        .map(|section| section.format.color.a()),
                    _ => None,
                });
                assert!(menu_alpha.is_some_and(|alpha| alpha > 0));
            }
        }
        assert_eq!(card_sizes[0], card_sizes[1]);
    }

    #[test]
    fn glass_dropdown_closed_keeps_source_title_opaque() {
        let ctx = egui::Context::default();
        let s = scheme();
        let opts = [ChoiceOption::new("one", "Menu row")];
        let motion = ChoiceMotion::settled(false);
        let mut menu_drawn = false;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(480.0, 760.0))),
                ..Default::default()
            },
            |ui| {
                let result = paint_glass_dropdown(
                    ui,
                    &s,
                    ChoiceViewport::new(480.0, 760.0),
                    "Source title",
                    "Selected value",
                    &opts,
                    "one",
                    true,
                    Some(&motion),
                );
                menu_drawn = result.menu.is_some();
            },
        );
        output.textures_delta.clear();
        assert!(!menu_drawn);
        let title_alpha = output.shapes.iter().find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.job.text == "Source title" => text
                .galley
                .job
                .sections
                .first()
                .map(|section| section.format.color.a()),
            _ => None,
        });
        assert_eq!(title_alpha, Some(255));
    }

    #[test]
    fn material_dropdown_expanded_places_menu_below_field() {
        let ctx = egui::Context::default();
        let s = scheme();
        let opts = options();
        let mut captured = None;
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(412.0, 800.0),
            )),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            let result = ui.scope(|ui| {
                ui.allocate_ui(egui::vec2(300.0, 0.0), |ui| {
                    paint_material_dropdown(
                        ui,
                        &s,
                        ChoiceViewport::new(412.0, 800.0),
                        "选择课表",
                        "第一张课表",
                        &opts,
                        "a",
                        true,
                        true,
                    )
                })
            });
            captured = Some(result.inner.inner);
        });
        output.textures_delta.clear();
        let result = captured.expect("material dropdown ran");
        let menu = result
            .menu
            .expect("expanded material dropdown draws its menu");
        assert_eq!(menu.items.len(), 3);
        assert_eq!(result.field_rect.width(), 300.0);
        assert_eq!(menu.rect.width(), 280.0);
        assert_eq!(menu.rect.min.y, result.field_rect.max.y);
        assert_eq!(menu.origin, (0.5, 0.0));
    }
}
