//! WidgetVariant / WidgetVariantInfo / PinWidgetRouting / GlobalWidgetCompatibility
//! (b356e2349)契约测试。基线逐值: WidgetVariantInfoTest 6 / PinWidgetRoutingTest 4。
//! 注册表顺序锁(15 条按声明序), S/M/L 三档声明尺寸与资源名逐字锁;
//! 路由双 key(simpleName 全小写 + 历史短 key)与未知回落 WeekGrid 锁;
//! 滚动归属不变量: 网格族恒静止, 其余族仅内容超高且 FIXED 窗排不下才滚。

use sleepy_app::widgets::forms::{
    all_widget_variants, family_scroll_allowed, pin_resolve, scroll_decision, vendor_by_id,
    WidgetFamily, WidgetScrollPolicy, WidgetVariant, GLOBAL_WIDGET_VENDORS, L_H, L_W, M_H, M_W,
    S_H, S_W,
};

// ---- WidgetVariant 枚举顺序 ----

#[test]
fn widget_variant_enum_order_is_regular_then_small() {
    assert_eq!(
        WidgetVariant::ALL,
        [WidgetVariant::Regular, WidgetVariant::Small]
    );
}

// ---- 尺寸三档 ----

#[test]
fn declared_size_tiers_match_info_xml_contract() {
    assert_eq!((S_W, S_H), (110, 110), "2x2");
    assert_eq!((M_W, M_H), (300, 160), "4x2");
    assert_eq!((L_W, L_H), (300, 250), "4x4");
}

// ---- ALL_WIDGET_VARIANTS 注册表 ----

#[test]
fn all_variants_registry_has_15_entries_in_declaration_order() {
    let v = all_widget_variants();
    assert_eq!(v.len(), 15);
    let names: Vec<&str> = v.iter().map(|i| i.receiver_name).collect();
    assert_eq!(
        names,
        vec![
            "WeekGridWidgetProvider",
            "WeekGridSmallWidgetProvider",
            "WeekGridVerticalWidgetProvider",
            "WeekGridHorizontalWidgetProvider",
            "TodayWidgetReceiver",
            "TodaySmallWidgetReceiver",
            "WeekListWidgetReceiver",
            "WeekListSmallWidgetReceiver",
            "WeekViewWidgetReceiver",
            "WeekViewSmallWidgetReceiver",
            "TwoDayWidgetReceiver",
            "TwoDaySmallWidgetReceiver",
            "TodayWideWidgetReceiver",
            "TwoDayWideWidgetReceiver",
            "WeekListWideWidgetReceiver",
        ],
        "顺序即契约: 管理页与刷新广播共用同一份列表"
    );
}

#[test]
fn every_variant_has_unique_receiver_and_label_and_preview() {
    let v = all_widget_variants();
    let mut names: Vec<&str> = v.iter().map(|i| i.receiver_name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), v.len(), "receiver 类不得重复");
    let mut labels: Vec<&str> = v.iter().map(|i| i.display_name_res).collect();
    labels.sort_unstable();
    labels.dedup();
    assert_eq!(labels.len(), v.len());
    let mut previews: Vec<&str> = v.iter().map(|i| i.preview_image_res).collect();
    previews.sort_unstable();
    previews.dedup();
    assert_eq!(previews.len(), v.len(), "预览资源必须唯一");
}

