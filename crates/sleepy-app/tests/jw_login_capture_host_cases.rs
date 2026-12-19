//! host-runtime 义务 9: jw-3 记档宿主帧遍历用例落位。
//! 基线 (b356e2349):
//! - JwZfRoundTwoCaptureTest.kt 4 例: shouldUseZfNewFetch 裸 /kbcx/、
//!   QZ 2024 tooltip 帧候选 OK、现代空应用表无锚、Table6/table_tb 入候选;
//! - HfutIssue25UrlEntryTest.kt 12 例: EAMS5 URL 锚 6 + 门户/相近串反例 3
//!   + 采集包实锤 3(HTML 零指纹 / 全 parser 0 课 / 周切片 JSON 防幻影);
//! - JwClassicEamsParserTest.kt:488-505 nbcc 移动 SPA 壳判型 null +
//!   锚零命中 + 单帧裁决 WRONG_PAGE。
//!   判型/帧遍历/registry 消费面均已由本批 6a/6b 与 jw 批落位, 本文件只锁用例。

use sleepy_app::jw_login::config::should_use_zf_new_fetch;
use sleepy_app::jw_login::frames::{
    find_anchors, select_best_frame, FrameCaptureStatus, FrameSnapshotList,
};
use sleepy_app::jw_login::parsers_wiring::RegistryFrameParsers;
use sleepy_app::jw_login::protocol_detect::{detect_protocol_from_html, detect_protocol_from_url};

