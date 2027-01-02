//! JwParserRegistryTest.kt(14 用例中可移植 5 条逐条 + fixture 依赖 9 条记档 jw-2/jw-3)
//! + JwQzSchoolRowMappingTest.kt 用例 3/4(候选排除 + 目录声明约定)。
//!   守卫/裁决行为经 select_best_with 注入合成 ParserOutput 锁契约;
//!   TYPE_PRIORITY 顺序锁(交换 kingo_zx/scau 两行必红, 红证据见报告)。

use sleepy_jw::catalog::{parse_schools_json, FACTORY_KEYS};
use sleepy_jw::course::Course;
use sleepy_jw::draft::{ALL_TYPES, WAKEUP_COMPAT_TYPES};
use sleepy_jw::registry::{
    candidate_types, factory_gap_keys, parser_for, qz_modern_features, run_factory,
    select_best_with, supports, type_priority, DECLARED_ONLY_TYPES, FACTORY_DIAG_NAMES,
    IMPLEMENTED_KEYS, QZ_HTML_TYPES,
};

fn course(tag: &str) -> Course {
    Course::new(tag, "", "", 1, 1, 2, 1, 16)
}

// ---- JwParserRegistryTest: all 22 protocol types are routable ----

#[test]
fn all_22_legacy_protocol_types_are_routable() {
    let types = [
        "wisedu",
        "pku",
        "bnuz",
        "cf",
        "hnust",
        "hniu",
        "zf",
        "zf_1",
        "urp",
        "urp_new",
        "zf_new",
        "qz",
        "qz_crazy",
        "qz_br",
        "qz_with_node",
        "qz_old",
        "seu",
        "zju",
        "ustc",
        "scu",
        "neu",
        "bjtu",
    ];
    for t in types {
        assert!(supports(Some(t)), "type {t} must be routable");
    }
}

// ---- JwParserRegistryTest: ALL_TYPES 36 项优先级序 ----

#[test]
fn all_types_contains_36_routable_types_in_priority_order() {
    assert_eq!(ALL_TYPES.len(), 36);
    assert_eq!(ALL_TYPES[0], "wisedu");
    assert_eq!(ALL_TYPES[1], "cqu");
    assert_eq!(ALL_TYPES[2], "chaoxing");
    assert_eq!(ALL_TYPES[3], "boya_pp");
    assert_eq!(ALL_TYPES[4], "eams5");
    let qz_indices: Vec<(usize, &str)> = ALL_TYPES
        .iter()
        .enumerate()
        .filter(|(_, t)| t.starts_with("qz"))
        .map(|(i, t)| (i, *t))
        .collect();
    assert_eq!(qz_indices.len(), 7);
    assert_eq!(qz_indices.last().unwrap().1, "qz_old", "qz_old 必须在末位");
    assert!(qz_indices[0].0 >= 16, "qz 系必须排在列表后半段");
}

// ---- JwParserRegistryTest: WakeUp 兼容型可路由且不改旧 UI 序 ----

#[test]
fn wakeup_compatibility_types_are_routable_without_changing_legacy_ui_order() {
    for ty in WAKEUP_COMPAT_TYPES {
        assert!(supports(Some(ty)), "type {ty} must be routable");
        assert!(
            parser_for(ty, "").is_ok(),
            "type {ty} must have a parser factory"
        );
    }
    assert!(WAKEUP_COMPAT_TYPES.iter().all(|t| !ALL_TYPES.contains(t)));
}

// ---- JwParserRegistryTest: parserFor 未知键 ----

#[test]
fn parser_for_reports_unknown_type_with_message() {
    let err = parser_for("unknown_type", "<html></html>").unwrap_err();
    assert!(err.contains("unknown_type"), "message 应含 unknown_type");
    assert_eq!(err, "协议 unknown_type 暂不支持");
    assert!(!supports(Some("unknown_type")));
}

// ---- JwParserRegistryTest: unknown_protocol_all_parsers_empty ----

#[test]
fn select_best_returns_empty_for_unknown_protocol_all_parsers_empty() {
    let html = "<html><body><p>not a schedule</p></body></html>";
    let (best, attempts) = sleepy_jw::registry::select_best(html, None);
    assert_eq!(best.len(), 0);
    assert!(attempts.len() >= 16, "attempts 必须包含全部候选");
    assert_eq!(attempts.len(), 53);
    assert!(attempts.iter().all(|a| a.course_count == 0));
}

// ---- 联动闸: 实现数 + 缺口数 = 184, 两表逐键相等 ----

