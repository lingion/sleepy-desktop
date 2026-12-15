//! jw-2 多帧捕获契约锁 — frame 树 fromJson 容错 / 锚点扫描 / selectBestFrame
//! 决策序 / 就绪重试 / CAPTURE_FRAMES_JS 逐字 / captureOnce 解包。
//! 基线 b356e2349 JwWebViewFrameCapture.kt 全文 + JwWebViewLoginScreen.kt:
//! 2634-2674,2946-2999。安卓对位测试类: JwWebViewFrameCaptureTest (18 用例) +
//! JwAutomaticSchemaFrameTest (8 用例) + JwGdutFrameCaptureTest (帧决策节)。
//! 夹具: tests/fixtures/android/jw/fixtures/adversarial/iframe-nested/ (21 文件,
//! 与安卓 app/src/test/resources 同名树 diff 为空)。
//! 解析器接缝用契约 fake (真实 registry 归 jw-1, shell 接线批注入)。

use sleepy_app::jw_login::frames::{
    capture_script, capture_with_retry_step, check_blank_shell, check_html, check_result,
    find_anchors, find_blocked_frames, ranked_candidates, select_best_frame,
    unwrap_capture_response, webview_no_response_result, FrameCaptureStatus, FrameParsers,
    FrameSnapshot, FrameSnapshotList, Readiness, RetryAction, ANCHORS, CAPTURE_MAX_DEPTH,
    CAPTURE_RETRY_INTERVAL_MS, DELAYED_CONTAINER_ANCHORS,
};

fn fixture(rel: &str) -> String {
    let path = format!(
        "{}/../../tests/fixtures/android/jw/fixtures/adversarial/{rel}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {rel}: {e}"))
}

/// 无解析器命中的空实现 — 纯锚点/登录指纹决策用例。
struct NoParsers;
impl FrameParsers for NoParsers {
    fn old_qz_super_has_courses(&self, _html: &str) -> bool {
        false
    }
    fn declared_course_count(&self, _ty: &str, _html: &str) -> usize {
        0
    }
    fn best_course_count(&self, _html: &str) -> usize {
        0
    }
}