#[test]
fn variant_resources_and_sizes_match_baseline_literals() {
    let v = all_widget_variants();
    // 逐条锁 label/preview 资源名与声明尺寸(资源名字面量证明分支选择)。
    let expect: [(&str, &str, &str, i32, i32); 15] = [
        (
            "WeekGridWidgetProvider",
            "widget_week_grid_label",
            "widget_preview_weekgrid",
            L_W,
            L_H,
        ),
        (
            "WeekGridSmallWidgetProvider",
            "widget_week_grid_small_label",
            "widget_preview_weekgrid_small",
            S_W,
            S_H,
        ),
        (
            "WeekGridVerticalWidgetProvider",
            "widget_week_grid_vertical_label",
            "widget_preview_weekgrid_vertical",
            M_W,
            M_H,
        ),
        (
            "WeekGridHorizontalWidgetProvider",
            "widget_week_grid_horizontal_label",
            "widget_preview_weekgrid_horizontal",
            M_W,
            M_H,
        ),
        (
            "TodayWidgetReceiver",
            "widget_today_label",
            "widget_preview_today",
            L_W,
            L_H,
        ),
        (
            "TodaySmallWidgetReceiver",
            "widget_today_small_label",
            "widget_preview_today_small",
            S_W,
            S_H,
        ),
        (
            "WeekListWidgetReceiver",
            "widget_week_list_label",
            "widget_preview_weeklist",
            L_W,
            L_H,
        ),
        (
            "WeekListSmallWidgetReceiver",
            "widget_week_list_small_label",
            "widget_preview_weeklist_small",
            S_W,
            S_H,
        ),
        (
            "WeekViewWidgetReceiver",
            "widget_week_view_label",
            "widget_preview_weekview",
            L_W,
            L_H,
        ),
        (
            "WeekViewSmallWidgetReceiver",
            "widget_week_view_small_label",
            "widget_preview_weekview_small",
            S_W,
            S_H,
        ),
        (
            "TwoDayWidgetReceiver",
            "widget_twoday_label",
            "widget_preview_twoday",
            L_W,
            L_H,
        ),
        (
            "TwoDaySmallWidgetReceiver",
            "widget_twoday_small_label",
            "widget_preview_twoday_small",
            S_W,
            S_H,
        ),
        (
            "TodayWideWidgetReceiver",
            "widget_today_wide_label",
            "widget_preview_today_wide",
            M_W,
            M_H,
        ),
        (
            "TwoDayWideWidgetReceiver",
            "widget_twoday_wide_label",
            "widget_preview_twoday_wide",
            M_W,
            M_H,
        ),
        (
            "WeekListWideWidgetReceiver",
            "widget_week_list_wide_label",
            "widget_preview_weeklist_wide",
            M_W,
            M_H,
        ),
    ];
    for (info, (name, label, preview, w, h)) in v.iter().zip(expect) {
        assert_eq!(info.receiver_name, name);
        assert_eq!(info.display_name_res, label);
        assert_eq!(info.preview_image_res, preview);
        assert_eq!(info.width_dp, w);
        assert_eq!(info.height_dp, h);
    }
}

#[test]
fn variant_kind_counts_match_design_section_7() {
    // Today/TwoDay/WeekList 三族 base+small+wide=3, WeekView=2, WeekGrid=4。
    let v = all_widget_variants();
    let count = |suffixes: &[&str]| {
        v.iter()
            .map(|i| {
                let mut s = i.receiver_name.to_string();
                for suf in suffixes {
                    if let Some(stripped) = s.strip_suffix(suf) {
                        s = stripped.to_string();
                        break;
                    }
                }
                s
            })
            .collect::<Vec<_>>()
    };
    let kinds = count(&[
        "SmallWidgetProvider",
        "SmallWidgetReceiver",
        "WideWidgetReceiver",
        "WideWidgetProvider",
        "VerticalWidgetProvider",
        "HorizontalWidgetProvider",
        "WidgetProvider",
        "WidgetReceiver",
    ]);
    for (kind, expect) in [
        ("Today", 3),
        ("TwoDay", 3),
        ("WeekList", 3),
        ("WeekView", 2),
        ("WeekGrid", 4),
    ] {
        assert_eq!(
            kinds.iter().filter(|k| k.as_str() == kind).count(),
            expect,
            "kind={kind}"
        );
    }
}