#[test]
fn factory_linkage_gate_implemented_plus_gaps_equals_184() {
    assert_eq!(FACTORY_KEYS.len(), 184);
    assert_eq!(FACTORY_DIAG_NAMES.len(), 184);
    for (i, key) in FACTORY_KEYS.iter().enumerate() {
        assert_eq!(
            FACTORY_DIAG_NAMES[i].0, *key,
            "诊断名表第 {i} 键必须与 FACTORY_KEYS 对齐"
        );
    }
    let gaps = factory_gap_keys();
    assert_eq!(IMPLEMENTED_KEYS.len() + gaps.len(), 184);
    for k in IMPLEMENTED_KEYS {
        assert!(FACTORY_KEYS.contains(&k));
        assert!(!gaps.contains(&k));
    }
    for k in &gaps {
        assert!(FACTORY_KEYS.contains(k));
    }
}

// ---- TYPE_PRIORITY 顺序锁(不变量: kingo_zx=205 插于 scau=200 之前) ----

#[test]
fn type_priority_insertion_order_is_locked() {
    let p = type_priority();
    assert_eq!(p.len(), 55);
    let keys: Vec<&str> = p.keys().copied().collect();
    // 全序快照(基线 JwParserRegistry.kt:19-73 linkedMapOf 逐行)。
    assert_eq!(
        keys,
        vec![
            "kingo_new",
            "jz",
            "south_soft",
            "login_chaoxing",
            "shuwei_json",
            "umooc",
            "yl",
            "suda_post",
            "cumtb",
            "xju_post",
            "ecupl",
            "ecupl_script",
            "ecupl_super",
            "new_urp_super",
            "thu",
            "nwpu_post",
            "wisedu",
            "cqu",
            "chaoxing",
            "boya_pp",
            "eams5",
            "classic_eams",
            "nuit",
            "kust",
            "pku",
            "seu",
            "zju",
            "ustc",
            "scu",
            "neu",
            "bjtu",
            "yethan",
            "bnuz",
            "cf_new",
            "cf",
            "hnust",
            "hniu",
            "zf",
            "zf_1",
            "urp",
            "urp_new",
            "zf_new",
            "qz",
            "qz_crazy",
            "qz_br",
            "qz_with_node",
            "qz_ieas",
            "qz_app",
            "ucas",
            "qz_old",
            "kingo_zx",
            "scau",
            "sg_asset",
            "banner",
            "studip",
        ]
    );
    // 值锁定关键行。
    assert_eq!(p.get("kingo_new"), Some(&8));
    assert_eq!(p.get("kingo_zx"), Some(&205));
    assert_eq!(p.get("scau"), Some(&200));
    assert_eq!(p.get("sg_asset"), Some(&210));
    assert_eq!(p.get("banner"), Some(&220));
    assert_eq!(p.get("studip"), Some(&230));
    // 顺序本身: kingo_zx 必须先于 scau(值 205>200 也不许排序重排)。
    assert!(
        keys.iter().position(|k| *k == "kingo_zx").unwrap()
            < keys.iter().position(|k| *k == "scau").unwrap()
    );
    // jw_home 刻意不在候选序中。
    assert!(!keys.contains(&"jw_home"));
    assert_eq!(candidate_types(), keys);
}

// ---- DECLARED_ONLY / QZ_HTML 集合完整性 ----

#[test]
fn declared_only_and_qz_html_sets_match_baseline_membership() {
    assert_eq!(DECLARED_ONLY_TYPES.len(), 133);
    assert_eq!(QZ_HTML_TYPES.len(), 14);
    assert_eq!(
        QZ_HTML_TYPES.to_vec(),
        vec![
            "qz_2017",
            "qz_2024",
            "qz_fspt",
            "qz_ustb",
            "qz",
            "qz_crazy",
            "qz_br",
            "qz_with_node",
            "qz_single_node",
            "qz_njust",
            "qz_wit",
            "qz_ecust",
            "qz_ahut",
            "qz_bjfu",
        ]
    );
    // DECLARED_ONLY 每项都是注册键。
    for t in DECLARED_ONLY_TYPES {
        assert!(FACTORY_KEYS.contains(&t), "{t} 必须是注册键");
    }
    assert!(DECLARED_ONLY_TYPES.contains(&"thu"));
    assert!(DECLARED_ONLY_TYPES.contains(&"qz_single_node"));
    assert!(!DECLARED_ONLY_TYPES.contains(&"qz"));
    assert!(!DECLARED_ONLY_TYPES.contains(&"umooc"));
}

