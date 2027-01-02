//! screens/widgets/create — 「创建悬浮小窗」决策契约(widgets-2 单元 5)。
//! 创建语义对位(用户裁决 + docs/DESIGN.md :135-137):
//! 安卓「添加到桌面」pin 通路(WidgetPinRequest.kt)→ 桌面「创建悬浮小窗」
//! (无边框置顶 egui viewport)。本批只交付窗口请求模型与决策, 不创建真窗口。
//! 基线证据(b356e2349):
//! - WidgetPinRequest.kt:22 PinResult 三态 REQUESTED/NOT_SUPPORTED/FAILED;
//!   :26 ACTION_PINNED; :29 PINNED_URI_PREFIX; :33 预检不支持 → NOT_SUPPORTED;
//!   :44-47 requestPin 布尔 → REQUESTED/FAILED; :43 requestCode = 类全名 hash;
//! - WidgetGalleryScreen.kt:227-233 NOT_SUPPORTED/FAILED → 提示
//!   widget_add_unsupported_hint; REQUESTED → 无副作用(系统确认与否都成立);
//! - WidgetConfigureCore.kt:24 FIRST_ADD_BINDING=0 哨兵; :34 无记录=首添;
//!   哨兵或真实绑定=已存在 → 编辑页(两路)。
//!   单点消费(widgets-1): forms::all_widget_variants(15 变体唯一真源)、
//!   size::pick_size_dp/fallback_size_dp、cores::configure/binding。

use std::collections::HashMap;

use sleepy_app::screens::widgets::create::{
    build_create_request, configure_route, first_add_write, java_string_hash_code,
    pin_callback_uri, pin_outcome, pinned_callback_action, request_code_for, ConfigureRoute,
    CreateOutcome, CreateRequest, PinOutcome, PinnedCallbackAction,
};
use sleepy_app::screens::widgets::settings::DesktopWidgetSettings;
use sleepy_app::widgets::cores::binding;
use sleepy_app::widgets::forms::all_widget_variants;

// ---- PinResult 三态对位(WidgetPinRequest.kt:22/:33/:44-47) ----

#[test]
fn unsupported_maps_to_hint_and_requested_maps_to_window_request() {
    let variant = &all_widget_variants()[0]; // WeekGridWidgetProvider
    let req = build_create_request(variant, None).unwrap();
    assert_eq!(
        pin_outcome(true, true, &req),
        PinOutcome::Requested(req.clone())
    );
    // NOT_SUPPORTED 与 FAILED 同兜底(:228-229 同一支)。
    assert_eq!(
        pin_outcome(false, false, &req),
        PinOutcome::Hint("widget_add_unsupported_hint")
    );
    assert_eq!(
        pin_outcome(true, false, &req),
        PinOutcome::Hint("widget_add_unsupported_hint")
    );
}

#[test]
fn requested_outcome_carries_no_side_effect_flag() {
    // :13 用户确认与否都无副作用 → 请求模型只声明, 不带强制落库。
    let variant = &all_widget_variants()[4]; // TodayWidgetReceiver
    let req = build_create_request(variant, None).unwrap();
    match pin_outcome(true, true, &req) {
        PinOutcome::Requested(r) => assert_eq!(r, req),
        other => panic!("REQUESTED 必须携带请求模型, got {other:?}"),
    }
}

// ---- callback 常量与 requestCode(:26/:29/:43) ----

#[test]
fn pinned_callback_constants_are_literal() {
    assert_eq!(
        pinned_callback_action(),
        "com.lingion.sleepy.widget.ACTION_PINNED"
    );
    assert_eq!(
        pin_callback_uri("TodayWidgetReceiver"),
        "sleepy-widget://pinned/TodayWidgetReceiver"
    );
}

#[test]
fn request_code_is_java_string_hash_of_full_class_name() {
    // Kotlin String.hashCode 口径: 31 进位, i32 环绕(字面真值为独立 oracle)。
    assert_eq!(java_string_hash_code(""), 0);
    assert_eq!(java_string_hash_code("a"), 97);
    assert_eq!(java_string_hash_code("abc"), 96354);
    // 类全名 hash 字面真值(JDK String.hashCode 语义外部核算), 测试内零公式重算。
    assert_eq!(
        java_string_hash_code("com.lingion.sleepy.widget.TodayWidgetReceiver"),
        17784141
    );
    assert_eq!(request_code_for("TodayWidgetReceiver"), 17784141);
    // 不同变体 requestCode 互不覆盖(:43 注释语义)。
    let codes: Vec<i32> = all_widget_variants()
        .iter()
        .map(|v| request_code_for(v.receiver_name))
        .collect();
    let mut sorted = codes.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), codes.len(), "15 变体 requestCode 互异");
}

