//! 逐条移植安卓 `SleepyNativeParserTest`(b356e2349:SleepyNativeParserTest.kt:10-359), 36 用例一一对应。
//! 另加 P 区块(issue#40)/来源元数据保真/fixedDate 严格解析等 7 条补锁(标注 added, 安卓本类未覆盖但源码契约)。

use sleepy_core::format::native::AUTO_COLOR;
use sleepy_core::format::native_parser::{parse, ParseResult};
use sleepy_core::time_table::parse_nodes;

fn p(text: &str) -> ParseResult {
    parse(text, 7, AUTO_COLOR).unwrap()
}

// ---- 示例① 最小单课 (§9-①) ----

#[test]
fn minimal_single_course_defaults() {
    let r = p("#sleepy-v1\nC高数|2|1-2");
    assert_eq!(1, r.courses.len());
    let c = &r.courses[0];
    assert_eq!("高数", c.course_name);
    assert_eq!(2, c.day);
    assert_eq!(1, c.start_node);
    assert_eq!(2, c.step);
    assert_eq!(1, c.start_week);
    assert_eq!(16, c.end_week);
    assert_eq!(3, c.week_type);
    assert_eq!("", c.teacher);
    assert_eq!("", c.room);
    assert_eq!(AUTO_COLOR, c.color);
    assert!(!c.own_time);
    assert!(r.dropped_lines.is_empty());
    assert!(r.warnings.is_empty());
    assert!(r.group_ids_authoritative);
}

// ---- 示例② 全字段单课 (§9-②) ----

#[test]
fn full_field_course() {
    let r = p("#sleepy-v1\nT测试表|2026-03-02|20|12|n=1\nC高等数学A|1|1-2|1-16|张三|A101|1|带习题册|19:00-21:30|7");
    assert_eq!(1, r.courses.len());
    let c = &r.courses[0];
    assert_eq!("张三", c.teacher);
    assert_eq!("A101", c.room);
    assert_eq!("#FFEADDFF", c.color);
    assert_eq!("带习题册", c.note);
    assert!(c.own_time);
    assert_eq!("19:00", c.start_time);
    assert_eq!("21:30", c.end_time);
    assert_eq!("测试表", r.table_name);
    assert_eq!("2026-03-02", r.start_date);
    assert_eq!(20, r.max_week);
    assert_eq!(12, r.nodes_per_day);
}

// ---- 示例③ 完整表 (§9-③) ----

#[test]
fn full_table_all_week_types() {
    let doc = "#sleepy-v1
T软件工程2026春|2026-03-02|20|12|n=10
N1|08:30|09:15
N9|19:00|19:45
C高等数学A|1|1-2|1-16|张三|A101|1|带好习题册||1
C高等数学A|3|3-4|1-16|张三|B202||||1
C大学英语|2|3-4|1-15单|李四|C301||||2
C数据结构|2|3-4|2-16双|王五|C302|#388E3C|||3
C体育|4|5-6|3-4定|赵六|田径场||||
C物理实验|5|8-9|8定|钱七|实验楼501||穿实验服||
CJava实战|4|9-11|1-16|孙八|机房|||19:00-21:30|4
C电磁场|2|6-7|1-8|周九|F405||||9
C电磁场|2|6-7|11-16|周九|F405||||9
C影视鉴赏|7|6|10-16双||D001||A\\|B候选||";
    let r = p(doc);
    assert_eq!(10, r.courses.len());
    assert!(r.dropped_lines.is_empty(), "dropped={:?}", r.dropped_lines);
    assert!(r.warnings.is_empty(), "warnings={:?}", r.warnings);
    let mut types: Vec<i32> = r.courses.iter().map(|c| c.week_type).collect();
    types.sort_unstable();
    types.dedup();
    assert_eq!(vec![0, 1, 2, 3], types);
    let eng: Vec<_> = r.courses.iter().filter(|c| c.week_type == 1).collect();
    assert_eq!(1, eng.len());
    assert_eq!("大学英语", eng[0].course_name);
    assert_eq!((1, 15), (eng[0].start_week, eng[0].end_week));
    let pe = r.courses.iter().find(|c| c.course_name == "体育").unwrap();
    assert_eq!((3, 4, 3), (pe.start_week, pe.end_week, pe.week_type));
    let lab = r
        .courses
        .iter()
        .find(|c| c.course_name == "物理实验")
        .unwrap();
    assert_eq!((8, 8, 3), (lab.start_week, lab.end_week, lab.week_type));
    let em: Vec<_> = r
        .courses
        .iter()
        .filter(|c| c.course_name == "电磁场")
        .collect();
    assert_eq!(2, em.len());
    assert_eq!(em[0].group_id, em[1].group_id);
    assert_eq!((1, 8), (em[0].start_week, em[0].end_week));
    assert_eq!((11, 16), (em[1].start_week, em[1].end_week));
    assert_eq!(2, parse_nodes(&r.time_json).len());
    let movie = r
        .courses
        .iter()
        .find(|c| c.course_name == "影视鉴赏")
        .unwrap();
    assert_eq!("A|B候选", movie.note);
    let java = r
        .courses
        .iter()
        .find(|c| c.course_name == "Java实战")
        .unwrap();
    assert!(java.own_time);
    assert_eq!(
        ("19:00", "21:30"),
        (java.start_time.as_str(), java.end_time.as_str())
    );
    let math: Vec<_> = r
        .courses
        .iter()
        .filter(|c| c.course_name == "高等数学A")
        .collect();
    assert_eq!(2, math.len());
    assert_eq!(math[0].group_id, math[1].group_id);
}