// ---- JwQzSchoolRowMappingTest 用例 3: 校行映射从不参与自动猜测 ----

#[test]
fn school_specific_row_maps_never_participate_in_automatic_guessing() {
    let candidates = candidate_types();
    for t in [
        "qz_single_node",
        "qz_njust",
        "qz_wit",
        "qz_ecust",
        "qz_ahut",
        "qz_bjfu",
    ] {
        assert!(!candidates.contains(&t), "{t} 不得进入自动候选");
    }
}

// ---- JwQzSchoolRowMappingTest 用例 4: 目录声明行约定 ----

#[test]
fn school_catalog_selects_the_declared_row_convention() {
    let schools = parse_schools_json(include_str!("../assets/schools.json")).unwrap();
    let expected = [
        ("安徽工业大学", "qz_ahut"),
        ("北京林业大学", "qz_bjfu"),
        ("华东理工大学", "qz_ecust"),
        ("南京农业大学", "qz_single_node"),
        ("南京理工大学", "qz_njust"),
        ("青岛农业大学", "qz_bjfu"),
        ("西南医科大学", "qz_single_node"),
    ];
    for (name, ty) in expected {
        let matches: Vec<_> = schools.iter().filter(|s| s.name == name).collect();
        assert_eq!(matches.len(), 1, "{name} 必须唯一");
        assert_eq!(matches[0].ty.as_deref(), Some(ty), "{name}");
        assert!(matches[0].can_import(), "{name}");
    }
}

// ---- 守卫契约(合成运行器): DECLARED_ONLY 空结果不回退 ----

#[test]
fn declared_only_type_with_empty_result_never_falls_back_to_general_rows() {
    let html = "<html></html>";
    let (best, _) = select_best_with(html, Some("thu"), |ty, _| {
        if ty == "zf" {
            sleepy_jw::registry::ParserOutput {
                courses: vec![course("general")],
                confidence: 95,
                ..Default::default()
            }
        } else {
            Default::default()
        }
    });
    assert!(best.is_empty(), "声明变体空结果不得回退通用行");
}

#[test]
fn umooc_is_always_declared_only() {
    let (best, _) = select_best_with("<html></html>", Some("umooc"), |ty, _| {
        if ty == "qz" {
            sleepy_jw::registry::ParserOutput {
                courses: vec![course("rival")],
                confidence: 100,
                ..Default::default()
            }
        } else {
            Default::default()
        }
    });
    assert!(best.is_empty());
}

#[test]
fn cf_new_guard_only_triggers_on_requested_weeks_marker() {
    let rival = |ty: &str, _: &str| {
        if ty == "zf" {
            sleepy_jw::registry::ParserOutput {
                courses: vec![course("general")],
                confidence: 90,
                ..Default::default()
            }
        } else {
            Default::default()
        }
    };
    let with_marker = r#"{"requestedWeeks":[1,2]}"#;
    let (best, _) = select_best_with(with_marker, Some("cf_new"), rival);
    assert!(best.is_empty(), "requestedWeeks 标记触发 cf_new 守卫");
    let (best2, _) = select_best_with("<html></html>", Some("cf_new"), rival);
    assert_eq!(best2.len(), 1, "无标记时走通用裁决");
}

// ---- QZ modern 守卫: features/title 命中只留 QZ 系 ----

fn modern_qz_html() -> String {
    "<table><tr><td name='kbDataTd'><ul><li class='qz-toolitiplists'>\
     <div class='qz-tooltipContent-title'>离散数学</div></li></ul></td></tr></table>"
        .to_string()
}

#[test]
fn modern_qz_page_filters_non_qz_candidates() {
    let html = modern_qz_html();
    assert_eq!(
        qz_modern_features(&html),
        vec!["qz-2024-tooltip".to_string()]
    );
    let (best, _) = select_best_with(&html, None, |ty, _| match ty {
        "zf" => sleepy_jw::registry::ParserOutput {
            courses: vec![course("zf"), course("zf2")],
            confidence: 95,
            ..Default::default()
        },
        "qz" => sleepy_jw::registry::ParserOutput {
            courses: vec![course("qz")],
            confidence: 100,
            ..Default::default()
        },
        _ => Default::default(),
    });
    assert_eq!(best, vec![course("qz")], "QZ 页只允许 QZ 系参与裁决");
}