fn fixture(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn single_frame(url: &str, html: &str) -> FrameSnapshotList {
    let json = serde_json::json!({
        "ok": true, "url": url, "depth": 8,
        "frames": [{
            "name": "(top)", "src": url, "depth": 0, "path": [], "html": html, "blocked": ""
        }],
    });
    FrameSnapshotList::from_json(&json.to_string())
}

// ============ JwZfRoundTwoCaptureTest 4 例 ============

#[test]
fn bare_kbcx_path_reaches_the_existing_zf_json_collector() {
    assert!(should_use_zf_new_fetch(
        Some("zf_new"),
        "https://jw.example.edu.cn/kbcx/xskbcx_cxXskbcxIndex.html?gnmkdm=N2151"
    ));
}

#[test]
fn qz_2024_tooltip_page_enters_the_frame_candidates() {
    let html = "<table><tr><td>上午</td><td name='kbDataTd'><ul><li class='qz-toolitiplists'>\n\
        <div class='qz-tooltipContent-title'>离散数学</div>\n\
        <div class='qz-tooltipContent-detailitem'>老师：陈老师</div>\n\
        <div class='qz-tooltipContent-detailitem'>地点：理科楼305</div>\n\
        <div class='qz-tooltipContent-detailitem'>时间：1-4周[1-2节]</div>\n\
        </li></ul></td></tr></table>";
    let snaps = single_frame("https://jw.example.edu.cn/", html);
    let r = select_best_frame(&snaps, 8, None, &RegistryFrameParsers::new());
    assert_eq!(r.status, FrameCaptureStatus::Ok);
}

#[test]
fn modern_empty_application_table_cannot_claim_a_timetable_anchor() {
    let html = "<table class='el-table__header'><tr><th><div>姓名</div></th></tr></table>\
        <table class='el-table__body'><tr><td><div class='cell' style='text-align: center;'>测试</div></td></tr></table>";
    assert!(find_anchors(html, &RegistryFrameParsers::new()).is_empty());
}

#[test]
fn class_table_six_and_nested_table_tb_enter_the_frame_candidates() {
    for id in ["Table6", "table_tb"] {
        let html = format!("<table id='{id}'><tr><td>课表</td></tr></table>");
        assert!(
            !find_anchors(&html, &RegistryFrameParsers::new()).is_empty(),
            "{id}"
        );
    }
}

// ============ HfutIssue25UrlEntryTest 12 例 ============

#[test]
fn hfut_eams5_course_table_url_detects_eams5() {
    assert_eq!(
        detect_protocol_from_url("https://jxglstu.hfut.edu.cn/eams5-student/for-std/course-table"),
        Some("eams5".to_string())
    );
}

#[test]
fn hfut_jxglstu_bare_host_detects_eams5() {
    assert_eq!(
        detect_protocol_from_url("https://jxglstu.hfut.edu.cn"),
        Some("eams5".to_string())
    );
}

#[test]
fn ahu_supwisdom_short_prefix_url_detects_eams5() {
    assert_eq!(
        detect_protocol_from_url("https://jw.ahu.edu.cn/student/for-std/course-table"),
        Some("eams5".to_string())
    );
}

#[test]
fn cumtb_supwisdom_short_prefix_url_detects_eams5() {
    assert_eq!(
        detect_protocol_from_url("https://jwxt.cumtb.edu.cn/student/for-std/course-table"),
        Some("eams5".to_string())
    );
}

#[test]
fn for_std_path_on_unknown_host_detects_eams5() {
    assert_eq!(
        detect_protocol_from_url("https://unknown-supwisdom.edu.cn/student/for-std/course-table"),
        Some("eams5".to_string())
    );
}

#[test]
fn for_std_path_without_trailing_slash_detects_eams5() {
    assert_eq!(
        detect_protocol_from_url("https://jw.ahu.edu.cn/student/for-std"),
        Some("eams5".to_string())
    );
}

#[test]
fn hfut_portal_home_url_is_not_eams5_anchor() {
    assert_eq!(detect_protocol_from_url("https://one.hfut.edu.cn/"), None);
}

#[test]
fn forum_standard_path_is_not_eams5() {
    assert_eq!(
        detect_protocol_from_url("https://example.com/forum-standard"),
        None
    );
}

#[test]
fn webvpn_rewrite_keeps_host_anchors_invisible_for_eams5() {
    assert_eq!(
        detect_protocol_from_url(
            "https://webvpn.example.edu.cn/http/77726476706e697374/student/for-std/course-table"
        ),
        None
    );
    assert_eq!(
        detect_protocol_from_url(
            "https://jxglstu.webvpn.example.edu.cn/eams5-student/for-std/course-table"
        ),
        None
    );
}

#[test]
fn issue25_portal_home_fixture_has_no_protocol_fingerprint() {
    let html = fixture("jw/fixtures/eams5/hfut-portal-home-issue25.sample.html");
    assert_eq!(
        detect_protocol_from_html(&html),
        None,
        "门户 SPA 壳不得被 HTML 层误判为任何协议"
    );
}

#[test]
fn issue25_portal_home_fixture_yields_zero_courses_across_all_parsers() {
    let html = fixture("jw/fixtures/eams5/hfut-portal-home-issue25.sample.html");
    let (courses, _) = sleepy_jw::registry::select_best(&html, None);
    assert_eq!(
        courses.len(),
        0,
        "门户页喂任何 parser 都必须是 0 课 (issue #25 实际失败形态)"
    );
}

#[test]
fn issue25_portal_course_timetable_json_is_not_parseable_as_eams5() {
    let json = fixture("jw/fixtures/eams5/hfut-portal-course-timetable-issue25.sample.json");
    let courses = sleepy_jw::parsers::eams5::generate(&json);
    assert_eq!(
        courses.len(),
        0,
        "门户周切片 JSON 不得被 EAMS5 parser 解析出课 (防幻影导入)"
    );
    assert!(
        json.contains("\"kcmc\"") && json.contains("\"skjc\"") && json.contains("\"cxjc\""),
        "fixture 必须保留门户 API 真实字段名 (kcmc/skjc/cxjc), 否则脱敏时丢了证据价值"
    );
}

// ============ nbcc 移动 SPA 壳 (JwClassicEamsParserTest:488-505) ============

#[test]
fn nbcc_mobile_spa_shell_types_null_zero_anchors_wrong_page() {
    let shell = fixture("jw/fixtures/classic_eams/nbcc-mobile-spa-shell.html");
    assert_eq!(
        detect_protocol_from_html(&shell),
        None,
        "判型层: HTML 级零命中 → null 走兜底"
    );
    assert!(
        find_anchors(&shell, &RegistryFrameParsers::new()).is_empty(),
        "SPA 壳不得命中任何容器锚"
    );
    let snaps = single_frame("https://webvpn.nbcc.edu.cn/", &shell);
    let r = select_best_frame(&snaps, 8, None, &RegistryFrameParsers::new());
    assert_eq!(
        r.status,
        FrameCaptureStatus::WrongPage,
        "无锚非登录壳必须 WRONG_PAGE 清晰失败, 绝不落伪成功"
    );
}