// ---- 三态处置 (§7.2) ----

#[test]
fn empty_means_default_with_reminder() {
    let r = p("#sleepy-v1\nC课|||||||||");
    assert_eq!(1, r.courses.len());
    assert_eq!(1, r.courses[0].day);
    assert_eq!(
        vec!["课程「课」没有写星期和节次，已放到周一第 1 节，请核对".to_string()],
        r.warnings
    );
}

#[test]
fn out_of_range_clamped_and_reported() {
    let r = p("#sleepy-v1\nC甲|0|1-2|1-16\nC乙|8|1-2|1-16\nC丙|9|1-2|1-16");
    assert_eq!(3, r.courses.len());
    assert_eq!(1, r.courses[0].day);
    assert_eq!(7, r.courses[1].day);
    assert_eq!(7, r.courses[2].day);
    assert!(!r.dropped_lines.is_empty());
}

#[test]
fn illegal_shape_line_dropped() {
    let r = p("#sleepy-v1\nC好课|1|1-2|1-16\nC坏课|张三|1-2|1-16\nC好课2|1|1-2|1-16");
    assert_eq!(2, r.courses.len());
    assert_eq!(1, r.dropped_lines.len());
    assert!(r.dropped_lines[0].contains("坏课"));
}

#[test]
fn no_name_line_dropped() {
    let result = parse("#sleepy-v1\nC|1|1-2|1-16", 7, AUTO_COLOR);
    let err = result.unwrap_err().to_string();
    assert!(err.contains("没进去") || err.contains("未能"), "err={err}");
}

#[test]
fn reversed_node_and_week_swapped_and_reported() {
    let r = p("#sleepy-v1\nC甲|1|4-3|16-1");
    assert_eq!(1, r.courses.len());
    assert_eq!(3, r.courses[0].start_node);
    assert_eq!(2, r.courses[0].step);
    assert_eq!(1, r.courses[0].start_week);
    assert_eq!(16, r.courses[0].end_week);
    assert!(!r.dropped_lines.is_empty());
}

#[test]
fn illegal_time_span_time_dropped_course_kept() {
    let r = p("#sleepy-v1\nC晚课|1|9-10|1-16||||||25:00-26:00\nC晚课|2|9-10|1-16||||||19:00-18:00");
    assert_eq!(2, r.courses.len());
    assert!(
        r.courses.iter().all(|c| !c.own_time),
        "ownTime={:?} dropped={:?}",
        r.courses.iter().map(|c| c.own_time).collect::<Vec<_>>(),
        r.dropped_lines
    );
}

#[test]
fn week_beyond_max_week_kept_not_clamped() {
    let r = p("#sleepy-v1\nT|2026-03-02|20|12\nC长周课|1|1-2|1-23");
    assert_eq!(23, r.courses[0].end_week);
    assert!(r.warnings.is_empty());
}

#[test]
fn unknown_week_suffix_line_dropped_all_failure() {
    let result = parse("#sleepy-v1\nC甲|1|1-2|1-16x", 7, AUTO_COLOR);
    assert!(result.is_err());
}

// ---- 上报双通道 (§7.3) ----

