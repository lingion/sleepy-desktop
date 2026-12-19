//! widgets-1 批: 悬浮小窗五形态几何契约 + 尺寸档位/滚动归属/紧凑窗/别名(纯逻辑层)。
//! 基线 = 安卓冻结 b356e2349 widget/ 家族; 位图 RemoteViews 改直接 egui 绘制,
//! 几何与字号预算契约逐值不变。渲染接线在 widgets-2 与 screens 合流后。

pub mod appearance;
pub mod cores;
pub mod fixed_window;
pub mod forms;
pub mod gallery;
pub mod geometry;
pub mod grid_card;
pub mod instance_data;
pub mod lanes;
pub mod management;
pub mod models;
pub mod preview;
pub mod scheme_host;
pub mod size;
pub mod text;
pub mod today_nav;
pub mod week_display;
pub mod wide_layout;
