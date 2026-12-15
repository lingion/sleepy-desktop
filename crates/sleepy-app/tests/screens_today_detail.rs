//! screens-2 detail: CourseDetailSheet.kt(:68-249) 纯决策直译 + ClusterOwnTimeGeometryTest.kt
//! R3 三条详情面契约(基线 b356e2349 逐条移植)。
//! 聚簇/链组/簇键/prune 全部消费 sleepy_core::conflict 单点; UndoManager 未落地,
//! 撤回只留只读注入接缝, 无第二份撤销栈。

use std::collections::HashMap;

use sleepy_app::screens::today::detail::*;
use sleepy_app::screens::today::model::node_string;
use sleepy_core::conflict::{find_clusters, prune_conflict_default_top};
use sleepy_core::model::Course;

const TJ: &str = r#"[{"node":1,"start":"08:00","end":"08:45"},
    {"node":2,"start":"08:55","end":"09:40"},{"node":3,"start":"09:50","end":"10:35"},
    {"node":4,"start":"10:45","end":"11:30"},{"node":5,"start":"11:40","end":"12:25"},
    {"node":6,"start":"14:00","end":"14:45"},{"node":7,"start":"14:55","end":"15:40"},
    {"node":8,"start":"16:00","end":"16:45"},{"node":9,"start":"17:05","end":"17:50"},
    {"node":10,"start":"18:00","end":"18:45"},{"node":11,"start":"18:55","end":"19:40"},
    {"node":12,"start":"19:50","end":"20:35"}]"#;

fn c(id: i64, day: i32, sn: i32, step: i32, own: bool, st: &str, en: &str) -> Course {
    Course {
        id,
        group_id: "g".into(),
        table_id: 1,
        course_name: if own { "B".into() } else { "REG".into() },
        day,
        start_node: sn,
        step,
        start_week: 1,
        end_week: 16,
        own_time: own,
        start_time: st.into(),
        end_time: en.into(),
        ..Course::default()
    }
}

fn named(id: i64, name: &str) -> Course {
    Course {
        course_name: name.into(),
        ..c(id, 1, 1, 2, false, "", "")
    }
}

// ===== 字段组装(:105-153) =====

#[test]
fn rows_assemble_name_teacher_room_week_note_in_order() {
    let course = Course {
        course_name: "高数".into(),
        teacher: "张三".into(),
        room: "21B4115中".into(),
        note: "带书".into(),
        ..named(1, "")
    };
    let sheet = course_detail(&course, Some(node_string(&course)), &[], None, true);
    assert!(sheet.visible);
    assert_eq!("高数", sheet.title);
    assert_eq!(Some("第1-2节".to_string()), sheet.time_chip);
    let rows: Vec<(&str, &str)> = sheet
        .rows
        .iter()
        .map(|r| (r.key.as_str(), r.value.as_str()))
        .collect();
    assert_eq!(
        vec![
            ("课程", "高数"),
            ("老师", "张三"),
            ("地点", "21B4115中"),
            ("时间", "1-2节 (1-16周)"),
            ("备注", "带书"),
        ],
        rows
    );
    assert_eq!(Some(DetailAction::Edit), sheet.edit_action);
}

#[test]
fn blank_name_falls_back_title_and_placeholder() {
    let course = named(1, "  ");
    let sheet = course_detail(&course, None, &[], None, true);
    assert_eq!("课程详情", sheet.title, "strings.xml:266");
    assert_eq!("—", sheet.rows[0].value, "空课程名显示占位");
    assert_eq!(None, sheet.time_chip);
}

#[test]
fn blank_teacher_room_note_rows_absent() {
    let course = Course {
        teacher: "\u{2007}".into(),
        room: String::new(),
        note: "\u{3000}".into(),
        ..named(1, "X")
    };
    let sheet = course_detail(&course, None, &[], None, true);
    let keys: Vec<&str> = sheet.rows.iter().map(|r| r.key.as_str()).collect();
    assert_eq!(
        vec!["课程", "时间"],
        keys,
        "Kotlin isBlank 认 FIGURE SPACE/全角空格"
    );
}