#[test]
fn t_row_clamp_goes_to_warnings() {
    let r = p("#sleepy-v1\nT|2026-13-99|99|999");
    assert!(r.warnings.len() >= 3, "warnings={:?}", r.warnings);
    assert!(r
        .warnings
        .iter()
        .any(|w| w.contains("maxWeek") || w.contains("周数")));
}

#[test]
fn node_reach_raises_nodes_per_day_with_warning() {
    let r = p("#sleepy-v1\nT|2026-03-02|20|12\nC高节次课|1|13-15|1-16");
    assert_eq!(15, r.nodes_per_day);
    assert!(r
        .warnings
        .iter()
        .any(|w| w.contains("13") || w.contains("节")));
}

// ---- groupId 分区 (§3.4) ----

#[test]
fn same_name_empty_token_share_group() {
    let r = p("#sleepy-v1\nC甲课|1|1-2|1-16\nC甲课|2|3-4|1-16\nC乙课|3|1-2|1-16");
    assert_eq!(r.courses[0].group_id, r.courses[1].group_id);
    assert_ne!(r.courses[0].group_id, r.courses[2].group_id);
}

#[test]
fn distinct_tokens_same_name_not_merged() {
    let r = p("#sleepy-v1\nC同名课|1|1-2|1-16||||||1\nC同名课|2|3-4|1-16||||||2");
    assert_ne!(r.courses[0].group_id, r.courses[1].group_id);
}

#[test]
fn group_id_deterministic() {
    let doc = "#sleepy-v1\nC甲|1|1-2|1-16||||||5";
    let a = p(doc).courses[0].group_id.clone();
    let b = p(doc).courses[0].group_id.clone();
    assert_eq!(a, b);
    assert_eq!(36, a.len());
}

// ---- 作息 (§5) ----

#[test]
fn nd_preset_expands() {
    let r = p("#sleepy-v1\nNd\nC高数|1|1-2|1-16");
    assert_eq!(12, parse_nodes(&r.time_json).len());
    assert_eq!(12, r.nodes_per_day);
}

#[test]
fn nd_plus_override_merges() {
    let r = p("#sleepy-v1\nNd\nN3|10:20|11:05\nC高数|1|1-2|1-16");
    let nodes = parse_nodes(&r.time_json);
    assert_eq!(12, nodes.len());
    let n3 = nodes.iter().find(|n| n.node == 3).unwrap();
    assert_eq!(
        chrono::NaiveTime::from_hms_opt(10, 20, 0).unwrap(),
        n3.start
    );
}

#[test]
fn illegal_node_line_dropped() {
    let r = p("#sleepy-v1\nNabc|08:00|08:45\nN2|xx|yy\nN3|09:00|08:00\nC高数|1|1-2|1-16");
    assert_eq!(1, r.courses.len());
    assert_eq!(3, r.dropped_lines.len());
}

#[test]
fn duplicate_node_number_first_wins() {
    let r = p("#sleepy-v1\nN1|08:00|08:45\nN1|09:00|09:45\nC高数|1|1-2|1-16");
    let nodes = parse_nodes(&r.time_json);
    assert_eq!(1, nodes.len());
    assert_eq!(
        chrono::NaiveTime::from_hms_opt(8, 0, 0).unwrap(),
        nodes[0].start
    );
    assert!(!r.dropped_lines.is_empty());
}

// ---- 识别集成/杂项 (§6.3, §7) ----

#[test]
fn v2_document_rejected_explicitly() {
    let err = parse("#sleepy-v2\nC高数|1|1-2", 7, AUTO_COLOR)
        .unwrap_err()
        .to_string();
    assert!(err.contains("升级"), "err={err}");
}

#[test]
fn second_magic_in_dropped_with_warning() {
    let r = p("#sleepy-v1\nC甲|1|1-2|1-16\n#sleepy-v1\nT第二张表\nC乙|2|1-2|1-16");
    assert_eq!(2, r.courses.len());
    assert!(
        r.warnings
            .iter()
            .any(|w| w.contains("第 2 张") || w.contains("2 张") || w.contains("表头")),
        "courses={} dropped={:?} warnings={:?}",
        r.courses.len(),
        r.dropped_lines,
        r.warnings
    );
}

#[test]
fn duplicate_lines_deduped_second_dropped() {
    let r = p("#sleepy-v1\nC高数|1|1-2|1-16\nC高数|1|1-2|1-16");
    assert_eq!(1, r.courses.len());
    assert_eq!(1, r.dropped_lines.len());
}

