//! host-followup 义务 1: JwProtocolDetectionTest.kt (基线 b356e2349) 参数化
//! 70 case 逐 case 对位, 外加夹具逐文件遍历。
//!
//! 70 case = url 23 + webvpn 21 + html 19 + fp 7, 每 case 的 url/html 输入与
//! 两层期望逐字抄录自基线参数化表; 夹具一律从
//! tests/fixtures/android/jw_fixtures/ 读取, 不在测试里内嵌 HTML。
//! 组合判型语义对位基线测试体: URL 层命中则 URL 结果, 否则 HTML 层, 否则 null。
//!
//! 遍历腿:
//! - detection-pages 逐 html 文件 (22 个), 期望来源 = 同名 expected.json 的
//!   _fingerprint.expectedProtocol (unknown 记 null); 无指纹时回落到 70 case 表;
//!   两者都无时只锁双层组合一致且结果可为 null 或已注册协议。
//! - fp-url-confusion 逐文件 (7 个), URL 来自 case.json inputUrl (缺失回落 70
//!   case 表), 期望逐字以基线 70 case 表为准: case.json 的
//!   expected.detectProtocolFromUrl 记录的是 T6 之前语义 (如 xtgl-no-slash 写
//!   null 而基线 T6 期望 zf_new), 只做 inputUrl 存在性对账, 不拿它覆盖基线。
//! - webvpn-urls 逐 txt (21 个), 期望优先取同名 case.json 的
//!   expected.detectProtocolFromUrlAfterT6 首 token (null 记 null), 无 case.json
//!   的 qz 三形态回落 70 case 表; 两源都可用时互相交叉对账。

use std::path::{Path, PathBuf};

use sleepy_app::jw_login::protocol_detect::{
    detect_protocol, detect_protocol_from_html, detect_protocol_from_url,
};

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/android/jw_fixtures")
}

fn fixture(rel: &str) -> String {
    let full = fixture_root().join(rel);
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {}: {e}", full.display()))
}

/// 参数化表一行。name = 基线 case 名, url/html = 输入, expected_* = 两层期望。
struct Case {
    name: &'static str,
    url: Option<&'static str>,
    html: Option<&'static str>,
    expected_from_url: Option<&'static str>,
    expected_from_html: Option<&'static str>,
}

const fn url_case(name: &'static str, url: &'static str, expected: Option<&'static str>) -> Case {
    Case {
        name,
        url: Some(url),
        html: None,
        expected_from_url: expected,
        expected_from_html: None,
    }
}

const fn html_case(name: &'static str, html: &'static str, expected: Option<&'static str>) -> Case {
    Case {
        name,
        url: None,
        html: Some(html),
        expected_from_url: None,
        expected_from_html: expected,
    }
}

const fn url_html_case(
    name: &'static str,
    url: &'static str,
    html: &'static str,
    expected_from_url: Option<&'static str>,
    expected_from_html: Option<&'static str>,
) -> Case {
    Case {
        name,
        url: Some(url),
        html: Some(html),
        expected_from_url,
        expected_from_html,
    }
}

const DP: &str = "detection-pages";
const FP: &str = "adversarial/fp-url-confusion";
const WV: &str = "adversarial/webvpn-urls";

