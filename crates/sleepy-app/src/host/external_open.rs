//! feat/about-actions: 用系统默认程序打开外部链接(关于页更新 banner/外链卡/
//! 作者卡消费点)。eframe 关默认特性 + egui-winit links 特性未开, `ctx.open_url`
//! 只打一行警告不可用(见 Cargo.toml `open` 依赖注释), 改走 `open` crate
//! 的 `that_detached`(不阻塞调用线程, 子进程与父进程生命周期脱钩)。

/// 打开一个外部链接/路径。失败时返回操作系统报错的字符串, 不 panic。
pub fn open_external(target: &str) -> Result<(), String> {
    open::that_detached(target).map_err(|err| err.to_string())
}

/// 宿主可替换的外链打开器: 生产默认 `open_external`, 测试换成记录闭包,
/// 断言动作对应的目标串而不真的拉起浏览器/系统程序。
pub type ExternalOpener = Box<dyn Fn(&str) -> Result<(), String>>;