#[test]
fn compact_week_variants_registered_independently_wide_provider_absent() {
    let v = all_widget_variants();
    assert_eq!(
        v.iter()
            .filter(|i| i.receiver_name == "WeekGridVerticalWidgetProvider")
            .count(),
        1
    );
    assert_eq!(
        v.iter()
            .filter(|i| i.receiver_name == "WeekGridHorizontalWidgetProvider")
            .count(),
        1
    );
    assert_eq!(
        v.iter()
            .filter(|i| i.receiver_name == "WeekGridWideWidgetProvider")
            .count(),
        0,
        "宽网格 provider 不进注册表"
    );
}

// ---- PinWidgetRouting ----

#[test]
fn pin_every_variant_routable_by_simple_name_and_short_key() {
    for info in all_widget_variants() {
        let simple = info.receiver_name.to_ascii_lowercase();
        assert_eq!(
            pin_resolve(Some(&simple)),
            info.receiver_name,
            "simple key={simple}"
        );
        // 历史短 key: 去 Receiver/Provider 后缀 + 去 Small 后缀 + 去 Widget 中缀。
        let mut s = info.receiver_name.to_string();
        for suf in ["Receiver", "Provider"] {
            if let Some(stripped) = s.strip_suffix(suf) {
                s = stripped.to_string();
                break;
            }
        }
        if let Some(stripped) = s.strip_suffix("Small") {
            s = stripped.to_string();
        }
        let short = s.replace("Widget", "").to_ascii_lowercase();
        assert_eq!(
            pin_resolve(Some(&short)),
            info.receiver_name,
            "short key={short}"
        );
    }
}

#[test]
fn pin_routed_set_matches_registry_one_to_one() {
    let mut routed: Vec<&str> = all_widget_variants()
        .iter()
        .map(|i| pin_resolve(Some(&i.receiver_name.to_ascii_lowercase())))
        .collect();
    routed.sort_unstable();
    routed.dedup();
    assert_eq!(routed.len(), 15);
    assert_eq!(
        pin_resolve(Some("weekgridvertical")),
        "WeekGridVerticalWidgetProvider"
    );
    assert_eq!(
        pin_resolve(Some("weekgridhorizontal")),
        "WeekGridHorizontalWidgetProvider"
    );
    // weekgridwide 不在双 key 表 → 回落 WeekGrid(宽网格无独立 pin 入口)。
    assert_eq!(pin_resolve(Some("weekgridwide")), "WeekGridWidgetProvider");
}

#[test]
fn pin_unknown_empty_or_none_falls_back_to_weekgrid() {
    assert_eq!(
        pin_resolve(Some("garbage-unknown-type")),
        "WeekGridWidgetProvider"
    );
    assert_eq!(pin_resolve(Some("")), "WeekGridWidgetProvider");
    assert_eq!(pin_resolve(None), "WeekGridWidgetProvider");
    assert_eq!(
        pin_resolve(Some("  TODAY ")),
        "TodayWidgetReceiver",
        "trim + 大小写不敏感"
    );
}

#[test]
fn pin_trim_follows_kotlin_char_whitespace_not_rust() {
    // W3: U+001C/1F 属 Kotlin 空白(剥后可路由); NEL U+0085 非空白(保留则未知回落)。
    assert_eq!(
        pin_resolve(Some("\u{1C}today\u{1F}")),
        "TodayWidgetReceiver"
    );
    assert_eq!(
        pin_resolve(Some("\u{85}today\u{85}")),
        "WeekGridWidgetProvider"
    );
}

#[test]
fn pin_legacy_handwritten_keys_keep_resolving() {
    assert_eq!(pin_resolve(Some("weekgrid")), "WeekGridWidgetProvider");
    assert_eq!(pin_resolve(Some("today")), "TodayWidgetReceiver");
    assert_eq!(pin_resolve(Some("twoday")), "TwoDayWidgetReceiver");
    assert_eq!(pin_resolve(Some("weeklist")), "WeekListWidgetReceiver");
}

// ---- 滚动归属不变量(锁不变量本身, 非快照) ----

