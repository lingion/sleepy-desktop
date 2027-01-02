//! Sleepy desktop app library: theme tokens (fonts/type scale/shape) and,
//! later, the adaptive shell and screens. The binary (`main.rs`) wires these
//! into eframe; integration tests consume this library in-memory.

pub mod desktop;
pub mod glass_host;
pub mod host;
pub mod jw_login;
pub mod render;
pub mod screens;
pub mod shell;
pub mod theme;
pub mod widgets;
