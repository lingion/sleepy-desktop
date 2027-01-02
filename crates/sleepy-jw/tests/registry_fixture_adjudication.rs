//! jw-1 记档收口(jw-3 份额): JwParserRegistryTest 真解析器夹具用例
//! + JwImportFieldIntegrityTest Eams5 解析面 + HfutIssue46LayoutNodeMappingTest
//! + FourSchoolParserTest classic 两例。基线 b356e2349。
//!   记档他人: zf_old 两例待 JwOldZfParser(jw-4); cf_kbxx 的 CF attempt
//!   断言待 JwChengFangParser(jw-2); ImportFieldIntegrity 草稿/实体映射面归
//!   draft/宿主批; HfutIssue25UrlEntryTest 属宿主 detectProtocolFromUrl。

use std::collections::BTreeMap;

use sleepy_jw::parsers::{classic_eams, eams5};
use sleepy_jw::registry::{parser_for, run_factory, select_best};

fn fixture(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

/// 基线 JwParserRegistryTest.kt L91 `maxByOrNull { it.confidence }`: 平票保留
/// 先出现者。Rust `max_by_key` 平票保留后者, 语义相反(审查 F2), 故手写折叠。
fn winner_of(
    attempts: &[sleepy_jw::registry::ParserAttempt],
) -> &sleepy_jw::registry::ParserAttempt {
    attempts
        .iter()
        .filter(|a| a.course_count > 0)
        .fold(
            None::<&sleepy_jw::registry::ParserAttempt>,
            |best, a| match best {
                None => Some(a),
                Some(b) if a.confidence > b.confidence => Some(a),
                _ => best,
            },
        )
        .expect("必须有赢家")
}

/// 基线 JwParserRegistryTest.kt L102/L115 `parserName.contains("JwQzParser")`。
/// 注意基线是子串匹配而非 startsWith(审查 F3)。实际 attempts 的 parserName
/// 恒为 "JwQzParser"(基线构造), 故对真实参与裁决的名字两谓词恰好等价;
/// 差异只在子串非前缀的合成名字上出现, 锁按基线原文用 contains。
fn baseline_winner_is_qz_family(name: &str) -> bool {
    name.contains("JwQzParser")
}

fn attempt(name: &str, confidence: i32, course_count: usize) -> sleepy_jw::registry::ParserAttempt {
    sleepy_jw::registry::ParserAttempt {
        parser_name: name.to_string(),
        ty: None,
        course_count,
        confidence,
        matched_features: Vec::new(),
        exception: None,
    }
}

// ══ 基线赢家名判定语义反例(审查 F3): contains 而非 startsWith ══

#[test]
fn baseline_qz_family_predicate_is_substring_not_prefix() {
    // "XJwQzParserY" 含子串 "JwQzParser" 而前缀不是: 基线 contains 命中,
    // starts_with 不命中。若此断言红, 说明谓词仍是前缀语义。
    assert!(baseline_winner_is_qz_family("XJwQzParserY"));
}

#[test]
fn baseline_qz_family_predicate_accepts_real_variant_names() {
    // 实际 attempts 名字与变体名的 contains 判定: 前缀即子串者命中,
    // 变体中间词插入者(JwQzCrazyParser/JwQzBrParser/JwQzWithNodeParser)不含
    // 连续子串 "JwQzParser", 均不命中(基线 attempts 名字恒为 JwQzParser)。
    assert!(baseline_winner_is_qz_family("JwQzParser"));
    assert!(baseline_winner_is_qz_family("JwQzParser(type=0)"));
    assert!(!baseline_winner_is_qz_family("JwQzCrazyParser"));
    assert!(!baseline_winner_is_qz_family("JwQzBrParser"));
    assert!(!baseline_winner_is_qz_family("JwQzWithNodeParser"));
    assert!(!baseline_winner_is_qz_family("JwNewZfParser"));
}

// ══ 平票反例(审查 F2): 基线 maxByOrNull 平票取先出现者 ══

#[test]
fn winner_of_tie_keeps_first_occurrence_like_max_by_or_null() {
    // 两个候选同 confidence=100, 先出现者必须胜出(Kotlin maxByOrNull 语义)。
    let attempts = vec![
        attempt("FirstParser", 100, 3),
        attempt("SecondParser", 100, 5),
    ];
    assert_eq!("FirstParser", winner_of(&attempts).parser_name);
}

#[test]
fn winner_of_strictly_higher_confidence_beats_earlier() {
    let attempts = vec![attempt("EarlyParser", 80, 9), attempt("LateParser", 100, 1)];
    assert_eq!("LateParser", winner_of(&attempts).parser_name);
}

#[test]
fn winner_of_skips_zero_course_attempts() {
    let attempts = vec![attempt("EmptyParser", 100, 0), attempt("RealParser", 70, 2)];
    assert_eq!("RealParser", winner_of(&attempts).parser_name);
}

// ══ JwParserRegistryTest: selectBest picks JwNewZfParser for zf_new kblist ══

#[test]
fn select_best_picks_new_zf_parser_for_zf_new_kblist() {
    let html = fixture("jw_fixtures/detection-pages/zf-new-xskbcx-kblist.html");
    let (best, attempts) = select_best(&html, None);
    assert!(best.len() >= 2, "至少 2 门课, 实际 {}", best.len());
    let winner = winner_of(&attempts);
    assert!(
        winner.parser_name.contains("JwNewZfParser"),
        "{}",
        winner.parser_name
    );
}

// ══ JwParserRegistryTest: selectBest picks JwQzParser for qz base xskb ══

#[test]
fn select_best_picks_qz_parser_for_qz_base_xskb_courses() {
    let html = fixture("jw_fixtures/detection-pages/qz-base-xskb-courses.html");
    let (best, attempts) = select_best(&html, None);
    assert_eq!(5, best.len());
    // 基线赢家断言 contains("JwQzParser")(JwParserRegistryTest.kt L102 原文),
    // 且 maxByOrNull 平票取先出现者(winner_of 单点)。
    let winner = winner_of(&attempts);
    assert!(
        baseline_winner_is_qz_family(&winner.parser_name),
        "{}",
        winner.parser_name
    );
}

// ══ JwParserRegistryTest: qz_html_into_newzf cross-fp ══

#[test]
fn select_best_handles_qz_html_into_newzf_cross_fp() {
    let html = fixture("jw_fixtures/adversarial/cross-fp-parsers/qz_html_into_newzf.html");
    let (best, attempts) = select_best(&html, None);
    // case.json 写 6, _doc 自证三段周次各出 1 条(正确行为)实为 7 条; 基线断言下限 6。
    assert!(best.len() >= 6, "至少 6 门课, 实际 {}", best.len());
    // 裁决关键: kbtable 锚 100 分赢家须是 Qz 系而非 NewZf;
    // maxByOrNull 平票取先出现者(qz 在 qz_with_node 之前, winner_of 单点);
    // 基线断言 contains("JwQzParser")(JwParserRegistryTest.kt L115 原文)。
    let winner = winner_of(&attempts);
    assert!(
        baseline_winner_is_qz_family(&winner.parser_name),
        "高置信赢家必须是 Qz 系: {}",
        winner.parser_name
    );
}

// ══ JwParserRegistryTest: cf_kbxx_into_newzf — NewZfParser must not steal ══

#[test]
fn select_best_handles_cf_kbxx_into_newzf_new_zf_must_not_steal() {
    let html = fixture("jw_fixtures/adversarial/cross-fp-parsers/cf_kbxx_into_newzf.html");
    let (_, attempts) = select_best(&html, None);
    let new_zf = attempts
        .iter()
        .find(|a| a.parser_name == "JwNewZfParser")
        .expect("NewZf attempt");
    assert_eq!(
        0, new_zf.course_count,
        "NewZfParser 不应抢 CF 页面 (kbxx marker 已删)"
    );
    // CF parser attempt 在场断言待 JwChengFangParser 接线(jw-2), 报告记档。
}

// ══ JwParserRegistryTest: zfnew_kblist_into_qzparser — QzParser must not steal ══

#[test]
fn select_best_handles_zfnew_kblist_into_qzparser_qz_must_not_steal() {
    let html = fixture("jw_fixtures/adversarial/cross-fp-parsers/zfnew_kblist_into_qzparser.html");
    let (best, attempts) = select_best(&html, None);
    let qz = attempts
        .iter()
        .find(|a| a.parser_name == "JwQzParser")
        .expect("Qz attempt");
    assert_eq!(0, qz.course_count);
    assert_eq!(
        Some("NO_TABLE_CONTAINER_MARKER"),
        qz.exception.as_deref(),
        "QzParser 缺 kbtable 应记 NO_TABLE_CONTAINER_MARKER"
    );
    assert!(best.len() >= 2, "至少 2 门课");
}

// ══ JwParserRegistryTest: unknown_protocol_all_parsers_empty(真夹具) ══

#[test]
fn select_best_returns_empty_for_unknown_protocol_fixture() {
    let html =
        fixture("jw_fixtures/adversarial/empty-semester/unknown_protocol_all_parsers_empty.html");
    let (best, attempts) = select_best(&html, None);
    assert_eq!(0, best.len());
    assert!(attempts.len() >= 16, "attempts 必须包含全部候选");
    assert!(attempts.iter().all(|a| a.course_count == 0));
}

// ══ JwParserRegistryTest: declaredType 两用例(真 qz 夹具) ══

#[test]
fn declared_type_with_courses_forces_that_parser_over_higher_confidence_rivals() {
    let html = fixture("jw_fixtures/detection-pages/qz-base-xskb-courses.html");
    let (best, _) = select_best(&html, Some("qz"));
    assert_eq!(5, best.len());
}

#[test]
fn declared_zf_new_on_qz_page_kbcontent_fallback_still_produces_five() {
    let html = fixture("jw_fixtures/detection-pages/qz-base-xskb-courses.html");
    let (best, attempts) = select_best(&html, Some("zf_new"));
    // T8 规则1: declaredType 解析 >0 课即强制使用(同源同数据不算死路)。
    assert_eq!(5, best.len());
    let zf = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("zf_new"))
        .expect("zf_new attempt");
    assert_eq!(
        5, zf.course_count,
        "declaredType 命中 kbcontent 容器也应产出 5 课"
    );
}

