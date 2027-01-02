//! 节假日与调休设置页契约 (screens-4 批, 单元 6)。
//! 安卓对照: HolidayGroupInteractionTest.kt (官方/自定义组各自折叠展开,
//! 弹窗编辑 end>=start 校验+类型切换保存), HolidayLoadingLayoutTest.kt
//! (刷新按钮 48dp 固定位/加载转圈不可点, 行高不动)。
//! 基线证据: HolidaySettingsScreen.kt:110-111 (2005..2049), :144-147
//! (展开集按 (year, activeTableId) 重置, 新组默认收起), :171-205
//! (saveRange 同 id 替换/deleteRange 网络段写 REMOVED 墓碑挂 sourceKey/
//! restoreRange 移除覆盖), :242-248 (workdayDates distinct 保序后排序),
//! :264-503 (页块序: 年份选择 → 数据源 → 调休说明卡 → 各映射卡 → dates 组
//! → maintenance 组条件出现), :397-416 (groupKey transfer:sourceKey 回退),
//! :461-500 (孤儿按 sourceDate 升序不自动删 + removed 恢复),
//! :557-573 (networkKeyOf + resolveEditTarget 网络段补 sourceKey),
//! :576-581 (段日期 M/d 或 M/d – M/d), :634-707 (映射卡标题 ifBlank 首日,
//! 行目标 lastOrNull), :783-877 (下拉候选=官方补班日全量升序+none+other,
//! other 弹日期选择器), :932-1048 (弹窗校验 datesValid/字段 isError/
//! name.trim/新段默认 1 月 1 日)。
//! 上游单点: merge_segments/is_orphan_for/with_target_exclusivity/transfer_for
//! 消费 sleepy_core::prefs::holiday (core-5)。

use chrono::NaiveDate;
use sleepy_app::screens::mine::settings::holiday::{
    build_date_management_row, build_orphan_rows, build_transfer_card, compute_holiday_dates,
    compute_workday_dates, delete_range, dropdown_candidates, dropdown_select,
    editing_dialog_state, expansion_state, maintenance_visible, network_key_of, new_editing_target,
    orphan_entries, page_blocks, resolve_edit_target, restore_range, save_range,
    segment_date_label, HolidayBlockKind, HolidayPageInput, MAX_YEAR, MIN_YEAR,
};
use sleepy_core::prefs::holiday::{
    HolidayEntry, HolidayRange, HolidayTransferEntry, REMOVED, TYPE_PUBLIC_HOLIDAY,
    TYPE_TRANSFER_WORKDAY,
};

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn range(id: &str, name: &str, day: u32) -> HolidayRange {
    HolidayRange {
        id: id.into(),
        name: name.into(),
        start_date: date(2026, 5, day),
        end_date: date(2026, 5, day + 1),
        kind: TYPE_PUBLIC_HOLIDAY.into(),
        source_key: None,
    }
}

#[test]
fn year_bounds_are_2005_and_2049() {
    assert_eq!(MIN_YEAR, 2005);
    assert_eq!(MAX_YEAR, 2049);
    assert!(year_prev_enabled(2006));
    assert!(!year_prev_enabled(2005));
    assert!(year_next_enabled(2048));
    assert!(!year_next_enabled(2049));
}

fn year_prev_enabled(year: i32) -> bool {
    sleepy_app::screens::mine::settings::holiday::year_prev_enabled(year)
}
fn year_next_enabled(year: i32) -> bool {
    sleepy_app::screens::mine::settings::holiday::year_next_enabled(year)
}

#[test]
fn network_key_prefixes_holiday_and_workday() {
    // :558-559 与 mergeSegments 命中规则一致。
    assert_eq!(
        network_key_of(TYPE_PUBLIC_HOLIDAY, date(2026, 5, 1)),
        "holiday:2026-05-01"
    );
    assert_eq!(
        network_key_of(TYPE_TRANSFER_WORKDAY, date(2026, 5, 9)),
        "workday:2026-05-09"
    );
    assert_eq!(
        network_key_of("anything_else", date(2026, 5, 1)),
        "holiday:2026-05-01"
    );
}