/// 基线 JwProtocolDetectionTest.kt:40-201, 70 行逐字。
const CASES: [Case; 70] = [
    // 1. URL 正样本 (21)
    url_case("url.wisedu.jwapp", "https://jwgl.hrbeu.edu.cn/jwapp/sys/wdkb/modules/xskcb/xskcb.do", Some("wisedu")),
    url_case("url.zfnew.jwglxt", "http://jwgl.sjzc.edu.cn/jwglxt/xtgl/login_slogin.html", Some("zf_new")),
    url_case("url.zfnew.xtgl-no-slash", "https://jwgl.example.edu.cn/xtgl", Some("zf_new")),
    url_case("url.zfnew.xtgl-slash", "http://jwgl.hebtu.edu.cn/xtgl/", Some("zf_new")),
    url_case("url.zfnew.kbcx", "https://jwgl.example.edu.cn/jwglxt/kbcx/xskbcx_cxXsKb.html?gnmkdm=N2151", Some("zf_new")),
    url_case("url.zf.default2", "https://jw.usts.edu.cn/default2.aspx", Some("zf")),
    url_case("url.zf.xskbcx-aspx", "https://jw.usts.edu.cn/xskbcx.aspx", Some("zf")),
    url_case("url.qz.jsxsd", "http://jiaowu.tjutcm.edu.cn/jsxsd/xskb/xskb_list.do", Some("qz")),
    url_case("url.qz.jxd-no-slash", "http://jwxt.lyu.edu.cn/jxd", Some("qz")),
    url_case("url.qz.logon", "http://jwgl.sdust.edu.cn/Logon.do?method=logon", Some("qz")),
    url_case("url.qz.verifycode", "http://jwgl.sdust.edu.cn/verifycode.servlet", Some("qz")),
    url_case("url.urp.xkaction", "https://bkjw.example.edu.cn/xkAction.do?actionType=6", Some("urp")),
    url_case("url.urpnew.thisSemester", "https://jwxt.imu.edu.cn/student/courseSelect/thisSemesterCurriculum/ajaxStudentSchedule/callback", Some("urp_new")),
    url_case("url.urpnew.courseSelect", "https://urpjw.example.edu.cn/courseSelect", Some("urp_new")),
    url_case("url.cf.gdut", "https://jxfw.gdut.edu.cn/xsgrkbcx!xsAllKbList.action", Some("cf")),
    url_case("url.cf.smu", "https://zhjw.smu.edu.cn/new/xskb/list", Some("cf")),
    url_case("url.pku.elective", "https://elective.pku.edu.cn/elective2008/syllabusV2/", Some("pku")),
    url_case("url.bnuz.es", "https://es.bnuz.edu.cn/default.aspx", Some("bnuz")),
    url_case("url.hnust.kdjw", "http://kdjw.hnust.cn:8080/kdjw", Some("hnust")),
    url_case("url.hnust.kdjw-edu", "https://kdjw.hnust.edu.cn/", Some("hnust")),
    url_case("url.hnust.xxjw-edu", "https://xxjw.hnust.edu.cn/", Some("hnust")),
    // 2. HTML 正样本 detection-pages (18)
    html_case("html.wisedu.login", "detection-pages/wisedu-login.html", Some("wisedu")),
    html_case("html.zfnew.login", "detection-pages/zf-new-login.html", Some("zf_new")),
    html_case("html.zf.login", "detection-pages/zf-old-login.html", Some("zf")),
    html_case("html.qz.login", "detection-pages/qz-base-login.html", Some("qz")),
    html_case("html.urpnew.login", "detection-pages/urp-new-login.html", Some("urp_new")),
    html_case("html.urp.login", "detection-pages/urp-old-login.html", Some("urp")),
    html_case("html.cf.login", "detection-pages/cf-chengfang-login.html", Some("cf")),
    html_case("html.pku.login", "detection-pages/pku-elective-login.html", Some("pku")),
    html_case("html.bnuz.login", "detection-pages/bnuz-es-login.html", Some("bnuz")),
    html_case("html.zfnew.kblist", "detection-pages/zf-new-xskbcx-kblist.html", Some("zf_new")),
    html_case("html.zfnew.kbgrid", "detection-pages/zf-new-kbgrid-view.html", Some("zf_new")),
    html_case("html.zf.blacktab", "detection-pages/zf-old-xskbcx-blacktab.html", Some("zf")),
    html_case("html.zf.courses", "detection-pages/zf-old-xskbcx-courses.html", Some("zf")),
    html_case("html.qz.xskb", "detection-pages/qz-base-xskb-courses.html", Some("qz")),
    html_case("html.urpnew.courses", "detection-pages/urp-new-schedule-courses.html", Some("urp_new")),
    html_case("html.bnuz.table1", "detection-pages/bnuz-es-table1.html", Some("bnuz")),
    html_case("html.cf.kbxx", "detection-pages/cf-chengfang-kbxx-empty.html", Some("cf")),
    html_case("html.pku.datagrid", "detection-pages/pku-elective-datagrid.html", Some("pku")),
    // 3. fp-url-confusion 7 负样本
    url_html_case(
        "fp.cas-gateway",
        "https://cas.example.edu.cn/authserver/login?service=https://jwgl.example.edu.cn/jwglxt/xtgl/login_slogin.html",
        "adversarial/fp-url-confusion/cas-authserver-gateway.html",
        None,
        None,
    ),
    url_html_case(
        "fp.qzu-subdomain-jwglxt-wins",
        "https://qzu.example.edu.cn/jwglxt/xtgl/login_slogin.html",
        "adversarial/fp-url-confusion/qzu-subdomain-portal.html",
        Some("zf_new"),
        Some("zf_new"),
    ),
    url_html_case(
        "fp.urp-old-displaytag",
        "https://urp.cqupt.edu.cn/courseTable/show",
        "adversarial/fp-url-confusion/urp-old-displaytag.html",
        None,
        Some("urp"),
    ),
    url_html_case(
        "fp.default2-and-jwglxt-precedence",
        "https://jwgl.example.edu.cn/jwglxt/kbcx/xskbcx_cxXsKb.html?from=default2.aspx&gnmkdm=N2151",
        "adversarial/fp-url-confusion/default2-and-jwglxt.html",
        Some("zf_new"),
        Some("zf_new"),
    ),
    url_html_case(
        "fp.xskbcx-aspx-old",
        "https://jw.usts.edu.cn/xskbcx.aspx",
        "adversarial/fp-url-confusion/xskbcx-aspx-old.html",
        Some("zf"),
        Some("zf"),
    ),
    url_html_case(
        "fp.xskbcx-cxxskb-new",
        "https://jwgl.example.edu.cn/jwglxt/kbcx/xskbcx_cxXsKb.html?gnmkdm=N2151",
        "adversarial/fp-url-confusion/xskbcx-cxxskb-new.html",
        Some("zf_new"),
        Some("zf_new"),
    ),
    url_html_case(
        "fp.xtgl-no-slash",
        "https://jwgl.example.edu.cn/xtgl",
        "adversarial/fp-url-confusion/xtgl-no-slash.html",
        Some("zf_new"),
        Some("zf_new"),
    ),
    // 4. webvpn 21 形态 (15 路径重写 + 2 南开 + 6 无 URL 指纹)
    url_case("webvpn.zfold-webhost", "https://webvpn.example.edu.cn/webvpn/jw.example.edu.cn/xskbcx.aspx", Some("zf")),
    url_case("webvpn.zfnew-webhost", "https://webvpn.example.edu.cn/webvpn/jwgl.example.edu.cn/jwglxt/kbcx/xskbcx_cxXsgrkb.html?gnmkdm=N2151", Some("zf_new")),
    url_case("webvpn.zfnew-httphex", "https://webvpn.example.edu.cn/http/7f3a9c/jwglxt/kbcx/xskbcx_cxXsgrkb.html?gnmkdm=N2151", Some("zf_new")),
    url_case("webvpn.zfnew-hexhost", "https://http-jwgl-example-edu-cn-80.webvpn.example.edu.cn/jwglxt/kbcx/xskbcx_cxXsgrkb.html?gnmkdm=N2151", Some("zf_new")),
    url_case("webvpn.qz-webhost", "https://webvpn.example.edu.cn/webvpn/jwxt.example.edu.cn/jsxsd/xskb/xskb_list.do", Some("qz")),
    url_case("webvpn.qz-httphex", "https://webvpn.example.edu.cn/http/c41d07/jwxt.example.edu.cn/jsxsd/xskb/xskb_list.do", Some("qz")),
    url_case("webvpn.qz-hexhost", "https://http-jwxt-example-edu-cn-80.webvpn.example.edu.cn/jsxsd/xskb/xskb_list.do", Some("qz")),
    url_case("webvpn.wisedu-webhost", "https://webvpn.example.edu.cn/webvpn/jwgl.example.edu.cn/jwapp/sys/wdkb/modules/xskcb/xskcb.do", Some("wisedu")),
    url_case("webvpn.wisedu-httphex", "https://webvpn.example.edu.cn/http/9c1b2d/jwapp/sys/wdkb/modules/xskcb/xskcb.do", Some("wisedu")),
    url_case("webvpn.urpnew-webhost", "https://webvpn.example.edu.cn/webvpn/urpjw.example.edu.cn/student/courseSelect/thisSemesterCurriculum/ajaxStudentSchedule/callback", Some("urp_new")),
    url_case("webvpn.urpnew-httphex", "https://webvpn.example.edu.cn/http/5e9a83/student/courseSelect/thisSemesterCurriculum/ajaxStudentSchedule/callback", Some("urp_new")),
    url_case("webvpn.urpold-webhost", "https://webvpn.example.edu.cn/webvpn/bkjw.example.edu.cn/xkAction.do?actionType=6", Some("urp")),
    url_case("webvpn.urpold-httphex", "https://webvpn.example.edu.cn/http/8d2f6a/xkAction.do?actionType=6", Some("urp")),
    url_case("webvpn.nbcc-q1-hex-classic-eams", "https://webvpn.nbcc.edu.cn/https/77726476706e69737468656265737421fae0469069276d52681887e2965720367f1df6/eams/courseTableForStd.action", Some("classic_eams")),
    url_case("webvpn.nbcc-q2-direct-classic-eams", "https://jwgl.webvpn.nbcc.cn/eams/courseTableForStd.action", Some("classic_eams")),
    url_case("url.nankai-course-table-direct-classic-eams", "https://eamis.nankai.edu.cn/eams/courseTableForStd.action", Some("classic_eams")),
    url_case("url.nankai-root-null", "https://eamis.nankai.edu.cn/", None),
    url_case("webvpn.cf-webhost-null", "https://webvpn.example.edu.cn/webvpn/jxfw.example.edu.cn/xsgrkbcx!xsAllKbList.action", None),
    url_case("webvpn.cf-httphex-null", "https://webvpn.example.edu.cn/http/e55b19/xsgrkbcx!xsAllKbList.action", None),
    url_case("webvpn.pku-webhost-null", "https://webvpn.example.edu.cn/webvpn/elective.pku.edu.cn/elective2008/", None),
    url_case("webvpn.pku-httphex-null", "https://webvpn.example.edu.cn/http/3a7c50/elective2008/", None),
    url_case("webvpn.bnuz-webhost-null", "https://webvpn.example.edu.cn/webvpn/es.bnuz.edu.cn/default.aspx", None),
    url_case("webvpn.bnuz-httphex-null", "https://webvpn.example.edu.cn/http/6f0d84/default.aspx", None),
    // 5. CAS 网关 HTML 单独负样本
    html_case("html.cas-gateway-null", "detection-pages/cas-gateway.html", None),
];