// ══ JwImportFieldIntegrityTest 用例1: print-data credit/note 解析面 ══
// 草稿 Codec roundtrip + toCourseEntities 映射面归 draft/宿主批(记档);
// 此处锁解析器产出的 credit/note/teacher/weeks 字段本体。

#[test]
fn print_data_credit_and_lesson_notes_survive_parsing() {
    let source = r#"{"studentTableVm":{"activities":[
        {"courseName":"实验","weekday":3,"startUnit":5,"endUnit":6,"weekIndexes":[2,6],
         "teachers":["甲","乙"],"room":"A101","credits":2.5,"lessonCode":"LAB01","lessonRemark":"分组教学"}
    ]}}"#;
    let courses = eams5::generate(source);
    assert_eq!(
        vec![2, 6],
        courses.iter().map(|c| c.start_week).collect::<Vec<_>>()
    );
    for c in &courses {
        assert_eq!(2.5f32, c.credit);
        assert_eq!("LAB01分组教学", c.note);
        assert_eq!("甲/乙", c.teacher);
    }
}

// ══ JwImportFieldIntegrityTest 用例4: Eams5 时间闸五组 ══

#[test]
fn eams5_rejects_invalid_or_incomplete_actual_times_before_creating_courses() {
    for (start, end) in [(0, 0), (870, 950), (800, 0), (1000, 900), (2500, 2600)] {
        let source = format!(
            r#"{{"result":{{"lessonList":[{{"id":1,"courseName":"课"}}],
            "scheduleList":[{{"lessonId":1,"weekday":1,"weekIndex":1,
             "startTime":{start},"endTime":{end},"periods":2}}]}}}}"#
        );
        assert!(eams5::generate(&source).is_empty(), "{start}-{end}");
    }
}

