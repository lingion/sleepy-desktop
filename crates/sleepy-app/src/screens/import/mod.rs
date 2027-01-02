//! 导入入口家族 UI 状态模型 (安卓 v1.1.0 b356e2349 ImportSheet.kt 直译)。
//! 纯决策层: 渲染接线由后续批次消费; 本层禁 GUI/GPU。

pub mod ai_prompt;
// app-closeout 义务 4: JwCaptureDump.buildZip + JwDiagnosticSession 逐字移植。
pub mod dated_rebase;
pub mod diag_dump;
pub mod diag_progress;
pub mod draft_box;
pub mod entry;
pub mod format_card;
pub mod preview_chain;
pub mod preview_ui;
pub mod receiver;
pub mod school_select;
pub mod thu_warning;