fn owned(opt: Option<&str>) -> Option<String> {
    opt.map(str::to_string)
}

/// 基线测试体逐行对位: url 非空测 URL 层, htmlFile 非空测 HTML 层, 再测组合层。
fn assert_case(case: &Case) {
    assert!(
        case.url.is_some() || case.html.is_some(),
        "[{}] 缺少判型输入: {}",
        case.name,
        case.name
    );
    if let Some(url) = case.url {
        assert_eq!(
            owned(case.expected_from_url),
            detect_protocol_from_url(url),
            "[{}] URL 层判型",
            case.name
        );
    }
    let html = case.html.map(fixture);
    if let Some(html) = html.as_deref() {
        assert_eq!(
            owned(case.expected_from_html),
            detect_protocol_from_html(html),
            "[{}] HTML 层判型",
            case.name
        );
    }
    let effective = detect_protocol(html.as_deref().unwrap_or(""), case.url);
    let expected = case.expected_from_url.or(case.expected_from_html);
    assert_eq!(owned(expected), effective, "[{}] 组合判型", case.name);
}

fn section(prefix: &str) -> Vec<&'static Case> {
    CASES
        .iter()
        .filter(|c| c.name.starts_with(prefix))
        .collect()
}

#[test]
fn android_detection_matrix_url_section_matches_baseline() {
    let cases = section("url.");
    assert_eq!(23, cases.len(), "url 23 case");
    for case in cases {
        assert_case(case);
    }
}