// ══ JwImportFieldIntegrityTest 用例5: AHU duration alone 不得造第一节 ══

#[test]
fn ahu_duration_alone_cannot_identify_the_first_lesson() {
    let source = r#"{"data":{"lessons":[{"id":1,"courseName":"课","weekday":1,"weekIndex":1,
        "startTime":0,"endTime":0,"periods":3}]}}"#;
    assert!(eams5::generate(source).is_empty());
}

// ══ FourSchoolParserTest: NWUPL / LIXIN(classic 两例) ══

#[test]
fn nwupl_uses_classic_eams_unit_count_ten() {
    let courses = classic_eams::generate(&fixture(
        "jw/fixtures/classic_eams/nwupl-task-activity.html",
    ));
    let first = courses.first().expect("NWUPL 首课");
    assert_eq!(3, first.day);
    assert_eq!(1, first.start_node);
    assert_eq!("思想道德与法治(tb1130012.04)", first.name);
}

#[test]
fn lixin_fragment_missing_calendar_and_period_matrix_cannot_invent_weeks_or_nodes() {
    // 残片 table0 = {}: 无法确立位图学期原点与节次索引, 必须整体空。
    assert!(
        classic_eams::generate(&fixture("jw/fixtures/classic_eams/lixin-new-activity.html"))
            .is_empty()
    );
}

// ══ HfutIssue46LayoutNodeMappingTest(8 例, 夹具 hfut-xc-datum-with-layout) ══

fn xc() -> String {
    fixture("jw/fixtures/eams5/hfut-xc-datum-with-layout.json")
}

#[test]
fn layout_present_all_122_schedule_rows_produce_courses() {
    assert_eq!(122, eams5::generate(&xc()).len());
}

#[test]
fn layout_present_1550_slot_maps_to_nodes_7_8_not_morning_fallback() {
    let courses = eams5::generate(&xc());
    let rows: Vec<_> = courses
        .iter()
        .filter(|c| {
            c.start_week == 5 && c.day == 2 && c.name == "习近平新时代中国特色社会主义思想概论"
        })
        .collect();
    assert!(
        !rows.is_empty(),
        "应存在 习概 周二 week5 行 (宣城 1550 时段)"
    );
    for c in rows {
        assert_eq!(7, c.start_node, "startNode (1550 → unit7)");
        assert_eq!(8, c.end_node, "endNode (1730 → unit8)");
    }
}