#[test]
fn full_width_pipe_secondary_separator_only_when_one_short() {
    let r = p("#sleepy-v1\nC物理课|周一|1-2|1-16");
    assert_eq!(1, r.courses.len());
    assert_eq!("物理课", r.courses[0].course_name);
    assert_eq!(1, r.courses[0].day);
    let r2 = p("#sleepy-v1\nCA｜B课|1|1-2|1-16");
    assert_eq!("A｜B课", r2.courses[0].course_name);
}

#[test]
fn crc_mismatch_warns_but_imports() {
    let r = p("#sleepy-v1\nC高数|1|1-2|1-16\nz|chk=crc32:deadbeef");
    assert_eq!(1, r.courses.len());
    assert!(r
        .warnings
        .iter()
        .any(|w| w.contains("校验") || w.contains("完整性")));
}

#[test]
fn n_mismatch_warns() {
    let r = p("#sleepy-v1\nT表|2026-03-02|20|12|n=5\nC高数|1|1-2|1-16");
    assert!(r
        .warnings
        .iter()
        .any(|w| w.contains("n=") || w.contains("计数")));
}

#[test]
fn empty_table_magic_only_is_success_zero_courses() {
    let r = p("#sleepy-v1\nT空表备份|2026-03-02|20|12");
    assert_eq!(0, r.courses.len());
    assert_eq!("空表备份", r.table_name);
    assert!(
        r.dropped_lines.is_empty(),
        "dropped={:?} warnings={:?}",
        r.dropped_lines,
        r.warnings
    );
}

#[test]
fn all_course_lines_dropped_is_failure() {
    let err = parse("#sleepy-v1\nC|1|1-2\nC坏|xyz", 7, AUTO_COLOR)
        .unwrap_err()
        .to_string();
    assert!(err.contains("没进去") || err.contains("未能"), "err={err}");
}

#[test]
fn gbk_garbage_fails_loud_with_encoding_cause() {
    // "#sleepy-v1\nC高数|1|1-2|1-16" 的 GBK 字节按 UTF-8 读 → U+FFFD(Python oracle 生成)
    let gbk_bytes: &[u8] = b"#sleepy-v1\nC\xb8\xdf\xca\xfd|1|1-2|1-16";
    let garbled = String::from_utf8_lossy(gbk_bytes);
    if let Ok(pr) = parse(&garbled, 7, AUTO_COLOR) {
        assert!(
            pr.courses.is_empty() || !pr.dropped_lines.is_empty(),
            "courses={:?} dropped={:?}",
            pr.courses,
            pr.dropped_lines
        )
    }
}

#[test]
fn comment_and_blank_lines_ignored() {
    let r = p("#sleepy-v1\n# 这是注释\n\nC高数|1|1-2|1-16\n");
    assert_eq!(1, r.courses.len());
    assert!(r.dropped_lines.is_empty());
}

#[test]
fn unknown_line_in_dropped() {
    let r = p("#sleepy-v1\nC高数|1|1-2|1-16\nX未知行类型|数据");
    assert_eq!(1, r.courses.len());
    assert_eq!(1, r.dropped_lines.len());
}

#[test]
fn trailing_extra_columns_ignored_v2_contract() {
    let r = p("#sleepy-v1\nC高数|1|1-2|1-16|||||||v2未来列|再来一列");
    assert_eq!(1, r.courses.len());
    assert_eq!("高数", r.courses[0].course_name);
}

#[test]
fn case_insensitive_prefixes() {
    let r = p("#sleepy-v1\nt表名|2026-03-02|20|12\nc高数|1|1-2|1-16");
    assert_eq!("表名", r.table_name);
    assert_eq!(1, r.courses.len());
}

#[test]
fn t_row_after_courses_still_applies() {
    let r = p("#sleepy-v1\nC高数|1|1-2|1-16\nT后置表|2026-03-02|18|14");
    assert_eq!("后置表", r.table_name);
    assert_eq!(18, r.max_week);
    assert_eq!(14, r.nodes_per_day);
}

#[test]
fn start_date_non_monday_normalized_silently() {
    let r = p("#sleepy-v1\nT表|2026-03-04|20|12");
    assert_eq!("2026-03-02", r.start_date);
    assert!(r.warnings.is_empty());
}