#[test]
fn android_detection_matrix_webvpn_section_matches_baseline() {
    // 基线第 4 段共 23 行: webvpn.* 21 行 + url.nankai 2 行。
    // 计数真源按名字前缀: url.nankai 两行归 url 段 23 (21 正样本 + 2 南开),
    // webvpn.* 21 行在此断言, 两段合计不重不漏。
    let cases = section("webvpn.");
    assert_eq!(21, cases.len(), "webvpn 21 case");
    assert_eq!(2, section("url.nankai").len(), "南开两行归 url 段");
    for case in cases {
        assert_case(case);
    }
}

#[test]
fn android_detection_matrix_html_section_matches_baseline() {
    let cases = section("html.");
    assert_eq!(19, cases.len(), "html 19 case");
    for case in cases {
        assert_case(case);
    }
}

#[test]
fn android_detection_matrix_fp_section_matches_baseline() {
    let cases = section("fp.");
    assert_eq!(7, cases.len(), "fp 7 case");
    for case in cases {
        assert_case(case);
    }
}

#[test]
fn android_detection_matrix_total_is_seventy_cases() {
    assert_eq!(70, CASES.len());
    let mut names: Vec<&str> = CASES.iter().map(|c| c.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(70, names.len(), "case 名唯一");
}

// ---------- 夹具逐文件遍历 ----------

fn read_dir_sorted(dir: &Path, ext: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("目录 {}: {e}", dir.display()))
        .map(|entry| entry.expect("dir entry").path())
        .filter(|p| p.extension().and_then(|e| e.to_str()) == Some(ext))
        .collect();
    out.sort();
    out
}

