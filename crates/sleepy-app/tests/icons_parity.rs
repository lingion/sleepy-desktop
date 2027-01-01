//! 资源批义务4: 图标库存在性/自绘 pathData 逐字/渲染器纯几何/三消费点对位锁。
//! 真源: google/material-design-icons commit 10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7
//! + 基线 b356e2349 res/drawable/ic_*.xml。全部纯 CPU, 不开窗口不碰 GPU。
//!   测试名统一 android_ 前缀; 名称过滤非零命中(cargo test --test icons_parity android_)。

use egui::{pos2, Color32, Pos2, Rect, Shape};
use sleepy_app::render::icons as ic;
use sleepy_app::render::icons::{parse_path, Icon};

/// 基线资源批清单(resources-icons-98.txt)的 98 名引用, 经 import 别名归并后
/// 映射到库常量。两名双前缀(OutlinedArrowBack/RoundedArrowBack)为
/// CourseSelectionSheet.kt:17-18 的 ArrowBack import 别名, 实体归并。
const ANDROID_ICON_NAMES: &[(&str, &Icon)] = &[
    (
        "Icons.AutoMirrored.Filled.ArrowBack",
        &ic::ARROW_BACK_FILLED,
    ),
    (
        "Icons.AutoMirrored.Filled.KeyboardArrowLeft",
        &ic::KEYBOARD_ARROW_LEFT_FILLED,
    ),
    (
        "Icons.AutoMirrored.Filled.KeyboardArrowRight",
        &ic::KEYBOARD_ARROW_RIGHT_FILLED,
    ),
    (
        "Icons.AutoMirrored.Outlined.ArrowBack",
        &ic::ARROW_BACK_OUTLINED,
    ),
    (
        "Icons.AutoMirrored.Outlined.ArrowForward",
        &ic::ARROW_FORWARD_OUTLINED,
    ),
    (
        "Icons.AutoMirrored.Outlined.OpenInNew",
        &ic::OPEN_IN_NEW_OUTLINED,
    ),
    (
        "Icons.AutoMirrored.Outlined.OutlinedArrowBack",
        &ic::ARROW_BACK_OUTLINED,
    ),
    ("Icons.AutoMirrored.Outlined.Redo", &ic::REDO_OUTLINED),
    ("Icons.AutoMirrored.Outlined.Undo", &ic::UNDO_OUTLINED),
    (
        "Icons.AutoMirrored.Rounded.ArrowBack",
        &ic::ARROW_BACK_ROUNDED,
    ),
    (
        "Icons.AutoMirrored.Rounded.KeyboardArrowRight",
        &ic::KEYBOARD_ARROW_RIGHT_ROUNDED,
    ),
    (
        "Icons.AutoMirrored.Rounded.OpenInNew",
        &ic::OPEN_IN_NEW_ROUNDED,
    ),
    (
        "Icons.AutoMirrored.Rounded.RoundedArrowBack",
        &ic::ARROW_BACK_ROUNDED,
    ),
    ("Icons.Filled.ArrowDropDown", &ic::ARROW_DROP_DOWN_FILLED),
    ("Icons.Filled.DateRange", &ic::DATE_RANGE_FILLED),
    ("Icons.Filled.Edit", &ic::EDIT_FILLED),
    ("Icons.Filled.Info", &ic::INFO_FILLED),
    ("Icons.Filled.Notifications", &ic::NOTIFICATIONS_FILLED),
    ("Icons.Filled.Palette", &ic::PALETTE_FILLED),
    ("Icons.Filled.SaveAlt", &ic::SAVE_ALT_FILLED),
    ("Icons.Filled.Tune", &ic::TUNE_FILLED),
    ("Icons.Filled.ViewWeek", &ic::VIEW_WEEK_FILLED),
    ("Icons.Filled.Widgets", &ic::WIDGETS_FILLED),
    ("Icons.Outlined.AccessTime", &ic::ACCESS_TIME_OUTLINED),
    ("Icons.Outlined.Add", &ic::ADD_OUTLINED),
    ("Icons.Outlined.AutoAwesome", &ic::AUTO_AWESOME_OUTLINED),
    ("Icons.Outlined.BugReport", &ic::BUG_REPORT_OUTLINED),
    ("Icons.Outlined.CalendarMonth", &ic::CALENDAR_MONTH_OUTLINED),
    ("Icons.Outlined.Check", &ic::CHECK_OUTLINED),
    ("Icons.Outlined.CheckCircle", &ic::CHECK_CIRCLE_OUTLINED),
    ("Icons.Outlined.ChevronLeft", &ic::CHEVRON_LEFT_OUTLINED),
    ("Icons.Outlined.ChevronRight", &ic::CHEVRON_RIGHT_OUTLINED),
    ("Icons.Outlined.Class", &ic::CLASS_OUTLINED),
    ("Icons.Outlined.Close", &ic::CLOSE_OUTLINED),
    ("Icons.Outlined.Code", &ic::CODE_OUTLINED),
    ("Icons.Outlined.Computer", &ic::COMPUTER_OUTLINED),
    ("Icons.Outlined.ContentCopy", &ic::CONTENT_COPY_OUTLINED),
    ("Icons.Outlined.DateRange", &ic::DATE_RANGE_OUTLINED),
    ("Icons.Outlined.Delete", &ic::DELETE_OUTLINED),
    ("Icons.Outlined.Description", &ic::DESCRIPTION_OUTLINED),
    ("Icons.Outlined.Download", &ic::DOWNLOAD_OUTLINED),
    ("Icons.Outlined.Edit", &ic::EDIT_OUTLINED),
    ("Icons.Outlined.Email", &ic::EMAIL_OUTLINED),
    ("Icons.Outlined.ExpandMore", &ic::EXPAND_MORE_OUTLINED),
    ("Icons.Outlined.FileUpload", &ic::FILE_UPLOAD_OUTLINED),
    ("Icons.Outlined.Groups", &ic::GROUPS_OUTLINED),
    ("Icons.Outlined.Info", &ic::INFO_OUTLINED),
    ("Icons.Outlined.IosShare", &ic::IOS_SHARE_OUTLINED),
    ("Icons.Outlined.Link", &ic::LINK_OUTLINED),
    ("Icons.Outlined.LocationOn", &ic::LOCATION_ON_OUTLINED),
    ("Icons.Outlined.NewReleases", &ic::NEW_RELEASES_OUTLINED),
    ("Icons.Outlined.Notifications", &ic::NOTIFICATIONS_OUTLINED),
    ("Icons.Outlined.Palette", &ic::PALETTE_OUTLINED),
    ("Icons.Outlined.Person", &ic::PERSON_OUTLINED),
    ("Icons.Outlined.PhoneAndroid", &ic::PHONE_ANDROID_OUTLINED),
    ("Icons.Outlined.QrCode2", &ic::QR_CODE_2_OUTLINED),
    ("Icons.Outlined.Refresh", &ic::REFRESH_OUTLINED),
    (
        "Icons.Outlined.RemoveCircleOutline",
        &ic::REMOVE_CIRCLE_OUTLINE_OUTLINED,
    ),
    ("Icons.Outlined.SaveAlt", &ic::SAVE_ALT_OUTLINED),
    ("Icons.Outlined.Schedule", &ic::SCHEDULE_OUTLINED),
    ("Icons.Outlined.School", &ic::SCHOOL_OUTLINED),
    ("Icons.Outlined.Settings", &ic::SETTINGS_OUTLINED),
    ("Icons.Outlined.Share", &ic::SHARE_OUTLINED),
    ("Icons.Outlined.Shield", &ic::SHIELD_OUTLINED),
    ("Icons.Outlined.SmartToy", &ic::SMART_TOY_OUTLINED),
    ("Icons.Outlined.Star", &ic::STAR_OUTLINED),
    ("Icons.Outlined.Today", &ic::TODAY_OUTLINED),
    ("Icons.Outlined.Tune", &ic::TUNE_OUTLINED),
    ("Icons.Outlined.ViewWeek", &ic::VIEW_WEEK_OUTLINED),
    ("Icons.Outlined.Visibility", &ic::VISIBILITY_OUTLINED),
    ("Icons.Outlined.VisibilityOff", &ic::VISIBILITY_OFF_OUTLINED),
    ("Icons.Outlined.Widgets", &ic::WIDGETS_OUTLINED),
    ("Icons.Rounded.Add", &ic::ADD_ROUNDED),
    ("Icons.Rounded.AutoAwesome", &ic::AUTO_AWESOME_ROUNDED),
    ("Icons.Rounded.Check", &ic::CHECK_ROUNDED),
    ("Icons.Rounded.CheckCircle", &ic::CHECK_CIRCLE_ROUNDED),
    ("Icons.Rounded.ChevronLeft", &ic::CHEVRON_LEFT_ROUNDED),
    ("Icons.Rounded.ChevronRight", &ic::CHEVRON_RIGHT_ROUNDED),
    ("Icons.Rounded.Close", &ic::CLOSE_ROUNDED),
    ("Icons.Rounded.Computer", &ic::COMPUTER_ROUNDED),
    ("Icons.Rounded.ContentCopy", &ic::CONTENT_COPY_ROUNDED),
    ("Icons.Rounded.Delete", &ic::DELETE_ROUNDED),
    ("Icons.Rounded.Description", &ic::DESCRIPTION_ROUNDED),
    ("Icons.Rounded.Download", &ic::DOWNLOAD_ROUNDED),
    ("Icons.Rounded.Edit", &ic::EDIT_ROUNDED),
    ("Icons.Rounded.Email", &ic::EMAIL_ROUNDED),
    ("Icons.Rounded.FileUpload", &ic::FILE_UPLOAD_ROUNDED),
    (
        "Icons.Rounded.KeyboardArrowDown",
        &ic::KEYBOARD_ARROW_DOWN_ROUNDED,
    ),
    (
        "Icons.Rounded.KeyboardArrowUp",
        &ic::KEYBOARD_ARROW_UP_ROUNDED,
    ),
    ("Icons.Rounded.PhoneAndroid", &ic::PHONE_ANDROID_ROUNDED),
    ("Icons.Rounded.QrCode2", &ic::QR_CODE_2_ROUNDED),
    ("Icons.Rounded.Refresh", &ic::REFRESH_ROUNDED),
    ("Icons.Rounded.Schedule", &ic::SCHEDULE_ROUNDED),
    ("Icons.Rounded.School", &ic::SCHOOL_ROUNDED),
    ("Icons.Rounded.Settings", &ic::SETTINGS_ROUNDED),
    ("Icons.Rounded.Share", &ic::SHARE_ROUNDED),
    ("Icons.Rounded.Visibility", &ic::VISIBILITY_ROUNDED),
    ("Icons.Rounded.VisibilityOff", &ic::VISIBILITY_OFF_ROUNDED),
];

