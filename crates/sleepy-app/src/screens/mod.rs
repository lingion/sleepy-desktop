//! 屏幕层: 各页面的几何与决策纯逻辑(安卓 v1.1.0 冻结基线 b356e2349 直译)。
//! 渲染接线由后续批次消费; 本层禁 GUI/GPU, 全部纯内存可测。

pub mod edit;
pub mod import;
pub mod manage;
pub mod mine;
pub mod schedule;
pub mod today;
pub mod widgets;