fn rel_of(path: &Path) -> String {
    let root = fixture_root();
    path.strip_prefix(&root)
        .unwrap_or_else(|e| panic!("{} 不在夹具根内: {e}", path.display()))
        .to_string_lossy()
        .replace('\\', "/")
}

/// expected.json 的 _fingerprint.expectedProtocol; 文件无指纹/字段空 → None 之外
/// 还需区分「无指纹」, 用 Option<Option<String>>: 外层 none = 无指纹。
fn expected_protocol_of_expected_json(path: &Path) -> Option<Option<String>> {
    let text = std::fs::read_to_string(path).ok()?;
    let root: serde_json::Value = serde_json::from_str(&text).ok()?;
    let fp = root.get("_fingerprint")?;
    let raw = fp
        .get("expectedProtocol")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if raw.trim().is_empty() {
        return Some(None);
    }
    Some(if raw == "unknown" {
        None
    } else {
        Some(raw.to_string())
    })
}

/// case.json 的某个 expected 字段首 token; "null ..." 记 null。
fn case_json_token(path: &Path, key: &str) -> Option<Option<String>> {
    let text = std::fs::read_to_string(path).ok()?;
    let root: serde_json::Value = serde_json::from_str(&text).ok()?;
    let raw = root.get("expected")?.get(key)?.as_str()?;
    let token = raw.split_whitespace().next().unwrap_or("");
    if token.is_empty() || token == "null" {
        Some(None)
    } else {
        Some(Some(token.to_string()))
    }
}

fn case_by_html(rel: &str) -> Option<&'static Case> {
    CASES.iter().find(|c| c.html == Some(rel))
}

fn case_by_url(url: &str) -> Option<&'static Case> {
    CASES.iter().find(|c| c.url == Some(url))
}

#[test]
fn android_detection_pages_every_html_file_is_traversed() {
    let dir = fixture_root().join(DP);
    let files = read_dir_sorted(&dir, "html");
    assert_eq!(22, files.len(), "detection-pages html 22 个");
    let mut asserted = 0usize;
    let mut from_expected_json = 0usize;
    let mut from_matrix = 0usize;
    let mut uncovered = 0usize;
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let rel = rel_of(&path);
        let html = std::fs::read_to_string(&path).unwrap();
        let actual_html = detect_protocol_from_html(&html);
        let expected_file = dir.join(name.replace(".html", ".expected.json"));
        let matrix = case_by_html(&rel);
        let expected = match expected_protocol_of_expected_json(&expected_file) {
            Some(e) => {
                from_expected_json += 1;
                if let Some(case) = matrix {
                    assert_eq!(
                        e,
                        owned(case.expected_from_html),
                        "[{name}] expected.json 与 70 case 表 HTML 期望一致"
                    );
                }
                e
            }
            None => {
                if let Some(case) = matrix {
                    from_matrix += 1;
                    owned(case.expected_from_html)
                } else {
                    // 无指纹也无 70 case 表对照的文件 (wisedu-xskcb-empty /
                    // zf-new-xskbcx-missing-fields / zf-old-xskbcx-empty): 只锁
                    // 双层一致与协议可路由性, 不凭空造期望 (基线参数化表同样
                    // 没有覆盖它们, expected.json 也无 _fingerprint)。
                    let combined = detect_protocol(&html, None);
                    assert_eq!(
                        actual_html, combined,
                        "[{name}] 无期望文件: 组合层与 HTML 层一致"
                    );
                    if let Some(ty) = combined.as_deref() {
                        assert!(
                            sleepy_jw::catalog::supports(Some(ty)),
                            "[{name}] HTML 层判型必须是已注册协议或 null, got {ty}"
                        );
                    }
                    uncovered += 1;
                    asserted += 1;
                    continue;
                }
            }
        };
        assert_eq!(
            expected, actual_html,
            "[{name}] detection-pages 逐文件 HTML 判型"
        );
        assert_eq!(
            expected,
            detect_protocol(&html, None),
            "[{name}] detection-pages 逐文件组合判型"
        );
        asserted += 1;
    }
    assert_eq!(22, asserted, "逐文件断言数覆盖全部 html");
    // 至少 10 个文件有 expected.json 指纹 (与基线矩阵测试的下限同源), 其余由 70 case 表支撑。
    assert!(
        from_expected_json >= 10,
        "expected.json 指纹文件过少: {from_expected_json}"
    );
    assert_eq!(
        22,
        from_expected_json + from_matrix + uncovered,
        "所有文件要么有指纹, 要么在 70 case 表, 要么落入无期望一致性腿"
    );
}