/// 契约 fake: 以显式标记串驱动课程数 (锁决策序, 不锁解析器本体)。
struct MarkerParsers {
    /// (标记, 课程数) — best_course_count / declared_course_count 共用。
    markers: Vec<(&'static str, usize)>,
    old_qz_marker: Option<&'static str>,
}

impl MarkerParsers {
    fn count(&self, html: &str) -> usize {
        self.markers
            .iter()
            .filter(|(m, _)| html.contains(m))
            .map(|(_, n)| *n)
            .max()
            .unwrap_or(0)
    }
}

impl FrameParsers for MarkerParsers {
    fn old_qz_super_has_courses(&self, html: &str) -> bool {
        self.old_qz_marker
            .map(|m| html.contains(m))
            .unwrap_or(false)
    }
    fn declared_course_count(&self, _ty: &str, html: &str) -> usize {
        self.count(html)
    }
    fn best_course_count(&self, html: &str) -> usize {
        self.count(html)
    }
}

fn snap(
    name: Option<&str>,
    src: Option<&str>,
    depth: usize,
    path: &[&str],
    html: Option<String>,
    blocked: Option<&str>,
) -> FrameSnapshot {
    FrameSnapshot {
        frame_name: name.map(str::to_string),
        frame_src: src.map(str::to_string),
        depth,
        parent_path: path.iter().map(|s| s.to_string()).collect(),
        outer_html: html,
        blocked_domain: blocked.map(str::to_string),
    }
}

fn list(frames: Vec<FrameSnapshot>) -> FrameSnapshotList {
    FrameSnapshotList {
        url: "https://jw.example.edu.cn/default2.aspx".to_string(),
        declared_max_depth: 8,
        frames,
    }
}

// ---------- ANCHORS 逐字 ----------

#[test]
fn anchors_verbatim_order() {
    assert_eq!(
        ANCHORS,
        [
            "Table1",
            "blacktab",
            "kbtable",
            "kbgrid_table_0",
            "kblist_table",
            "kbList",
            "kbxx",
            "timetable",
            "_dgdata",
            "pageRpt",
            "mytable",
            "reportArea",
            "xkinfo",
            "kbDiv",
            "sample-table-1",
            "manualArrangeCourseTable",
            "Table6",
            "table_tb",
            "kbgrid_table",
        ]
    );
    assert_eq!(
        DELAYED_CONTAINER_ANCHORS,
        [
            "Table1Wrap",
            "kbgrid_table_0",
            "kblist_table",
            "kbcontent",
            "timetable_con",
            "el-table__body",
            "kbDataTd"
        ]
    );
}

// ---------- case #1: 4 层嵌套 ----------

#[test]
fn four_level_iframe_recursion_reaches_deepest_table1() {
    let snaps = list(vec![
        snap(
            Some("(top)"),
            Some("https://jw.example.edu.cn/default2.aspx"),
            0,
            &[],
            Some(fixture("iframe-nested/zf_4level_top.html")),
            None,
        ),
        snap(
            Some("L2_main"),
            Some("L2_xsmain.html"),
            1,
            &["(top)"],
            Some(fixture("iframe-nested/zf_4level_l2.html")),
            None,
        ),
        snap(
            Some("L3_inner"),
            Some("L3_xskbcx_main.html"),
            2,
            &["(top)", "L2_main"],
            Some(fixture("iframe-nested/zf_4level_l3.html")),
            None,
        ),
        snap(
            Some("L4_kb"),
            Some("L4_xskbcx_with_table.html"),
            3,
            &["(top)", "L2_main", "L3_inner"],
            Some(fixture("iframe-nested/zf_4level_l4.html")),
            None,
        ),
    ]);
    let r = select_best_frame(&snaps, 8, None, &NoParsers);
    assert_eq!(r.status, FrameCaptureStatus::Ok);
    assert_eq!(
        r.selected_frame_path.unwrap(),
        vec!["(top)", "L2_main", "L3_inner", "L4_kb"]
    );
    assert!(r.matched_anchors.contains(&"Table1".to_string()));
    assert!(r.html.contains("高等数学"));
    assert_eq!(r.max_depth_reached, 3);
}

// ---------- case #2: 3 层链 ----------

#[test]
fn three_layer_zf_chain_selects_inner_xskbcx_frame() {
    let snaps = list(vec![
        snap(
            Some("(top)"),
            Some("https://jw.suda.edu.cn/default2.aspx"),
            0,
            &[],
            Some(fixture("iframe-nested/zf_3layer_top.html")),
            None,
        ),
        snap(
            Some("menu"),
            Some("xs_left.aspx"),
            1,
            &["(top)"],
            Some("<html><body><ul><li>首页</li></ul></body></html>".to_string()),
            None,
        ),
        snap(
            Some("main"),
            Some("xs_main.aspx"),
            1,
            &["(top)"],
            Some(fixture("iframe-nested/zf_3layer_mid.html")),
            None,
        ),
        snap(
            Some("content"),
            Some("xskbcx.aspx"),
            2,
            &["(top)", "main"],
            Some(fixture("iframe-nested/zf_3layer_inner.html")),
            None,
        ),
    ]);
    let r = select_best_frame(&snaps, 8, None, &NoParsers);
    assert_eq!(r.status, FrameCaptureStatus::Ok);
    assert_eq!(
        r.selected_frame_path.unwrap(),
        vec!["(top)", "main", "content"]
    );
    assert!(r.html.contains("线性代数"));
    assert_eq!(r.skipped_frames, vec!["menu".to_string()]);
}

// ---------- case #3/#11: frame+iframe 混合 ----------

#[test]
fn mixed_frames_and_iframes_single_layer_selects_lastprogress() {
    let snaps = list(vec![
        snap(
            Some("(top)"),
            Some("https://jw.example.edu.cn/default2.aspx"),
            0,
            &[],
            Some(fixture("iframe-nested/zf_mixed_top.html")),
            None,
        ),
        snap(
            Some("menuFrame"),
            Some("menu_side.html"),
            1,
            &["(top)"],
            Some(fixture("iframe-nested/zf_mixed_menu.html")),
            None,
        ),
        snap(
            Some("lastProgress"),
            Some("lastProgress_kbcx.html"),
            1,
            &["(top)"],
            Some(fixture("iframe-nested/zf_mixed_inner.html")),
            None,
        ),
    ]);
    let r = select_best_frame(&snaps, 8, None, &NoParsers);
    assert_eq!(r.status, FrameCaptureStatus::Ok);
    assert_eq!(
        r.selected_frame_path.unwrap(),
        vec!["(top)", "lastProgress"]
    );
}

// ---------- case #4: 顶层假 Table1 → 内层真表 (解析数回退) ----------

#[test]
fn fake_top_table1_falls_back_to_inner_real_table_by_parse_result() {
    let top_html = fixture("iframe-nested/zf_fake_t1_top.html");
    let inner_html = fixture("iframe-nested/zf_fake_t1_inner.html");
    assert!(find_anchors(&top_html, &NoParsers).contains(&"Table1".to_string()));
    let snaps = list(vec![
        snap(
            Some("(top)"),
            Some("https://jw.example.edu.cn/default2.aspx"),
            0,
            &[],
            Some(top_html),
            None,
        ),
        snap(
            Some("kbcx"),
            Some("xskbcx_real.html"),
            1,
            &["(top)"],
            Some(inner_html.clone()),
            None,
        ),
    ]);
    // fake: 只有含 "操作系统" 的内层真表解出 3 门课。
    let parsers = MarkerParsers {
        markers: vec![("操作系统", 3)],
        old_qz_marker: None,
    };
    let r = select_best_frame(&snaps, 8, None, &parsers);
    assert_eq!(r.status, FrameCaptureStatus::Ok);
    assert_eq!(r.selected_frame_path.unwrap(), vec!["(top)", "kbcx"]);
    assert!(r.html.contains("操作系统"));
    assert!(!r.html.contains("当前周次"));
    assert!(r.course_count > 0);
}

// ---------- case #5: 跨域 iframe ----------

#[test]
fn crossorigin_iframe_yields_blocked_with_domain_hint() {
    let snaps = list(vec![
        snap(
            Some("(top)"),
            Some("https://jw.main.edu.cn/default2.aspx"),
            0,
            &[],
            Some(fixture("iframe-nested/zf_crossorigin_top.html")),
            None,
        ),
        snap(
            Some("menu"),
            Some("https://sso.other-school.edu.cn/cas/login"),
            1,
            &["(top)"],
            None,
            Some("sso.other-school.edu.cn"),
        ),
        snap(
            Some("main"),
            Some("https://jw-vpn.campus.edu.cn/http/777.../xskbcx.aspx"),
            1,
            &["(top)"],
            None,
            Some("jw-vpn.campus.edu.cn"),
        ),
    ]);
    let r = select_best_frame(&snaps, 8, None, &NoParsers);
    assert_eq!(r.status, FrameCaptureStatus::CrossDomainIframeBlocked);
    assert_eq!(
        r.blocked_frames,
        vec![
            "menu@sso.other-school.edu.cn".to_string(),
            "main@jw-vpn.campus.edu.cn".to_string(),
        ]
    );
    assert_eq!(r.selected_frame_path, None);
}

// ---------- case #8: iframe 内层登录页 ----------

#[test]
fn session_expired_inside_iframe_detected_on_inner_frame() {
    let snaps = list(vec![
        snap(
            Some("(top)"),
            Some("https://jw.example.edu.cn/xskbcx.aspx"),
            0,
            &[],
            Some(fixture("iframe-nested/zf_expired_top.html")),
            None,
        ),
        snap(
            Some("main"),
            Some("../common/login_redirect.html"),
            1,
            &["(top)"],
            Some(fixture("iframe-nested/zf_expired_login_inner.html")),
            None,
        ),
    ]);
    let r = select_best_frame(&snaps, 8, None, &NoParsers);
    assert_eq!(r.status, FrameCaptureStatus::SessionExpired);
    assert_eq!(r.selected_frame_path.unwrap(), vec!["(top)", "main"]);
    assert!(r.diagnostic_hint.contains("登录") || r.diagnostic_hint.contains("会话"));
    // 隐私红线: hint 不含 HTML 原文/Cookie/学号。
    assert!(!r.diagnostic_hint.contains("__VIEWSTATE"));
    assert!(!r.diagnostic_hint.contains("txtUserName"));
}

#[test]
fn merged_login_frameset_from_login_expired_group_is_session_expired() {
    let html = fixture("login-expired/zf_expired_merged.html");
    let snaps = list(vec![snap(
        Some("(top)"),
        Some("https://jw.example.edu.cn/default2.aspx"),
        0,
        &[],
        Some(html),
        None,
    )]);
    let r = select_best_frame(&snaps, 8, None, &NoParsers);
    assert_eq!(r.status, FrameCaptureStatus::SessionExpired);
}

// ---------- case #9: qz 3 层 + 诱饵 ----------

#[test]
fn qz_deep3_with_decoy_selects_kbframe_and_skips_noticeframe() {
    let snaps = list(vec![
        snap(
            Some("(top)"),
            Some("https://jw.example.edu.cn/jsxsd/framework/xskb/xskb_list.do"),
            0,
            &[],
            Some(fixture("iframe-nested/qz_deep3_top.html")),
            None,
        ),
        snap(
            Some("topFrame"),
            Some("header.jsp"),
            1,
            &["(top)"],
            Some("<html><body>header</body></html>".to_string()),
            None,
        ),
        snap(
            Some("mainFrame"),
            Some("maintab.jsp"),
            1,
            &["(top)"],
            Some(fixture("iframe-nested/qz_deep3_maintab.html")),
            None,
        ),
        snap(
            Some("noticeFrame"),
            Some("notice.jsp"),
            2,
            &["(top)", "mainFrame"],
            Some("<html><body>放假通知</body></html>".to_string()),
            None,
        ),
        snap(
            Some("kbFrame"),
            Some("xskb_list_dk.jsp"),
            2,
            &["(top)", "mainFrame"],
            Some(fixture("iframe-nested/qz_deep3_inner.html")),
            None,
        ),
    ]);
    let r = select_best_frame(&snaps, 8, None, &NoParsers);
    assert_eq!(r.status, FrameCaptureStatus::Ok);
    let path = r.selected_frame_path.unwrap();
    assert_eq!(path, vec!["(top)", "mainFrame", "kbFrame"]);
    assert!(!path.contains(&"noticeFrame".to_string()));
    assert!(r.matched_anchors.contains(&"kbtable".to_string()));
    assert!(r.skipped_frames.contains(&"noticeFrame".to_string()));
}

// ---------- case #6/#7: 延迟渲染 + 空壳 ----------

#[test]
fn delayed_kbcontainer_readiness_and_give_up() {
    let html = fixture("iframe-nested/zf_delayed_kbcontainer.html");
    assert_eq!(check_html(&html, 0), Readiness::Delay);
    assert_eq!(check_html(&html, 2), Readiness::Delay);
    assert_eq!(check_html(&html, 3), Readiness::GiveUp);
}

#[test]
fn about_blank_shell_is_wrong_page_placeholder_and_blank_shell_detected() {
    let shell = "<html><head></head><body></body></html>";
    assert!(check_blank_shell(shell));
    assert!(!check_blank_shell(&fixture(
        "iframe-nested/zf_3layer_inner.html"
    )));
    let snaps = list(vec![
        snap(Some("(top)"), Some("https://jw.example.edu.cn/default2.aspx"), 0, &[],
            Some("<html><body><h3>个人课表</h3><iframe name=\"main\" src=\"about:blank\"></iframe></body></html>".to_string()), None),
        snap(Some("main"), Some("about:blank"), 1, &["(top)"], Some(shell.to_string()), None),
    ]);
    let r = select_best_frame(&snaps, 8, None, &NoParsers);
    assert_eq!(r.status, FrameCaptureStatus::WrongPage);
    assert!(snaps
        .frames
        .iter()
        .any(|f| check_blank_shell(f.outer_html.as_deref().unwrap_or(""))));
}

// ---------- empty-semester 组 ----------

#[test]
fn empty_grid_frame_retained_for_readiness_check() {
    let html = fixture("empty-semester/zf_new_grid_empty.html");
    assert!(find_anchors(&html, &NoParsers).contains(&"kbgrid_table_0".to_string()));
    assert_eq!(check_html(&html, 0), Readiness::Delay);
    let snaps = list(vec![snap(
        Some("(top)"),
        Some("https://jw.example.edu.cn/jwglxt/kbcx/xskbcx_cxXsgrkb.html"),
        0,
        &[],
        Some(html),
        None,
    )]);
    let r = select_best_frame(&snaps, 8, None, &NoParsers);
    assert_eq!(r.status, FrameCaptureStatus::Ok);
    assert_eq!(check_result(&r, 0), Readiness::Delay);
    assert!(r.matched_anchors.contains(&"kbgrid_table_0".to_string()));
}

// ---------- case #18: UCAS personSchedule 双指纹 ----------

#[test]
fn ucas_personschedule_grid_captured_by_title_and_coursetime() {
    let html = fixture("iframe-nested/ucas_person_schedule.html");
    assert!(find_anchors(&html, &NoParsers).is_empty());
    assert!(html.to_lowercase().contains("<title>个人课表</title>"));
    assert!(html.to_lowercase().contains("/course/coursetime/"));
    let snaps = list(vec![snap(
        Some("(top)"),
        Some("https://xkgo.ucas.ac.cn:3000/course/personSchedule"),
        0,
        &[],
        Some(html),
        None,
    )]);
    let r = select_best_frame(&snaps, 8, None, &NoParsers);
    assert_eq!(r.status, FrameCaptureStatus::Ok);
    assert!(r
        .matched_anchors
        .contains(&"ucas-personSchedule".to_string()));
}

#[test]
fn sep_portal_without_coursetime_links_stays_wrong_page() {
    let html = "<!DOCTYPE html><html><head><title>SEP 教育业务接入平台</title></head>\
<body><div id=\"appStore\"><table class='table table-striped'><tr><td>应用列表</td></tr></table></div></body></html>";
    let snaps = list(vec![snap(
        Some("(top)"),
        Some("https://sep.ucas.ac.cn/appStore"),
        0,
        &[],
        Some(html.to_string()),
        None,
    )]);
    let r = select_best_frame(&snaps, 8, None, &NoParsers);
    assert_eq!(r.status, FrameCaptureStatus::WrongPage);
}

// ---------- _dgdata 尾部子串锚 ----------

#[test]
fn aspnet_dgdata_suffix_anchor_hits_and_false_positives_rejected() {
    let html = "<html><body>\
<table id=\"ctl00_contentParent_dgData\" border=\"1\">\
<tr><th>节次</th><th>星期日</th><th>星期一</th></tr>\
<tr><td align=\"center\">1</td><td></td><td>｛高等数学(1-16周)[教师：张三,地点：X101]｝</td></tr>\
</table></body></html>";
    assert!(find_anchors(html, &NoParsers).contains(&"_dgdata".to_string()));
    let snaps = list(vec![snap(
        Some("(top)"),
        Some("https://jws.xju.edu.cn/xskb.aspx"),
        0,
        &[],
        Some(html.to_string()),
        None,
    )]);
    assert_eq!(
        select_best_frame(&snaps, 8, None, &NoParsers).status,
        FrameCaptureStatus::Ok
    );
    let innocent = "<html><body><div id=\"badge\"></div><div id=\"_dgdatax\"></div></body></html>";
    assert!(!find_anchors(innocent, &NoParsers).contains(&"_dgdata".to_string()));
}

// ---------- 南开 #236 ----------

#[test]
fn nankai_course_grid_anchor_and_root_stub_negative() {
    let html = {
        let path = format!(
            "{}/../../tests/fixtures/android/jw/fixtures/classic_eams/nankai-course-table-action.html",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::read_to_string(&path).unwrap()
    };
    assert!(find_anchors(&html, &NoParsers).contains(&"manualArrangeCourseTable".to_string()));
    let stub = "<html><head><title></title></head><body></body></html>";
    assert!(find_anchors(stub, &NoParsers).is_empty());
}

// ---------- fromJson 容错 ----------

// optstring-microfix 断言重写: 原断言 outer_html=None 系 JVM 测试面
// (org.json optString 对 null 回 "" → ifBlank → None); 安卓 API35
// optString("html","") 对显式 null 返回 "null" → ifBlank 不触发 →
// outerHTML=Some("null") 视为可达 frame。基线 JwWebViewFrameCapture.kt:97/:105,
// 双 oracle /tmp/optstring_audit/optstring_null_android_sdk35.txt。
#[test]
fn from_json_tolerates_null_html_blocked_and_missing_frames() {
    let parsed = FrameSnapshotList::from_json(
        r#"{"ok":true,"url":"u","depth":2,"frames":[
            {"name":"a","src":"https://x.example/","depth":1,"path":["(top)"],"html":null,"blocked":"x.example"},
            {"name":"b","src":"","depth":1,"path":[],"html":"<html></html>","blocked":""}]}"#,
    );
    assert_eq!(parsed.frames.len(), 2);
    assert_eq!(parsed.frames[0].outer_html, Some("null".to_string()));
    assert_eq!(
        parsed.frames[0].blocked_domain.as_deref(),
        Some("x.example")
    );
    assert_eq!(parsed.frames[0].parent_path, vec!["(top)".to_string()]);
    assert_eq!(parsed.frames[1].frame_src, None);
    assert_eq!(parsed.frames[1].blocked_domain, None);
    assert_eq!(FrameSnapshotList::from_json("{}").frames.len(), 0);
    assert_eq!(FrameSnapshotList::from_json("").url, "");
    assert_eq!(FrameSnapshotList::from_json("not json").frames.len(), 0);
    // ok=false 不抛 (基线容错注释)。
    assert_eq!(
        FrameSnapshotList::from_json(r#"{"ok":false}"#).frames.len(),
        0
    );
}

// ---------- 硬指纹 logout-redirect 先于锚点 (JOU) ----------

#[test]
fn logout_redirect_hard_fingerprint_precedes_anchor_ok() {
    // 跳转前 HTML 仍含真实 id="Table1" 骨架 — 必须 SESSION_EXPIRED 而非 OK。
    let html = "<html><head><script>window.parent.location.href='logout.aspx'</script></head>\
<body><table id=\"Table1\"><tr><td>课</td></tr></table></body></html>";
    let snaps = list(vec![
        snap(
            Some("(top)"),
            None,
            0,
            &[],
            Some("<html>shell</html>".to_string()),
            None,
        ),
        snap(
            Some("main"),
            None,
            1,
            &["(top)"],
            Some(html.to_string()),
            None,
        ),
    ]);
    let r = select_best_frame(&snaps, 8, None, &NoParsers);
    assert_eq!(r.status, FrameCaptureStatus::SessionExpired);
    assert_eq!(r.selected_frame_path.unwrap(), vec!["(top)", "main"]);
    assert!(r.diagnostic_hint.contains("logout.aspx"));
}

// ---------- 候选排序不变量 ----------

#[test]
fn candidate_ranking_anchor_count_then_depth_then_dom_order() {
    let two = "<table id=\"Table1\"></table><div class=\"blacktab\"></div>";
    let one_deep = "<table id=\"kbtable\"></table>";
    let one_shallow_a = "<table id=\"Table6\"></table>";
    let one_shallow_b = "<table id=\"mytable\"></table>";
    let snaps = list(vec![
        snap(
            Some("(top)"),
            None,
            0,
            &[],
            Some("<html>x</html>".to_string()),
            None,
        ),
        snap(
            Some("shallowA"),
            None,
            1,
            &["(top)"],
            Some(one_shallow_a.to_string()),
            None,
        ),
        snap(
            Some("shallowB"),
            None,
            1,
            &["(top)"],
            Some(one_shallow_b.to_string()),
            None,
        ),
        snap(
            Some("deep"),
            None,
            2,
            &["(top)", "shallowA"],
            Some(one_deep.to_string()),
            None,
        ),
        snap(
            Some("two"),
            None,
            1,
            &["(top)"],
            Some(two.to_string()),
            None,
        ),
    ]);
    let ranked = ranked_candidates(&snaps, 8, &NoParsers);
    let names: Vec<&str> = ranked
        .iter()
        .map(|c| c.snapshot.frame_name.as_deref().unwrap())
        .collect();
    assert_eq!(names, vec!["two", "deep", "shallowA", "shallowB"]);
}

// ---------- 深度限制 (JwGdutFrameCaptureTest) ----------

fn gdut_snapshots(inner_html: String) -> FrameSnapshotList {
    FrameSnapshotList {
        url: "https://jxfw.gdut.edu.cn/".to_string(),
        declared_max_depth: 8,
        frames: vec![
            snap(
                Some("(top)"),
                None,
                0,
                &[],
                Some("<html>教学管理系统</html>".to_string()),
                None,
            ),
            snap(
                Some("iframe_0"),
                Some("xsgrkbcx!xsgrkbMain.action"),
                1,
                &["(top)"],
                Some("<html>课表查询</html>".to_string()),
                None,
            ),
            snap(
                Some("wdkb"),
                Some("xsgrkbcx!getXsgrbkList.action"),
                2,
                &["(top)", "iframe_0"],
                Some("<html>学生个人课表</html>".to_string()),
                None,
            ),
            snap(
                Some("list"),
                Some("xsgrkbcx!xsAllKbList.action?xnxqdm=202601"),
                3,
                &["(top)", "iframe_0", "wdkb"],
                Some(inner_html),
                None,
            ),
            snap(
                Some("frmlist"),
                Some("xsgrkbcx!xskbList2.action?xnxqdm=202601"),
                3,
                &["(top)", "iframe_0", "wdkb"],
                Some("<html><table class='datagrid-btable'></table></html>".to_string()),
                None,
            ),
        ],
    }
}

#[test]
fn capture_depth_limits_script_timetable_traversal() {
    let parsers = MarkerParsers {
        markers: vec![("COURSE_MARKER", 2)],
        old_qz_marker: None,
    };
    let snaps =
        gdut_snapshots("<html><script>var kbxx=[COURSE_MARKER];</script></html>".to_string());
    assert_eq!(
        select_best_frame(&snaps, 2, Some("cf"), &parsers).status,
        FrameCaptureStatus::WrongPage
    );
    let r = select_best_frame(&snaps, 3, Some("cf"), &parsers);
    assert_eq!(r.status, FrameCaptureStatus::Ok);
    assert_eq!(r.selected_frame_path.unwrap().last().unwrap(), "list");
    assert_eq!(r.course_count, 2);
    assert!(r.matched_anchors[0].starts_with("declared-cf"));
}

#[test]
fn expired_sibling_or_ancestor_rejects_cached_script_courses() {
    let login = "<html><form action='/authserver/login'><input type=\"password\"></form></html>";
    let parsers = MarkerParsers {
        markers: vec![("COURSE_MARKER", 2)],
        old_qz_marker: None,
    };
    for frame_name in ["(top)", "wdkb", "frmlist"] {
        for inner in [
            "<html><script>var kbxx=[COURSE_MARKER];</script></html>",
            "<html><script>var kbxx = [];</script></html>",
        ] {
            let mut snaps = gdut_snapshots(inner.to_string());
            for f in &mut snaps.frames {
                if f.frame_name.as_deref() == Some(frame_name) {
                    f.outer_html = Some(login.to_string());
                }
            }
            assert_eq!(
                select_best_frame(&snaps, 8, Some("cf"), &parsers).status,
                FrameCaptureStatus::SessionExpired,
                "{frame_name}"
            );
            assert_eq!(
                select_best_frame(&snaps, 8, None, &parsers).status,
                FrameCaptureStatus::SessionExpired,
                "{frame_name}"
            );
        }
    }
}

#[test]
fn unreachable_login_frames_do_not_invalidate_accessible_timetable() {
    let login = "<html><form action='/authserver/login'><input type=\"password\"></form></html>";
    let parsers = MarkerParsers {
        markers: vec![("COURSE_MARKER", 2)],
        old_qz_marker: None,
    };
    let base =
        gdut_snapshots("<html><script>var kbxx=[COURSE_MARKER];</script></html>".to_string());
    for extra in [
        snap(
            Some("login"),
            None,
            4,
            &["(top)", "iframe_0", "wdkb", "list"],
            Some(login.to_string()),
            None,
        ),
        snap(
            Some("login"),
            Some("https://sso.example.edu.cn"),
            1,
            &["(top)"],
            None,
            Some("sso.example.edu.cn"),
        ),
    ] {
        let mut snaps = base.clone();
        snaps.frames.push(extra);
        assert_eq!(
            select_best_frame(&snaps, 3, Some("cf"), &parsers).status,
            FrameCaptureStatus::Ok
        );
        assert_eq!(
            select_best_frame(&snaps, 3, None, &parsers).status,
            FrameCaptureStatus::Ok
        );
    }
}

// ---------- 自动 schema 通路 (JwAutomaticSchemaFrameTest) ----------

#[test]
fn automatic_capture_uses_registered_schema_without_decorative_anchors() {
    // 无锚点但可解析 (fake: SCHEMA_MARKER) 的深帧胜过无锚点门户顶帧。
    let schema_html = "<script>const arbitraryPayload=SCHEMA_MARKER;</script>";
    let parsers = MarkerParsers {
        markers: vec![("SCHEMA_MARKER", 1)],
        old_qz_marker: None,
    };
    let snaps = FrameSnapshotList {
        url: "https://example.edu".to_string(),
        declared_max_depth: 8,
        frames: vec![
            snap(
                Some("(top)"),
                None,
                0,
                &[],
                Some("<html><body>门户</body></html>".to_string()),
                None,
            ),
            snap(
                Some("schedule"),
                Some("/schedule"),
                2,
                &["(top)", "main"],
                Some(schema_html.to_string()),
                None,
            ),
        ],
    };
    assert!(find_anchors(schema_html, &parsers).is_empty());
    let r = select_best_frame(&snaps, 8, None, &parsers);
    assert_eq!(r.status, FrameCaptureStatus::Ok);
    assert_eq!(
        r.selected_frame_path.unwrap(),
        vec!["(top)", "main", "schedule"]
    );
    assert_eq!(r.html, schema_html);
    assert_eq!(r.course_count, 1);
    assert_eq!(r.all_frames.len(), 2);
    // 声明型同样命中并记录解析数。
    let declared = select_best_frame(&snaps, 8, Some("urp_new"), &parsers);
    assert_eq!(declared.status, FrameCaptureStatus::Ok);
    assert_eq!(declared.course_count, 1);
}

#[test]
fn empty_decorated_frame_cannot_hide_other_frames_actual_schema() {
    let schema_html = "<script>const arbitraryPayload=SCHEMA_MARKER;</script>";
    let parsers = MarkerParsers {
        markers: vec![("SCHEMA_MARKER", 1)],
        old_qz_marker: None,
    };
    let snaps = FrameSnapshotList {
        url: "https://example.edu".to_string(),
        declared_max_depth: 8,
        frames: vec![
            snap(
                Some("(top)"),
                None,
                0,
                &[],
                Some("<table id='Table1'><tr><td>暂无课程</td></tr></table>".to_string()),
                None,
            ),
            snap(
                Some("schedule"),
                Some("/schedule"),
                2,
                &["(top)", "main"],
                Some(schema_html.to_string()),
                None,
            ),
        ],
    };
    let r = select_best_frame(&snaps, 8, None, &parsers);
    assert_eq!(r.status, FrameCaptureStatus::Ok);
    assert_eq!(r.html, schema_html);
    assert!(r.course_count > 0);
}

#[test]
fn no_schema_and_no_known_container_remains_wrong_page() {
    let parsers = MarkerParsers {
        markers: vec![],
        old_qz_marker: None,
    };
    let snaps = list(vec![snap(
        Some("(top)"),
        None,
        0,
        &[],
        Some("<p>dateList courseName classWeek</p>".to_string()),
        None,
    )]);
    assert_eq!(
        select_best_frame(&snaps, 8, None, &parsers).status,
        FrameCaptureStatus::WrongPage
    );
}

// ---------- CF/URP 结构锚 (jw-0 script 层承载字面量识别) ----------

#[test]
fn cf_schema_anchor_and_negatives() {
    let good = "<html><script>var kbxx = [{\"kcmc\":\"课程\",\"xq\":\"1\",\"jcdm2\":\"1,2\",\"zcs\":\"1,3\"}];</script></html>";
    assert!(find_anchors(good, &NoParsers).contains(&"cf-course-schema".to_string()));
    // 空 kbxx 空学期信号仍是锚 (声明解析器保留)。
    let empty = "<html><script>var kbxx = [];</script></html>";
    assert!(find_anchors(empty, &NoParsers).contains(&"cf-course-schema".to_string()));
    for bad in [
        "<html><p>kbxx kcmc jcdm2 zcs xq</p></html>",
        "<html><script>var kbxx = [{\"news\":\"announcement\"}];</script></html>",
        "<html><script>var kbxx = [broken];</script></html>",
        "<html><script>var kbxx = [{\"kcmc\":\"课程\"}];</script></html>",
        "<html><script>var kbxx = null; var unrelated = [];</script></html>",
        "<html><pre>var kbxx = [];</pre></html>",
    ] {
        assert!(
            !find_anchors(bad, &NoParsers).contains(&"cf-course-schema".to_string()),
            "{bad}"
        );
    }
    // 登录页否决 CF 锚 (缓存课表 + 登录 form)。
    let login_cached = format!(
        "<html><script>var kbxx = [{{\"kcmc\":\"课程\",\"xq\":\"1\",\"jcdm2\":\"1,2\",\"zcs\":\"1\"}}];</script>\
<body><form action='/authserver/login'><input type=\"password\"></form></body></html>"
    );
    assert!(!find_anchors(&login_cached, &NoParsers).contains(&"cf-course-schema".to_string()));
}

#[test]
fn urp_flat_array_anchor_including_empty_weeks() {
    let html = r#"<html><script>window.schedule=[{"kcm":"A","cxjc":2,"id":{"skxq":1,"skjc":1,"skzc":"101"}}];</script></html>"#;
    assert!(find_anchors(html, &NoParsers).contains(&"new-urp-array".to_string()));
    let empty_term = r#"<html><script>window.schedule=[{"kcm":"A","cxjc":2,"id":{"skxq":1,"skjc":1,"skzc":"000"}}];</script></html>"#;
    assert!(find_anchors(empty_term, &NoParsers).contains(&"new-urp-array".to_string()));
    let bad_weeks = r#"<html><script>var x=[{"kcm":"A","id":{"skzc":"bad"}}]</script></html>"#;
    assert!(find_anchors(bad_weeks, &NoParsers).contains(&"new-urp-array".to_string()));
    // 缺 skzc → 非 URP flat 结构。
    let missing = r#"<html><script>var x=[{"kcm":"A","id":{"skxq":1}}]</script></html>"#;
    assert!(!find_anchors(missing, &NoParsers).contains(&"new-urp-array".to_string()));
}

#[test]
fn urp_flat_array_frame_select_ok() {
    let html = r#"<html><script>window.schedule=[{"kcm":"A","cxjc":2,"id":{"skxq":1,"skjc":1,"skzc":"101"}}];</script></html>"#;
    let snaps = FrameSnapshotList {
        url: "https://example.edu/timetable".to_string(),
        declared_max_depth: 0,
        frames: vec![snap(
            Some("(top)"),
            None,
            0,
            &[],
            Some(html.to_string()),
            None,
        )],
    };
    let r = select_best_frame(&snaps, 8, None, &NoParsers);
    assert_eq!(r.status, FrameCaptureStatus::Ok);
    assert_eq!(r.html, html);
}

// ---------- 老 QZ 结构锚 (接缝驱动) ----------

#[test]
fn old_qz_structural_anchor_requires_parser_confirmation() {
    let html = "<html><body><table id='1-1-2'></table></body></html>";
    let no = NoParsers;
    assert!(!find_anchors(html, &no).contains(&"old-qz-structural".to_string()));
    let yes = MarkerParsers {
        markers: vec![],
        old_qz_marker: Some("1-1-2"),
    };
    assert!(find_anchors(html, &yes).contains(&"old-qz-structural".to_string()));
    // 无 id 形态 → 即便解析器愿意也不进该分支。
    let plain = "<html><body>text</body></html>";
    let yes2 = MarkerParsers {
        markers: vec![],
        old_qz_marker: Some("text"),
    };
    assert!(!find_anchors(plain, &yes2).contains(&"old-qz-structural".to_string()));
}

// ---------- 就绪检查结果级 ----------

#[test]
fn parsed_courses_ready_despite_stale_loading_decorations() {
    let mut r = webview_no_response_result();
    r.status = FrameCaptureStatus::Ok;
    r.course_count = 1;
    r.html = "<div id='kblist_table'>loading</div><script>courses</script>".to_string();
    for retry in 0..=3 {
        assert_eq!(check_result(&r, retry), Readiness::Ready);
    }
}

#[test]
fn expired_sessions_bypass_delayed_page_retries() {
    let mut r = webview_no_response_result();
    r.status = FrameCaptureStatus::SessionExpired;
    r.html = "<div id='kbgrid_table_0'>loading</div>".to_string();
    assert_eq!(check_result(&r, 0), Readiness::Ready);
}

// ---------- captureWithRetry 决策 ----------

#[test]
fn retry_step_delay_then_give_up_upgrades_status() {
    let mut r = webview_no_response_result();
    r.status = FrameCaptureStatus::WrongPage;
    r.html = "<html><head></head><body></body></html>".to_string();
    assert_eq!(
        capture_with_retry_step(&r, 0),
        RetryAction::RetryAfterMs(1500)
    );
    assert_eq!(CAPTURE_RETRY_INTERVAL_MS, 1500);
    match capture_with_retry_step(&r, 3) {
        RetryAction::Done(done) => {
            assert_eq!(done.status, FrameCaptureStatus::IframeNavPending);
            assert_eq!(done.retry_count, 3);
            assert!(done.diagnostic_hint.contains("重试 3 次"));
        }
        other => panic!("expected Done, got {other:?}"),
    }
    // 非空壳的延迟容器耗尽 → CONTAINER_EMPTY_AFTER_DELAY。
    let mut delayed = webview_no_response_result();
    delayed.html = fixture("iframe-nested/zf_delayed_kbcontainer.html");
    match capture_with_retry_step(&delayed, 3) {
        RetryAction::Done(done) => {
            assert_eq!(done.status, FrameCaptureStatus::ContainerEmptyAfterDelay);
        }
        other => panic!("expected Done, got {other:?}"),
    }
}

// ---------- captureOnce 注入 JS 与解包 ----------

#[test]
fn capture_script_appends_depth_and_thu_replaces_outerhtml_read() {
    let js = capture_script(None);
    assert!(js.ends_with("(8);"));
    assert_eq!(CAPTURE_MAX_DEPTH, 8);
    assert!(js.contains("win.document.documentElement.outerHTML"));
    assert!(js.contains("function walk(win, depth, path, out)"));
    assert!(js.contains("var tags = ['frame','iframe'];"));
    assert!(js.contains("out.push(snap(win, '(top)', win.location.href, 0, []));"));
    let thu = capture_script(Some("thu"));
    assert!(thu.ends_with("(8);"));
    assert!(!thu.contains("html = win.document.documentElement.outerHTML;"));
    assert!(thu.contains("[name=p_xnxq]"));
    assert!(thu.contains("semester snapshot mismatch"));
}

#[test]
fn unwrap_capture_response_handles_json_string_literal_and_null() {
    assert!(unwrap_capture_response(None).is_none());
    assert!(unwrap_capture_response(Some("")).is_none());
    assert!(unwrap_capture_response(Some("null")).is_none());
    // evaluateJavascript 双层: JSON 字符串字面量先解一层。
    let inner = r#"{"ok":true,"url":"https://x.edu/","depth":8,"frames":[{"name":"(top)","src":null,"depth":0,"path":[],"html":"<html>t</html>","blocked":""}]}"#;
    let quoted = serde_json::to_string(inner).unwrap();
    let parsed = unwrap_capture_response(Some(&quoted)).unwrap();
    assert_eq!(parsed.url, "https://x.edu/");
    assert_eq!(parsed.frames.len(), 1);
    // wry 回调直接给 JSON 对象文本, 不套引号 — 同样可解。
    let direct = unwrap_capture_response(Some(inner)).unwrap();
    assert_eq!(direct.frames.len(), 1);
}

#[test]
fn no_response_result_matches_baseline_shape() {
    let r = webview_no_response_result();
    assert_eq!(r.status, FrameCaptureStatus::WrongPage);
    assert_eq!(r.diagnostic_hint, "WebView 未返回响应");
    assert_eq!(r.selected_frame_path, None);
    assert_eq!(r.html, "");
}

// ---------- blocked 帧名回退 ----------

#[test]
fn blocked_frame_name_falls_back_to_src_tail_then_unknown() {
    let snaps = list(vec![
        snap(
            None,
            Some("https://a.edu/path/menu.html"),
            1,
            &["(top)"],
            None,
            Some("a.edu"),
        ),
        snap(None, None, 1, &["(top)"], None, Some("b.edu")),
    ]);
    let blocked = find_blocked_frames(&snaps);
    assert_eq!(
        blocked,
        vec!["menu.html@a.edu".to_string(), "unknown@b.edu".to_string()]
    );
}

// ---------- optstring-microfix: frames 三类 null 安卓 API35 生产面 ----------
// CAPTURE_FRAMES_JS 对跨域 frame 显式写 name/src/html=null(基线
// JwWebViewLoginScreen.kt:2637/2644/2661); 安卓 optString 对显式 null 返回
// "null" → ifBlank 不触发。对位 JwWebViewFrameCapture.kt:87-113 fromJson。

#[test]
fn android_frames_name_src_html_null_become_literal_null_text() {
    let parsed = FrameSnapshotList::from_json(
        r#"{"ok":true,"url":"u","depth":1,"frames":[
            {"name":null,"src":null,"depth":1,"path":["(top)"],"html":null,"blocked":""}]}"#,
    );
    assert_eq!(1, parsed.frames.len());
    assert_eq!(
        Some("null".to_string()),
        parsed.frames[0].frame_name,
        "name=null → Some(\"null\"); JVM 面 None"
    );
    assert_eq!(
        Some("null".to_string()),
        parsed.frames[0].frame_src,
        "src=null → \"null\"; JVM 面 None"
    );
    assert_eq!(
        Some("null".to_string()),
        parsed.frames[0].outer_html,
        "html=null → outerHTML=\"null\" 视为可达; JVM 面 None 不可达"
    );
    assert_eq!(None, parsed.frames[0].blocked_domain, "blocked 空串仍 None");
}