// ==================== ① 98 名存在性锁 ====================

#[test]
fn android_icon_list_has_98_names_merged_to_96_entities() {
    assert_eq!(98, ANDROID_ICON_NAMES.len(), "98 名清单一个不少");
    // 归并不变量: 双前缀两名(OutlinedArrowBack/RoundedArrowBack)是 ArrowBack
    // 的 import 别名(CourseSelectionSheet.kt:17-18), 去掉这 2 个别名行后
    // 剩 96 命名实体。注意 arrow_back filled/outlined、tune filled/outlined、
    // access_time/schedule 三对是真源合法同几何(跨风格同形), 属不同命名实体,
    // 故命名实体数 96 而非几何去重数 93。material 全表锁 96(另测)。
    let aliases = [
        "Icons.AutoMirrored.Outlined.OutlinedArrowBack",
        "Icons.AutoMirrored.Rounded.RoundedArrowBack",
    ];
    let named: Vec<_> = ANDROID_ICON_NAMES
        .iter()
        .filter(|(n, _)| !aliases.contains(n))
        .collect();
    assert_eq!(96, named.len(), "去 2 别名行 = 96 命名实体");
    // 别名与基名同实体(按值等价, const 实例化指针不可用)。
    let base_outlined = ANDROID_ICON_NAMES
        .iter()
        .find(|(n, _)| *n == "Icons.AutoMirrored.Outlined.ArrowBack")
        .unwrap()
        .1;
    let base_rounded = ANDROID_ICON_NAMES
        .iter()
        .find(|(n, _)| *n == "Icons.AutoMirrored.Rounded.ArrowBack")
        .unwrap()
        .1;
    for (n, i) in ANDROID_ICON_NAMES {
        if *n == aliases[0] {
            assert_eq!(
                *i, base_outlined,
                "OutlinedArrowBack 别名 = ArrowBack Outlined"
            );
        }
        if *n == aliases[1] {
            assert_eq!(
                *i, base_rounded,
                "RoundedArrowBack 别名 = ArrowBack Rounded"
            );
        }
    }
    // 96 命名实体与 material 全表一一对应(按值集合)。
    assert_eq!(96, ic::material_icons().len());
}

#[test]
fn android_icons_all_nonempty_paths_and_24_viewport() {
    for (name, icon) in ANDROID_ICON_NAMES {
        assert!(!icon.paths.is_empty(), "{name} 路径非空");
        assert_eq!(24.0, icon.viewport_width, "{name} viewportWidth=24");
        assert_eq!(24.0, icon.viewport_height, "{name} viewportHeight=24");
        assert!(icon.transform.is_none(), "{name} Material 无 group 变换");
        for path in icon.paths {
            assert!(!path.d.is_empty(), "{name} path d 非空");
            assert_eq!(1.0, path.alpha, "{name} Material 全不透明");
            assert_eq!("nonzero", path.fill_rule, "{name} 真源缺省 nonzero");
            let subs = parse_path(path.d);
            assert!(!subs.is_empty(), "{name} 可解析");
            assert!(
                subs.iter().all(|s| s.points.len() >= 2),
                "{name} 每子路径至少 2 点"
            );
        }
    }
}

#[test]
fn android_material_table_has_96_named_entities() {
    // P2-1 修复: 单向值集合锁改双向逐名映射。98 名去 2 别名 = 96 命名实体,
    // 逐名在库全表找到同名项并按值全等(含 name/viewport/transform/paths);
    // 同几何孪生(arrow_back/tune/access_time)靠实体自带 name 判别,
    // 表项名与常量错配、重复替换均红; 反向每个表项必须回到 96 命名实体。
    let table = ic::material_icons();
    assert_eq!(96, table.len());
    let aliases = [
        "Icons.AutoMirrored.Outlined.OutlinedArrowBack",
        "Icons.AutoMirrored.Rounded.RoundedArrowBack",
    ];
    let named: Vec<(&str, &Icon)> = ANDROID_ICON_NAMES
        .iter()
        .filter(|(n, _)| !aliases.contains(n))
        .map(|(n, i)| (*n, *i))
        .collect();
    assert_eq!(96, named.len(), "去 2 别名行 = 96 命名实体");
    let mut names: Vec<&str> = table.iter().map(|(n, _)| *n).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(96, names.len(), "表内 96 名唯一");
    for (tname, icon) in table {
        assert_eq!(*tname, icon.name, "表项名与实体自带 name 一致");
        assert_eq!(24.0, icon.viewport_width, "{tname}");
        assert!(!icon.paths.is_empty(), "{tname}");
    }
    for (baseline, expected) in &named {
        let hit = table
            .iter()
            .find(|(n, _)| *n == expected.name)
            .unwrap_or_else(|| panic!("{baseline} 实体 {} 缺表项", expected.name));
        assert_eq!(
            hit.1, *expected,
            "{baseline} 表项实体逐字段对位(name/paths)"
        );
    }
    for (tname, icon) in table {
        let back = named.iter().any(|(_, e)| e.name == *tname && e == icon);
        assert!(back, "表项 {tname} 必须回到 96 命名实体");
    }
}

#[test]
fn android_all_96_entities_tessellate_without_panic() {
    let rect = Rect::from_min_size(pos2(10.0, 20.0), egui::vec2(22.0, 22.0));
    for (name, icon) in ic::material_icons() {
        let (tris, bounds) = ic::tessellate_geometry(icon, rect, Color32::BLACK);
        assert!(tris > 0, "{name} 产出三角形");
        assert!(
            rect.expand(0.51).contains_rect(bounds),
            "{name} 落在目标槽内: {bounds:?}"
        );
    }
}

// ==================== ② 自绘矢量逐字锁 ====================

/// 基线 ic_calendar.xml pathData(逐字)。
const IC_CALENDAR_BASELINE: &str = "M19,4h-1V2h-2v2H8V2H6v2H5C3.89,4 3.01,4.9 3.01,6L3,20c0,1.1 0.89,2 2,2h14c1.1,0 2,-0.9 2,-2V6C21,4.9 20.1,4 19,4zM19,20H5V10h14V20zM9,14H7v-2h2V14zM13,14h-2v-2h2V14zM17,14h-2v-2h2V14zM9,18H7v-2h2V18zM13,18h-2v-2h2V18zM17,18h-2v-2h2V18z";

/// 基线 ic_widget.xml pathData(逐字)。
const IC_WIDGET_BASELINE: &str = "M13,13v8h8v-8h-8zM3,21h8v-8H3v8zM3,3v8h8V3H3zm13.66,-1.31L11,7.34 16.66,13l5.66,-5.66 -5.66,-5.65z";

/// 基线 ic_calendar.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_CALENDAR_BASELINE_PATHS: &[&str] = &[
    "M19,4h-1V2h-2v2H8V2H6v2H5C3.89,4 3.01,4.9 3.01,6L3,20c0,1.1 0.89,2 2,2h14c1.1,0 2,-0.9 2,-2V6C21,4.9 20.1,4 19,4zM19,20H5V10h14V20zM9,14H7v-2h2V14zM13,14h-2v-2h2V14zM17,14h-2v-2h2V14zM9,18H7v-2h2V18zM13,18h-2v-2h2V18zM17,18h-2v-2h2V18z",
];

/// 基线 ic_chevron_left.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_CHEVRON_LEFT_BASELINE_PATHS: &[&str] =
    &["M15.41,16.59L10.83,12l4.58,-4.59L14,6l-6,6 6,6 1.41,-1.41z"];

/// 基线 ic_chevron_right.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_CHEVRON_RIGHT_BASELINE_PATHS: &[&str] =
    &["M8.59,16.59L13.17,12 8.59,7.41 10,6l6,6 -6,6 -1.41,-1.41z"];

/// 基线 ic_dark_mode.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_DARK_MODE_BASELINE_PATHS: &[&str] = &[
    "M12,3c-4.97,0 -9,4.03 -9,9s4.03,9 9,9 9,-4.03 9,-9c0,-0.46 -0.04,-0.92 -0.1,-1.36 -0.98,1.37 -2.58,2.26 -4.4,2.26 -2.98,0 -5.4,-2.42 -5.4,-5.4 0,-1.81 0.89,-3.42 2.26,-4.4 -0.44,-0.07 -0.9,-0.1 -1.36,-0.1z",
];

/// 基线 ic_description.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_DESCRIPTION_BASELINE_PATHS: &[&str] = &[
    "M14,2H6c-1.1,0 -1.99,0.9 -1.99,2L4,20c0,1.1 0.89,2 1.99,2H18c1.1,0 2,-0.9 2,-2V8l-6,-6zM16,18H8v-2h8v2zM16,14H8v-2h8v2zM13,9V3.5L18.5,9H13z",
];

/// 基线 ic_edit.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_EDIT_BASELINE_PATHS: &[&str] = &[
    "M3,17.25V21h3.75L17.81,9.94l-3.75,-3.75L3,17.25zM20.71,7.04c0.39,-0.39 0.39,-1.02 0,-1.41l-2.34,-2.34a0.9959,0.9959 0,0 0,-1.41 0l-1.83,1.83 3.75,3.75 1.83,-1.83z",
];

/// 基线 ic_info.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_INFO_BASELINE_PATHS: &[&str] = &[
    "M11,7h2v2h-2zM11,11h2v6h-2zM12,2C6.48,2 2,6.48 2,12s4.48,10 10,10 10,-4.48 10,-10S17.52,2 12,2zM12,20c-4.41,0 -8,-3.59 -8,-8s3.59,-8 8,-8 8,3.59 8,8 -3.59,8 -8,8z",
];

