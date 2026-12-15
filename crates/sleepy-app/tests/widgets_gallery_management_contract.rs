//! WidgetGalleryData / WidgetManagementCore / WidgetRoutes / WidgetEditCore.
//! filterAvailableTables(b356e2349)契约 + 外观键消费(core-2 单点)。
//! 基线逐值: WidgetGalleryContractTest 2 / WidgetManagementCoreTest 8 /
//! WidgetRoutesTest 3(可纯逻辑折算部分) / WidgetEditCoreTest 6。
//! Intent flags/Compose 画廊 UI 归平台壳折算表。

use sleepy_app::widgets::cores::edit::filter_available_tables;
use sleepy_app::widgets::forms::{all_widget_variants, WidgetVariantInfo};
use sleepy_app::widgets::gallery::{build_groups, row_box_aspect_ratios};
use sleepy_app::widgets::management::{build_placed_items, tap_request_code};
use sleepy_core::model::Course;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

fn variant_by_name(name: &str) -> WidgetVariantInfo {
    *all_widget_variants()
        .iter()
        .find(|v| v.receiver_name == name)
        .unwrap()
}

// ---- WidgetGalleryContractTest ----

#[test]
fn gallery_groups_partition_registry_into_five_families_in_first_seen_order() {
    let groups = build_groups();
    assert_eq!(groups.len(), 5);
    assert_eq!(
        groups.iter().map(|g| g.key.as_str()).collect::<Vec<_>>(),
        vec!["WeekGrid", "Today", "WeekList", "WeekView", "TwoDay"],
        "5 主家族按注册表首现顺序"
    );
    let all: Vec<&WidgetVariantInfo> = groups.iter().flat_map(|g| g.all_variants.iter()).collect();
    assert_eq!(all.len(), all_widget_variants().len(), "15 变体无遗漏");
    for v in all_widget_variants() {
        assert!(all.contains(&v), "变体 {} 必须在分组中", v.receiver_name);
    }
}

#[test]
fn gallery_primary_is_largest_area_variant_and_remaining_excludes_it() {
    for group in build_groups() {
        let area = |v: &WidgetVariantInfo| v.width_dp as i64 * v.height_dp as i64;
        let max_area = group.all_variants.iter().map(area).max().unwrap();
        assert_eq!(
            area(&group.primary_variant),
            max_area,
            "家族 {} 主变体必须最大档",
            group.key
        );
        assert_eq!(max_area, 300 * 250, "当前 5 族最大档均 4x4");
        assert_eq!(
            group.remaining_variants,
            group
                .all_variants
                .iter()
                .filter(|v| **v != group.primary_variant)
                .cloned()
                .collect::<Vec<_>>()
        );
        assert!(group.all_variants.contains(&group.primary_variant));
        assert_eq!(group.is_multi_size, group.all_variants.len() > 1);
    }
}

#[test]
fn gallery_group_members_sorted_by_area_descending_stable() {
    for group in build_groups() {
        let areas: Vec<i64> = group
            .all_variants
            .iter()
            .map(|v| v.width_dp as i64 * v.height_dp as i64)
            .collect();
        let mut sorted = areas.clone();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        assert_eq!(areas, sorted, "家族 {} 组内按面积降序", group.key);
    }
    // WeekGrid 组: L(300x250) 在前, 三个 M/S 按面积; 同面积保持注册表相对序。
    let weekgrid = build_groups()
        .into_iter()
        .find(|g| g.key == "WeekGrid")
        .unwrap();
    assert_eq!(
        weekgrid.all_variants[0].receiver_name,
        "WeekGridWidgetProvider"
    );
    let m_names: Vec<&str> = weekgrid.all_variants[1..]
        .iter()
        .map(|v| v.receiver_name)
        .collect();
    assert_eq!(
        m_names,
        vec![
            "WeekGridVerticalWidgetProvider",
            "WeekGridHorizontalWidgetProvider",
            "WeekGridSmallWidgetProvider"
        ],
        "M(48000)x2 稳定序在 S(12100) 前"
    );
}

#[test]
fn gallery_row_aspect_follows_row_leader_declared_ratio() {
    let variants = all_widget_variants();
    // columns=2: 每排框比例 = 该排面积最大者的声明宽高比。
    let ratios = row_box_aspect_ratios(variants, 2);
    assert_eq!(ratios.len(), variants.len());
    for (i, ratio) in ratios.iter().enumerate() {
        let row_start = i / 2 * 2;
        let row = &variants[row_start..(row_start + 2).min(variants.len())];
        let leader = row
            .iter()
            .max_by_key(|v| v.width_dp as i64 * v.height_dp as i64)
            .unwrap();
        assert_eq!(*ratio, leader.width_dp as f32 / leader.height_dp as f32);
    }
    // 同排全部元素拿到同一个比例(非各自比例)。
    assert_eq!(ratios[0], ratios[1]);
}

#[test]
#[should_panic]
fn gallery_row_aspect_rejects_non_positive_columns() {
    row_box_aspect_ratios(all_widget_variants(), 0);
}

// ---- WidgetManagementCoreTest ----

#[test]
fn management_no_placed_widgets_yields_empty() {
    let variants = [
        variant_by_name("WeekGridWidgetProvider"),
        variant_by_name("TodayWidgetReceiver"),
    ];
    let rows = build_placed_items(&variants, |_| vec![], |_| None, |_| None);
    assert!(rows.is_empty());
}

#[test]
fn management_one_row_per_id_in_enumeration_order() {
    let today = variant_by_name("TodayWidgetReceiver");
    let rows = build_placed_items(&[today], |_| vec![11, 7], |_| None, |_| None);
    assert_eq!(
        rows.iter().map(|r| r.widget_id).collect::<Vec<_>>(),
        vec![11, 7]
    );
    assert!(rows.iter().all(|r| r.variant == today));
}