#[test]
fn layout_present_1920_slot_maps_to_nodes_10_11_not_9_10() {
    let courses = eams5::generate(&xc());
    let rows: Vec<_> = courses
        .iter()
        .filter(|c| c.name == "情景喜剧与美国文化")
        .collect();
    assert!(!rows.is_empty());
    for c in rows {
        assert_eq!(10, c.start_node, "startNode (1920 → unit10)");
        assert_eq!(11, c.end_node, "endNode (2100 → unit11)");
    }
}

#[test]
fn layout_present_morning_and_afternoon_slots_unchanged() {
    let courses = eams5::generate(&xc());
    let os: Vec<_> = courses
        .iter()
        .filter(|c| c.name == "操作系统" && c.day == 1)
        .collect();
    assert!(!os.is_empty());
    assert_eq!((3, 4), (os[0].start_node, os[0].end_node));
    let dm: Vec<_> = courses
        .iter()
        .filter(|c| c.name == "数字媒体技术")
        .collect();
    assert!(!dm.is_empty());
    assert_eq!((5, 6), (dm[0].start_node, dm[0].end_node));
}

#[test]
fn layout_present_unit_pair_distribution_matches_capture_ground_truth() {
    let mut dist: BTreeMap<(i32, i32), usize> = BTreeMap::new();
    for c in eams5::generate(&xc()) {
        *dist.entry((c.start_node, c.end_node)).or_default() += 1;
    }
    assert_eq!(Some(&22), dist.get(&(1, 2)));
    assert_eq!(Some(&47), dist.get(&(3, 4)));
    assert_eq!(Some(&35), dist.get(&(5, 6)));
    assert_eq!(Some(&10), dist.get(&(7, 8)));
    assert_eq!(Some(&8), dist.get(&(10, 11)));
}

#[test]
fn no_layout_legacy_five_slot_heuristic_still_resolves_985_standard_times() {
    let legacy = r#"{"result":{"lessonList":[
        {"id":1001,"courseName":"高等数学"},
        {"id":1002,"courseName":"大学物理"}
      ],
      "scheduleList":[
        {"lessonId":1001,"room":{"nameZh":"A楼101"},"weekday":1,"personName":"张三","weekIndex":1,"startTime":800,"endTime":950,"periods":2},
        {"lessonId":1002,"room":{"nameZh":"B楼205"},"weekday":3,"personName":"李四","weekIndex":1,"startTime":1010,"endTime":1200,"periods":2}
      ]}}"#;
    let courses = eams5::generate(legacy);
    assert_eq!(2, courses.len());
    assert_eq!((1, 2), (courses[0].start_node, courses[0].end_node));
    assert_eq!((3, 4), (courses[1].start_node, courses[1].end_node));
}

#[test]
fn no_layout_unmappable_time_keeps_periods_fallback_semantics() {
    let legacy = r#"{"result":{"lessonList":[{"id":7,"courseName":"习概"}],
      "scheduleList":[
        {"lessonId":7,"room":{"nameZh":"x"},"weekday":2,"personName":"周","weekIndex":5,"startTime":1550,"endTime":1730,"periods":2}
      ]}}"#;
    let courses = eams5::generate(legacy);
    assert_eq!(1, courses.len());
    assert_eq!(1, courses[0].start_node);
    assert_eq!(2, courses[0].end_node);
}

#[test]
fn layout_covers_all_referenced_start_times_exactly() {
    // 布局 startTime 集必须覆盖 datum 全部 schedule startTime(JS periods 预填
    // 与 parser 查表共同依赖)。基线用正则抽取, 桌面直接结构化读取等价。
    let raw: serde_json::Value = serde_json::from_str(&xc()).expect("json");
    let unit_starts: std::collections::BTreeSet<i64> = raw["courseUnitList"]
        .as_array()
        .expect("units")
        .iter()
        .filter_map(|u| u["startTime"].as_i64())
        .collect();
    let sched_starts: std::collections::BTreeSet<i64> = raw["result"]["scheduleList"]
        .as_array()
        .expect("schedules")
        .iter()
        .filter_map(|s| s["startTime"].as_i64())
        .collect();
    let missing: Vec<_> = sched_starts.difference(&unit_starts).collect();
    assert!(missing.is_empty(), "布局未覆盖 startTime: {missing:?}");
}

// ══ registry 接缝: 布局夹具经 eams5 键全量一致 ══

#[test]
fn registry_eams5_layout_fixture_matches_direct_generate() {
    let source = xc();
    assert_eq!(
        eams5::generate(&source),
        parser_for("eams5", &source).expect("parserFor").courses
    );
    let out = run_factory("eams5", &source);
    assert_eq!(122, out.courses.len());
}