#[test]
fn android_frames_null_html_counts_as_reachable_in_select_best_frame() {
    // selectBestFrame 分支对位基线 JwWebViewFrameCapture.kt:87-113 的
    // outerHTML 可达判定: 唯一 frame html=null 时安卓视为可达 → WrongPage
    // 带选中路径与 "null" html; JVM 面不可达 → reach 空 → "页面无可读 frame"。
    let snaps = FrameSnapshotList::from_json(
        r#"{"ok":true,"url":"https://x.edu/","depth":1,"frames":[
            {"name":"main","src":"https://x.edu/f","depth":1,"path":["(top)"],"html":null,"blocked":""}]}"#,
    );
    let r = select_best_frame(&snaps, 8, None, &NoParsers);
    assert_eq!(FrameCaptureStatus::WrongPage, r.status);
    assert_eq!(
        Some(vec!["(top)".to_string(), "main".to_string()]),
        r.selected_frame_path,
        "可达 frame 被选中; JVM 面 reach 空 → None"
    );
    assert_eq!("null", r.html);
    assert_eq!(
        "当前页面未检测到课表容器", r.diagnostic_hint,
        "JVM 面 reach 空 → 页面无可读 frame"
    );
}

// ---- vts-fold: frames fromJson 安卓口径收口 ----
// 基线 JwWebViewFrameCapture.kt:87-113; getString(path j) 数字元素
// Double.toString 保留 .0(容器 numberToString 折整, 两面判别)。