/// 基线 ic_launcher_monochrome.xml pathData 逐字(17 路径, 评审 P3-2 全量锁)。
const IC_LAUNCHER_MONOCHROME_BASELINE_PATHS: &[&str] = &[
    "M127.41,153.86h0.00a13.22,13.22 0 0 1 13.22,13.22v60.26a13.22,13.22 0 0 1 -13.22,13.22h-0.00a13.22,13.22 0 0 1 -13.22,-13.22v-60.26a13.22,13.22 0 0 1 13.22,-13.22z",
    "M127.41,314.05h0.00a13.22,13.22 0 0 1 13.22,13.22v17.64a13.22,13.22 0 0 1 -13.22,13.22h-0.00a13.22,13.22 0 0 1 -13.22,-13.22v-17.64a13.22,13.22 0 0 1 13.22,-13.22z",
    "M170.03,128.14h0.00a13.22,13.22 0 0 1 13.22,13.22v119.04a13.22,13.22 0 0 1 -13.22,13.22h-0.00a13.22,13.22 0 0 1 -13.22,-13.22v-119.04a13.22,13.22 0 0 1 13.22,-13.22z",
    "M170.03,322.13h0.00a13.22,13.22 0 0 1 13.22,13.22v26.46a13.22,13.22 0 0 1 -13.22,13.22h-0.00a13.22,13.22 0 0 1 -13.22,-13.22v-26.46a13.22,13.22 0 0 1 13.22,-13.22z",
    "M212.65,111.24h0.74a12.49,12.49 0 0 1 12.49,12.49v44.83a12.49,12.49 0 0 1 -12.49,12.49h-0.74a12.49,12.49 0 0 1 -12.49,-12.49v-44.83a12.49,12.49 0 0 1 12.49,-12.49z",
    "M212.65,229.55h0.74a12.49,12.49 0 0 1 12.49,12.49v61.73a12.49,12.49 0 0 1 -12.49,12.49h-0.74a12.49,12.49 0 0 1 -12.49,-12.49v-61.73a12.49,12.49 0 0 1 12.49,-12.49z",
    "M212.65,364.75h0.74a12.49,12.49 0 0 1 12.49,12.49v11.03a12.49,12.49 0 0 1 -12.49,12.49h-0.74a12.49,12.49 0 0 1 -12.49,-12.49v-11.03a12.49,12.49 0 0 1 12.49,-12.49z",
    "M256.00,103.16h0.00a13.22,13.22 0 0 1 13.22,13.22v43.36a13.22,13.22 0 0 1 -13.22,13.22h-0.00a13.22,13.22 0 0 1 -13.22,-13.22v-43.36a13.22,13.22 0 0 1 13.22,-13.22z",
    "M256.00,220.73h0.00a13.22,13.22 0 0 1 13.22,13.22v44.09a13.22,13.22 0 0 1 -13.22,13.22h-0.00a13.22,13.22 0 0 1 -13.22,-13.22v-44.09a13.22,13.22 0 0 1 13.22,-13.22z",
    "M256.00,339.03h0.00a13.22,13.22 0 0 1 13.22,13.22v43.36a13.22,13.22 0 0 1 -13.22,13.22h-0.00a13.22,13.22 0 0 1 -13.22,-13.22v-43.36a13.22,13.22 0 0 1 13.22,-13.22z",
    "M298.62,111.24h0.74a12.49,12.49 0 0 1 12.49,12.49v11.03a12.49,12.49 0 0 1 -12.49,12.49h-0.74a12.49,12.49 0 0 1 -12.49,-12.49v-11.03a12.49,12.49 0 0 1 12.49,-12.49z",
    "M298.62,195.75h0.74a12.49,12.49 0 0 1 12.49,12.49v61.73a12.49,12.49 0 0 1 -12.49,12.49h-0.74a12.49,12.49 0 0 1 -12.49,-12.49v-61.73a12.49,12.49 0 0 1 12.49,-12.49z",
    "M298.62,330.95h0.74a12.49,12.49 0 0 1 12.49,12.49v44.83a12.49,12.49 0 0 1 -12.49,12.49h-0.74a12.49,12.49 0 0 1 -12.49,-12.49v-44.83a12.49,12.49 0 0 1 12.49,-12.49z",
    "M341.24,136.96h0.74a12.49,12.49 0 0 1 12.49,12.49v27.93a12.49,12.49 0 0 1 -12.49,12.49h-0.74a12.49,12.49 0 0 1 -12.49,-12.49v-27.93a12.49,12.49 0 0 1 12.49,-12.49z",
    "M384.59,153.86h0.74a12.49,12.49 0 0 1 12.49,12.49v19.11a12.49,12.49 0 0 1 -12.49,12.49h-0.74a12.49,12.49 0 0 1 -12.49,-12.49v-19.11a12.49,12.49 0 0 1 12.49,-12.49z",
    "M384.59,271.43h0.74a12.49,12.49 0 0 1 12.49,12.49v61.73a12.49,12.49 0 0 1 -12.49,12.49h-0.74a12.49,12.49 0 0 1 -12.49,-12.49v-61.73a12.49,12.49 0 0 1 12.49,-12.49z",
    "M341.24,238.36h0.74a12.49,12.49 0 0 1 12.49,12.49v119.78a12.49,12.49 0 0 1 -12.49,12.49h-0.74a12.49,12.49 0 0 1 -12.49,-12.49v-119.78a12.49,12.49 0 0 1 12.49,-12.49z",
];

/// 基线 ic_notification_location.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_NOTIFICATION_LOCATION_BASELINE_PATHS: &[&str] = &[
    "M12,2.5A6.5,6.5 0,0 0,5.5 9c0,4.75 6.5,12.5 6.5,12.5S18.5,13.75 18.5,9A6.5,6.5 0,0 0,12 2.5zM12,6.2A2.8,2.8 0,1 1,12 11.8A2.8,2.8 0,0 1,12 6.2z",
];

/// 基线 ic_notification_time.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_NOTIFICATION_TIME_BASELINE_PATHS: &[&str] = &[
    "M12,2A10,10 0,1 0,12 22A10,10 0,1 0,12 2M12,4A8,8 0,1 1,12 20A8,8 0,1 1,12 4M11,6L11,12.5L16.2,15.6L17.2,13.9L13,11.4L13,6Z",
];

/// 基线 ic_notifications.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_NOTIFICATIONS_BASELINE_PATHS: &[&str] = &[
    "M12,22c1.1,0 2,-0.9 2,-2h-4c0,1.1 0.9,2 2,2zM18,16v-5c0,-3.07 -1.64,-5.64 -4.5,-6.32V4c0,-0.83 -0.67,-1.5 -1.5,-1.5s-1.5,0.67 -1.5,1.5v0.68C7.63,5.36 6,7.92 6,11v5l-2,2v1h16v-1l-2,-2z",
];

/// 基线 ic_palette.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_PALETTE_BASELINE_PATHS: &[&str] = &[
    "M12,2C6.49,2 2,6.49 2,12s4.49,10 10,10c1.38,0 2.5,-1.12 2.5,-2.5 0,-0.61 -0.23,-1.2 -0.64,-1.67 -0.08,-0.1 -0.13,-0.21 -0.13,-0.33 0,-0.28 0.22,-0.5 0.5,-0.5H16c3.31,0 6,-2.69 6,-6 0,-4.96 -4.49,-9 -10,-9zM17.5,13c-0.83,0 -1.5,-0.67 -1.5,-1.5S16.67,10 17.5,10s1.5,0.67 1.5,1.5S18.33,13 17.5,13zM14.5,9C13.67,9 13,8.33 13,7.5S13.67,6 14.5,6s1.5,0.67 1.5,1.5S15.33,9 14.5,9zM5,11.5C5,10.67 5.67,10 6.5,10S8,10.67 8,11.5 7.33,13 6.5,13 5,12.33 5,11.5zM11,7.5C11,8.33 10.33,9 9.5,9S8,8.33 8,7.5 8.67,6 9.5,6 11,6.67 11,7.5z",
];

/// 基线 ic_person.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_PERSON_BASELINE_PATHS: &[&str] = &[
    "M12,12c2.21,0 4,-1.79 4,-4s-1.79,-4 -4,-4 -4,1.79 -4,4 1.79,4 4,4zM12,14c-2.67,0 -8,1.34 -8,4v2h16v-2c0,-2.66 -5.33,-4 -8,-4z",
];

/// 基线 ic_qr_code.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_QR_CODE_BASELINE_PATHS: &[&str] = &[
    "M3,11h8V3H3v8zM5,5h4v4H5V5zM3,21h8v-8H3v8zM5,15h4v4H5v-4zM13,3v8h8V3h-8zM19,9h-4V5h4v4zM13,13h2v2h-2zM15,15h2v2h-2zM13,17h2v2h-2zM17,17h2v2h-2zM19,15h2v2h-2zM15,19h2v2h-2zM17,13h2v2h-2zM19,19h2v2h-2z",
];

/// 基线 ic_schedule.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_SCHEDULE_BASELINE_PATHS: &[&str] = &[
    "M11.99,2C6.47,2 2,6.48 2,12s4.47,10 9.99,10C17.52,22 22,17.52 22,12S17.52,2 11.99,2zM12,20c-4.42,0 -8,-3.58 -8,-8s3.58,-8 8,-8 8,3.58 8,8 -3.58,8 -8,8zM12.5,7H11v6l5.25,3.15 0.75,-1.23 -4.5,-2.67z",
];

