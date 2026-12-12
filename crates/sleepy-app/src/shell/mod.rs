//! shell-1 自适应壳层 (docs/DESIGN.md:69-88 八不变量的纯逻辑层)。
//! 真源: Sleepy Android v1.1.0 基线 b356e2349,
//! 参照 ui/nav/SleepyNavHost.kt MainRoute(:592-1000)。
//! 渲染接线最小: 判定/几何/决策全部纯函数, 由宿主每帧注入实际几何与设置。

pub mod back;
pub mod layout;
pub mod nav;
pub mod tabs;
