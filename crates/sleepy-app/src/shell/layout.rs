//! 双栏/单栏几何判定与双栏排版常量 (DESIGN.md 不变量 1/2/3)。
//! 基线证据 (b356e2349, ui/nav/SleepyNavHost.kt):
//! - :636 isCompact = widthSizeClass Compact (M3 窗口类: 宽 < 600dp);
//!   sizeClass == null 也按 Compact (桌面宿主已提供窗口类, 该分支不移植)。
//! - :640 portrait = screenWidthDp < screenHeightDp (逐帧真实几何, 不用 orientation 枚举)。
//! - :642 if (!isCompact && !portrait) 双栏。
//! - :777-779 外层 padding horizontal 16 vertical 12, spacedBy(16)。
//! - :784/:810 两半 weight(1f) 等分; :786/:812 clip RoundedCornerShape(16.dp)。
//! - :803 沟槽 width(12.dp) 背景色。
//! - :652 effectiveRightTab = currentTab == Schedule ? Today : currentTab。
//!   桌面 dp 换算: egui 逻辑像素即 dp (pixels_per_point 处理 DPI)。

/// 双栏宽度阈: M3 WindowWidthSizeClass.Compact 上界 (宽 >= 600dp 非 Compact)。
pub const SPLIT_MIN_WIDTH: f32 = 600.0;

/// 双栏/单栏判定 (DESIGN.md 不变量 1)。纯函数无缓存: 宿主每帧用当前窗口
/// 逻辑尺寸调用, 几何变化当帧生效。当且仅当 宽>=600 且 宽>=高 时双栏;
/// 竖屏 (宽<高) 永远单栏; 正方形 (宽==高>=600) 双栏。
pub fn is_split(width: f32, height: f32) -> bool {
    width >= SPLIT_MIN_WIDTH && width >= height
}

/// 外层水平 padding (:778 padding(horizontal = 16.dp))。
pub const OUTER_PADDING_HORIZONTAL: f32 = 16.0;
/// 外层垂直 padding (:778 padding(vertical = 12.dp))。
pub const OUTER_PADDING_VERTICAL: f32 = 12.0;
/// 两半间距 (:779 Arrangement.spacedBy(16.dp))。
pub const HALF_SPACING: f32 = 16.0;
/// 背景色沟槽宽 (:803 width(12.dp))。
pub const GUTTER_WIDTH: f32 = 12.0;
/// 左右卡圆角 (:786/:812 RoundedCornerShape(16.dp))。
pub const CARD_CORNER_RADIUS: f32 = 16.0;
/// 悬浮 Dock 胶囊本体高 (PillNavigationBar.kt:108 NavDockSpec.capsuleHeight)。
/// 注意与玻璃 Dock BAR_HEIGHT 62 (glass::physics::dock) 是两个控件的常量,
/// 禁止合并: 此处是经典/首帧估算用的自研 Pill 胶囊。
pub const DOCK_CAPSULE_HEIGHT: f32 = 64.0;
/// 胶囊底边悬浮高度 (PillNavigationBar.kt:107 NavDockSpec.bottomFloat)。
pub const DOCK_BOTTOM_FLOAT: f32 = 12.0;

/// Dock 遮挡余量 (DESIGN.md 不变量 8; :853-855):
/// 实测遮挡高度 > 0 时注入实测值, 首帧 (0) 用 capsuleHeight+bottomFloat 估算。
pub fn dock_bottom_inset(measured_overlay: f32) -> f32 {
    if measured_overlay > 0.0 {
        measured_overlay
    } else {
        DOCK_CAPSULE_HEIGHT + DOCK_BOTTOM_FLOAT
    }
}

/// Rail 跑道胶囊宽 (:1019 size(width = 64.dp))。
pub const COMBINED_CAPSULE_WIDTH: f32 = 64.0;
/// Rail 跑道胶囊高 (:1019 size(height = 32.dp))。
pub const COMBINED_CAPSULE_HEIGHT: f32 = 32.0;

/// 双栏排版解算结果 (逻辑 dp)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SplitGeometry {
    /// 外层 padding 之后的内容宽。
    pub content_width: f32,
    /// 外层 padding 之后的内容高。
    pub content_height: f32,
    /// 左右两半各自宽度 (weight(1f) 等分, 扣沟槽与间距)。
    pub half_width: f32,
}

/// 双栏几何纯函数 (:777-816): padding 16/12, spacedBy 16, 沟槽 12,
/// 两半 weight(1f) 等分剩余宽度。
/// 内容 Row 三子项 (左/沟槽/右), spacedBy(16) 在每对相邻子项间各放 16,
/// 固定占用 = 16 + 12 + 16 = 44dp。仅在 is_split 为真时由宿主调用。
pub fn split_geometry(width: f32, height: f32) -> SplitGeometry {
    let content_width = width - 2.0 * OUTER_PADDING_HORIZONTAL;
    let content_height = height - 2.0 * OUTER_PADDING_VERTICAL;
    let half_width = (content_width - GUTTER_WIDTH - 2.0 * HALF_SPACING) / 2.0;
    SplitGeometry {
        content_width,
        content_height,
        half_width,
    }
}

/// 右半 tab 派生 (:652): 课表选中时右半显示今日, 其余原样。
pub fn effective_right_tab(current: crate::shell::tabs::Tab) -> crate::shell::tabs::Tab {
    use crate::shell::tabs::Tab;
    if current == Tab::Schedule {
        Tab::Today
    } else {
        current
    }
}

/// 双栏左右分派: 左半课表永久固定, 右半为派生 tab。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SplitPanes {
    pub left: crate::shell::tabs::Tab,
    pub right: crate::shell::tabs::Tab,
}

pub fn split_panes(current: crate::shell::tabs::Tab) -> SplitPanes {
    SplitPanes {
        left: crate::shell::tabs::Tab::Schedule,
        right: effective_right_tab(current),
    }
}

/// Rail 单项 (:673-771 when(effectiveRightTab) 三分支 + :1055/:1130)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RailItem {
    /// 合成跑道胶囊: 课表 + 派生当前 tab, 强高亮。
    Combined {
        tab: crate::shell::tabs::Tab,
        selected: bool,
    },
    /// 普通 NavigationRailItem 单图标。
    Plain {
        tab: crate::shell::tabs::Tab,
        selected: bool,
    },
}

impl RailItem {
    pub fn tab(self) -> crate::shell::tabs::Tab {
        match self {
            RailItem::Combined { tab, .. } | RailItem::Plain { tab, .. } => tab,
        }
    }

    /// 更新红点 (:616/:673-770): 仅 Mine 项且 updateNoticeVisible。
    pub fn show_update_dot(self, update_notice_visible: bool) -> bool {
        update_notice_visible && self.tab() == crate::shell::tabs::Tab::Mine
    }
}

/// Rail 项合成: 顺序恒为 Today/Manage/Mine (与 when 三分支逐项一致),
/// 派生当前 tab 位置落合成跑道胶囊 (选中), 其余两项普通未选。
pub fn rail_items(current: crate::shell::tabs::Tab) -> [RailItem; 3] {
    use crate::shell::tabs::Tab;
    let effective = effective_right_tab(current);
    [Tab::Today, Tab::Manage, Tab::Mine].map(|tab| {
        if tab == effective {
            RailItem::Combined {
                tab,
                selected: true,
            }
        } else {
            RailItem::Plain {
                tab,
                selected: false,
            }
        }
    })
}