/// 基线 ic_share.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_SHARE_BASELINE_PATHS: &[&str] = &[
    "M18,16.08c-0.76,0 -1.44,0.3 -1.96,0.77L8.91,12.7c0.05,-0.23 0.09,-0.46 0.09,-0.7s-0.04,-0.47 -0.09,-0.7l7.05,-4.11c0.54,0.5 1.25,0.81 2.04,0.81 1.66,0 3,-1.34 3,-3s-1.34,-3 -3,-3 -3,1.34 -3,3c0,0.24 0.04,0.47 0.09,0.7L8.04,9.81C7.5,9.31 6.79,9 6,9c-1.66,0 -3,1.34 -3,3s1.34,3 3,3c0.79,0 1.5,-0.31 2.04,-0.81l7.12,4.16c-0.05,0.21 -0.08,0.43 -0.08,0.65 0,1.61 1.31,2.92 2.92,2.92s2.92,-1.31 2.92,-2.92 -1.31,-2.92 -2.92,-2.92z",
];

/// 基线 ic_today.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_TODAY_BASELINE_PATHS: &[&str] = &[
    "M19,3h-1V1h-2v2H8V1H6v2H5C3.89,3 3.01,3.9 3.01,5L3,19c0,1.1 0.89,2 2,2h14c1.1,0 2,-0.9 2,-2V5C21,3.9 20.1,3 19,3zM19,19H5V8h14V19zM7,10h5v5L7,15z",
];

/// 基线 ic_upload.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_UPLOAD_BASELINE_PATHS: &[&str] = &["M9,16h6v-6h4l-7,-7 -7,7h4zM5,18h14v2L5,20z"];

/// 基线 ic_widget.xml pathData 逐字(1 路径, 评审 P3-2 全量锁)。
const IC_WIDGET_BASELINE_PATHS: &[&str] = &[
    "M13,13v8h8v-8h-8zM3,21h8v-8H3v8zM3,3v8h8V3H3zm13.66,-1.31L11,7.34 16.66,13l5.66,-5.66 -5.66,-5.65z",
];
#[test]
fn android_custom_calendar_pathdata_verbatim_and_commands() {
    let icon = &ic::IC_CALENDAR;
    assert_eq!(
        IC_CALENDAR_BASELINE, icon.paths[0].d,
        "pathData 逐字对基线 ic_calendar.xml"
    );
    assert_eq!(24.0, icon.viewport_width);
    assert_eq!(24.0, icon.viewport_height);
    assert_eq!(1, icon.paths.len());
    let subs = parse_path(icon.paths[0].d);
    // 命令计数: 8 个 M 子路径(外框/内洞/6 日期格), 全部 z 闭合。
    assert_eq!(8, subs.len(), "8 子路径(外框+内洞+6 格)");
    assert!(subs.iter().all(|s| s.closed), "全部 z 闭合");
    // 抽点: 首点 M19,4; 内洞 M19,20; 末格 M17,18。
    assert_eq!(pos2(19.0, 4.0), subs[0].points[0]);
    assert_eq!(pos2(19.0, 20.0), subs[1].points[0]);
    assert_eq!(pos2(17.0, 18.0), subs[7].points[0]);
    // 相对 l/h/v 解析抽点: 外框 L3,20(绝对), c 折线终点 (19,4) 回起点。
    let first = &subs[0];
    assert!(
        first.points.iter().any(|&p| p == pos2(3.0, 20.0)),
        "L3,20 绝对落点"
    );
    assert_eq!(
        pos2(19.0, 4.0),
        *first.points.last().unwrap(),
        "末 C 回起点"
    );
    // 曲线抽点: 外框角 C21,4.9 20.1,4 19,4 的控制点使前一段端点过 (21,6)。
    assert!(
        first
            .points
            .iter()
            .any(|&p| (p - pos2(21.0, 6.0)).length() < 0.01),
        "V6C21,4.9.. 逆推角点 (21,6)"
    );
}

#[test]
fn android_custom_widget_pathdata_verbatim_and_four_subpaths() {
    let icon = &ic::IC_WIDGET;
    assert_eq!(
        IC_WIDGET_BASELINE, icon.paths[0].d,
        "pathData 逐字对基线 ic_widget.xml"
    );
    let subs = parse_path(icon.paths[0].d);
    assert_eq!(4, subs.len(), "三方块 + 菱形 4 子路径");
    assert!(subs.iter().all(|s| s.closed));
    // 抽点: 菱形 M16.66,1.69 起, L11,7.34 顶点。
    assert_eq!(pos2(16.66, 1.69), subs[3].points[0]);
    assert!(subs[3]
        .points
        .iter()
        .any(|&p| (p - pos2(11.0, 7.34)).length() < 1e-4));
    assert!(subs[3]
        .points
        .iter()
        .any(|&p| (p - pos2(22.32, 7.34)).length() < 1e-4));
}

#[test]
fn android_custom_twenty_drawables_present_with_verbatim_paths() {
    assert_eq!(20, ic::custom_icons().len());
    // P3-2 修复: 逐字锁从 2/20 扩到 20 全量。19 个 vector 的 pathData 与
    // 基线 res/drawable 逐字常量全等(路径序一致); launcher_background 为
    // <shape> solid 无 pathData, 锁 1x1 折算矩形这一记档形态。
    let baselines: [(&str, &Icon, Option<&[&str]>); 20] = [
        (
            "ic_calendar.xml",
            &ic::IC_CALENDAR,
            Some(IC_CALENDAR_BASELINE_PATHS),
        ),
        (
            "ic_chevron_left.xml",
            &ic::IC_CHEVRON_LEFT,
            Some(IC_CHEVRON_LEFT_BASELINE_PATHS),
        ),
        (
            "ic_chevron_right.xml",
            &ic::IC_CHEVRON_RIGHT,
            Some(IC_CHEVRON_RIGHT_BASELINE_PATHS),
        ),
        (
            "ic_dark_mode.xml",
            &ic::IC_DARK_MODE,
            Some(IC_DARK_MODE_BASELINE_PATHS),
        ),
        (
            "ic_description.xml",
            &ic::IC_DESCRIPTION,
            Some(IC_DESCRIPTION_BASELINE_PATHS),
        ),
        ("ic_edit.xml", &ic::IC_EDIT, Some(IC_EDIT_BASELINE_PATHS)),
        ("ic_info.xml", &ic::IC_INFO, Some(IC_INFO_BASELINE_PATHS)),
        (
            "ic_launcher_background.xml",
            &ic::IC_LAUNCHER_BACKGROUND,
            None,
        ),
        (
            "ic_launcher_monochrome.xml",
            &ic::IC_LAUNCHER_MONOCHROME,
            Some(IC_LAUNCHER_MONOCHROME_BASELINE_PATHS),
        ),
        (
            "ic_notification_location.xml",
            &ic::IC_NOTIFICATION_LOCATION,
            Some(IC_NOTIFICATION_LOCATION_BASELINE_PATHS),
        ),
        (
            "ic_notification_time.xml",
            &ic::IC_NOTIFICATION_TIME,
            Some(IC_NOTIFICATION_TIME_BASELINE_PATHS),
        ),
        (
            "ic_notifications.xml",
            &ic::IC_NOTIFICATIONS,
            Some(IC_NOTIFICATIONS_BASELINE_PATHS),
        ),
        (
            "ic_palette.xml",
            &ic::IC_PALETTE,
            Some(IC_PALETTE_BASELINE_PATHS),
        ),
        (
            "ic_person.xml",
            &ic::IC_PERSON,
            Some(IC_PERSON_BASELINE_PATHS),
        ),
        (
            "ic_qr_code.xml",
            &ic::IC_QR_CODE,
            Some(IC_QR_CODE_BASELINE_PATHS),
        ),
        (
            "ic_schedule.xml",
            &ic::IC_SCHEDULE,
            Some(IC_SCHEDULE_BASELINE_PATHS),
        ),
        ("ic_share.xml", &ic::IC_SHARE, Some(IC_SHARE_BASELINE_PATHS)),
        ("ic_today.xml", &ic::IC_TODAY, Some(IC_TODAY_BASELINE_PATHS)),
        (
            "ic_upload.xml",
            &ic::IC_UPLOAD,
            Some(IC_UPLOAD_BASELINE_PATHS),
        ),
        (
            "ic_widget.xml",
            &ic::IC_WIDGET,
            Some(IC_WIDGET_BASELINE_PATHS),
        ),
    ];
    for (file, icon, baseline) in baselines {
        assert!(!icon.paths.is_empty(), "{file}");
        match baseline {
            Some(paths) => {
                assert_eq!(icon.paths.len(), paths.len(), "{file} 路径数对基线");
                for (i, (got, want)) in icon.paths.iter().zip(paths).enumerate() {
                    assert_eq!(got.d, *want, "{file} 第{i}路径 pathData 逐字对基线");
                }
            }
            None => {
                assert_eq!(1, icon.paths.len(), "{file} shape 折算单路径");
                assert_eq!("M0,0H1V1H0Z", icon.paths[0].d, "{file} 1x1 折算矩形记档");
            }
        }
        let subs: Vec<_> = icon.paths.iter().flat_map(|p| parse_path(p.d)).collect();
        assert!(!subs.is_empty(), "{file} 可解析");
    }
    // 非 24 viewport 两例: launcher_background(shape 折算 1x1) 与
    // launcher_monochrome(512 + group 0.7/pivot 256)。
    assert_eq!(1.0, ic::IC_LAUNCHER_BACKGROUND.viewport_width);
    assert_eq!(512.0, ic::IC_LAUNCHER_MONOCHROME.viewport_width);
    assert_eq!(512.0, ic::IC_LAUNCHER_MONOCHROME.viewport_height);
    assert_eq!(
        Some((0.7, 0.7, 256.0, 256.0)),
        ic::IC_LAUNCHER_MONOCHROME.transform
    );
    // 17 胶囊路径, 末 4 右列 fillAlpha 0.45。
    assert_eq!(17, ic::IC_LAUNCHER_MONOCHROME.paths.len());
    assert!(ic::IC_LAUNCHER_MONOCHROME.paths[..13]
        .iter()
        .all(|p| p.alpha == 1.0));
    assert!(ic::IC_LAUNCHER_MONOCHROME.paths[13..]
        .iter()
        .all(|p| p.alpha == 0.45));
}