#[test]
fn management_rows_follow_variant_metadata_order() {
    let weekgrid = variant_by_name("WeekGridWidgetProvider");
    let today = variant_by_name("TodayWidgetReceiver");
    let twoday = variant_by_name("TwoDayWidgetReceiver");
    let rows = build_placed_items(
        &[weekgrid, today, twoday],
        |v| {
            if v.receiver_name == today.receiver_name {
                vec![1]
            } else {
                vec![]
            }
        },
        |_| None,
        |_| None,
    );
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].variant, today);
}

#[test]
fn management_bound_table_resolves_name_and_absent_never_queries() {
    let today = variant_by_name("TodayWidgetReceiver");
    let rows = build_placed_items(
        &[today],
        |_| vec![1],
        |_| Some(5),
        |id| {
            if id == 5 {
                Some("数学课表".to_string())
            } else {
                None
            }
        },
    );
    assert_eq!(rows[0].table_name.as_deref(), Some("数学课表"));
    // 无绑定 → tableNameFor 绝不被调(基线 error("must not be invoked"))。
    let rows = build_placed_items(
        &[today],
        |_| vec![1],
        |_| None,
        |_| panic!("must not be invoked when binding is absent"),
    );
    assert_eq!(rows[0].table_name, None);
}

#[test]
fn management_deleted_table_binding_renders_none() {
    let today = variant_by_name("TodayWidgetReceiver");
    let rows = build_placed_items(&[today], |_| vec![1], |_| Some(42), |_| None);
    assert_eq!(rows[0].table_name, None);
}

#[test]
fn management_distinct_bindings_visible_and_same_id_across_variants_not_collapsed() {
    let today = variant_by_name("TodayWidgetReceiver");
    let twoday = variant_by_name("TwoDayWidgetReceiver");
    let rows = build_placed_items(
        &[today, twoday],
        |v| {
            if v.receiver_name == today.receiver_name {
                vec![1]
            } else {
                vec![2]
            }
        },
        |id| if id == 1 { Some(10) } else { Some(20) },
        |bound| {
            Some(if bound == 10 {
                "本人课表".to_string()
            } else {
                "室友课表".to_string()
            })
        },
    );
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].table_name.as_deref(), Some("本人课表"));
    assert_eq!(rows[1].table_name.as_deref(), Some("室友课表"));
    // 同 id 跨两个 variant 不合并。
    let rows = build_placed_items(&[today, twoday], |_| vec![7], |_| None, |_| None);
    assert_eq!(rows.len(), 2);
}

// ---- WidgetRoutesTest(纯逻辑折算) ----

#[test]
fn routes_tap_request_code_is_widget_id_and_stable() {
    assert_eq!(tap_request_code(42), 42);
    assert_ne!(tap_request_code(1), tap_request_code(2));
    assert_eq!(tap_request_code(7), tap_request_code(7));
}

// ---- WidgetEditCoreTest.filterAvailableTables ----

#[test]
fn edit_filter_empty_input_yields_empty() {
    let out = filter_available_tables(&[], |_| 0);
    assert!(out.is_empty());
}

#[test]
fn edit_filter_drops_zero_course_tables_and_keeps_order() {
    let out = filter_available_tables(&[1i64, 2, 3], |id| match id {
        2 => 5,
        _ => 0,
    });
    assert_eq!(out, vec![2]);
    // 计数相同 → 保输入序而非计数序。
    let out = filter_available_tables(&[3i64, 1, 2], |_| 5);
    assert_eq!(out, vec![3, 1, 2]);
}

#[test]
fn edit_filter_invokes_count_once_per_table() {
    let calls = std::cell::Cell::new(0);
    filter_available_tables(&[1i64, 2], |_| {
        calls.set(calls.get() + 1);
        1
    });
    assert_eq!(calls.get(), 2);
}

// ---- 外观键消费(core-2 单点 getter, 本批只消费不改 core) ----

#[test]
fn appearance_keys_defaults_match_baseline() {
    let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    assert!(!prefs.is_widget_use_alias(), "widget_use_alias 出厂 false");
    assert!(!prefs.is_widget_colorless(), "widget_colorless 出厂 false");
    assert!(prefs.is_widget_separator(), "widget_separator 出厂 true");
    assert!(
        !prefs.is_widget_scroll_enabled(),
        "widget_scroll_enabled 出厂 false(FIXED)"
    );
}

#[test]
fn alias_key_drives_display_name_selection() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    let mut course = Course {
        course_name: "高等数学".into(),
        alias: " 高数 ".into(),
        ..Default::default()
    };
    assert_eq!(
        sleepy_app::widgets::text::display_name(&course, prefs.is_widget_use_alias()),
        "高等数学"
    );
    prefs.set_widget_use_alias(true);
    assert_eq!(
        sleepy_app::widgets::text::display_name(&course, prefs.is_widget_use_alias()),
        "高数",
        "别名 trim 后生效"
    );
    course.alias = "  ".into();
    assert_eq!(
        sleepy_app::widgets::text::display_name(&course, prefs.is_widget_use_alias()),
        "高等数学",
        "空白别名回退课名"
    );
}

#[test]
fn colorless_key_drives_card_alpha_matrix() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    assert_eq!(
        sleepy_app::widgets::grid_card::card_alpha(prefs.is_widget_colorless(), false),
        200
    );
    prefs.set_widget_colorless(true);
    assert_eq!(
        sleepy_app::widgets::grid_card::card_alpha(prefs.is_widget_colorless(), false),
        255
    );
    assert_eq!(
        sleepy_app::widgets::grid_card::card_alpha(prefs.is_widget_colorless(), true),
        153
    );
}
