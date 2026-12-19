//! widgets-2 批: 悬浮小窗管理页/样式库/编辑页/小窗设置/创建决策(纯逻辑层)。
//! 基线 = 安卓冻结 b356e2349 ui/screen/widget/ + widget/ 家族;
//! 「添加到桌面」语义对位「创建悬浮小窗」(DESIGN.md :135-137, 用户裁决)。
//! 五形态几何/尺寸档位/画廊分组单点全在 widgets-1 widgets/ 域, 本层只消费;
//! 平台窗口壳(egui viewport 创建/置顶/穿透)归 desktop 批, 本层交付窗口请求模型。

pub mod create;
pub mod edit;
pub mod gallery;
pub mod management;
pub mod settings;
pub mod ui;
