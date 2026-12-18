//! render-1 渲染接线层: 已锁纯逻辑模型的 egui 绘制面消费。
//! 本层只做像素折算、曲线求值、动画作用域宿主状态机与绘制;
//! 禁重写任何决策/几何/文案逻辑, 禁发明基线没有的视觉行为。

pub mod easing;
pub mod edit_paint;
pub mod float_host;
pub mod golden_meta;
pub mod grid_card_paint;
pub mod icons;
pub mod import;
pub mod manage;
pub mod measure;
pub mod nav;
pub mod pages;
pub mod peek;
pub mod return_scope;
pub mod sdf_direction;
pub mod settings;
pub mod sheets;
pub mod strings;
mod strings_locales;
pub mod theme;
pub mod units;
pub mod wide_shell;
pub mod widgets_paint;
