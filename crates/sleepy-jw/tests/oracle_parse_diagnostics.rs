//! jw-5 oracle: JwParseDiagnosticsTest.kt(b356e2349)9 测试逐字搬入。
//! classify 为 JwParseDiagnostics.kt(:83-237)新译入 diagnostics.rs;
//! Category 复用 draft::DiagCategory(既有映射面), Result 补全
//! attempts/matched_features/course_count/user_message 四面。
//! 夹具根 jw_fixtures/detection-pages 与 jw_fixtures/adversarial。

use sleepy_jw::catalog::School;
use sleepy_jw::diagnostics::{classify, DiagFullResult};
use sleepy_jw::draft::DiagCategory;

fn school_lyu() -> School {
    let mut s = School::new(
        "L",
        "临沂大学",
        "http://jwgl.lyu.edu.cn/jwglxt",
        Some("zf_new"),
    );
    s.sort_key_full = "linyidaxue".to_string();
    s
}

fn school_qz() -> School {
    let mut s = School::new(
        "H",
        "哈工程",
        "http://jw.hrbeu.edu.cn/jsxsd/",
        Some("qz_crazy"),
    );
    s.sort_key_full = "haerbin".to_string();
    s
}

fn fixture(name: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/jw_fixtures/detection-pages/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn adv_fixture(group: &str, name: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/jw_fixtures/adversarial/{group}/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn run(html: &str, url: &str, school: &School) -> DiagFullResult {
    classify(html, url, Some(school), &[])
}

// 基线: session expired 502 login page detected as SESSION_EXPIRED。
#[test]
fn session_expired_login_page_detected() {
    let html = adv_fixture("login-expired", "zf_new_fetch_expired_returns_login.html");
    let diag = run(&html, "https://jw.example.edu.cn/jwglxt/", &school_lyu());
    assert_eq!(
        DiagCategory::SessionExpired,
        diag.category,
        "会话过期页应判为 SESSION_EXPIRED"
    );
    assert_eq!(0, diag.course_count, "0 课");
    assert!(
        diag.matched_features
            .iter()
            .any(|f| ["login_slogin", "登录", "captcha", "viewstate"].contains(&f.as_str())),
        "应命中登录页指纹: {:?}",
        diag.matched_features
    );
    assert!(
        !diag.user_message.to_lowercase().contains("jsessionid"),
        "userMessage 不得含学号/cookie"
    );
    assert!(
        !diag.user_message.to_lowercase().contains("<html"),
        "userMessage 不得含完整 HTML"
    );
    assert!(
        diag.user_message.contains("登录") || diag.user_message.contains("会话"),
        "userMessage 应给出登录提示"
    );
}

// 基线: qiangzhi login page Logon_do classified as SESSION_EXPIRED。
#[test]
fn qiangzhi_logon_login_classified_session_expired() {
    let html = adv_fixture("login-expired", "qz_sdust_logon_login.html");
    let diag = run(&html, "http://jwgl.sdust.edu.cn/", &school_qz());
    assert_eq!(DiagCategory::SessionExpired, diag.category);
    assert!(
        diag.matched_features.contains(&"logon".to_string()),
        "logon 路径应被命中"
    );
}

// 基线: blank html with no table container classified as NO_TABLE_CONTAINER。
#[test]
fn blank_html_no_container_classified() {
    let html = adv_fixture("image-table", "blank_no_table.html");
    let diag = run(&html, "https://jw.example.edu.cn/", &school_lyu());
    assert_eq!(
        DiagCategory::NoTableContainer,
        diag.category,
        "无任何容器 → NO_TABLE_CONTAINER"
    );
    assert!(diag.matched_features.contains(&"no_container".to_string()));
}

// 基线: image cell zf table with img only classified as IMAGE_OR_EMPTY_CELLS。
#[test]
fn image_cell_zf_table_classified_image_or_empty() {
    let html = adv_fixture("image-table", "zf_image_cell.html");
    let diag = run(
        &html,
        "https://jw.example.edu.cn/xskbcx.aspx",
        &school_lyu(),
    );
    assert_eq!(
        DiagCategory::ImageOrEmptyCells,
        diag.category,
        "图片课表应判 IMAGE_OR_EMPTY_CELLS"
    );
    assert!(
        diag.matched_features.contains(&"img_in_table".to_string()),
        "应含 img_in_table 标签"
    );
}

// 基线: empty semester page with explicit empty marker classified as EMPTY_SEMESTER。
#[test]
fn empty_semester_explicit_marker_classified() {
    let html = adv_fixture("empty-semester", "unknown_protocol_all_parsers_empty.html");
    let diag = run(&html, "https://jw.example.edu.cn/", &school_lyu());
    assert_eq!(
        DiagCategory::EmptySemester,
        diag.category,
        "含'尚未产生课表数据'应判 EMPTY_SEMESTER"
    );
}

// 基线: header without per-row node classified as HEADER_NO_NODE。
#[test]
fn header_without_node_classified_header_no_node() {
    // 构造: 容器在(Table1)但无任何 "第N节" 行头, 无 img, 无空课声明
    let html = r#"<html><body><table id="Table1"><tr><td>课程</td></tr></table></body></html>"#;
    let diag = run(html, "https://jw.example.edu.cn/xskbcx.aspx", &school_lyu());
    assert_eq!(
        DiagCategory::HeaderNoNode,
        diag.category,
        "容器在但无行头 → HEADER_NO_NODE"
    );
}

// 基线: pku elective datagrid classified correctly for PKU school。
#[test]
fn pku_elective_datagrid_classified_correctly() {
    let html = fixture("pku-elective-datagrid.html");
    let mut pku = School::new("B", "北京大学", "https://elective.pku.edu.cn", Some("pku"));
    pku.sort_key_full = "beida".to_string();
    let diag = run(&html, "https://elective.pku.edu.cn/", &pku);
    assert!(
        diag.matched_features.contains(&"datagrid".to_string()),
        "PKU datagrid 容器命中"
    );
    assert_ne!(
        DiagCategory::WrongProtocol,
        diag.category,
        "PKU 学校不应判 WRONG_PROTOCOL"
    );
}

// 基线: wrong protocol detected when school type qz but page has Table1。
#[test]
fn wrong_protocol_qz_school_sees_zf_table1() {
    let html = adv_fixture("cross-fp-parsers", "zf_old_table1_into_newzf.html");
    let diag = run(&html, "https://jw.example.edu.cn/xskbcx.aspx", &school_qz());
    assert_eq!(
        DiagCategory::WrongProtocol,
        diag.category,
        "qz 学校看到 zf 容器 → WRONG_PROTOCOL"
    );
    assert!(
        diag.user_message.contains("不一致") || diag.user_message.contains("切换"),
        "userMessage 应提及协议不一致"
    );
}

// 基线: userMessage never contains sensitive data across all fixtures。
#[test]
fn user_message_never_contains_sensitive_data() {
    let mut bnuz = School::new("B", "北师珠", "http://es.bnuz.edu.cn", Some("bnuz"));
    bnuz.sort_key_full = "beishizhu".to_string();
    let mut pku = School::new("B", "北大", "https://elective.pku.edu.cn", Some("pku"));
    pku.sort_key_full = "beida".to_string();
    let fixtures: Vec<(String, School)> = vec![
        (
            adv_fixture("login-expired", "wisedu_cas_login_expired.html"),
            school_lyu(),
        ),
        (
            adv_fixture("login-expired", "bnuz_es_default_login.html"),
            bnuz,
        ),
        (
            adv_fixture("login-expired", "pku_iaaa_login_redirect.html"),
            pku,
        ),
        (
            adv_fixture("image-table", "qz_image_cell.html"),
            school_qz(),
        ),
    ];
    let patterns = [
        fancy_regex::Regex::new(r"(?i)(sessionid|csrf|token|cookie)").unwrap(),
        fancy_regex::Regex::new(r"(?i)<html|<body|<script").unwrap(),
        fancy_regex::Regex::new(r"(?i)password").unwrap(),
    ];
    for (html, school) in &fixtures {
        let diag = classify(html, &school.url, Some(school), &[]);
        for p in &patterns {
            let hit = p.is_match(&diag.user_message).unwrap();
            let brief: String = diag.user_message.chars().take(50).collect();
            assert!(
                !hit,
                "[{}] userMessage 不应含敏感数据: {brief}",
                school.name
            );
        }
    }
}