#[test]
fn android_custom_notification_arcs_preserved_and_approximated() {
    // 弧线消费清单(基线自绘): ic_notification_location / ic_notification_time
    // (ic_edit 含 a 命令, ic_launcher_monochrome 17 胶囊亦 a)。
    // location: 外环+内孔 2 子路径; time: 外环/内环/指针 3 子路径(前两段无 z,
    // 隐式闭合语义由填充承担)。
    let loc = parse_path(ic::IC_NOTIFICATION_LOCATION.paths[0].d);
    assert_eq!(2, loc.len());
    let time = parse_path(ic::IC_NOTIFICATION_TIME.paths[0].d);
    assert_eq!(3, time.len());
    assert!(time[2].closed, "指针段 Z 闭合");
    for icon in [&ic::IC_EDIT, &ic::IC_LAUNCHER_MONOCHROME] {
        let subs: Vec<_> = icon.paths.iter().flat_map(|p| parse_path(p.d)).collect();
        assert!(!subs.is_empty());
    }
    // ic_notification_location 外环: M12,2.5 A6.5 到 (5.5,9) → 半圆弧。
    let subs = parse_path(ic::IC_NOTIFICATION_LOCATION.paths[0].d);
    let outer = &subs[0];
    assert_eq!(pos2(12.0, 2.5), outer.points[0]);
    assert!(
        outer
            .points
            .iter()
            .any(|&p| (p - pos2(5.5, 9.0)).length() < 1e-3),
        "弧线终点精确"
    );
}

#[test]
fn android_custom_chevron_relative_commands_sampled() {
    // ic_chevron_left.xml: 相对 l 命令逐字, 抽点锁。
    let subs = parse_path(ic::IC_CHEVRON_LEFT.paths[0].d);
    assert_eq!(1, subs.len());
    let pts = &subs[0].points;
    assert_eq!(pos2(15.41, 16.59), pts[0]);
    assert!(pts.iter().any(|&p| p == pos2(10.83, 12.0)), "L10.83,12");
    assert!(pts.iter().any(|&p| (p - pos2(14.0, 6.0)).length() < 1e-4));
    assert!(
        pts.iter().any(|&p| (p - pos2(8.0, 12.0)).length() < 1e-4),
        "l-6,6"
    );
}

// ==================== ③ 渲染器纯几何锁 ====================

fn mesh_triangles(mesh: &egui::epaint::Mesh) -> usize {
    // 羽化条带三角形总有至少一个 alpha=0 的外缘顶点, 原几何的填充三角形
    // 三个顶点都不透明; 只数不透明三角形, 就是羽化前(图标真实填充)的
    // 三角形数, 不受羽化新增三角形影响。
    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter(|tri| tri.iter().all(|&i| mesh.vertices[i as usize].color.a() > 0))
        .count()
}

/// 只用不透明顶点求包围盒(定义同 app_time_slot_editor_paint.rs 的
/// opaque_bounds): 羽化外缘透明顶点会把 calc_bounds() 撑大, 不能再当作
/// 图标真实填充范围的判据。
fn opaque_bounds(mesh: &egui::epaint::Mesh) -> Rect {
    let mut bounds = Rect::NOTHING;
    for v in &mesh.vertices {
        if v.color.a() > 0 {
            bounds.extend_with(v.pos);
        }
    }
    bounds
}

/// 三角形面积按三顶点 alpha 均值加权, 求网格覆盖率field 的积分。重心坐标
/// 按三角形三顶点 alpha 均值乘面积求和, 得到羽化网格覆盖率场的积分。
/// 直边两侧的线性渐变条带本身积分守恒, 但斜接出的转角会偏离原始轮廓:
/// 每个凸角比直角内缩多算 1/12, 每个凹角少算 1/12(見下方三处用例的推导)。
/// 不是"与转角无关"的精确恒等式, 需按转角数逐个订正期望值, 不能当通用
/// 守恒判据使用。
fn weighted_area(mesh: &egui::epaint::Mesh) -> f32 {
    let mut area = 0.0;
    for tri in mesh.indices.as_chunks::<3>().0 {
        let (p, q, r) = (
            mesh.vertices[tri[0] as usize].pos,
            mesh.vertices[tri[1] as usize].pos,
            mesh.vertices[tri[2] as usize].pos,
        );
        let avg_alpha = (mesh.vertices[tri[0] as usize].color.a() as f32
            + mesh.vertices[tri[1] as usize].color.a() as f32
            + mesh.vertices[tri[2] as usize].color.a() as f32)
            / (3.0 * 255.0);
        let tri_area = ((q.x - p.x) * (r.y - p.y) - (r.x - p.x) * (q.y - p.y)).abs() * 0.5;
        area += tri_area * avg_alpha;
    }
    area
}

/// icons.rs ICON_AA_FEATHER 羽化在 effective_scale=1(本测试 rect/viewport
/// 等比且 pixels_per_point=1)下, 外缘相对真实轮廓向外扩张的量: 单侧
/// 半物理像素。tessellate_geometry 直接透传 icon_mesh 的完整网格(含羽化
/// 透明顶点), 其 calc_bounds() 比真实轮廓整体大了两侧各一份, 需要按此量
/// 折算期望值, 而不是放宽容差。
const SQUARE_AA_OUTER_MARGIN: f32 = 0.5;

/// 覆盖率积分(weighted_area)与按转角订正后的期望面积比较时的容差,
/// 沿用本文件里其余面积断言同量级的浮点累加误差, 不额外放大。
const AA_COVERAGE_AREA_TOLERANCE: f32 = 1e-2;

#[test]
fn android_renderer_triangle_counts_and_bounds_square() {
    // 已知 path: 4x4 正方形, 1 闭合子路径, 耳切 2 三角形, 包围盒精确。
    let icon = Icon {
        name: "test",
        viewport_width: 24.0,
        viewport_height: 24.0,
        transform: None,
        paths: &[ic::IconPath {
            d: "M0,0H4V4H0Z",
            fill_rule: "nonzero",
            alpha: 1.0,
        }],
    };
    let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(24.0, 24.0));
    let mesh = ic::icon_mesh(&icon, rect, Color32::BLACK);
    assert_eq!(2, mesh_triangles(&mesh), "正方形 2 三角形");
    // 填充三角形数已按不透明口径锁住; 包围盒同样改用不透明顶点, 排除
    // 羽化外缘透明顶点对尺寸的影响。但不透明(内缩)顶点本身相对真实轮廓
    // 单侧内缩了 SQUARE_AA_OUTER_MARGIN, 期望值要按同样的量内缩, 不是
    // 羽化前的原始 4x4。
    let b = opaque_bounds(&mesh);
    let expected = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(4.0, 4.0));
    let expected_inner = expected.shrink(SQUARE_AA_OUTER_MARGIN);
    assert_eq!(
        expected_inner, b,
        "等比缩放 24/24=1, 不透明填充边界=path 实际范围 4x4 单侧内缩 0.5"
    );
    let (tris, bounds) = ic::tessellate_geometry(&icon, rect, Color32::BLACK);
    // tessellate_geometry 直接透传完整网格(2 填充三角形 + 羽化条带
    // 2*4=8 三角形), 以及含透明外缘的完整包围盒, 按已知量折算后比较。
    assert_eq!(10, tris, "2 填充三角形 + 4 边羽化条带 2*4=8");
    let expected_outer = expected.expand(SQUARE_AA_OUTER_MARGIN);
    assert_eq!(expected_outer, bounds, "含羽化外缘的完整包围盒按外扩量折算");
}

#[test]
fn android_renderer_concave_polygon_triangulates_to_n_minus_2() {
    // L 形凹多边形 6 顶点 → 4 三角形; 原始(羽化前)总面积 = 12(4x4 缺
    // 2x2 一角)。但 mesh_triangles/本测试只累加不透明三角形, 其面积是
    // 羽化后向内收缩 0.5 物理像素的内核面积, 不再是 12。
    //
    // 内核面积按六条边各自内移 0.5、在相邻内移直线的交点处精确重建新
    // 顶点算出(轴对齐直角多边形的 miter 内缩在直角处是精确的, 不是近似
    // 公式): 新顶点为 (0.5,0.5) (3.5,0.5) (3.5,1.5) (1.5,1.5) (1.5,3.5)
    // (0.5,3.5), 鞋带公式算出面积=5.0, 与线上实测 5 一致。
    let icon = Icon {
        name: "test",
        viewport_width: 24.0,
        viewport_height: 24.0,
        transform: None,
        paths: &[ic::IconPath {
            d: "M0,0H4V2H2V4H0Z",
            fill_rule: "nonzero",
            alpha: 1.0,
        }],
    };
    let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(24.0, 24.0));
    let mesh = ic::icon_mesh(&icon, rect, Color32::BLACK);
    assert_eq!(4, mesh_triangles(&mesh), "6 顶点多边形 n-2=4");
    let mut area = 0.0;
    for tri in mesh.indices.as_chunks::<3>().0 {
        // 羽化条带三角形面积不属于原始多边形面积守恒口径, 跳过含透明
        // 顶点的三角形, 只累加填充三角形。
        if tri
            .iter()
            .any(|&i| mesh.vertices[i as usize].color.a() == 0)
        {
            continue;
        }
        let [a, b, c] = [tri[0], tri[1], tri[2]];
        let (p, q, r) = (
            mesh.vertices[a as usize].pos,
            mesh.vertices[b as usize].pos,
            mesh.vertices[c as usize].pos,
        );
        area += ((q.x - p.x) * (r.y - p.y) - (r.x - p.x) * (q.y - p.y)).abs() * 0.5;
    }
    assert!((area - 5.0).abs() < 1e-3, "凹多边形内缩后内核面积: {area}");
    // 斜接转角偏离直边积分守恒: 每个凸角多 1/12, 凹角少 1/12。L 形
    // 5 凸角 1 凹角, 期望 12 + 4/12 = 12.33...(线上实测 12.333333)。
    let covered = weighted_area(&mesh);
    assert!(
        (covered - (12.0 + 4.0 / 12.0)).abs() < AA_COVERAGE_AREA_TOLERANCE,
        "凹多边形羽化覆盖率积分应为 12+4/12, 实测 {covered}"
    );
}