#[test]
fn edit_action_absent_when_callback_missing() {
    let sheet = course_detail(&named(1, "X"), None, &[], None, false);
    assert_eq!(None, sheet.edit_action);
}

#[test]
fn missing_course_hides_sheet() {
    assert_eq!(DetailVisibility::Hidden, detail_visibility(false));
    assert_eq!(DetailVisibility::Visible, detail_visibility(true));
}

// ===== 聚簇(:91-97): 同日 + timeJson 归一 + ≥2 课 =====

#[test]
fn cluster_only_for_same_day_and_at_least_two_members() {
    let target = named(1, "A");
    let other_day = Course {
        day: 2,
        ..named(2, "B")
    };
    let sheet = course_detail(&target, None, &[target.clone(), other_day], None, true);
    assert!(sheet.default_top.is_none(), "异日课不参与聚簇");

    let non_conflict = Course {
        start_node: 5,
        ..named(2, "B")
    };
    let sheet = course_detail(&target, None, &[target.clone(), non_conflict], None, true);
    assert!(sheet.default_top.is_none(), "同目无交集不成簇");
}

// ===== ClusterOwnTimeGeometryTest.kt:50-73 R3 两条(详情面时间域聚簇) =====

#[test]
fn detail_sheet_raw_rows_no_false_cluster_for_disjoint_times() {
    let morning = c(1, 1, 1, 2, true, "08:20", "09:05");
    let b = c(2, 1, 1, 2, true, "16:40", "16:50");
    // 详情路径带 timeJson: 时间零交集不成簇
    let sheet = course_detail(
        &morning,
        None,
        &[morning.clone(), b.clone()],
        Some(TJ),
        true,
    );
    assert!(
        sheet.default_top.is_none(),
        "时间零交集 ownTime 课对不得成簇"
    );
    // 节点域对照: 同节点区间会成簇(旧路径误报本体)
    assert_eq!(1, find_clusters(&[morning, b], None).len());
}

#[test]
fn detail_sheet_real_overlap_still_clusters() {
    let reg = c(1, 1, 8, 1, false, "", "");
    let b = c(2, 1, 8, 1, true, "16:40", "16:50");
    let sheet = course_detail(&reg, None, &[reg.clone(), b.clone()], Some(TJ), true);
    let top = sheet.default_top.expect("重叠 5 分钟必须成簇");
    assert_eq!(
        "1:8:1", top.cluster_key,
        "簇键 = day:startNode:step(引擎唯一真值)"
    );
}

#[test]
fn cluster_key_time_domain_matches_grid_domain_for_own_time_pair() {
    // ClusterOwnTimeGeometryTest.kt:78-88: 详情面簇键必须被时间域 prune 判活。
    let reg = c(1, 1, 8, 1, false, "", "");
    let b = c(2, 1, 8, 1, true, "16:40", "16:50");
    let sheet = course_detail(&reg, None, &[reg.clone(), b.clone()], Some(TJ), true);
    let key = sheet.default_top.unwrap().cluster_key;
    let mut prefs = HashMap::new();
    prefs.insert(key, 2i64);
    let pruned = prune_conflict_default_top(&prefs, &[reg, b], Some(TJ));
    assert_eq!(1, pruned.len(), "网格簇键必须被 prune 判活(键域一致)");
}

// ===== 默认置顶选择区(:167-248) =====

fn overlapping_cluster() -> Vec<Course> {
    // 三层真重叠: id1(1-4), id2(2-3), id3(3-4) 链组 ≥2 层。
    vec![
        c(1, 1, 1, 4, false, "", ""),
        c(2, 1, 2, 2, false, "", ""),
        c(3, 1, 3, 2, false, "", ""),
    ]
}

