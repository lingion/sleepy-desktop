# Sleepy Desktop

Sleepy 课程表桌面原生版 — Rust + egui/wgpu,支持 Windows 与 Linux。与 [Android 版](https://github.com/lingion/sleepy) v1.1.0 全功能 1:1 对齐,按窗口大小自动切换手机/平板视图。同属一个开源跨端课程表项目:[iOS 版](https://github.com/lingion/sleepy-ios) · [HarmonyOS 版](https://github.com/lingion/sleepy-harmonyos)。

状态: 开发中(移植战役进行中,台账见 docs/parity-ledger.json)。

## 技术

- 纯 Rust:egui/eframe 0.38 + wgpu 30,自定义液态玻璃渲染管线
- rusqlite(bundled SQLite),数据与安卓 sleepy.db v19 及 .sleepy/.sleepybackup 格式互通
- 教务导入:wry 系统 WebView 登录 + Rust 解析器(185 协议域)
- 桌面集成:托盘、系统通知、自启、文件关联、悬浮小窗

## 构建

```bash
cargo build --release
cargo test --workspace
```

本机 crates 走项目级 .cargo/config.toml 的 rsproxy 镜像;CI 直连 crates.io。

## 许可

GPL-3.0-only(与 Android 版一致;液态玻璃栈为 FLClash GPL-3.0 衍生)。第三方致谢随发布补齐。