#[test]
fn android_renderer_ring_has_hole_evenodd_and_nonzero() {
    // 环: 外方 0..8。nonzero 孔必须反向绕(M2,2V6H6V2Z), 同向孔按 SVG 语义
    // 实心; evenodd 与方向无关。两规则渲染一致(原始孔 16, 原始环面积 48)。
    //
    // 不透明内核面积(本测试只累加不透明三角形)按 0.5 内缩折算: 外方
    // 8x8 向内收缩到 7x7=49; 孔边缘的"内缩"方向是朝孔外扩张(孔越大,
    // 实心区越小), 4x4 孔外扩到 5x5=25; 内核环面积 = 49-25=24, 与线上
    // 实测一致。
    const NZ: &[ic::IconPath] = &[ic::IconPath {
        d: "M0,0H8V8H0Z M2,2V6H6V2Z",
        fill_rule: "nonzero",
        alpha: 1.0,
    }];
    const EO: &[ic::IconPath] = &[ic::IconPath {
        d: "M0,0H8V8H0Z M2,2H6V6H2Z",
        fill_rule: "evenodd",
        alpha: 1.0,
    }];
    for (rule, paths) in [("nonzero", NZ), ("evenodd", EO)] {
        let icon = Icon {
            name: "test",
            viewport_width: 24.0,
            viewport_height: 24.0,
            transform: None,
            paths,
        };
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(24.0, 24.0));
        let mesh = ic::icon_mesh(&icon, rect, Color32::BLACK);
        assert!(mesh_triangles(&mesh) >= 8, "{rule}: 环至少 8 三角形");
        let mut area = 0.0;
        for tri in mesh.indices.as_chunks::<3>().0 {
            if tri
                .iter()
                .any(|&i| mesh.vertices[i as usize].color.a() == 0)
            {
                continue;
            }
            let (p, q, r) = (
                mesh.vertices[tri[0] as usize].pos,
                mesh.vertices[tri[1] as usize].pos,
                mesh.vertices[tri[2] as usize].pos,
            );
            area += ((q.x - p.x) * (r.y - p.y) - (r.x - p.x) * (q.y - p.y)).abs() * 0.5;
        }
        assert!(
            (area - 24.0).abs() < 1e-2,
            "{rule}: 内核环面积 7*7-5*5=24, 实测 {area}"
        );
        // 外方 4 凸角多 4/12, 孔边界(孔内缩方向相反, 等效 4 凹角)多扣
        // 4/12, 两者抵消, 环仍为 48。
        let covered = weighted_area(&mesh);
        assert!(
            (covered - 48.0).abs() < AA_COVERAGE_AREA_TOLERANCE,
            "{rule}: 羽化覆盖率积分应为 48(凸凹角偏差抵消), 实测 {covered}"
        );
    }
}

#[test]
fn android_renderer_evenodd_disjoint_solids_and_nested_hole() {
    // evenodd 分离两方块: 原始(羽化前)64+36=100 面积。
    //
    // 不透明内核面积按两方块各自独立内缩 0.5 折算: 8x8 到 7x7=49,
    // 6x6(10..16, 0..6)到 5x5=25, 内核合计 49+25=74, 与线上实测一致。
    let icon = Icon {
        name: "test",
        viewport_width: 24.0,
        viewport_height: 24.0,
        transform: None,
        paths: &[ic::IconPath {
            d: "M0,0H8V8H0Z M10,0H16V6H10Z",
            fill_rule: "evenodd",
            alpha: 1.0,
        }],
    };
    let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(24.0, 24.0));
    let mesh = ic::icon_mesh(&icon, rect, Color32::BLACK);
    // 扫描线按顶点 y 分带(0/6/8 三带), 三角形数依带切分; 锁面积守恒 100。
    assert!(mesh_triangles(&mesh) >= 4);
    let mut area = 0.0;
    for tri in mesh.indices.as_chunks::<3>().0 {
        if tri
            .iter()
            .any(|&i| mesh.vertices[i as usize].color.a() == 0)
        {
            continue;
        }
        let (p, q, r) = (
            mesh.vertices[tri[0] as usize].pos,
            mesh.vertices[tri[1] as usize].pos,
            mesh.vertices[tri[2] as usize].pos,
        );
        area += ((q.x - p.x) * (r.y - p.y) - (r.x - p.x) * (q.y - p.y)).abs() * 0.5;
    }
    assert!(
        (area - 74.0).abs() < 1e-2,
        "内核两方块面积 49+25=74, 实测 {area}"
    );
    // 两方块各 4 凸角, 共 8 个凸角, 多算 8/12, 期望 100 + 8/12 =
    // 100.666...(线上实测 100.66666)。
    let covered = weighted_area(&mesh);
    assert!(
        (covered - (100.0 + 8.0 / 12.0)).abs() < AA_COVERAGE_AREA_TOLERANCE,
        "两方块羽化覆盖率积分应为 100+8/12, 实测 {covered}"
    );
}

#[test]
fn android_renderer_viewport_transform_and_scale_uniform() {
    // 非等 rect: 24 viewport → 48x24 槽等比缩放(scale=1, 居中)。
    let icon = Icon {
        name: "test",
        viewport_width: 24.0,
        viewport_height: 24.0,
        transform: None,
        paths: &[ic::IconPath {
            d: "M0,0H24V24H0Z",
            fill_rule: "nonzero",
            alpha: 1.0,
        }],
    };
    let rect = Rect::from_min_size(pos2(100.0, 50.0), egui::vec2(48.0, 24.0));
    let mesh = ic::icon_mesh(&icon, rect, Color32::BLACK);
    // 整格填充方块, 外轮廓方向可判定, 会走羽化: 用不透明顶点边界对位
    // "短边适配居中"的真实墨迹位置, 按单侧 0.5 内缩折算期望。
    let b = opaque_bounds(&mesh);
    assert_eq!(
        Rect::from_min_size(pos2(112.0, 50.0), egui::vec2(24.0, 24.0))
            .shrink(SQUARE_AA_OUTER_MARGIN),
        b,
        "短边适配居中"
    );
    // tint alpha 与路径 alpha 相乘。
    let half = ic::icon_mesh(&icon, rect, Color32::from_rgba_unmultiplied(255, 0, 0, 200));
    // 羽化边新增的透明顶点 alpha=0, 不参与 tint*path alpha 的口径校验;
    // 不透明顶点仍应全部是 200, 且至少有一个。
    let mut has_opaque = false;
    assert!(half.vertices.iter().all(|v| {
        if v.color.a() == 0 {
            true
        } else {
            has_opaque = true;
            v.color.a() == 200
        }
    }));
    assert!(has_opaque, "半透明 tint 的网格应至少有一个不透明顶点");
}

#[test]
fn android_renderer_all_path_commands_upper_lower() {
    // M/m L/l H/h V/v C/c S/s Q/q T/t A/a Z/z 全命令覆盖(相对/绝对混排,
    // flag 粘连 "0 1,0" 与 "01" 两种语法)。
    let d =
        "M1,1 l2,0 h1 v2 C5,4 6,4 7,3 S9,1 9,3 Q10,5 11,4 T13,4 A2,2 0 0115,6 a1.5,1.5 0 1,0 1,2 Z";
    let subs = parse_path(d);
    assert_eq!(1, subs.len());
    assert!(subs[0].closed);
    let pts = &subs[0].points;
    assert_eq!(pos2(1.0, 1.0), pts[0]);
    assert!(
        pts.iter().any(|&p| p == pos2(4.0, 3.0)),
        "l2,0 h1 v2 → (4,3)"
    );
    assert!(
        pts.iter().any(|&p| (p - pos2(7.0, 3.0)).length() < 1e-4),
        "C 终点"
    );
    assert!(
        pts.iter().any(|&p| (p - pos2(9.0, 3.0)).length() < 1e-4),
        "S 终点"
    );
    assert!(
        pts.iter().any(|&p| (p - pos2(11.0, 4.0)).length() < 1e-4),
        "Q 终点"
    );
    assert!(
        pts.iter().any(|&p| (p - pos2(13.0, 4.0)).length() < 1e-4),
        "T 终点"
    );
    assert!(
        pts.iter().any(|&p| (p - pos2(15.0, 6.0)).length() < 1e-4),
        "A flag 粘连 01"
    );
    assert!(
        pts.iter().any(|&p| (p - pos2(16.0, 8.0)).length() < 1e-4),
        "a 相对终点"
    );
}

#[test]
fn android_renderer_arc_bezier_deviation_bounded() {
    // 弧线近似偏差实测: 24 viewport 内最大半径 r=10(基线 notification 系),
    // 90 度段经典径向误差上限约 2.7e-4·r。取半圆 M0,0 A10,10 → 20,0(弦=2r,
    // 圆心 (10,0) 唯一), 采样折线点到圆心距离与 r=10 的最大偏差须 < 0.01 单位。
    let subs = parse_path("M0,0A10,10 0 0,1 20,0");
    let mut max_dev = 0.0f32;
    for p in &subs[0].points {
        let dev = ((*p - pos2(10.0, 0.0)).length() - 10.0).abs();
        max_dev = max_dev.max(dev);
    }
    assert!(
        max_dev < 0.01,
        "半圆(2×90 度段)近似最大径向偏差 {max_dev} 单位(24 viewport)"
    );
    // large-arc 反向半圆(经负 y)同精度, 圆心仍 (10,0)。
    let subs2 = parse_path("M0,0A10,10 0 1,1 20,0");
    for p in &subs2[0].points {
        let dev = ((*p - pos2(10.0, 0.0)).length() - 10.0).abs();
        max_dev = max_dev.max(dev);
    }
    assert!(
        max_dev < 0.01,
        "large-arc 半圆近似最大径向偏差 {max_dev} 单位"
    );
    // 报告记档值: 实测上限打印供报告引数(cargo test -- --nocapture)。
    println!("arc bezier max radial deviation (r=10, 24 viewport): {max_dev}");
}

// ==================== ④ 消费点对位锁 ====================