#[test]
fn grid_family_never_scrolls_regardless_of_size_or_policy() {
    // 不变量: 任何网格族形态, 任何内容高/窗高/策略组合, 一律不滚。
    for family in [
        WidgetFamily::WeekGrid,
        WidgetFamily::WeekGridSmall,
        WidgetFamily::WeekGridVertical,
        WidgetFamily::WeekGridHorizontal,
    ] {
        for policy in [WidgetScrollPolicy::Fixed, WidgetScrollPolicy::Scroll] {
            for (content_h, window_h) in [(100.0, 500.0), (900.0, 100.0), (250.0, 250.0)] {
                assert!(
                    !scroll_decision(family, policy, content_h, window_h, false),
                    "网格恒静止: family={family:?} policy={policy:?}"
                );
            }
        }
    }
}

#[test]
fn non_grid_family_scrolls_only_when_policy_scroll_and_overflow_and_no_fixed_window() {
    for family in [
        WidgetFamily::Today,
        WidgetFamily::TodaySmall,
        WidgetFamily::TodayWide,
        WidgetFamily::TwoDay,
        WidgetFamily::TwoDaySmall,
        WidgetFamily::TwoDayWide,
        WidgetFamily::WeekList,
        WidgetFamily::WeekListSmall,
        WidgetFamily::WeekListWide,
        WidgetFamily::WeekView,
        WidgetFamily::WeekViewSmall,
    ] {
        // FIXED 策略恒不滚; 内容不超高恒不滚; FIXED 窗已排下(window_fits=true)不滚。
        assert!(
            !scroll_decision(family, WidgetScrollPolicy::Fixed, 900.0, 100.0, false),
            "{family:?}"
        );
        assert!(
            !scroll_decision(family, WidgetScrollPolicy::Scroll, 100.0, 500.0, false),
            "{family:?}"
        );
        assert!(
            !scroll_decision(family, WidgetScrollPolicy::Scroll, 900.0, 100.0, true),
            "{family:?}"
        );
        assert!(
            scroll_decision(family, WidgetScrollPolicy::Scroll, 900.0, 100.0, false),
            "{family:?}"
        );
    }
}

#[test]
fn family_scroll_allowed_is_the_static_half_of_the_invariant() {
    assert!(!family_scroll_allowed(WidgetFamily::WeekGrid));
    assert!(!family_scroll_allowed(WidgetFamily::WeekGridSmall));
    assert!(!family_scroll_allowed(WidgetFamily::WeekGridVertical));
    assert!(!family_scroll_allowed(WidgetFamily::WeekGridHorizontal));
    assert!(family_scroll_allowed(WidgetFamily::Today));
    assert!(family_scroll_allowed(WidgetFamily::WeekViewSmall));
}

// ---- GlobalWidgetCompatibility ----

#[test]
fn vendor_registry_has_29_entries_with_unique_ids() {
    assert_eq!(GLOBAL_WIDGET_VENDORS.len(), 29);
    let mut ids: Vec<&str> = GLOBAL_WIDGET_VENDORS.iter().map(|v| v.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 29);
}

#[test]
fn vendor_tier_boundaries_match_baseline() {
    let pixel = vendor_by_id("google").unwrap();
    assert!(pixel.standard_app_widget_supported);
    assert_eq!(pixel.private_surface, None);
    let harmony = vendor_by_id("harmonyos-next").unwrap();
    assert!(
        !harmony.standard_app_widget_supported,
        "鸿蒙 NEXT 无标准 AppWidget 面"
    );
    assert_eq!(
        harmony.private_surface,
        Some("Native service card HAP / ArkTS")
    );
    let oppo = vendor_by_id("oppo").unwrap();
    assert_eq!(oppo.private_surface, Some("Pantanal / UPK authorization"));
    let meizu = vendor_by_id("meizu").unwrap();
    assert!(meizu.standard_app_widget_supported);
    assert_eq!(
        meizu.private_surface,
        Some("No public Aicy card protocol"),
        "标准面支持但记录私有面缺协议"
    );
    assert!(vendor_by_id("no-such-vendor").is_none());
}
