//! WidgetVariant / WidgetVariantInfo / PinWidgetRouting / GlobalWidgetCompatibility
//! (b356e2349)直译 + 滚动归属不变量决策。
//! ALL_WIDGET_VARIANTS 是刷新广播与管理页的唯一真源, 顺序即契约;
//! receiver 类在桌面端以类名字符串标识(资源 id → 资源名字面量)。
//! 滚动归属: 网格族恒静止; 其余族仅显式开滚动且内容超高且 FIXED 窗排不下才滚
//! (forceScroll = scrollEnabled && contentH > hDp && window == null)。

use std::collections::HashMap;
use std::sync::OnceLock;

/// WidgetVariant.kt: 枚举声明序即契约。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetVariant {
    Regular,
    Small,
}

impl WidgetVariant {
    pub const ALL: [WidgetVariant; 2] = [WidgetVariant::Regular, WidgetVariant::Small];
}

// 三档声明尺寸, 与 res/xml/*_widget_info.xml 的 minWidth/minHeight 逐一对应。
pub const S_W: i32 = 110;
pub const S_H: i32 = 110; // 2x2
pub const M_W: i32 = 300;
pub const M_H: i32 = 160; // 4x2
pub const L_W: i32 = 300;
pub const L_H: i32 = 250; // 4x4

/// WidgetVariantInfo data class: receiver 类名 + label/preview 资源名 + 声明尺寸。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WidgetVariantInfo {
    pub receiver_name: &'static str,
    pub display_name_res: &'static str,
    pub preview_image_res: &'static str,
    pub width_dp: i32,
    pub height_dp: i32,
}

const fn v(
    receiver_name: &'static str,
    display_name_res: &'static str,
    preview_image_res: &'static str,
    width_dp: i32,
    height_dp: i32,
) -> WidgetVariantInfo {
    WidgetVariantInfo {
        receiver_name,
        display_name_res,
        preview_image_res,
        width_dp,
        height_dp,
    }
}

/// ALL_WIDGET_VARIANTS(WidgetVariantInfo.kt): 15 条按声明序。
pub fn all_widget_variants() -> &'static [WidgetVariantInfo] {
    const ALL: [WidgetVariantInfo; 15] = [
        v(
            "WeekGridWidgetProvider",
            "widget_week_grid_label",
            "widget_preview_weekgrid",
            L_W,
            L_H,
        ),
        v(
            "WeekGridSmallWidgetProvider",
            "widget_week_grid_small_label",
            "widget_preview_weekgrid_small",
            S_W,
            S_H,
        ),
        v(
            "WeekGridVerticalWidgetProvider",
            "widget_week_grid_vertical_label",
            "widget_preview_weekgrid_vertical",
            M_W,
            M_H,
        ),
        v(
            "WeekGridHorizontalWidgetProvider",
            "widget_week_grid_horizontal_label",
            "widget_preview_weekgrid_horizontal",
            M_W,
            M_H,
        ),
        v(
            "TodayWidgetReceiver",
            "widget_today_label",
            "widget_preview_today",
            L_W,
            L_H,
        ),
        v(
            "TodaySmallWidgetReceiver",
            "widget_today_small_label",
            "widget_preview_today_small",
            S_W,
            S_H,
        ),
        v(
            "WeekListWidgetReceiver",
            "widget_week_list_label",
            "widget_preview_weeklist",
            L_W,
            L_H,
        ),
        v(
            "WeekListSmallWidgetReceiver",
            "widget_week_list_small_label",
            "widget_preview_weeklist_small",
            S_W,
            S_H,
        ),
        v(
            "WeekViewWidgetReceiver",
            "widget_week_view_label",
            "widget_preview_weekview",
            L_W,
            L_H,
        ),
        v(
            "WeekViewSmallWidgetReceiver",
            "widget_week_view_small_label",
            "widget_preview_weekview_small",
            S_W,
            S_H,
        ),
        v(
            "TwoDayWidgetReceiver",
            "widget_twoday_label",
            "widget_preview_twoday",
            L_W,
            L_H,
        ),
        v(
            "TwoDaySmallWidgetReceiver",
            "widget_twoday_small_label",
            "widget_preview_twoday_small",
            S_W,
            S_H,
        ),
        v(
            "TodayWideWidgetReceiver",
            "widget_today_wide_label",
            "widget_preview_today_wide",
            M_W,
            M_H,
        ),
        v(
            "TwoDayWideWidgetReceiver",
            "widget_twoday_wide_label",
            "widget_preview_twoday_wide",
            M_W,
            M_H,
        ),
        v(
            "WeekListWideWidgetReceiver",
            "widget_week_list_wide_label",
            "widget_preview_weeklist_wide",
            M_W,
            M_H,
        ),
    ];
    &ALL
}