#[test]
fn android_nav_tab_icons_match_baseline_enum() {
    use sleepy_app::render::nav::tab_icon;
    use sleepy_app::shell::tabs::Tab;
    // MainActivity.kt:238-241; 课表几何见 android_schedule_tab_icon_*。
    assert_eq!(tab_icon(Tab::Schedule), &ic::CALENDAR_MONTH_TAB);
    assert_eq!(tab_icon(Tab::Today), &ic::TODAY_OUTLINED);
    assert_eq!(tab_icon(Tab::Manage), &ic::SETTINGS_OUTLINED);
    assert_eq!(tab_icon(Tab::Mine), &ic::PERSON_OUTLINED);
}

#[test]
fn android_share_entries_icons_match_baseline_order() {
    use sleepy_app::render::sheets::share_entry_icon;
    use sleepy_app::screens::today::share::{share_entries, ShareFormat};
    // ShareScheduleSheet.kt:70/98/123/147/169 五入口图标。
    let expected: &[(ShareFormat, &Icon)] = &[
        (ShareFormat::WebLink, &ic::LINK_OUTLINED),
        (ShareFormat::Native, &ic::STAR_OUTLINED),
        (ShareFormat::ShareText, &ic::SHARE_OUTLINED),
        (ShareFormat::WakeUpJson, &ic::CODE_OUTLINED),
        (ShareFormat::Ics, &ic::CALENDAR_MONTH_OUTLINED),
    ];
    let entries = share_entries();
    assert_eq!(5, entries.len());
    for (entry, (format, icon)) in entries.iter().zip(expected) {
        assert_eq!(*format, entry.format, "入口序与基线一致");
        assert_eq!(
            share_entry_icon(entry.format),
            *icon,
            "实体逐字段相等(含 paths)"
        );
    }
    // 尺寸档位: classic 盒 44 / 图标 24(:610/:617-621), glasmio 23(:595)。
    assert_eq!(44.0, sleepy_app::render::sheets::SHARE_ICON_BOX_DP);
    assert_eq!(24.0, sleepy_app::render::sheets::SHARE_ICON_DP);
    assert_eq!(23.0, sleepy_app::render::sheets::SHARE_ICON_GLASMIO_DP);
}

#[test]
fn android_manage_action_icons_dual_style_variants_present() {
    // AllTablesScreen.kt:201-256 三动作双风格实体(名锁 + 尺寸档位)。
    for icon in [
        &ic::CONTENT_COPY_OUTLINED,
        &ic::CONTENT_COPY_ROUNDED,
        &ic::REFRESH_OUTLINED,
        &ic::REFRESH_ROUNDED,
        &ic::SETTINGS_OUTLINED,
        &ic::SETTINGS_ROUNDED,
        &ic::CHECK_CIRCLE_OUTLINED,
        &ic::PERSON_OUTLINED,
        &ic::LOCATION_ON_OUTLINED,
        &ic::CLASS_OUTLINED,
        &ic::EDIT_OUTLINED,
        &ic::EDIT_ROUNDED,
    ] {
        assert!(!icon.paths.is_empty());
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(20.0, 20.0));
        let mesh = ic::icon_mesh(icon, rect, Color32::WHITE);
        assert!(mesh_triangles(&mesh) > 0);
        // icons.rs map() 里 viewport_half 按 effective_scale(=scale*ppp)
        // 折算、随后又乘回 scale, 两处缩放抵消: 羽化外扩的物理量恒为
        // ICON_AA_FEATHER*0.5/pixels_per_point, 与 icon 自身 viewport 同
        // rect 的缩放比无关, 这里 ppp=1 故恒为 0.5, 不随 icon 换算。原
        // 0.51 容差(0.5 羽化外扩 + 0.01 浮点余量)已经够, 不必按缩放放大。
        assert!(rect
            .expand(SQUARE_AA_OUTER_MARGIN + 0.01)
            .contains_rect(mesh.calc_bounds()));
    }
    // 触控目标 48dp(GlassControlLayout.touchTarget)。
    assert_eq!(48.0, sleepy_app::render::manage::ACTION_TOUCH_TARGET_DP);
}

#[test]
fn android_nav_item_paints_24dp_icon_and_dot_top_end() {
    // NavigationTabIcon(:1030-1046)帧级对位。P3-3 修复: 不只数 Mesh,
    // 补 24dp 尺寸(墨迹宽高对 24dp 槽库直算, 0.5dp 口径)、竖直位置
    // (指示胶囊位 center.y-8)与红点贴 Mine 图标盒 TopEnd(:1039-1044)。
    use egui::{Context, RawInput};
    use sleepy_app::render::nav::{show_bottom_nav, tab_icon, NavStyle};
    use sleepy_app::shell::nav::NavForm;
    use sleepy_app::shell::tabs::{ordered_tabs, Tab};
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let style = NavStyle {
        scheme,
        tier: None,
        locale: "zh",
    };
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 100.0))),
        ..Default::default()
    };
    let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 80.0));
    let mut output = ctx.run_ui(input, |ui| {
        show_bottom_nav(
            ui,
            rect,
            NavForm::NavigationBar,
            Tab::Schedule,
            false,
            true,
            &style,
        );
    });
    output.textures_delta.clear();
    let mut meshes: Vec<&std::sync::Arc<egui::epaint::Mesh>> = Vec::new();
    let mut dot = None;
    for clipped in &output.shapes {
        match &clipped.shape {
            Shape::Mesh(m) => meshes.push(m),
            Shape::Circle(c) if (c.radius - 3.5).abs() < 0.01 && c.fill == scheme.primary => {
                dot = Some(c.center)
            }
            _ => {}
        }
    }
    assert_eq!(4, meshes.len(), "4 个 tab 各一个图标 Mesh");
    let tabs = ordered_tabs(false);
    let icon_center_y = rect.center().y - 8.0;
    for (mesh, tab) in meshes.iter().zip(tabs) {
        let tint = if tab == Tab::Schedule {
            scheme.on_secondary_container
        } else {
            scheme.on_surface_variant
        };
        let b = mesh.calc_bounds();
        // 24dp 槽库直算(scale=1)。墨迹在 viewport 内可不对称(Today y1..21),
        // 故槽位 y 断言走"生产 Mesh 中心 vs 槽中心 24dp 期望 Mesh 中心",
        // 尺寸另由墨迹宽高硬锁; 槽改 20/28dp 两锁之一必红。
        let slot = Rect::from_center_size(
            Pos2::new(b.center().x, icon_center_y),
            egui::vec2(24.0, 24.0),
        );
        let expected = ic::icon_mesh(tab_icon(tab), slot, tint);
        let eb = expected.calc_bounds();
        assert_eq!(
            mesh.vertices.len(),
            expected.vertices.len(),
            "{tab:?} 实体顶点数"
        );
        assert_eq!(
            mesh.indices.len(),
            expected.indices.len(),
            "{tab:?} 实体三角形数"
        );
        assert!(
            (b.width() - eb.width()).abs() <= 0.5,
            "{tab:?} 24dp 墨迹宽 {}",
            b.width()
        );
        assert!(
            (b.height() - eb.height()).abs() <= 0.5,
            "{tab:?} 24dp 墨迹高 {}",
            b.height()
        );
        assert!(
            (b.center().x - eb.center().x).abs() <= 0.01
                && (b.center().y - eb.center().y).abs() <= 0.01,
            "{tab:?} 图标在指示胶囊位(slot center y={icon_center_y})"
        );
        assert!(
            {
                let mut has_opaque = false;
                let ok = mesh.vertices.iter().all(|v| {
                    if v.color.a() == 0 {
                        true
                    } else {
                        has_opaque = true;
                        v.color == tint
                    }
                });
                has_opaque && ok
            },
            "{tab:?} tint 单色"
        );
    }
    let dot = dot.expect("Mine 更新红点 7dp primary 在场");
    // Mine 是第 4 个 tab; 图标墨迹水平对称, Mesh 中心 x = 24dp 盒中心 x。
    let mine_cx = meshes[3].calc_bounds().center().x;
    assert!(
        (dot.x - (mine_cx + 12.0 - 3.5)).abs() <= 0.6,
        "红点贴 Mine 图标盒右缘"
    );
    assert!(
        (dot.y - (icon_center_y - 12.0 + 3.5)).abs() <= 0.6,
        "红点贴 Mine 图标盒顶缘"
    );
}

// ==================== P3-4: manage 消费点风格分支帧级锁 ====================

/// 帧内是否存在指定实体在 size dp 槽、指定 tint 下的墨迹(顶点数+宽高 0.5dp)。
fn frame_has_icon(
    shapes: &[egui::epaint::ClippedShape],
    icon: &Icon,
    size: f32,
    tint: Color32,
) -> bool {
    shapes.iter().any(|cl| match &cl.shape {
        Shape::Mesh(m) => {
            let b = m.calc_bounds();
            let expected = ic::icon_mesh(
                icon,
                Rect::from_center_size(b.center(), egui::vec2(size, size)),
                tint,
            );
            let eb = expected.calc_bounds();
            m.vertices.len() == expected.vertices.len()
                && m.indices.len() == expected.indices.len()
                && (b.width() - eb.width()).abs() <= 0.5
                && (b.height() - eb.height()).abs() <= 0.5
                && {
                    let mut has_opaque = false;
                    let ok = m.vertices.iter().all(|v| {
                        if v.color.a() == 0 {
                            true
                        } else {
                            has_opaque = true;
                            v.color == tint
                        }
                    });
                    has_opaque && ok
                }
        }
        _ => false,
    })
}