#[test]
fn marker_wrapped_native_doc_detected() {
    let text = "转换结果：\n<<<SLEEPY-BEGIN>>>\n#sleepy-v1\nC高数|1|1-2|1-16\n<<<SLEEPY-END>>>";
    let r = p(text);
    assert_eq!(1, r.courses.len());
}

// ---- added: P 区块 (issue#40, 基线 Parser.kt:149-205/346-397), 安卓本测试类未覆盖 ----

#[test]
fn added_p_block_header_and_nodes_parsed() {
    let doc = "#sleepy-v1\nT表|2026-03-02|20|12\nP作息表|9|2\nPn1|08:00|08:45\nPn2|08:55|09:40\nC高数|1|1-2|1-16";
    let r = p(doc);
    let pt = r.period_table.expect("P 区块应产出 periodTable");
    assert_eq!(9, pt.source_id);
    assert_eq!("作息表", pt.name);
    assert_eq!(2, pt.nodes_per_day);
    assert_eq!(2, parse_nodes(&pt.time_json).len());
    assert!(r.dropped_lines.is_empty(), "dropped={:?}", r.dropped_lines);
}

#[test]
fn added_pd_expands_preset_only_with_header() {
    let doc = "#sleepy-v1\nP作息表|3|12\nPd\nC高数|1|1-2|1-16";
    let r = p(doc);
    let pt = r.period_table.unwrap();
    assert_eq!(12, parse_nodes(&pt.time_json).len());
    // Pd 不影响课表内作息兼容列
    assert_eq!("", r.time_json);
}

#[test]
fn added_second_p_header_dropped_bad_p_header_warns() {
    let doc = "#sleepy-v1\nP第一张|1|12\nPn1|08:00|08:45\nP第二张|2|12\nC高数|1|1-2|1-16";
    let r = p(doc);
    assert_eq!(1, r.period_table.unwrap().source_id);
    assert!(r.dropped_lines.iter().any(|l| l.contains("P第二张")));
    let doc2 = "#sleepy-v1\nP|0|12\nC高数|1|1-2|1-16";
    let r2 = p(doc2);
    assert!(r2.period_table.is_none());
    assert!(r2
        .warnings
        .iter()
        .any(|w| w.contains("时间节次表区块无法解析")));
}

#[test]
fn added_period_only_doc_zero_courses_success() {
    // v1.0.56 T11: 0 C 行 + P 区块 → courses 空 + periodTable 非空(纯作息路径)
    let doc = "#sleepy-v1\nP作息表|5|12\nPd";
    let r = p(doc);
    assert!(r.courses.is_empty());
    assert!(r.period_table.is_some());
    assert!(r.dropped_lines.is_empty());
}

// ---- added: 来源元数据保真(基线 Parser.kt:59-78, source/jw 不做宽容归一) ----