/// 历史短 key 规则(PinWidgetRouting.kt): 顺序去 Receiver/Provider/Small 后缀,
/// 再去 Widget 中缀, 全小写。
fn short_key(simple_name: &str) -> String {
    let mut s = simple_name.to_string();
    for suffix in ["Receiver", "Provider", "Small"] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            s = stripped.to_string();
        }
    }
    s.replace("Widget", "").to_ascii_lowercase()
}

/// typeKeyToClass: 从注册表派生双入口(simpleName 全小写 + 历史短 key)。
fn type_key_to_receiver() -> &'static HashMap<String, &'static str> {
    static MAP: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = HashMap::new();
        for variant in all_widget_variants() {
            map.insert(
                variant.receiver_name.to_ascii_lowercase(),
                variant.receiver_name,
            );
            map.insert(short_key(variant.receiver_name), variant.receiver_name);
        }
        map
    })
}

/// PinWidgetRouting.resolveClass: 未知/空/None 一律回落 WeekGrid(永不空)。
pub fn pin_resolve(widget_type: Option<&str>) -> &'static str {
    widget_type
        .map(|t| sleepy_core::wakeup::compat::grammar::kotlin_trim(t).to_ascii_lowercase())
        .and_then(|k| type_key_to_receiver().get(k.as_str()).copied())
        .unwrap_or("WeekGridWidgetProvider")
}

/// 五形态族(含档位变体): 滚动归属按族判定。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetFamily {
    Today,
    TodaySmall,
    TodayWide,
    TwoDay,
    TwoDaySmall,
    TwoDayWide,
    WeekList,
    WeekListSmall,
    WeekListWide,
    WeekView,
    WeekViewSmall,
    WeekGrid,
    WeekGridSmall,
    WeekGridVertical,
    WeekGridHorizontal,
}

/// per-widget 滚动开关生效值(scroll::resolve 的输出档位)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetScrollPolicy {
    Fixed,
    Scroll,
}

/// 静态半不变量: 网格族(含紧凑竖/横)恒静止, 其余族允许滚动。
pub fn family_scroll_allowed(family: WidgetFamily) -> bool {
    !matches!(
        family,
        WidgetFamily::WeekGrid
            | WidgetFamily::WeekGridSmall
            | WidgetFamily::WeekGridVertical
            | WidgetFamily::WeekGridHorizontal
    )
}

/// 滚动归属决策(不变量本身): 网格族任何组合都不滚; 其余族仅
/// 显式开滚动 && 内容高 > 窗高 && FIXED 窗排不下(window_fits=false)才滚。
pub fn scroll_decision(
    family: WidgetFamily,
    policy: WidgetScrollPolicy,
    content_h_dp: f32,
    window_h_dp: f32,
    fixed_window_fits: bool,
) -> bool {
    family_scroll_allowed(family)
        && policy == WidgetScrollPolicy::Scroll
        && content_h_dp > window_h_dp
        && !fixed_window_fits
}

/// WidgetIntegrationTier(GlobalWidgetCompatibility.kt)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetIntegrationTier {
    StandardAppWidget,
    PublicVendorExtension,
    PlatformBound,
}

/// GlobalWidgetVendor data class。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlobalWidgetVendor {
    pub id: &'static str,
    pub display_name: &'static str,
    pub tier: WidgetIntegrationTier,
    pub standard_app_widget_supported: bool,
    pub private_surface: Option<&'static str>,
}