#[test]
fn hash_code_non_ascii_and_supplementary_plane_literal_oracles() {
    // 独立 oracle(JDK String.hashCode 外部核算字面真值):
    // BMP 非 ASCII 单码元直接累加。
    assert_eq!(java_string_hash_code("é"), 233);
    assert_eq!(java_string_hash_code("中"), 20013);
    assert_eq!(java_string_hash_code("中文"), 646394);
    // 增补平面反例: 😀 = U+1F600 → 代理对 0xD83D,0xDE00,
    // hash = 0xD83D*31 + 0xDE00 = 1772899; 若误按 chars/码点口径结果必不同。
    assert_eq!(java_string_hash_code("😀"), 1772899);
    assert_eq!(java_string_hash_code("é中😀"), 27946695);
    // Java 著名同 hash 对(31 进位 i32 环绕成立)。
    assert_eq!(java_string_hash_code("Aa"), 2112);
    assert_eq!(java_string_hash_code("BB"), 2112);
}

// ---- 窗口请求模型(桌面新增承载) ----

#[test]
fn create_request_is_borderless_always_on_top_with_declared_size() {
    let variant = &all_widget_variants()[0]; // WeekGrid 300x250
    let req = build_create_request(variant, None).unwrap();
    assert_eq!(
        req,
        CreateRequest {
            receiver_name: "WeekGridWidgetProvider",
            width_dp: 300.0,
            height_dp: 250.0,
            borderless: true,
            settings: DesktopWidgetSettings::default(),
            binding_table_id: None,
        }
    );
    assert!(req.settings.always_on_top, "悬浮小窗定义即置顶");
}

#[test]
fn every_variant_yields_a_request_with_its_declared_size() {
    for variant in all_widget_variants() {
        let req = build_create_request(variant, None).unwrap();
        assert_eq!(req.receiver_name, variant.receiver_name);
        assert_eq!(req.width_dp, variant.width_dp as f32);
        assert_eq!(req.height_dp, variant.height_dp as f32);
        assert!(req.borderless);
    }
}

#[test]
fn explicit_binding_flows_into_request() {
    let variant = &all_widget_variants()[4];
    let req = build_create_request(variant, Some(7)).unwrap();
    assert_eq!(req.binding_table_id, Some(7));
    // 哨兵 0 不当显式绑定(消费 display_binding 语义)。
    let req0 = build_create_request(variant, Some(0)).unwrap();
    assert_eq!(
        req0.binding_table_id, None,
        "FIRST_ADD_BINDING 哨兵译回跟随默认"
    );
}

#[test]
fn size_hint_selection_consumes_widgets1_pick_size_single_point() {
    // hint 命中候选 → 取差和最小; 无 hint → 声明尺寸。
    let sizes = [(300.0f32, 160.0f32), (300.0, 250.0)];
    let picked = sleepy_app::widgets::size::pick_size_dp(&sizes, Some((300.0, 160.0)));
    assert_eq!(picked, Some((300.0, 160.0)));
    let fallback = sleepy_app::widgets::size::fallback_size_dp(0, 0, 300, 250);
    assert_eq!(fallback, (300, 250), "MIN 缺失退 MAX(widgets-1 单点)");
}

// ---- 首添两路(WidgetConfigureCore.kt:24/:34) ----

#[test]
fn configure_route_absent_is_first_add_sentinel_or_real_goes_edit() {
    assert_eq!(configure_route(None), ConfigureRoute::FirstAddAutoFinish);
    assert_eq!(
        configure_route(Some(0)),
        ConfigureRoute::OpenEditor,
        "哨兵=已存在"
    );
    assert_eq!(configure_route(Some(7)), ConfigureRoute::OpenEditor);
}

#[test]
fn first_add_writes_sentinel_via_binding_single_point() {
    let mut raw: HashMap<String, i64> = HashMap::new();
    first_add_write(&mut raw, 96);
    assert_eq!(binding::read(&raw, 96), Some(0), "哨兵 0 落库");
    assert_eq!(
        configure_route(binding::read(&raw, 96)),
        ConfigureRoute::OpenEditor
    );
    // 二次进入不重写哨兵(:34 注释: 否则长按编辑路线静默失效)。
    binding::write(&mut raw, 96, 7);
    assert_eq!(
        configure_route(binding::read(&raw, 96)),
        ConfigureRoute::OpenEditor
    );
    assert_eq!(binding::read(&raw, 96), Some(7));
}

// ---- 创建结果汇总(壳层消费入口) ----

#[test]
fn create_outcome_requested_carries_request_and_callback_identity() {
    let variant = &all_widget_variants()[4];
    let req = build_create_request(variant, None).unwrap();
    let outcome = CreateOutcome {
        pin: pin_outcome(true, true, &req),
        callback_action: PinnedCallbackAction {
            action: pinned_callback_action().to_string(),
            uri: pin_callback_uri(variant.receiver_name),
            request_code: request_code_for(variant.receiver_name),
        },
    };
    assert_eq!(
        outcome.callback_action.uri,
        "sleepy-widget://pinned/TodayWidgetReceiver"
    );
    assert_eq!(
        outcome.callback_action.action,
        "com.lingion.sleepy.widget.ACTION_PINNED"
    );
    assert!(matches!(outcome.pin, PinOutcome::Requested(_)));
}