#[test]
fn transfer_group_key_prefers_source_key_then_user_id_then_network_key() {
    // :404 sourceKey ?: if (id in userRangeIds) id else networkKeyOf。
    let seg = HolidayRange {
        source_key: Some("holiday:2026-05-01".into()),
        ..range("net", "劳动节", 1)
    };
    assert_eq!(
        sleepy_app::screens::mine::settings::holiday::transfer_group_key(
            &seg,
            &std::collections::HashSet::new()
        ),
        "transfer:holiday:2026-05-01"
    );
    let custom = range("user1", "校庆", 10);
    let mut ids = std::collections::HashSet::new();
    ids.insert("user1".to_string());
    assert_eq!(
        sleepy_app::screens::mine::settings::holiday::transfer_group_key(&custom, &ids),
        "transfer:user1"
    );
    let net = range("agg", "端午", 20);
    assert_eq!(
        sleepy_app::screens::mine::settings::holiday::transfer_group_key(&net, &ids),
        "transfer:holiday:2026-05-20"
    );
}

#[test]
fn expansion_belongs_to_visit_year_table_and_new_groups_stay_collapsed() {
    // :144-147 remember(year, activeTableId) 重置空集; 新组恒收起。
    let mut state = expansion_state();
    assert!(!state.is_expanded("transfer:holiday:2026-05-01"));
    state.toggle("transfer:holiday:2026-05-01");
    assert!(state.is_expanded("transfer:holiday:2026-05-01"));
    assert!(!state.is_expanded("transfer:user1"), "他组不受影响");
    state.toggle("transfer:holiday:2026-05-01");
    assert!(!state.is_expanded("transfer:holiday:2026-05-01"));
    // HolidayGroupInteractionTest: 官方/自定义各自独立展开。
    state.toggle("official");
    state.toggle("custom");
    assert!(state.is_expanded("official") && state.is_expanded("custom"));
    state.toggle("official");
    assert!(!state.is_expanded("official") && state.is_expanded("custom"));
}

#[test]
fn save_range_replaces_same_id_and_delete_writes_removed_tombstone_for_network_segments() {
    // :172-198。
    let mut overrides = vec![range("user1", "旧名", 10)];
    let saved = save_range(&overrides, range("user1", "新名", 12));
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].name, "新名");
    // 已存在 id 删除 = 直接移除。
    overrides = vec![range("user1", "旧名", 10)];
    let after = delete_range(&overrides, &range("user1", "旧名", 10));
    assert!(after.is_empty());
    // 网络段删除 = REMOVED 覆盖挂 networkKeyOf(type, start)。
    let net = range("agg", "网络段", 1);
    let after = delete_range(&[], &net);
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].kind, REMOVED);
    assert_eq!(after[0].source_key.as_deref(), Some("holiday:2026-05-01"));
    assert_eq!(after[0].start_date, net.start_date);
    // 恢复 = 移除该 id 覆盖 (:200-205)。
    let restored = restore_range(&after, &after[0].clone());
    assert!(restored.is_empty());
}

#[test]
fn workday_dates_flatten_active_transfer_ranges_distinct_then_sorted() {
    // :242-248 generateSequence 逐日 + distinct + sorted。
    let workdays = vec![
        HolidayRange {
            kind: TYPE_TRANSFER_WORKDAY.into(),
            ..range("w1", "", 9)
        },
        HolidayRange {
            kind: TYPE_TRANSFER_WORKDAY.into(),
            ..range("w2", "", 5)
        },
    ];
    let holidays = vec![range("h1", "假", 1)];
    let mut active = Vec::new();
    active.extend(holidays.clone());
    active.extend(workdays.clone());
    let dates = compute_workday_dates(&active);
    assert_eq!(
        dates,
        vec![
            date(2026, 5, 5),
            date(2026, 5, 6),
            date(2026, 5, 9),
            date(2026, 5, 10)
        ]
    );
    // 重叠段 distinct。
    let overlap = vec![
        HolidayRange {
            kind: TYPE_TRANSFER_WORKDAY.into(),
            ..range("w1", "", 9)
        },
        HolidayRange {
            kind: TYPE_TRANSFER_WORKDAY.into(),
            ..range("w2", "", 9)
        },
    ];
    assert_eq!(
        compute_workday_dates(&overlap),
        vec![date(2026, 5, 9), date(2026, 5, 10)]
    );
}

#[test]
fn holiday_dates_flatten_active_public_holiday_ranges_distinct_then_sorted() {
    // G 批(:461-463 yearDates): 对位 workdayDates 同逻辑, 但只收
    // PUBLIC_HOLIDAY 类型段, TRANSFER_WORKDAY 段不计入。
    let holidays = vec![range("h1", "假", 1), range("h2", "假2", 5)];
    let workdays = vec![HolidayRange {
        kind: TYPE_TRANSFER_WORKDAY.into(),
        ..range("w1", "", 9)
    }];
    let mut active = Vec::new();
    active.extend(holidays);
    active.extend(workdays);
    assert_eq!(
        compute_holiday_dates(&active),
        vec![
            date(2026, 5, 1),
            date(2026, 5, 2),
            date(2026, 5, 5),
            date(2026, 5, 6),
        ]
    );
    assert_eq!(compute_holiday_dates(&[]), Vec::<NaiveDate>::new());
}