// path 元素 Double: getString → String.valueOf(Double) = Double.toString,
// "1.0"/"1.0E21"/"-0.0"(serde 面 1.0→"1.0" 同, 但 1e21→"1e21" 红)。
#[test]
fn android_frames_path_double_elements_use_double_to_string() {
    let json = r#"{"ok":true,"url":"u","depth":1,"frames":[{"name":"a","src":"s","depth":1,"path":[1.0,1e21,-0.0,7],"html":"h","blocked":""}]}"#;
    let parsed = FrameSnapshotList::from_json(json);
    assert_eq!(
        vec![
            "1.0".to_string(),
            "1.0E21".to_string(),
            "-0.0".to_string(),
            "7".to_string()
        ],
        parsed.frames[0].parent_path,
        "path Double 标量 getString=Double.toString: 1e21→1.0E21(serde 面 1e21 红)"
    );
}

// path 元素容器: getString → toString 插入序紧凑 JSON(键序/数字/quote 判别)。
#[test]
fn android_frames_path_container_elements_use_insertion_order_to_string() {
    let json = r#"{"ok":true,"url":"u","depth":1,"frames":[{"name":"a","src":"s","depth":1,"path":[{"z":1.0,"a":"p/q"},[1,"a/b"]],"html":"h","blocked":""}]}"#;
    let parsed = FrameSnapshotList::from_json(json);
    assert_eq!(
        vec![
            r#"{"z":1,"a":"p\/q"}"#.to_string(),
            r#"[1,"a\/b"]"#.to_string()
        ],
        parsed.frames[0].parent_path,
        "path 容器 getString=toString: z 前 a 后插入序, numberToString, '/' 转义"
    );
}