#[test]
fn default_top_rows_use_layer_rep_and_join_names_with_dunhao() {
    let all = overlapping_cluster();
    let sheet = course_detail(&all[0], None, &all, Some(TJ), true);
    let top = sheet.default_top.expect("真重叠簇显示置顶区");
    assert!(top.rows.len() >= 2, "链组层数 >=2 才有意义(:181)");
    for row in &top.rows {
        assert!(!row.label.is_empty());
        assert!(!row.selected, "默认无勾选(系统按 primaryComparator 自动)");
    }
    assert!(top.rows.iter().any(|r| r.rep_id == 1));
}

#[test]
fn single_layer_chain_has_no_picker() {
    // v7.10.16p: 时间域成簇但节点域并排(链组只串成一条链) → layers.size < 2 不显示。
    // 边缘槽位课(isIrregularNode)保留占位节点 1-2, 时间 16:40-16:50 与节8 真重叠。
    let reg = c(1, 1, 8, 1, false, "", "");
    let edge = Course {
        is_irregular_node: true,
        ..c(2, 1, 1, 2, true, "16:40", "16:50")
    };
    let sheet = course_detail(&reg, None, &[reg.clone(), edge], Some(TJ), true);
    assert!(sheet.default_top.is_none(), "单图层无谁压谁, 不弹默认置顶");
}

#[test]
fn saved_rep_id_marks_selected_row_and_toggle_clears() {
    let all = overlapping_cluster();
    let mut prefs = HashMap::new();
    let key = {
        let sheet = course_detail(&all[0], None, &all, Some(TJ), true);
        let top = sheet.default_top.unwrap();
        let key = top.cluster_key.clone();
        prefs.insert(key.clone(), top.rows[0].rep_id);
        key
    };
    let sheet = course_detail_with_saved(&all[0], None, &all, Some(TJ), true, Some(&prefs));
    let top = sheet.default_top.unwrap();
    let selected = top
        .rows
        .iter()
        .find(|r| r.selected)
        .expect("已存 repId 行勾选");
    let rep = selected.rep_id;
    assert_eq!(
        DefaultTopChange {
            cluster_key: key.clone(),
            rep_id: None
        },
        select_default_top(&key, rep, Some(rep)),
        "再点已选行 = 清除"
    );
    assert_eq!(
        DefaultTopChange {
            cluster_key: "k".into(),
            rep_id: Some(rep)
        },
        select_default_top("k", rep, None),
        "未存时点选 = 写入 repId"
    );
}

#[test]
fn blank_layer_member_names_fall_back_placeholder() {
    let all = vec![
        c(1, 1, 1, 4, false, "", ""),
        Course {
            course_name: "".into(),
            ..c(2, 1, 2, 2, false, "", "")
        },
        c(3, 1, 3, 2, false, "", ""),
    ];
    let sheet = course_detail(&all[0], None, &all, Some(TJ), true);
    let top = sheet.default_top.unwrap();
    assert!(
        top.rows
            .iter()
            .flat_map(|r| r.label.split('、'))
            .any(|n| n == "—"),
        "空名图层成员显示 —"
    );
}

// ===== 撤回(core-6 接缝) =====
// 修复轮 1(⚠️3): delete_guard 测试随超规格守卫一并移除(基线无实锚, 检索证据见修复报告)。

#[test]
fn undo_availability_is_read_only_from_injected_source() {
    struct Empty;
    impl DetailUndoSource for Empty {
        fn has_undo(&self) -> bool {
            false
        }
    }
    struct Ready;
    impl DetailUndoSource for Ready {
        fn has_undo(&self) -> bool {
            true
        }
    }
    assert_eq!(UndoAvailability::Unavailable, undo_availability(&Empty));
    assert_eq!(UndoAvailability::Available, undo_availability(&Ready));
    let action = undo_delete_action(&Ready, 1);
    assert_eq!(Some(UndoDeleteAction { course_id: 1 }), action);
    assert_eq!(None, undo_delete_action(&Empty, 1));
}

#[test]
fn edit_entry_dismisses_sheet_then_routes_course() {
    // TodayScreen.kt:215-218: onEdit = { selectedCourse = null; onEditCourse(course) }。
    let decision = edit_entry_decision(7);
    assert_eq!(Some(7), decision.route_course_id);
    assert!(decision.dismiss);
}