#[test]
fn android_manage_action_icons_follow_style_branch() {
    // AllTablesScreen.kt:210/:228(复制) :237/:240(教务更新) :245/:249(编辑):
    // glasmio=Rounded / classic=Outlined, 20dp; actionTint(:208) 当前行
    // onPrimaryContainer。徽标 CheckCircle Outlined tint primary(:163)。
    // 帧级锁两种 style 各选对变体: 若分支翻转, 对侧变体墨迹不匹配即红。
    use egui::{Context, RawInput};
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    use sleepy_core::model::TimeTable;
    use sleepy_core::prefs::store::UiStyle;
    use sleepy_jw::catalog::School;
    use sleepy_jw::draft::JwImportDraftCodec;
    // draft.rs:203-205: catalogId 非空时 sortKey 不得为空, 否则解析拒绝。
    let school = School {
        sort_key: "test-school".to_owned(),
        name: "测试大学".to_owned(),
        url: "https://jw.example.com".to_owned(),
        catalog_id: "test-school".to_owned(),
        ..School::default()
    };
    let table = TimeTable {
        id: 1,
        name: "甲".to_owned(),
        start_date: "2026-09-07".to_owned(),
        jw_school_source_json: JwImportDraftCodec::to_school_source_json(&school),
        jw_school_source_verified: true,
        ..TimeTable::default()
    };
    let catalog = vec![school];
    let scheme = light_scheme();
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        let glass = style == UiStyle::LiquidGlass;
        let (copy, refresh, settings) = if glass {
            (
                &ic::CONTENT_COPY_ROUNDED,
                &ic::REFRESH_ROUNDED,
                &ic::SETTINGS_ROUNDED,
            )
        } else {
            (
                &ic::CONTENT_COPY_OUTLINED,
                &ic::REFRESH_OUTLINED,
                &ic::SETTINGS_OUTLINED,
            )
        };
        let ctx = Context::default();
        install_fonts(&ctx);
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 900.0))),
            ..Default::default()
        };
        let tables = [table.clone()];
        let cat = catalog.clone();
        let mut output = ctx.run_ui(input, |ui| {
            sleepy_app::render::manage::show_all_tables(ui, &scheme, style, &tables, 1, 3, &cat);
        });
        output.textures_delta.clear();
        let tint = scheme.on_primary_container; // 当前行(:208)
        assert!(
            frame_has_icon(&output.shapes, copy, 20.0, tint),
            "{style:?} 复制变体 20dp"
        );
        assert!(
            frame_has_icon(&output.shapes, refresh, 20.0, tint),
            "{style:?} 教务更新变体 20dp(jw 源行)"
        );
        assert!(
            frame_has_icon(&output.shapes, settings, 20.0, tint),
            "{style:?} 编辑=Settings 变体 20dp"
        );
        assert!(
            frame_has_icon(
                &output.shapes,
                &ic::CHECK_CIRCLE_OUTLINED,
                24.0,
                scheme.primary
            ),
            "{style:?} 当前行徽标 CheckCircle Outlined primary"
        );
    }
}

#[test]
fn android_period_row_icons_follow_style_branch_and_size() {
    // PeriodTablesScreen.kt:186-198: 编辑 Edit / 复制 ContentCopy,
    // glasmio Rounded 20dp / classic Outlined 24dp 缺省, tint onSurfaceVariant。
    use egui::{Context, RawInput};
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    use sleepy_core::model::PeriodTable;
    use sleepy_core::prefs::store::UiStyle;
    let scheme = light_scheme();
    let periods = [PeriodTable {
        id: 7,
        name: "作息".to_owned(),
        ..PeriodTable::default()
    }];
    for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
        let glass = style == UiStyle::LiquidGlass;
        let (edit, copy, size) = if glass {
            (&ic::EDIT_ROUNDED, &ic::CONTENT_COPY_ROUNDED, 20.0)
        } else {
            (&ic::EDIT_OUTLINED, &ic::CONTENT_COPY_OUTLINED, 24.0)
        };
        let ctx = Context::default();
        install_fonts(&ctx);
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 900.0))),
            ..Default::default()
        };
        let rows = periods.clone();
        let mut output = ctx.run_ui(input, |ui| {
            sleepy_app::render::manage::show_period_tables(ui, &scheme, style, &rows, &[]);
        });
        output.textures_delta.clear();
        let tint = scheme.on_surface_variant;
        assert!(
            frame_has_icon(&output.shapes, edit, size, tint),
            "{style:?} 编辑变体 {size}dp"
        );
        assert!(
            frame_has_icon(&output.shapes, copy, size, tint),
            "{style:?} 复制变体 {size}dp"
        );
    }
}

/// 课表 tab 的静止几何: 框体与两个孔同 Material, 中间六个日期格带 0.35 单位
/// 圆角(NavIconParts.kt calFrameAndHoles + calDot1..6)。
#[test]
fn android_schedule_tab_icon_uses_rounded_date_cells() {
    use sleepy_app::render::nav::tab_icon;
    use sleepy_app::shell::tabs::Tab;
    const FRAME: &str = "M19,4h-1V2h-2v2H8V2H6v2H5C3.89,4 3.01,4.9 3.01,6L3,20c0,1.1 0.89,2 2,2h14c1.1,0 2,-0.9 2,-2V6C21,4.9 20.1,4 19,4zM19,20H5V10h14V20zM19,8H5V6h14V8z";
    const DOTS: [&str; 6] = [
        "M7.35,12h1.3c.19,0 .35,.16 .35,.35v1.3c0,.19-.16,.35-.35,.35h-1.3c-.19,0-.35-.16-.35-.35v-1.3c0-.19,.16-.35,.35-.35z",
        "M11.35,12h1.3c.19,0 .35,.16 .35,.35v1.3c0,.19-.16,.35-.35,.35h-1.3c-.19,0-.35-.16-.35-.35v-1.3c0-.19,.16-.35,.35-.35z",
        "M15.35,12h1.3c.19,0 .35,.16 .35,.35v1.3c0,.19-.16,.35-.35,.35h-1.3c-.19,0-.35-.16-.35-.35v-1.3c0-.19,.16-.35,.35-.35z",
        "M7.35,16h1.3c.19,0 .35,.16 .35,.35v1.3c0,.19-.16,.35-.35,.35h-1.3c-.19,0-.35-.16-.35-.35v-1.3c0-.19,.16-.35,.35-.35z",
        "M11.35,16h1.3c.19,0 .35,.16 .35,.35v1.3c0,.19-.16,.35-.35,.35h-1.3c-.19,0-.35-.16-.35-.35v-1.3c0-.19,.16-.35,.35-.35z",
        "M15.35,16h1.3c.19,0 .35,.16 .35,.35v1.3c0,.19-.16,.35-.35,.35h-1.3c-.19,0-.35-.16-.35-.35v-1.3c0-.19,.16-.35,.35-.35z",
    ];
    let icon = tab_icon(Tab::Schedule);
    assert_eq!((icon.viewport_width, icon.viewport_height), (24.0, 24.0));
    assert_eq!(icon.transform, None);
    let got: Vec<&str> = icon.paths.iter().map(|p| p.d).collect();
    let mut want = vec![FRAME];
    want.extend(DOTS);
    assert_eq!(got, want);
    for path in icon.paths {
        assert_eq!(path.fill_rule, "nonzero");
        assert_eq!(path.alpha, 1.0);
        assert!(!parse_path(path.d).is_empty(), "{}", path.d);
    }
    // 共享的 Material 原图标不受影响, 其余消费点继续使用它。
    assert_ne!(icon, &ic::CALENDAR_MONTH_OUTLINED);
}

/// 导入页的二维码入口基线用 QrCode2 (ImportSheet.kt:416 Rounded/Outlined,
/// :868 Rounded), 不是 QrCode: 两者图形不同, 路径须与 Material 真源 qr_code_2 一致。
#[test]
fn android_qr_code_2_matches_material_source_pathdata() {
    const OUTLINED: &str = "M15,21h-2v-2h2V21z M13,14h-2v5h2V14z M21,12h-2v4h2V12z M19,10h-2v2h2V10z M7,12H5v2h2V12z M5,10H3v2h2V10z M12,5h2V3h-2V5 z M4.5,4.5v3h3v-3H4.5z M9,9H3V3h6V9z M4.5,16.5v3h3v-3H4.5z M9,21H3v-6h6V21z M16.5,4.5v3h3v-3H16.5z M21,9h-6V3h6V9z M19,19v-3 l-4,0v2h2v3h4v-2H19z M17,12l-4,0v2h4V12z M13,10H7v2h2v2h2v-2h2V10z M14,9V7h-2V5h-2v4L14,9z M6.75,5.25h-1.5v1.5h1.5V5.25z M6.75,17.25h-1.5v1.5h1.5V17.25z M18.75,5.25h-1.5v1.5h1.5V5.25z";
    const ROUNDED: &str = "M15,21h-2v-2h2V21z M13,14h-2v5h2V14z M21,12h-2v4h2V12z M19,10h-2v2h2V10z M7,12H5v2h2V12z M5,10H3v2h2V10z M12,5h2V3h-2V5 z M4.5,4.5v3h3v-3H4.5z M8,9H4C3.45,9,3,8.55,3,8V4c0-0.55,0.45-1,1-1h4c0.55,0,1,0.45,1,1v4C9,8.55,8.55,9,8,9z M4.5,16.5v3h3v-3 H4.5z M8,21H4c-0.55,0-1-0.45-1-1v-4c0-0.55,0.45-1,1-1h4c0.55,0,1,0.45,1,1v4C9,20.55,8.55,21,8,21z M16.5,4.5v3h3v-3H16.5z M20,9 h-4c-0.55,0-1-0.45-1-1V4c0-0.55,0.45-1,1-1h4c0.55,0,1,0.45,1,1v4C21,8.55,20.55,9,20,9z M19,19v-3l-4,0v2h2v3h4v-2H19z M17,12 l-4,0v2h4V12z M13,10H7v2h2v2h2v-2h2V10z M14,9V7h-2V5h-2v4L14,9z M6.75,5.25h-1.5v1.5h1.5V5.25z M6.75,17.25h-1.5v1.5h1.5V17.25z M18.75,5.25h-1.5v1.5h1.5V5.25z";
    for (name, icon, want) in [
        ("QR_CODE_2_OUTLINED", &ic::QR_CODE_2_OUTLINED, OUTLINED),
        ("QR_CODE_2_ROUNDED", &ic::QR_CODE_2_ROUNDED, ROUNDED),
    ] {
        assert_eq!(icon.name, name);
        assert_eq!((icon.viewport_width, icon.viewport_height), (24.0, 24.0));
        assert_eq!(icon.paths.len(), 1, "{name} 单路径");
        assert_eq!(icon.paths[0].d, want, "{name} 路径数据");
        assert!(!parse_path(icon.paths[0].d).is_empty(), "{name}");
    }
}