// name/src 容器: optString → toString 插入序(CAPTURE_FRAMES_JS 生产面
// name/src 恒字符串或 null, 容器属外部脏 JSON 可达面)。
#[test]
fn android_frames_name_container_opt_string_insertion_order() {
    let json = r#"{"ok":true,"url":"u","depth":1,"frames":[{"name":{"z":1,"a":2},"src":"s","depth":1,"path":[],"html":"h","blocked":""}]}"#;
    let parsed = FrameSnapshotList::from_json(json);
    assert_eq!(
        Some(r#"{"z":1,"a":2}"#.to_string()),
        parsed.frames[0].frame_name,
        "name 容器 → toString 插入序(serde 字母序 a 前 z 后, 红)"
    );
}

// 构造词法: 安卓 JSONObject(json) 拒对象尾逗号(→ 空树), 尾部垃圾容忍;
// 原 jw JVM strict_value 双向偏差(尾逗号接受/尾部垃圾拒绝)。
#[test]
fn android_frames_constructor_rejects_object_trailing_comma_tolerates_garbage() {
    let bad = r#"{"ok":true,"url":"u","depth":1,"frames":[{"name":"a","src":"s","depth":1,"path":[],"html":"h","blocked":"",}]}"#;
    assert!(
        FrameSnapshotList::from_json(bad).frames.is_empty(),
        "对象尾逗号安卓构造 JSONException → 空树; JVM 面接受出帧"
    );
    let garbage = r#"{"ok":true,"url":"u","depth":1,"frames":[{"name":"a","src":"s","depth":1,"path":[],"html":"h","blocked":""}]} 尾部垃圾"#;
    let parsed = FrameSnapshotList::from_json(garbage);
    assert_eq!(1, parsed.frames.len(), "尾部垃圾安卓构造容忍 → 正常出帧");
    assert_eq!("u", parsed.url);
}
