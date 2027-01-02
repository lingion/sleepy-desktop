//! glass-3:backdrop 离屏管线纯逻辑层。
//! 双图谱槽位布局(atlas)、分离高斯核(blur)、场景图层序(scenes)、
//! clash 可读性 5 点 tap(luma)、uniform 头部装配(uniforms)、RT 创建参数与
//! pane 帧映射(frame)。接线层(egui_wgpu PaintCallback)在 sleepy-app glass_host。

pub mod atlas;
pub mod blur;
pub mod decide;
pub mod frame;
pub mod luma;
pub mod neutral;
pub mod scenes;
pub mod uniforms;
pub mod wire;