#[test]
fn android_fp_url_confusion_every_file_is_traversed() {
    let dir = fixture_root().join(FP);
    let files = read_dir_sorted(&dir, "html");
    assert_eq!(7, files.len(), "fp-url-confusion html 7 个");
    let case_jsons = read_dir_sorted(&dir, "json");
    assert_eq!(
        6,
        case_jsons.len(),
        "case.json 6 个 (qzu 无 case.json, 由 70 case 表持有)"
    );
    let mut asserted = 0usize;
    for path in files {
        let rel = rel_of(&path);
        let case = case_by_html(&rel).unwrap_or_else(|| panic!("{rel} 不在 70 case 表"));
        // case.json 存在时必须与表内 URL 逐字一致; 期望值以基线表为准。
        let case_json = dir.join(
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .replace(".html", ".case.json"),
        );
        if case_json.exists() {
            let text = std::fs::read_to_string(&case_json).unwrap();
            let root: serde_json::Value = serde_json::from_str(&text).unwrap();
            let input_url = root["inputUrl"].as_str().unwrap();
            assert_eq!(
                Some(input_url),
                case.url,
                "[{}] case.json inputUrl 与表一致",
                case.name
            );
            let html_file = root["htmlFile"].as_str();
            assert_eq!(
                Some(path.file_name().unwrap().to_string_lossy().as_ref()),
                html_file,
                "[{}] case.json htmlFile 指向本文件",
                case.name
            );
        }
        assert_case(case);
        asserted += 1;
    }
    assert_eq!(7, asserted);
}

#[test]
fn android_webvpn_urls_every_txt_file_is_traversed() {
    let dir = fixture_root().join(WV);
    let files = read_dir_sorted(&dir, "txt");
    assert_eq!(21, files.len(), "webvpn-urls txt 21 个");
    let mut asserted = 0usize;
    let mut from_case_json = 0usize;
    let mut from_matrix = 0usize;
    for path in files {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let url = std::fs::read_to_string(&path).unwrap().trim().to_string();
        assert!(!url.is_empty(), "[{name}] txt 含 URL");
        let actual = detect_protocol_from_url(&url);
        let from_json = case_json_token(
            &path.with_extension("case.json"),
            "detectProtocolFromUrlAfterT6",
        );
        let matrix = case_by_url(&url);
        let expected = match from_json {
            Some(e) => {
                from_case_json += 1;
                if let Some(case) = matrix {
                    assert_eq!(
                        e,
                        owned(case.expected_from_url),
                        "[{name}] case.json 与 70 case 表 URL 期望一致"
                    );
                }
                e
            }
            None => {
                let case = matrix.unwrap_or_else(|| {
                    panic!("[{name}] 无 case.json 也不在 70 case 表, 无法确定期望")
                });
                from_matrix += 1;
                owned(case.expected_from_url)
            }
        };
        assert_eq!(expected, actual, "[{name}] webvpn-urls 逐 txt URL 判型");
        // 组合判型: 无 HTML 时 URL 命中即返回, 否则 null (与基线 detectProtocol 同)。
        assert_eq!(
            expected,
            detect_protocol("", Some(&url)),
            "[{name}] webvpn-urls 逐 txt 组合判型"
        );
        asserted += 1;
    }
    assert_eq!(21, asserted);
    assert_eq!(21, from_case_json + from_matrix);
}