#[test]
fn kbtable_title_also_marks_modern_qz_page() {
    let html = "<table id='kbtable'><tr><td><div class='kbcontent'>课程\
        <font title='周次(节次)'>2-10(双周)</font></div></td></tr></table>";
    let (best, _) = select_best_with(html, None, |ty, _| match ty {
        "zf" => sleepy_jw::registry::ParserOutput {
            courses: vec![course("zf")],
            confidence: 99,
            ..Default::default()
        },
        "qz_br" => sleepy_jw::registry::ParserOutput {
            courses: vec![course("qzbr")],
            confidence: 85,
            ..Default::default()
        },
        _ => Default::default(),
    });
    assert_eq!(best, vec![course("qzbr")]);
}

// ---- 裁决契约: 两段折叠 + 平票保留先出现者 ----

#[test]
fn high_confidence_stage_ignores_course_count() {
    let (best, _) = select_best_with("<html></html>", None, |ty, _| match ty {
        "zf" => sleepy_jw::registry::ParserOutput {
            courses: vec![course("zf1"), course("zf2"), course("zf3")],
            confidence: 85,
            ..Default::default()
        },
        "qz" => sleepy_jw::registry::ParserOutput {
            courses: vec![course("qz1")],
            confidence: 90,
            ..Default::default()
        },
        _ => Default::default(),
    });
    assert_eq!(best, vec![course("qz1")], "conf>=80 段先比置信度, 不比行数");
}

#[test]
fn equal_confidence_tie_breaks_by_priority_then_first_occurrence() {
    for (old, new, expected) in [
        (90, 90, "zf_new"),
        (79, 79, "zf_new"),
        (50, 79, "zf"),
        (79, 50, "zf_new"),
        (80, 79, "zf"),
    ] {
        let (best, _) = select_best_with("<html></html>", None, |ty, _| match ty {
            "zf" | "zf_new" => sleepy_jw::registry::ParserOutput {
                courses: vec![course(ty)],
                confidence: if ty == "zf" { old } else { new },
                ..Default::default()
            },
            _ => Default::default(),
        });
        assert_eq!(best, vec![course(expected)], "zf={old}, zf_new={new}");
    }
    // 平票且优先级同(候选表每键唯一 → 用低置信段验证先出现者):
    // 低置信段按 size → confidence → priority; size/conf/priority 全平 → 先出现者。
    let (best2, _) = select_best_with("<html></html>", None, |ty, _| match ty {
        "umooc" => sleepy_jw::registry::ParserOutput {
            courses: vec![course("umooc")],
            confidence: 10,
            ..Default::default()
        },
        "yl" => sleepy_jw::registry::ParserOutput {
            courses: vec![course("yl")],
            confidence: 10,
            ..Default::default()
        },
        _ => Default::default(),
    });
    assert_eq!(
        best2,
        vec![course("umooc")],
        "umooc 与 yl 同优先级 13, 先出现者胜"
    );
}

#[test]
fn low_confidence_stage_prefers_more_courses() {
    let (best, _) = select_best_with("<html></html>", None, |ty, _| match ty {
        "zf" => sleepy_jw::registry::ParserOutput {
            courses: vec![course("a")],
            confidence: 79,
            ..Default::default()
        },
        "qz" => sleepy_jw::registry::ParserOutput {
            courses: vec![course("b"), course("c")],
            confidence: 10,
            ..Default::default()
        },
        _ => Default::default(),
    });
    assert_eq!(best.len(), 2, "无 conf>=80 时按行数裁决");
}

// ---- declared 注入 + declared 非空强制 ----

#[test]
fn declared_type_outside_candidates_is_injected_and_forced_when_nonempty() {
    // qz_single_node 不在候选序; 声明后注入且非空强制, 压过高置信对手。
    let html = "<html></html>";
    let (best, attempts) = select_best_with(html, Some("qz_single_node"), |ty, _| match ty {
        "zf" => sleepy_jw::registry::ParserOutput {
            courses: vec![course("zf")],
            confidence: 100,
            ..Default::default()
        },
        "qz_single_node" => sleepy_jw::registry::ParserOutput {
            courses: vec![course("school")],
            confidence: 60,
            ..Default::default()
        },
        _ => Default::default(),
    });
    assert_eq!(best, vec![course("school")]);
    assert!(
        attempts
            .iter()
            .any(|a| a.ty.as_deref() == Some("qz_single_node")),
        "声明键必须注入 attempts"
    );
    assert_eq!(attempts.len(), 54);
}

