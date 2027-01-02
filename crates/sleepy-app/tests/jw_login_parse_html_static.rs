//! host-followup 义务 3: JwImportViewModel.parseHtmlStatic (:241-307) 宿主腿。
//! 基线 b356e2349: SCAU override 谓词 → ECUPL script 改判 → registry parserFor
//! → attempts 组装 → JwParseException 包装 (message take(60))。
//! 消费 sleepy-jw 既有 pub 面 (scau::parse_element_ui_strategy / ecupl 常量 /
//! registry::parser_for / qz::generate NoTable), 生产函数零改动。
//! JwDeclaredHtmlCaptureTest / JwGdutFrameCaptureTest 中 parseHtmlStatic 相关
//! 断言逐字搬入 (帧选择腿归 jw_login_frame_legs.rs)。

use sleepy_app::jw_login::parsers_wiring::parse_html_static;
use sleepy_jw::course::Course;

fn fixture(rel: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{rel}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

/// 基线 longtail_scau pinned Element UI 形态 (JwScauParserTest 同源)。
fn scau_pinned_html() -> String {
    let course = "<div style='position: relative'><div></div><div></div><div style='display:none'>课程</div><div>* 编译原理(理论)</div><div>方凤美</div><div>班级</div><div>(2-3,5-14周)</div><div>3212</div></div>";
    format!(
        "<div class='el-table__body-wrapper'><table class='el-table__body'><tbody><tr><td>1-2节</td><td>{course}</td>{}</tr></tbody></table></div>",
        "<td></td>".repeat(6)
    )
}

// ---------- SCAU override (:247-253) ----------

#[test]
fn android_parse_static_scau_override_redirects_qz_zf_zf1() {
    let html = scau_pinned_html();
    let expected = sleepy_jw::parsers::scau::parse_element_ui_strategy(&html);
    assert_eq!(2, expected.len(), "override 谓词非空");
    for ty in ["qz", "zf", "zf_1"] {
        let (courses, attempts) =
            parse_html_static(&html, ty).unwrap_or_else(|e| panic!("{ty}: {}", e.message));
        assert_eq!(expected, courses, "{ty} override 课程");
        assert_eq!(1, attempts.len());
        assert_eq!(
            Some("scau".to_string()),
            attempts[0].ty,
            "{ty} override attempts.type"
        );
        assert_eq!("JwScauParser", attempts[0].parser_name);
        assert_eq!(2, attempts[0].course_count);
        assert_eq!(None, attempts[0].exception);
    }
}

#[test]
fn android_parse_static_scau_override_requires_both_anchors_and_strategy() {
    let html = scau_pinned_html();
    // 缺 el-table__body-wrapper 锚 → 不改判, 声明 qz 走原路 (无 kbtable → NoTable)。
    let no_wrapper = html.replace("el-table__body-wrapper", "plain-wrapper");
    let err = parse_html_static(&no_wrapper, "qz").unwrap_err();
    assert_eq!(
        "页面缺少 #kbtable，可能未到达课表页/选错教务类型",
        err.message
    );
    // 双锚在但 strategy 空 → 不改判; 老正方无 Table1 返回空课程 (不抛, 基线
    // JwOldZfParser 语义, 只有 qz 系缺 #kbtable 才抛 NO_TABLE_CONTAINER_MARKER)。
    let empty_strategy = "<div class='el-table__body-wrapper'><table class='el-table__body'><tbody><tr><td>1-2节</td><td>无结构</td></tr></tbody></table></div>";
    assert!(sleepy_jw::parsers::scau::parse_element_ui_strategy(empty_strategy).is_empty());
    let (courses, attempts) = parse_html_static(empty_strategy, "zf").unwrap();
    assert!(courses.is_empty());
    assert_eq!(Some("zf".to_string()), attempts[0].ty, "保持声明型");
}

#[test]
fn android_parse_static_scau_override_not_applied_to_other_types() {
    let html = scau_pinned_html();
    // zf_new 不在 {qz, zf, zf_1} → 不改判, attempts.type 保持声明值。
    let (_, attempts) = parse_html_static(&html, "zf_new").unwrap();
    assert_eq!(Some("zf_new".to_string()), attempts[0].ty);
}

// ---------- ECUPL script 改判 (:254-259) ----------

#[test]
fn android_parse_static_ecupl_override_classic_eams_to_script() {
    let html = fixture("jw/ecupl_script_sample.html");
    let expected = sleepy_jw::ecupl::script_generate(&html);
    assert_eq!(4, expected.len());
    let (courses, attempts) = parse_html_static(&html, "classic_eams").unwrap();
    assert_eq!(expected, courses);
    assert_eq!(Some("ecupl_script".to_string()), attempts[0].ty);
    assert_eq!("JwEcuplScriptParser", attempts[0].parser_name);
    assert_eq!(4, attempts[0].course_count);
}

#[test]
fn android_parse_static_ecupl_override_requires_all_three_predicates() {
    let html = fixture("jw/ecupl_script_sample.html");
    // 去掉 addActivityByTime( → 三谓词不全, 不改判。
    let no_add = html.replace("addActivityByTime(", "addActivityByTimeX(");
    let (_, attempts) = parse_html_static(&no_add, "classic_eams").unwrap();
    assert_eq!(Some("classic_eams".to_string()), attempts[0].ty);
    // 声明非 classic_eams → 不改判 (即使三谓词全中)。
    let (_, attempts) = parse_html_static(&html, "zf").unwrap();
    assert_eq!(Some("zf".to_string()), attempts[0].ty);
    // 直接声明 ecupl_script → 同课程, 不经改判。
    let (courses, _) = parse_html_static(&html, "ecupl_script").unwrap();
    assert_eq!(sleepy_jw::ecupl::script_generate(&html), courses);
}

// ---------- parserFor 未注册 → JwParseException 包装 (:260-277) ----------

#[test]
fn android_parse_static_unknown_type_wraps_none_attempt() {
    let err = parse_html_static("<html></html>", "no_such_type").unwrap_err();
    assert_eq!("协议 no_such_type 暂不支持", err.message);
    assert_eq!(1, err.attempts.len());
    let a = &err.attempts[0];
    assert_eq!("<none>", a.parser_name);
    assert_eq!(Some("no_such_type".to_string()), a.ty);
    assert_eq!(0, a.course_count);
    assert_eq!(0, a.confidence);
    assert!(a.matched_features.is_empty());
    assert_eq!(Some("IllegalArgumentException".to_string()), a.exception);
}

// ---------- JwParseException 直接冒泡 (:290-291, qz NO_TABLE) ----------

#[test]
fn android_parse_static_qz_missing_kbtable_bubbles_no_table_marker() {
    for ty in ["qz", "qz_fspt", "qz_2017"] {
        let err = parse_html_static("<html><body>无表</body></html>", ty).unwrap_err();
        assert_eq!(
            "页面缺少 #kbtable，可能未到达课表页/选错教务类型", err.message,
            "{ty}"
        );
        let a = &err.attempts[0];
        assert_eq!("JwQzParser", a.parser_name, "{ty}");
        assert_eq!(Some("qz".to_string()), a.ty, "{ty}");
        assert_eq!(0, a.course_count);
        assert_eq!(Some("NO_TABLE_CONTAINER_MARKER".to_string()), a.exception);
    }
}

// ---------- 通用 Exception 包装 (:292-306, message take(60)) ----------

#[test]
fn android_parse_static_aic_missing_semester_wraps_generic_exception() {
    let err = parse_html_static("<html><body>无学期表</body></html>", "aic").unwrap_err();
    assert_eq!(
        "parser 解析异常: IllegalArgumentException: 请选择学期课表后再导入",
        err.message
    );
    let a = &err.attempts[0];
    assert_eq!("JwAicParser", a.parser_name);
    assert_eq!(Some("aic".to_string()), a.ty);
    assert_eq!(0, a.course_count);
    assert_eq!(
        Some("IllegalArgumentException: 请选择学期课表后再导入".to_string()),
        a.exception
    );
}

// ---------- take(60) 窗口: 基线 class 前缀不计入 60 (评审 P3-7 真修) ----------

#[test]
fn android_parse_static_zf_index_exception_keeps_full_message_within_take60() {
    // 基线 :294 "parser 解析异常: ${simpleName}: ${e.message?.take(60)}":
    // take(60) 只作用于异常 message 本体 ("Index 4 out of bounds for length 3",
    // 33 字符), class 前缀不计入窗口。宿主 registry 曾对 "Class: message"
    // 整体 take(60) → 61 字符串丢尾 "3"。触发串取基线 F6 三字段属性块
    // (parsers_secondary_zf_old.rs:259 同源)。
    let html = r#"<table id="Table1"><tr><td>第1节</td><td><a>高等数学<br>通识必修<br>周一第1,2节{第1-16周}<br>张老师<br>A101</a></td><td><a>大学英语<br>必修<br>周二第1,2节{第1-16周}</a></td></tr><tr><td>第3节</td><td><a>大学物理<br>{第1-8周}<br>李老师<br>C303</a></td><td></td></tr></table>"#;
    let err = parse_html_static(html, "zf").unwrap_err();
    assert_eq!(
        "parser 解析异常: IndexOutOfBoundsException: Index 4 out of bounds for length 3",
        err.message
    );
    let a = &err.attempts[0];
    assert_eq!(
        Some("IndexOutOfBoundsException: Index 4 out of bounds for length 3".to_string()),
        a.exception
    );
    assert_eq!(Some("zf".to_string()), a.ty);
    assert_eq!(0, a.course_count);
}

#[test]
fn android_parse_static_zf_string_index_exception_keeps_full_message_within_take60() {
    // 基线 F6 "节/" 串首 substring(-1,0) → StringIndexOutOfBoundsException;
    // message 本体 "begin -1, end 0, length N" 远短于 60, 前缀不占窗口。
    let html = r#"<table id="Table1"><tr><td>第1节</td><td><a>高等数学<br>{第1-16周}<br>张老师<br>A101</a></td><td><a>离散数学<br>节/周(1-5)<br>陈老师<br>B202</a></td></tr></table>"#;
    let err = parse_html_static(html, "zf").unwrap_err();
    let a = &err.attempts[0];
    let exception = a.exception.as_deref().unwrap();
    assert!(
        exception.starts_with("StringIndexOutOfBoundsException: begin -1, end 0, length "),
        "{exception}"
    );
    // length 尾数不得被截: 整体 = 前缀 + message, message 全长 < 60。
    let body = exception
        .strip_prefix("StringIndexOutOfBoundsException: ")
        .unwrap();
    assert!(body.chars().count() < 60);
    assert!(
        body.chars().last().unwrap().is_ascii_digit(),
        "尾数字符保留: {body}"
    );
    assert_eq!(format!("parser 解析异常: {exception}"), err.message);
}

#[test]
fn android_parse_static_qz_app_bad_json_wraps_json_decoding_exception() {
    let err = parse_html_static("{bad json", "qz_app").unwrap_err();
    assert!(
        err.message
            .starts_with("parser 解析异常: JsonDecodingException: "),
        "{}",
        err.message
    );
    let a = &err.attempts[0];
    assert_eq!(Some("qz_app".to_string()), a.ty);
    assert_eq!(0, a.course_count);
    assert!(a
        .exception
        .as_deref()
        .unwrap()
        .starts_with("JsonDecodingException: "));
    // take(60): exception 串长度不超过 "JsonDecodingException: " + 60 字符。
    let suffix = a
        .exception
        .as_deref()
        .unwrap()
        .strip_prefix("JsonDecodingException: ")
        .unwrap();
    assert!(
        suffix.chars().count() <= 60,
        "take(60) 越界: {}",
        suffix.chars().count()
    );
}

// ---------- 成功路径 attempts 组装 (:278-289) ----------

#[test]
fn android_parse_static_cf_success_attempt_carries_diag_confidence_features() {
    let html = fixture("jw/cf-chengfang/typical_two_courses.html");
    let (courses, attempts) = parse_html_static(&html, "cf").unwrap();
    assert_eq!(sleepy_jw::parsers::cf::generate(&html), courses);
    assert_eq!(2, courses.len());
    let a = &attempts[0];
    assert_eq!("JwChengFangParser", a.parser_name);
    assert_eq!(Some("cf".to_string()), a.ty);
    assert_eq!(2, a.course_count);
    assert_eq!(sleepy_jw::parsers::cf::confidence(&html), a.confidence);
    assert_eq!(
        sleepy_jw::parsers::cf::matched_features(&html),
        a.matched_features
    );
    assert_eq!(None, a.exception);
}

// ---------- JwDeclaredHtmlCaptureTest parseHtmlStatic 断言 (:31) ----------

fn declared_samples() -> Vec<(&'static str, String)> {
    vec![
        ("cnu", r#"<table><tbody><tr><td>节次</td><td><div class='curriculum-item'><div><span>课程甲</span></div><div>张</div><div>1-2周[1-2节]</div><div>A</div></div></td><td></td><td></td><td></td><td></td><td></td><td></td></tr></tbody></table>"#.to_string()),
        ("gliet", r#"<table role='presentation'><tr><td>第1、2节</td><td><div>课号:101张<br>课程甲<br>(1-2)A</div></td></tr></table>"#.to_string()),
        ("shcc", r#"<script>var ypData=[{"kcS":"报关实务","js":"张(1-2)","jsmc":"A","xqj":3,"djj":5,"skcd":2}];</script>"#.to_string()),
        ("hbmzu", r#"<table class='list_table tac'><tr><td><p><span>课程甲</span><span>1-2周</span><span>A</span><span>张</span></p></td></tr></table>"#.to_string()),
        ("nua", r#"<table><tr><th>课表</th></tr><tr><td>课程甲</td><td>张</td><td></td><td>1-2周 周三5,6</td><td>A</td></tr></table>"#.to_string()),
        ("gdei", r#"<table><tbody><tr><td>第1-2节</td><td><div><div>课程甲</div><div><span>第1-2周</span></div><div></div><div>A</div><div>张</div></div></td></tr></tbody></table>"#.to_string()),
        ("aic", r#"<table id='table'><tr><th>课表</th></tr><tr><td>1</td><td><div class='courseInfo'><b>课程甲</b><span class='weekDetail'>1-2周</span><span class='place'>A</span><span class='teacher'>张</span></div></td></tr></table><script>getScheduleNew.do</script>"#.to_string()),
        ("hust", r#"<div class='main-page-block'><div><p>课程甲</p><p></p><p>专业</p><div class='search-details-body'><div><div class='text-box'>时间:1-2周 星期三 1-2节</div><div class='text-box'>教师:张</div><div class='text-box'>教室:A</div></div></div></div></div>"#.to_string()),
    ]
}

#[test]
fn android_parse_static_declared_capture_samples_nonempty() {
    for (ty, html) in declared_samples() {
        let (courses, _) =
            parse_html_static(&html, ty).unwrap_or_else(|e| panic!("{ty}: {}", e.message));
        assert!(!courses.is_empty(), "{ty} parseHtmlStatic 非空");
    }
}

// ---------- JwGdutFrameCaptureTest parseHtmlStatic 断言 ----------

#[test]
fn android_parse_static_gdut_typical_matches_direct_parser() {
    let html = fixture("jw/cf-chengfang/typical_two_courses.html");
    let (courses, _) = parse_html_static(&html, "cf").unwrap();
    assert_eq!(sleepy_jw::parsers::cf::generate(&html), courses);
    assert_eq!(2, courses.len());
}

#[test]
fn android_parse_static_gdut_ruc_shcc_shared_schema_declarations() {
    // 基线 :131-151 shared schema extraction (parseHtmlStatic 腿)。
    let sources: Vec<(&str, &str, &str)> = vec![
        (
            "ruc",
            "data",
            r#"{"schoolHours":["08:00~08:45"],"course":[{"title":"课程甲","week":"1","start":"1","quittingTime":"1","weekly":"1周"}]}"#,
        ),
        (
            "shcc",
            "ypData",
            r#"[{"kcS":"课程甲","js":"张(1-2)","jsmc":"A","xqj":3,"djj":5,"skcd":2}]"#,
        ),
    ];
    for (ty, original_name, data) in sources {
        let original = format!("<script>var {original_name}={data};</script>");
        let expected = sleepy_jw::registry::parser_for(ty, &original)
            .unwrap()
            .courses;
        assert!(!expected.is_empty(), "{ty} 原声明非空");
        for declaration in ["var A", "let B", "const anyName", "window.payload"] {
            let html = format!("<script>{declaration}={data};</script>");
            let (courses, _) = parse_html_static(&html, ty).unwrap();
            assert_eq!(expected, courses, "{ty} {declaration}");
        }
    }
}

#[test]
fn android_parse_static_gdut_full_semester_preserves_every_course() {
    let html = fixture("jw/cf-chengfang/gdut-20261116.html");
    // 基线 :201-240 期望 38 行逐字。
    let expected: Vec<Course> = vec![
        Course::new("形势与政策", "教室01", "教师01", 2, 8, 9, 14, 16),
        Course::new("大学生心理健康教育", "教室01", "教师02", 2, 8, 9, 1, 6),
        Course::new("大学物理(2)", "教室02", "教师03", 1, 3, 4, 1, 5),
        Course::new("大学物理(2)", "教室02", "教师03", 1, 3, 4, 7, 19),
        Course::new("大学物理(2)", "教室02", "教师03", 3, 3, 4, 1, 14),
        Course::new(
            "大学物理实验(2)",
            "教室03,教室04,教室05,教室06,教室07",
            "教师04,教师05,教师06,教师07,教师08,教师09,教师10",
            5,
            3,
            5,
            1,
            4,
        ),
        Course::new(
            "大学物理实验(2)",
            "教室03,教室04,教室05,教室06,教室07",
            "教师04,教师05,教师06,教师07,教师08,教师09,教师10",
            5,
            3,
            5,
            6,
            9,
        ),
        Course::new("电路", "教室08", "教师11", 3, 1, 2, 1, 19),
        Course::new("电路", "教室09", "教师11", 4, 1, 2, 1, 4),
        Course::new("电路", "教室10", "教师11", 5, 1, 2, 1, 3),
        Course::new("电路", "教室10", "教师11", 5, 1, 2, 6, 19),
        Course::new("电路实验", "教室11", "教师12", 2, 6, 8, 18, 18),
        Course::new("电路实验", "教室12", "教师12", 4, 9, 10, 7, 7),
        Course::new("电路实验", "教室12", "教师12", 4, 11, 12, 7, 7),
        Course::new("电路实验", "教室12", "教师12", 4, 10, 12, 3, 4),
        Course::new("电路实验", "教室12", "教师12", 4, 10, 12, 17, 17),
        Course::new(
            "大学美育(2)",
            "教室13",
            "教师13,教师14,教师15",
            6,
            6,
            8,
            7,
            14,
        ),
        Course::new("概率论与数理统计", "教室01", "教师16", 1, 6, 7, 7, 10),
        Course::new("概率论与数理统计", "教室14", "教师16", 2, 6, 7, 1, 5),
        Course::new("概率论与数理统计", "教室14", "教师16", 2, 6, 7, 7, 17),
        Course::new("工程电磁场", "教室15", "教师17", 2, 1, 2, 1, 8),
        Course::new("工程电磁场", "教室15", "教师17", 4, 3, 4, 1, 8),
        Course::new("模拟电子技术", "教室16", "教师17", 1, 6, 7, 11, 12),
        Course::new("模拟电子技术", "教室15", "教师17", 2, 1, 2, 9, 19),
        Course::new("模拟电子技术", "教室15", "教师17", 4, 3, 4, 9, 19),
        Course::new("模拟电子技术实验", "教室12", "教师18", 2, 10, 13, 13, 16),
        Course::new("信号分析与处理", "教室17", "教师19", 2, 3, 4, 1, 16),
        Course::new("工程训练", "教室01", "教师20", 2, 5, 7, 6, 6),
        Course::new("工程训练", "", "教师20", 3, 3, 4, 15, 16),
        Course::new("工程训练", "", "教师20", 3, 5, 6, 15, 16),
        Course::new("工程训练", "", "教师20", 3, 7, 8, 15, 16),
        Course::new("工程训练", "", "教师20", 5, 3, 4, 14, 15),
        Course::new("工程训练", "", "教师20", 5, 6, 7, 14, 15),
        Course::new("工程训练", "", "教师20", 5, 8, 9, 17, 17),
        Course::new("纳米材料与纳米技术", "教室18", "教师21", 1, 10, 12, 1, 5),
        Course::new("纳米材料与纳米技术", "教室18", "教师21", 1, 10, 12, 7, 9),
        Course::new("摄影基础", "教室19", "教师22", 1, 10, 12, 11, 18),
        Course::new("体育(3)", "", "教师23", 4, 6, 7, 1, 18),
    ];
    let (courses, _) = parse_html_static(&html, "cf").unwrap();
    assert_eq!(expected, courses);
    assert_eq!(expected, sleepy_jw::registry::select_best(&html, None).0);
    for declaration in ["const arbitraryName", "window.payload"] {
        let renamed = html.replace("var kbxx", declaration);
        let (renamed_courses, _) = parse_html_static(&renamed, "cf").unwrap();
        assert_eq!(expected, renamed_courses, "{declaration}");
    }
    let mut names: Vec<&str> = courses.iter().map(|c| c.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(16, names.len());
    let sum: i32 = courses
        .iter()
        .map(|c| (c.end_week - c.start_week + 1) * (c.end_node - c.start_node + 1))
        .sum();
    assert_eq!(503, sum);
}
