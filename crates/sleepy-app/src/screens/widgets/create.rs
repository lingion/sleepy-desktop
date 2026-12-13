//! 「创建悬浮小窗」决策 — 安卓「添加到桌面」pin 通路的桌面对位(用户裁决 +
//! docs/DESIGN.md :135-137)。本批只交付窗口请求模型与纯决策, 平台窗口壳
//! (egui viewport 创建/置顶/穿透)归 desktop 批, 本层不创建真窗口。
//! 基线证据(b356e2349):
//! - WidgetPinRequest.kt:22 PinResult 三态; :26 ACTION_PINNED; :29 PINNED_URI_PREFIX;
//!   :33 预检不支持 → NOT_SUPPORTED; :44-47 requestPin 布尔 → REQUESTED/FAILED;
//!   :43 requestCode = receiver 类全名 hashCode(不同变体 callback 互不覆盖);
//!   :13 用户确认与否都无副作用。
//! - WidgetGalleryScreen.kt:227-233 NOT_SUPPORTED/FAILED → widget_add_unsupported_hint;
//!   REQUESTED → 仅释放按压。
//! - WidgetConfigureCore.kt:24 FIRST_ADD_BINDING=0 哨兵; :34 两路决策。
//! 语义对位: 预检 = 平台壳能力探测(无边框置顶 viewport 可创建); requestPin =
//! 壳层创建请求; callback 身份保留常量与 requestCode 语义供壳层回灌实例 id。
//! 单点消费(widgets-1): forms::all_widget_variants、size::pick_size_dp/
//! fallback_size_dp、cores::configure/binding/edit::display_binding。
//! java_string_hash_code: Kotlin String.hashCode(31 进位 i32 环绕)仓内无公共
//! 单点, 本模块首份实现并记档, 后续消费点一律复用此处, 禁第二份。

use std::collections::HashMap;

use crate::screens::widgets::settings::DesktopWidgetSettings;
use crate::widgets::cores::{binding, configure, edit as edit_core};
use crate::widgets::forms::WidgetVariantInfo;

/// ACTION_PINNED(WidgetPinRequest.kt:26)。
pub fn pinned_callback_action() -> &'static str {
    "com.lingion.sleepy.widget.ACTION_PINNED"
}

/// PINNED_URI_PREFIX + receiver simpleName(:29/:39)。
pub fn pin_callback_uri(receiver_simple_name: &str) -> String {
    format!("sleepy-widget://pinned/{receiver_simple_name}")
}

/// Kotlin String.hashCode: h = 31*h + c, i32 环绕(UTF-16 码元口径; receiver
/// 类名全 ASCII, 码元与 char 一致)。
pub fn java_string_hash_code(s: &str) -> i32 {
    let mut h: i32 = 0;
    for unit in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(unit as i32);
    }
    h
}

/// requestCode(:43): receiver 类全名 hash。
pub fn request_code_for(receiver_simple_name: &str) -> i32 {
    java_string_hash_code(&format!("com.lingion.sleepy.widget.{receiver_simple_name}"))
}

/// 悬浮小窗创建请求(平台壳消费; 本批不创建真窗口)。
#[derive(Debug, Clone, PartialEq)]
pub struct CreateRequest {
    pub receiver_name: &'static str,
    pub width_dp: f32,
    pub height_dp: f32,
    /// 无边框(悬浮小窗定义, 桌面新增承载)。
    pub borderless: bool,
    /// 置顶/穿透/锁定位初值(桌面新增, settings.rs 单点)。
    pub settings: DesktopWidgetSettings,
    /// 显式绑定; 哨兵 0 与缺失都译回 None(display_binding 语义)。
    pub binding_table_id: Option<i64>,
}

/// 形态 → 请求模型: 尺寸取声明档位(widgets-1 forms 唯一真源); 绑定走
/// display_binding 哨兵过滤。variant 不在注册表时返回 None(壳层拒建)。
pub fn build_create_request(variant: &WidgetVariantInfo, binding_table_id: Option<i64>) -> Option<CreateRequest> {
    if !crate::widgets::forms::all_widget_variants().iter().any(|v| v.receiver_name == variant.receiver_name) {
        return None;
    }
    Some(CreateRequest {
        receiver_name: variant.receiver_name,
        width_dp: variant.width_dp as f32,
        height_dp: variant.height_dp as f32,
        borderless: true,
        settings: DesktopWidgetSettings::default(),
        binding_table_id: edit_core::display_binding(binding_table_id),
    })
}

/// PinResult 三态对位(:22/:33/:44-47 + Gallery :227-233)。
#[derive(Debug, Clone, PartialEq)]
pub enum PinOutcome {
    /// REQUESTED: 壳层创建请求已受理(确认与否都无副作用)。
    Requested(CreateRequest),
    /// NOT_SUPPORTED / FAILED 同兜底: 提示资源键。
    Hint(&'static str),
}

/// supported = 预检(:33); requested = 创建受理布尔(:44-47)。
pub fn pin_outcome(supported: bool, requested: bool, request: &CreateRequest) -> PinOutcome {
    if !supported {
        return PinOutcome::Hint("widget_add_unsupported_hint");
    }
    if requested {
        PinOutcome::Requested(request.clone())
    } else {
        PinOutcome::Hint("widget_add_unsupported_hint")
    }
}

/// callback 身份(壳层回灌实例 id 用)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedCallbackAction {
    pub action: String,
    pub uri: String,
    pub request_code: i32,
}

/// 创建结果汇总(壳层消费入口)。
#[derive(Debug, Clone, PartialEq)]
pub struct CreateOutcome {
    pub pin: PinOutcome,
    pub callback_action: PinnedCallbackAction,
}

/// 首添两路(WidgetConfigureCore.kt:34, 消费 widgets-1 configure 单点)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigureRoute {
    /// 无记录 → 写哨兵自动完成, 无 UI。
    FirstAddAutoFinish,
    /// 哨兵或真实绑定 → 已存在, 进编辑页。
    OpenEditor,
}

pub fn configure_route(existing_binding: Option<i64>) -> ConfigureRoute {
    if configure::is_first_add(existing_binding) {
        ConfigureRoute::FirstAddAutoFinish
    } else {
        ConfigureRoute::OpenEditor
    }
}

/// 首添落库: 哨兵 0 经 binding 单点写入(FIRST_ADD_BINDING 契约)。
pub fn first_add_write(raw: &mut HashMap<String, i64>, widget_id: i32) {
    binding::write(raw, widget_id, configure::FIRST_ADD_BINDING);
}