#[test]
fn transfer_card_rows_one_per_day_with_last_or_null_target() {
    // :646-705 段内逐日; 目标 transfers.lastOrNull{sourceDate==date}?.targetDate。
    let seg = range("official", "劳动节", 1);
    let transfers = vec![
        HolidayTransferEntry {
            source_date: date(2026, 5, 1),
            target_date: date(2026, 5, 9),
            segment_id: "official".into(),
        },
        HolidayTransferEntry {
            source_date: date(2026, 5, 1),
            target_date: date(2026, 5, 10),
            segment_id: "official".into(),
        },
    ];
    let card = build_transfer_card(&seg, &transfers);
    assert_eq!(card.title, "劳动节");
    assert_eq!(card.subtitle, "5/1 – 5/2");
    assert_eq!(card.rows.len(), 2);
    assert_eq!(card.rows[0].date, date(2026, 5, 1));
    assert_eq!(
        card.rows[0].target_date,
        Some(date(2026, 5, 10)),
        "lastOrNull 取最后一条"
    );
    assert_eq!(card.rows[1].target_date, None);
    // ifBlank 标题回退首日 (:644)。
    let unnamed = range("official", " ", 1);
    assert_eq!(build_transfer_card(&unnamed, &[]).title, "5/1");
}

#[test]
fn dropdown_candidates_list_all_workdays_ascending_then_none_then_other() {
    // :827-830 官方补班日全量升序, 不分组/不禁用/不猜, 尾部 none/other。
    let workdays = vec![date(2026, 5, 9), date(2026, 5, 5)];
    let options = dropdown_candidates(&workdays);
    let ids: Vec<&str> = options.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(ids, vec!["2026-05-05", "2026-05-09", "none", "other"]);
    // 选中 id = targetDate?.toString() ?: "none" (:827)。
    assert_eq!(dropdown_select("none"), (None, false));
    assert_eq!(dropdown_select("other"), (None, true));
    let (picked, show_picker) = dropdown_select("2026-05-09");
    assert_eq!(picked, Some(date(2026, 5, 9)));
    assert!(!show_picker);
}

#[test]
fn orphan_entries_sorted_by_source_date_and_not_auto_deleted() {
    // :461-466 今年放假日集合之外的映射 = 孤儿, 升序; 保留手动清除。
    let year_dates = vec![date(2026, 5, 1), date(2026, 5, 2)];
    let transfers = vec![
        HolidayTransferEntry {
            source_date: date(2026, 5, 20),
            target_date: date(2026, 5, 9),
            segment_id: "x".into(),
        },
        HolidayTransferEntry {
            source_date: date(2026, 5, 1),
            target_date: date(2026, 5, 9),
            segment_id: "x".into(),
        },
        HolidayTransferEntry {
            source_date: date(2026, 5, 3),
            target_date: date(2026, 5, 10),
            segment_id: "x".into(),
        },
    ];
    let orphans = orphan_entries(&transfers, &year_dates);
    assert_eq!(orphans.len(), 2);
    assert_eq!(orphans[0].source_date, date(2026, 5, 3));
    assert_eq!(orphans[1].source_date, date(2026, 5, 20));
    // 维护组出现条件: 有孤儿或有 removed (:468)。
    assert!(maintenance_visible(true, false));
    assert!(maintenance_visible(false, true));
    assert!(!maintenance_visible(false, false));
    // 孤儿行文案 (:763-764) "M/d → M/d (周X)"。
    let rows = build_orphan_rows(&orphans);
    assert_eq!(rows[0].text, "5/3 → 5/10 (周日)");
    assert_eq!(rows[1].text, "5/20 → 5/9 (周六)");
}

#[test]
fn resolve_edit_target_copies_network_segment_with_source_key() {
    // :565-573 用户段原样; 网络段 copy(sourceKey=networkKeyOf)。
    let custom = range("user1", "校庆", 10);
    let mut ids = std::collections::HashSet::new();
    ids.insert("user1".to_string());
    let target = resolve_edit_target(&custom, &ids);
    assert!(!target.is_new);
    assert_eq!(target.range.source_key, None);
    assert_eq!(target.range.id, "user1");
    let net = range("agg", "端午", 20);
    let target = resolve_edit_target(&net, &ids);
    assert!(!target.is_new);
    assert_eq!(
        target.range.source_key.as_deref(),
        Some("holiday:2026-05-20")
    );
}