#[test]
fn declared_type_with_zero_courses_falls_back_to_general_adjudication() {
    let (best, _) = select_best_with("<html></html>", Some("zf_new"), |ty, _| {
        if ty == "qz" {
            sleepy_jw::registry::ParserOutput {
                courses: vec![course("qz")],
                confidence: 100,
                ..Default::default()
            }
        } else {
            Default::default()
        }
    });
    assert_eq!(best, vec![course("qz")]);
}

// ---- 诊断名: zf type 后缀 + cqu 条件分支 ----

#[test]
fn diag_names_carry_zf_type_suffix_and_cqu_conditional_branch() {
    let (_, attempts) = select_best_with("<html></html>", None, |_, _| Default::default());
    let zf = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("zf"))
        .unwrap();
    assert_eq!(zf.parser_name, "JwOldZfParser(type=0)");
    let zf1 = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("zf_1"))
        .unwrap();
    assert_eq!(zf1.parser_name, "JwOldZfParser(type=1)");
    let (_, plain) = select_best_with("<html></html>", None, |_, _| Default::default());
    assert_eq!(
        plain
            .iter()
            .find(|a| a.ty.as_deref() == Some("cqu"))
            .unwrap()
            .parser_name,
        "JwCquParser"
    );
    let cqu_html = "  <html><table class='print-schedule-table'></table></html>";
    let (_, branch) = select_best_with(cqu_html, None, |_, _| Default::default());
    assert_eq!(
        branch
            .iter()
            .find(|a| a.ty.as_deref() == Some("cqu"))
            .unwrap()
            .parser_name,
        "JwUndergradCParser"
    );
}

// ---- QZ modern features 契约(JwQzRoundTwoModernTest 可移植部分) ----

#[test]
fn qz_2017_element_table_feature_requires_seven_days_and_centered_cells() {
    let days = ["日", "一", "二", "三", "四", "五", "六"];
    let header = format!(
        "<table class='el-table__header'><tr><th>节次</th>{}</tr></table>",
        days.iter()
            .map(|d| format!("<th><div>星期{d}</div></th>"))
            .collect::<String>()
    );
    let body = "<table class='el-table__body'><tbody><tr>\
        <td><div class='cell' style='text-align: center;'></div></td></tr></tbody></table>";
    let html = format!("{header}{body}");
    assert_eq!(
        qz_modern_features(&html),
        vec!["qz-2017-element-table".to_string()]
    );
    // 星期不足 7 → 无特征。
    let short = format!(
        "<table class='el-table__header'><tr><th><div>星期一</div></th></tr></table>{body}"
    );
    assert!(qz_modern_features(&short).is_empty());
    // 天 → 日 归一去重: 星期日+星期天 只算一天。
    let dup = format!(
        "<table class='el-table__header'><tr>{}</tr></table>{body}",
        ["一", "二", "三", "四", "五", "六", "日", "天"]
            .iter()
            .map(|d| format!("<th><div>星期{d}</div></th>"))
            .collect::<String>()
    );
    assert_eq!(
        qz_modern_features(&dup),
        vec!["qz-2017-element-table".to_string()]
    );
}

// ---- 生产工厂 stub 语义: 已实现键与缺口键 ----

#[test]
fn run_factory_wires_implemented_keys_and_stubs_gaps() {
    // jw_home 登记型: 恒空、零置信、无特征。
    let home = run_factory("jw_home", "<html></html>");
    assert!(home.courses.is_empty());
    assert_eq!(home.confidence, 0);
    assert!(home.matched_features.is_empty());
    // 缺口键 stub 恒空。
    let zf = run_factory("zf", "<html></html>");
    assert!(zf.courses.is_empty());
    assert_eq!(zf.confidence, 0);
}

#[test]
fn bitmap_positions_count_utf16_units() {
    for (ty, source) in [
        (
            "cqu",
            r#"{"classTimetableVOList":[{"courseName":"数学","weekDay":2,"periodFormat":"3-4","teachingWeek":"𠮷1"}]}"#,
        ),
        (
            "wisedu",
            r#"{"datas":{"xskcb":{"rows":[{"KCM":"数学","SKXQ":2,"KSJC":3,"JSJC":4,"SKZC":"𠮷1"}]}}}"#,
        ),
    ] {
        let courses = sleepy_jw::registry::run_factory(ty, source).courses;
        assert_eq!(courses.len(), 1, "{ty}");
        assert_eq!((courses[0].start_week, courses[0].end_week), (3, 3), "{ty}");
    }
}