#[test]
fn added_source_metadata_keeps_original_characters() {
    // 全角字母 ｘ 在课程字段会被归一为 x, 但 source/jw 元数据按原文保留
    let doc = "#sleepy-v1\nT表|2026-03-02|20|12|source={\"u\":\"ｘ\"}|jw={\"s\":\"ｙ\"}\nC高数|1|1-2|1-16";
    let r = p(doc);
    assert_eq!(r#"{"u":"ｘ"}"#, r.import_source_json);
    assert_eq!(r#"{"s":"ｙ"}"#, r.jw_school_source_json);
}

// ---- added: fixedDate 第 12 列严格 ISO 解析(基线 Parser.kt:501-503) ----

#[test]
fn added_fixed_date_strict_iso() {
    let doc = "#sleepy-v1\nC单次课|1|1-2|8定|||||||别名|2026-03-05";
    let r = p(doc);
    assert_eq!(Some("2026-03-05".to_string()), r.courses[0].fixed_date);
    assert_eq!("别名", r.courses[0].alias);
    // LocalDate.parse 严格两位月日: "2026-3-5" 非法 → None(课程仍入库)
    let doc2 = "#sleepy-v1\nC单次课|1|1-2|8定|||||||别名|2026-3-5";
    let r2 = p(doc2);
    assert_eq!(None, r2.courses[0].fixed_date);
}

// ---- added: groupId 确定性 UUID 与 Java nameUUIDFromBytes 逐值对齐(Python oracle) ----

#[test]
fn added_group_id_matches_java_name_uuid_oracle() {
    // oracle: Python md5 + version3/variant 位, 与 java.util.UUID.nameUUIDFromBytes 同构
    let r = p("#sleepy-v1\nT测试表|2026-03-02|20|12\nC甲|1|1-2|1-16||||||1");
    assert_eq!(
        "99c99f6e-de75-39af-bc91-fde2cdb9a57b",
        r.courses[0].group_id
    );
    let r2 = p("#sleepy-v1\nC甲课|1|1-2|1-16");
    assert_eq!(
        "6d3c276b-ebc6-35ec-865e-8e02616e7c97",
        r2.courses[0].group_id
    );
}

// ---- added: shorten 截断 = Kotlin take(40) 的 UTF-16 code unit 口径(基线 Parser.kt:541) ----

#[test]
fn added_dropped_line_shorten_utf16_units() {
    // "C" + 38 ASCII + 增补字符 😀(2 units) + 竖线尾 = 42 units: Kotlin take(40) 把代理对劈开,
    // 保留 39 units + 半个字符; Rust String 无法承载孤立代理, 以 U+FFFD 替换(展示层唯一分歧)。
    // chars().take(40) 的错误实现会完整保留 😀(41 units), 此锁必须先红。
    // day 列 "x" 形状非法 → 整行丢弃并 shorten(课名本身合法, 不走去重/乱码路径)。
    let bad = format!("C{}😀|x", "b".repeat(38));
    // 附一条合法课, 避免全 C 丢弃触发 §7.8 失败路径
    let doc = format!("#sleepy-v1\n{bad}\nC正常课|1|1-2|1-16");
    let r = p(&doc);
    assert_eq!(1, r.dropped_lines.len());
    let line = &r.dropped_lines[0];
    assert_eq!(
        40,
        line.encode_utf16().count(),
        "截断按 UTF-16 unit: {line:?}"
    );
    assert!(
        line.ends_with('\u{FFFD}'),
        "半个代理对以 U+FFFD 替换: {line:?}"
    );
    assert!(!line.contains('😀'));
}

// ---- added(修复轮1 FINDING 2): 归一改变剥除范围 → 原文行数分叉 → Internal 方向锁 ----

#[test]
fn added_normalize_marker_divergence_locks_internal_direction() {
    // 前置全角ｂｅｇｉｎ marker: 原文侧不命中(括号内字母全角), ASCII BEGIN/END 剥出 4 行;
    // 归一侧全角ｂｅｇｉｎ变 ASCII 后 BEGIN 匹配点前移 → 剥除范围扩大成 6 行。
    // z_idx=5 在归一行上定位后切原文(4 行)越界 → Internal。
    // 基线同构: subList 抛 IndexOutOfBounds 被 runCatching 吞成 failure(方向一致)。
    let doc = "<<<SLEEPY-ｂｅｇｉｎ>>>\n闲聊一\n闲聊二\n<<<SLEEPY-BEGIN>>>\n#sleepy-v1\nT表|2026-03-02|20|12\nC高数|1|1-2|1-16\nz|chk=crc32:00000000\n<<<SLEEPY-END>>>";
    let err = parse(doc, 7, AUTO_COLOR).unwrap_err();
    assert!(
        matches!(
            err,
            sleepy_core::format::native_parser::ParseError::Internal(_)
        ),
        "分叉输入必须走 Internal 失败方向, 实际: {err:?}"
    );
    assert!(err.to_string().contains("chk 定位越界"), "错误话术: {err}");
}

#[test]
fn added_ascii_marker_both_sides_stripped_no_divergence() {
    // 对照组: ASCII END 两侧同样剥除, 行数不分叉; crc 不符只 warning 不失败。
    let doc = "#sleepy-v1\nT表|2026-03-02|20|12\nC高数|1|1-2|1-16\nz|chk=crc32:00000000\n<<<SLEEPY-end>>>";
    let r = p(doc);
    assert_eq!(1, r.courses.len());
    assert!(r.warnings.iter().any(|w| w.contains("完整性校验不符")));
}

// ---- added(修复轮1 FINDING 3): split_respecting_escape 同路径无损重组锁 ----

#[test]
fn added_course_line_backslash_supplementary_name_survives() {
    // 手输畸形「课名内 \+😀」: 切列保留转义对, unescape 消费 \+高位代理后两半相邻重组,
    // 课名无损为 😀(与 Kotlin 一致), 不触发 U+FFFD 乱码丢弃。
    let doc = "#sleepy-v1\nC\\😀|1|1-2|1-16";
    let r = p(doc);
    assert_eq!(1, r.courses.len());
    assert_eq!("😀", r.courses[0].course_name);
    assert!(r.dropped_lines.is_empty());
}

// ---- 原生文本解析容忍 (安卓 v1.1.3 对齐) ----

#[test]
fn tolerant_missing_day_and_span_reminders() {
    let r =
        p("#sleepy-v1\nC缺星期||3-4|1-16\nC缺节次|2||1-16\nC都缺\\|了|||1-16\nC完整|3|1-2|1-16");
    assert_eq!(4, r.courses.len());
    let slots: Vec<(i32, i32, i32)> = r
        .courses
        .iter()
        .map(|c| (c.day, c.start_node, c.step))
        .collect();
    assert_eq!(vec![(1, 3, 2), (2, 1, 1), (1, 1, 1), (3, 1, 2)], slots);
    assert_eq!(
        vec![
            "课程「缺星期」没有写星期，已放到周一，请核对".to_string(),
            "课程「缺节次」没有写节次，已放到第 1 节，请核对".to_string(),
            "课程「都缺|了」没有写星期和节次，已放到周一第 1 节，请核对".to_string(),
        ],
        r.warnings
    );
    assert!(r.dropped_lines.is_empty());
}

#[test]
fn tolerant_bad_week_row_dropped_without_reminder() {
    let r = p("#sleepy-v1\nC好课|1|1-2|1-16\nC坏周||1-2|1-16x");
    assert_eq!(1, r.courses.len());
    assert!(r.warnings.is_empty());
    assert_eq!(1, r.dropped_lines.len());
}

#[test]
fn tolerant_fixed_date_invalid_kept_and_reported() {
    for value in ["2026-02-30", "2026/03/04", "abc"] {
        let line = format!("C高数|3|1-2|1-16||||||||{value}");
        let r = p(&format!("#sleepy-v1\n{line}"));
        assert_eq!(1, r.courses.len(), "value={value}");
        let c = &r.courses[0];
        assert_eq!((3, 1, 2), (c.day, c.start_node, c.step), "value={value}");
        assert_eq!(
            (1, 16, 0),
            (c.start_week, c.end_week, c.week_type),
            "value={value}"
        );
        assert_eq!(None, c.fixed_date, "value={value}");
        assert_eq!(vec![line.clone()], r.dropped_lines, "value={value}");
    }
    let valid = p("#sleepy-v1\nC高数|3|1-2|1-16||||||||2026-03-04");
    assert_eq!(Some("2026-03-04".to_string()), valid.courses[0].fixed_date);
    assert!(valid.dropped_lines.is_empty());
    let blank = p("#sleepy-v1\nC高数|3|1-2|1-16||||||||  |x");
    assert_eq!(None, blank.courses[0].fixed_date);
    assert!(blank.dropped_lines.is_empty());
}

#[test]
fn tolerant_node_span_en_dash_and_bad_spans_dropped() {
    let r = p("#sleepy-v1\nC好课|1|5–6|1-16\nC逗号节|2|5,6|1-16\nC三x节|3|3x|1-16");
    assert_eq!(1, r.courses.len());
    assert_eq!((5, 2), (r.courses[0].start_node, r.courses[0].step));
    assert_eq!(2, r.dropped_lines.len());
}

#[test]
fn tolerant_code_fence_wrappers_accepted() {
    let docs = [
        "```\n#sleepy-v1\nC高数|1|1-2|1-16\n```",
        "```text\n#sleepy-v1\nC高数|1|1-2|1-16\n````",
        "``` text\n#sleepy-v1\nC高数|1|1-2|1-16\n```",
    ];
    for doc in docs {
        let r = p(doc);
        assert_eq!(1, r.courses.len(), "doc={doc:?}");
        assert!(
            r.dropped_lines.is_empty(),
            "doc={doc:?} dropped={:?}",
            r.dropped_lines
        );
        assert!(
            r.warnings.is_empty(),
            "doc={doc:?} warnings={:?}",
            r.warnings
        );
    }
}

#[test]
fn tolerant_stray_backtick_lines_still_dropped() {
    for stray in ["``", "```a b", "```C高数|1|1-2|1-16", "```text```"] {
        let r = p(&format!("#sleepy-v1\nC高数|1|1-2|1-16\n{stray}"));
        assert_eq!(1, r.courses.len(), "stray={stray}");
        assert_eq!(vec![stray.to_string()], r.dropped_lines);
    }
}