#[test]
fn new_editing_target_defaults_to_jan_first_of_year_public_holiday() {
    // :441-451 新增: 新 id, 空名, start=end=year-01-01, PUBLIC_HOLIDAY, sourceKey=null。
    let target = new_editing_target(2026, "newid".into());
    assert!(target.is_new);
    assert_eq!(target.range.id, "newid");
    assert_eq!(target.range.name, "");
    assert_eq!(target.range.start_date, date(2026, 1, 1));
    assert_eq!(target.range.end_date, date(2026, 1, 1));
    assert_eq!(target.range.kind, TYPE_PUBLIC_HOLIDAY);
    assert_eq!(target.range.source_key, None);
}

#[test]
fn dialog_validation_dates_valid_end_not_before_start_and_error_flags() {
    // :944-946 datesValid; :973/:980 字段 isError; :1006 非法提示条件。
    let valid = editing_dialog_state("2026-05-20", "2026-05-22");
    assert!(valid.dates_valid);
    assert!(!valid.start_is_error);
    assert!(!valid.end_is_error);
    assert!(!valid.error_text_visible);
    let reversed = editing_dialog_state("2026-05-22", "2026-05-20");
    assert!(!reversed.dates_valid);
    assert!(reversed.end_is_error, "end<start 且 start 合法 → end 错");
    assert!(!reversed.start_is_error);
    assert!(reversed.error_text_visible);
    let bad_start = editing_dialog_state("garbage", "2026-05-20");
    assert!(!bad_start.dates_valid);
    assert!(bad_start.start_is_error);
    assert!(!bad_start.end_is_error, "start 非法时 end 早于判定跳过");
    let both_empty = editing_dialog_state("", "");
    assert!(!both_empty.dates_valid);
    assert!(!both_empty.start_is_error, "空白字段不报错");
    assert!(!both_empty.end_is_error);
    assert!(!both_empty.error_text_visible, "全空白不显示非法提示");
    let blank_end = editing_dialog_state("2026-05-20", "");
    assert!(!blank_end.dates_valid);
    assert!(!blank_end.end_is_error, "end 空白 isNotBlank=false");
    assert!(blank_end.error_text_visible, "start 非空白即显示提示");
}

#[test]
fn dialog_save_trims_name_and_keeps_id_type_source_key() {
    // :949-953 onSave(HolidayRange(target.id, name.trim(), start, end, type, sourceKey));
    // 与 HolidayGroupInteractionTest.glassModeRangeEditorKeepsMaterialFieldsAndValidatesBeforeSaving 对齐。
    let target = range("custom", "School group", 10);
    let saved = sleepy_app::screens::mine::settings::holiday::dialog_save(
        &target,
        "  校庆周  ",
        "2026-05-20",
        "2026-05-22",
        TYPE_TRANSFER_WORKDAY,
    )
    .expect("valid dates");
    assert_eq!(saved.id, "custom");
    assert_eq!(saved.name, "校庆周");
    assert_eq!(saved.start_date, date(2026, 5, 20));
    assert_eq!(saved.end_date, date(2026, 5, 22));
    assert_eq!(saved.kind, TYPE_TRANSFER_WORKDAY);
    assert_eq!(saved.source_key, None);
    assert!(sleepy_app::screens::mine::settings::holiday::dialog_save(
        &target,
        "x",
        "bad",
        "2026-05-22",
        TYPE_PUBLIC_HOLIDAY
    )
    .is_none());
}

#[test]
fn segment_date_label_single_or_range() {
    // :576-581。
    let single = HolidayRange {
        end_date: date(2026, 5, 1),
        ..range("a", "", 1)
    };
    assert_eq!(segment_date_label(&single), "5/1");
    assert_eq!(segment_date_label(&range("a", "", 1)), "5/1 – 5/2");
    // 日期管理行标题 ifBlank → 段日期 (:595)。
    let unnamed = range("a", "", 1);
    let row = build_date_management_row(&unnamed);
    assert_eq!(row.title, "5/1 – 5/2");
    assert_eq!(row.subtitle, "5/1 – 5/2");
    assert_eq!(row.type_label_key, "holiday_type_holiday");
    let workday = HolidayRange {
        kind: TYPE_TRANSFER_WORKDAY.into(),
        ..range("w", "补班", 9)
    };
    assert_eq!(
        build_date_management_row(&workday).type_label_key,
        "holiday_type_workday"
    );
}