const fn vendor(
    id: &'static str,
    display_name: &'static str,
    tier: WidgetIntegrationTier,
    standard_app_widget_supported: bool,
    private_surface: Option<&'static str>,
) -> GlobalWidgetVendor {
    GlobalWidgetVendor {
        id,
        display_name,
        tier,
        standard_app_widget_supported,
        private_surface,
    }
}

/// GLOBAL_WIDGET_VENDORS: 29 厂商按声明序, 顺序即契约。
pub const GLOBAL_WIDGET_VENDORS: [GlobalWidgetVendor; 29] = [
    vendor(
        "google",
        "Google Pixel / AOSP",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "samsung",
        "Samsung Galaxy / One UI",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "sony",
        "Sony Xperia",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "motorola",
        "Motorola / Lenovo",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "asus",
        "ASUS Zenfone / ROG",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "nothing",
        "Nothing",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "hmd",
        "HMD / Nokia",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "tecno",
        "TECNO",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "infinix",
        "Infinix",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "itel",
        "itel",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "zte",
        "ZTE",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "tcl",
        "TCL",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "sharp",
        "Sharp",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "fujitsu",
        "Fujitsu",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "panasonic",
        "Panasonic",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "kyocera",
        "Kyocera",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "cat",
        "CAT",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "unihertz",
        "Unihertz",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "doogee",
        "DOOGEE",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "ulefone",
        "Ulefone",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "blackview",
        "Blackview",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "vivo",
        "vivo / OriginOS",
        WidgetIntegrationTier::PublicVendorExtension,
        true,
        Some("OriginOS atomic component review"),
    ),
    vendor(
        "xiaomi",
        "Xiaomi / HyperOS",
        WidgetIntegrationTier::PublicVendorExtension,
        true,
        Some("AppVault exposure and store review"),
    ),
    vendor(
        "oppo",
        "OPPO / ColorOS",
        WidgetIntegrationTier::PlatformBound,
        true,
        Some("Pantanal / UPK authorization"),
    ),
    vendor(
        "honor",
        "HONOR / MagicOS",
        WidgetIntegrationTier::PlatformBound,
        true,
        Some("YOYO / MagicOS card authorization"),
    ),
    vendor(
        "huawei",
        "Huawei EMUI",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        None,
    ),
    vendor(
        "harmonyos-next",
        "Huawei HarmonyOS NEXT",
        WidgetIntegrationTier::PlatformBound,
        false,
        Some("Native service card HAP / ArkTS"),
    ),
    vendor(
        "meizu",
        "Meizu / Flyme",
        WidgetIntegrationTier::StandardAppWidget,
        true,
        Some("No public Aicy card protocol"),
    ),
    vendor(
        "snapdragon-spaces",
        "Qualcomm Snapdragon Spaces",
        WidgetIntegrationTier::PlatformBound,
        false,
        Some("Separate XR platform"),
    ),
];

pub fn vendor_by_id(id: &str) -> Option<&'static GlobalWidgetVendor> {
    GLOBAL_WIDGET_VENDORS.iter().find(|v| v.id == id)
}

// ── 刷新广播清单与厂商动作(WidgetUpdaterWiringTest / WidgetVendorActionsTest) ──

/// WidgetUpdater.remoteViewsReceiverClasses: 全部变体 receiver 的声明序清单,
/// 数据变更同步广播覆盖每一类(普通与小尺寸都在内)。
pub fn refresh_receiver_names() -> Vec<&'static str> {
    all_widget_variants()
        .iter()
        .map(|v| v.receiver_name)
        .collect()
}

/// WidgetEditWideGridSection.appliesTo: 宽网格编辑段只出现在可解析模式的
/// 两个显式 4x2 新接收器上, 旧宽接收器与其余家族都不出现。
pub fn edit_wide_grid_applies_to(receiver_simple_name: Option<&str>) -> bool {
    crate::widgets::wide_layout::mode_for_receiver_name(receiver_simple_name).is_some()
}

/// WidgetVendorActions.XIAOMI_UPDATE_ACTION: 小米公开 AppVault 广播,
/// 复用接收器正常更新路径, 不引入厂商专属渲染。
pub const XIAOMI_UPDATE_ACTION: &str = "miui.appwidget.action.APPWIDGET_UPDATE";
