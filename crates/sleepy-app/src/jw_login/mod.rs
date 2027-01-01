//! jw-2 — 教务 WebView 登录壳 (Sleepy 安卓 v1.1.0 b356e2349 → Rust 桌面)。
//!
//! 分层与安卓一致: 纯逻辑 (config/cookies/detect/frames) 全部可独立测试,
//! shell.rs 是 wry 接线 (窗口创建代码存在但测试永不触发; Linux GTK 与 egui
//! 共存验证归 CI desktop-2 矩阵, 本机 GUI 禁跑)。
//!
//! 解析器接缝: frames::FrameParsers 注入 trait。安卓侧 selectBestFrame 直接调
//! JwParserRegistry / JwChengFangParser 等; 桌面解析器注册表由 jw-1 批在
//! sleepy-jw 落位, 收口后由 shell 接线批注入真实实现, 本批用契约 fake 锁决策序。

pub mod bridge_script;
pub mod capture_bridge;
pub mod capture_feedback;
pub mod config;
pub mod cookie_bridge;
pub mod cookies;
pub mod detect;
pub mod diag_network;
pub mod diagnostics;
pub mod domain_match;
pub mod frames;
pub mod host_wiring;
pub mod live_diagnostics;
pub mod open_request;
pub mod outcome;
pub mod page_load;
pub mod parsers_wiring;
pub mod protocol_detect;
pub mod runtime;
pub mod sep_protocol;
pub mod shell;
pub mod thu_semester;
pub mod ucas_details;