#[test]
fn page_block_order_year_source_makeup_transfer_cards_dates_maintenance() {
    // :264-503: 年份 → 数据源 → 调休说明卡 → 映射卡(放假日段序) → dates 组
    // → maintenance(条件)。
    let input = HolidayPageInput {
        active_segments: vec![range("h", "劳动节", 1)],
        has_orphans: true,
        has_removed: false,
        active_table_id: Some(7),
        table_count: 3,
    };
    let blocks = page_blocks(&input);
    let kinds: Vec<HolidayBlockKind> = blocks.iter().map(|b| b.kind).collect();
    assert_eq!(
        kinds,
        vec![
            HolidayBlockKind::YearSelector,
            HolidayBlockKind::DataSource,
            HolidayBlockKind::MakeupInfo,
            HolidayBlockKind::TransferCard,
            HolidayBlockKind::DatesGroup,
            HolidayBlockKind::MaintenanceGroup,
        ]
    );
    // 说明卡副标题: 无表 no_table, 有表 subtitle (:368-369)。
    assert_eq!(blocks[2].subtitle_key, Some("holiday_makeup_subtitle"));
    // 课表切换下拉仅当 activeTableId!=null 且 tables.size>1 (:379)。
    assert!(blocks[2].show_table_dropdown);
    let none = HolidayPageInput {
        active_table_id: None,
        ..input.clone()
    };
    let blocks = page_blocks(&none);
    assert_eq!(blocks[2].subtitle_key, Some("holiday_makeup_no_table"));
    assert!(!blocks[2].show_table_dropdown);
    let single = HolidayPageInput {
        table_count: 1,
        ..input.clone()
    };
    assert!(!page_blocks(&single)[2].show_table_dropdown);
    // 无放假日段 → 无映射卡; 无孤儿无 removed → 无维护组。
    let empty = HolidayPageInput {
        active_segments: vec![],
        has_orphans: false,
        has_removed: false,
        active_table_id: Some(7),
        table_count: 1,
    };
    let kinds: Vec<HolidayBlockKind> = page_blocks(&empty).iter().map(|b| b.kind).collect();
    assert_eq!(
        kinds,
        vec![
            HolidayBlockKind::YearSelector,
            HolidayBlockKind::DataSource,
            HolidayBlockKind::MakeupInfo,
            HolidayBlockKind::DatesGroup,
        ]
    );
    // 映射卡只含 PUBLIC_HOLIDAY 段 (:398), workday 段不进。
    let mixed = HolidayPageInput {
        active_segments: vec![
            range("h", "假", 1),
            HolidayRange {
                kind: TYPE_TRANSFER_WORKDAY.into(),
                ..range("w", "补", 9)
            },
        ],
        ..input
    };
    let blocks = page_blocks(&mixed);
    let transfer_count = blocks
        .iter()
        .filter(|b| b.kind == HolidayBlockKind::TransferCard)
        .count();
    assert_eq!(transfer_count, 1);
}

#[test]
fn data_source_action_has_fixed_touch_target_and_loading_blocks_clicks() {
    // HolidayLoadingLayoutTest: 48dp 固定位, loading 时无可点按钮, 行高不动。
    use sleepy_app::screens::mine::settings::holiday::{
        data_source_action, SOURCE_ACTION_TOUCH_TARGET_DP,
    };
    assert_eq!(SOURCE_ACTION_TOUCH_TARGET_DP, 48.0);
    assert!(data_source_action(true).is_loading);
    assert!(!data_source_action(true).clickable);
    assert!(!data_source_action(false).is_loading);
    assert!(data_source_action(false).clickable);
}

#[test]
fn year_data_entries_survive_merge_via_core_single_point() {
    // merge_segments 归 core-5: 本层不再造合并; 此处锁接线可调用。
    let entries = vec![
        HolidayEntry {
            date: date(2026, 5, 1),
            name: "劳动节".into(),
            kind: TYPE_PUBLIC_HOLIDAY.into(),
        },
        HolidayEntry {
            date: date(2026, 5, 2),
            name: "劳动节".into(),
            kind: TYPE_PUBLIC_HOLIDAY.into(),
        },
    ];
    let merged = sleepy_core::prefs::holiday::merge_segments(&entries, &[]);
    assert_eq!(merged.active.len(), 1);
    assert_eq!(merged.active[0].start_date, date(2026, 5, 1));
    assert_eq!(merged.active[0].end_date, date(2026, 5, 2));
}
