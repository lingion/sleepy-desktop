//! host-runtime 义务 6: detectProtocolFromUrl / detectProtocolFromHtml /
//! detectProtocol 组合判型 + hitFeatures 宿主移植契约。
//! 基线 JwImportViewModel.kt:150-152(URL 入口 isBlank+lowercase),
//! :159(html), :165-170(组合: URL 命中直返否则 HTML), :327-487(URL 判型链
//! 逐条), :493-591(HTML 判型链), :597-606(extractTitle), :611-645(hitFeatures)。
//! 用例逐字对位 JwProtocolDetectionUnitTest.kt 26 例。

use sleepy_app::jw_login::protocol_detect::{
    detect_protocol, detect_protocol_from_html, detect_protocol_from_url,
    detect_protocol_hit_features, extract_title,
};

fn fixture(name: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/jw_fixtures/detection-pages/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

// ============ URL 层边界 ============

#[test]
fn url_with_qz_substring_but_jwglxt_path_is_zf_new_not_qz() {
    assert_eq!(
        detect_protocol_from_url("https://qzu.example.edu.cn/jwglxt/xtgl/login_slogin.html"),
        Some("zf_new".to_string())
    );
    assert_eq!(
        detect_protocol("", Some("https://qz.example.edu.cn/jwglxt/")),
        Some("zf_new".to_string())
    );
}

#[test]
fn ieas_kbcx_url_wins_over_generic_zf_new_kbcx_marker() {
    assert_eq!(
        detect_protocol_from_url("https://jwxt.buaa.edu.cn:7001/ieas2.1/kbcx/queryGrkb"),
        Some("qz_ieas".to_string())
    );
}

#[test]
fn byxt_buaa_routes_to_neu_family_including_bare_host() {
    assert_eq!(
        detect_protocol_from_url("https://byxt.buaa.edu.cn/jwapp/sys/homeapp/index.do"),
        Some("neu".to_string())
    );
    assert_eq!(
        detect_protocol_from_url("https://byxt.buaa.edu.cn/jwapp/sys/homeapp/home/index.html"),
        Some("neu".to_string())
    );
    assert_eq!(
        detect_protocol_from_url("https://byxt.buaa.edu.cn/"),
        Some("neu".to_string())
    );
}

#[test]
fn jwxt_buaa_old_ieas_entries_stay_qz_ieas() {
    assert_eq!(
        detect_protocol_from_url("https://jwxt.buaa.edu.cn:7001/ieas2.1"),
        Some("qz_ieas".to_string())
    );
    assert_eq!(
        detect_protocol_from_url("https://jwxt-7001.e2.buaa.edu.cn/ieas2.1/kbcx/queryGrkb"),
        Some("qz_ieas".to_string())
    );
}

#[test]
fn ucas_person_schedule_url_selects_ucas() {
    assert_eq!(
        detect_protocol_from_url("https://xkgo.ucas.ac.cn:3000/course/personSchedule"),
        Some("ucas".to_string())
    );
}

#[test]
fn xtgl_without_trailing_slash_hits_zf_new() {
    assert_eq!(
        detect_protocol_from_url("https://jwgl.example.edu.cn/xtgl"),
        Some("zf_new".to_string())
    );
    assert_eq!(
        detect_protocol_from_url("http://115.236.84.158/xtgl"),
        Some("zf_new".to_string())
    );
    assert_eq!(
        detect_protocol_from_url("https://jwgl.example.edu.cn/xtgl/"),
        Some("zf_new".to_string())
    );
}

#[test]
fn bare_urp_host_no_longer_pins_urp_new() {
    assert_eq!(
        detect_protocol_from_url("https://urp.cqupt.edu.cn/courseTable/show"),
        None
    );
    assert_eq!(
        detect_protocol_from_url("https://urpjw.example.edu.cn/some/path"),
        None
    );
}

#[test]
fn xkaction_do_hits_old_urp_with_case_normalization() {
    assert_eq!(
        detect_protocol_from_url("https://222.194.15.1/xkAction.do?actionType=6"),
        Some("urp".to_string())
    );
    assert_eq!(
        detect_protocol_from_url("https://BKJW.EXAMPLE.EDU.CN/XKACTION.DO"),
        Some("urp".to_string())
    );
}

#[test]
fn jxd_without_trailing_slash_hits_qz() {
    assert_eq!(
        detect_protocol_from_url("http://jwxt.lyu.edu.cn/jxd"),
        Some("qz".to_string())
    );
    assert_eq!(
        detect_protocol_from_url("http://jwxt.lyu.edu.cn/jxd/"),
        Some("qz".to_string())
    );
}

#[test]
fn jxd_not_hit_by_other_substrings() {
    assert_eq!(
        detect_protocol_from_url("https://example.edu.cn/jxdvanced"),
        None
    );
    assert_eq!(
        detect_protocol_from_url("https://myjxd.example.edu.cn/"),
        None
    );
}

#[test]
fn xskbcx_aspx_not_absorbed_by_xskbcx_cx() {
    assert_eq!(
        detect_protocol_from_url("https://jw.usts.edu.cn/xskbcx.aspx"),
        Some("zf".to_string())
    );
    assert_eq!(
        detect_protocol_from_url("https://jwgl.example.edu.cn/jwglxt/kbcx/xskbcx_cxXsKb.html"),
        Some("zf_new".to_string())
    );
}

#[test]
fn cas_gateway_urls_return_null() {
    assert_eq!(
        detect_protocol_from_url(
            "https://cas.example.edu.cn/authserver/login?service=https%3A%2F%2Fjwgl.example.edu.cn%2Fjwglxt"
        ),
        None
    );
    assert_eq!(
        detect_protocol_from_url("https://sso.example.edu.cn/cas/login"),
        None
    );
}

#[test]
fn blank_url_returns_null() {
    assert_eq!(detect_protocol_from_url(""), None);
    assert_eq!(detect_protocol_from_url("   "), None);
}

#[test]
fn bare_school_hosts_return_null_for_html_fallback() {
    assert_eq!(detect_protocol_from_url("http://jwgl.sdust.edu.cn/"), None);
    assert_eq!(detect_protocol_from_url("https://jwc.lyu.edu.cn/"), None);
}

#[test]
fn chaoxing_tenant_domains_detect_chaoxing_including_webvpn_rewrite() {
    assert_eq!(
        detect_protocol_from_url("https://hbut.jw.chaoxing.com/admin"),
        Some("chaoxing".to_string())
    );
    assert_eq!(
        detect_protocol_from_url("http://ynzi.fanya.chaoxing.com/portal/index!utp"),
        Some("chaoxing".to_string())
    );
    assert_eq!(
        detect_protocol_from_url(
            "https://tju.webvpn.tju.edu.cn/http/68747470732f2f/hbut.jw.chaoxing.com/admin"
        ),
        Some("chaoxing".to_string())
    );
}

#[test]
fn chaoxing_aggregate_and_reverse_splice_domains_not_misdetected() {
    assert_eq!(
        detect_protocol_from_url("https://chaoxing.com/mooc-enc/video"),
        None
    );
    assert_eq!(
        detect_protocol_from_url("https://jw.chaoxing.example.org/login"),
        None
    );
    assert_eq!(
        detect_protocol_from_url("https://notjw.chaoxing.com.cn/x"),
        None
    );
    assert_eq!(
        detect_protocol_from_url("https://mirrorjw.chaoxing.com.net/portal"),
        None
    );
}

// ============ HTML 层边界 ============

#[test]
fn bnuz_login_viewstate_not_absorbed_by_old_zf() {
    assert_eq!(
        detect_protocol_from_html(&fixture("bnuz-es-login.html")),
        Some("bnuz".to_string())
    );
}

#[test]
fn old_zf_login_viewstate_detects_zf() {
    assert_eq!(
        detect_protocol_from_html(&fixture("zf-old-login.html")),
        Some("zf".to_string())
    );
}

#[test]
fn bnuz_plus_default2_same_page_goes_zf() {
    let html = "<html><head><title>欢迎使用正方教务管理系统</title></head>\n\
        <body><form action=\"default.aspx\"><input name=\"__VIEWSTATE\"/></form>\n\
        <!-- deprecated: default2.aspx --></body></html>";
    assert_eq!(detect_protocol_from_html(html), Some("zf".to_string()));
}

#[test]
fn url_layer_wins_over_html_layer() {
    let html = "<html><head><title>混合特征</title>\n\
        <link rel=\"stylesheet\" href=\"/zftal-ui-v5-1.0.2/assets/css/zftal-ui.css\">\n\
        <input type=\"hidden\" name=\"__VIEWSTATE\" value=\"...\"/></head>\n\
        <body>正方软件股份有限公司 版本 V-8.0.0</body></html>";
    assert_eq!(
        detect_protocol(
            html,
            Some("https://example.edu.cn/jwglxt/xtgl/login_slogin.html")
        ),
        Some("zf_new".to_string())
    );
    assert_eq!(
        detect_protocol(html, Some("https://jw.example.edu.cn/xskbcx.aspx")),
        Some("zf".to_string())
    );
}

#[test]
fn cas_gateway_html_returns_null() {
    assert_eq!(
        detect_protocol_from_html(&fixture("cas-gateway.html")),
        None
    );
}

#[test]
fn blank_html_returns_null() {
    assert_eq!(detect_protocol_from_html(""), None);
    assert_eq!(detect_protocol_from_html("   "), None);
    assert_eq!(detect_protocol_from_html("<html></html>"), None);
}

#[test]
fn combined_both_layers_null_returns_null() {
    assert_eq!(
        detect_protocol(
            &fixture("cas-gateway.html"),
            Some("https://cas.example.edu.cn/authserver/login?service=foo")
        ),
        None
    );
}

// ============ 诊断 API ============

#[test]
fn hit_features_returns_all_matched_fingerprints() {
    let html = "<html><head><title>教学管理信息服务平台</title>\n\
        <link href=\"/zftal-ui-v5-1.0.2/x.css\"/></head>\n\
        <body>__VIEWSTATE __VIEWSTATE 正方软件股份有限公司</body></html>";
    let hits = detect_protocol_hit_features(html);
    assert!(hits.contains(&"zftal-ui-".to_string()));
    assert!(hits.contains(&"title:教学管理信息服务平台".to_string()));
    assert!(hits.contains(&"__VIEWSTATE".to_string()));
    assert!(hits.len() >= 3);
}

#[test]
fn hit_features_empty_for_fingerprintless_html() {
    assert!(detect_protocol_hit_features("<html></html>").is_empty());
}

// ============ extractTitle 直断言 (:597-606) ============

#[test]
fn extract_title_window_trim_and_missing_forms() {
    assert_eq!(
        extract_title("<html><head><title>  标题  </title></head></html>"),
        "标题"
    );
    assert_eq!(extract_title("<TITLE>x</TiTlE>"), "x");
    assert_eq!(extract_title("<html></html>"), "");
    assert_eq!(extract_title("<title"), "");
    assert_eq!(extract_title("<title>no close"), "");
}

// ============ webvpn 重写子链 (:337-364, 基线链内序逐字) ============

#[test]
fn webvpn_rewrite_subchain_anchors_and_null_fallthrough() {
    // courseTableForStd 全小写字面量 → classic_eams (置于 nuit 之前)。
    assert_eq!(
        detect_protocol_from_url(
            "https://x.webvpn.x.edu.cn/http/68747470732f2f/a.edu.cn/courseTableForStd"
        ),
        Some("classic_eams".to_string())
    );
    assert_eq!(
        detect_protocol_from_url("https://jwgl.webvpn.nbcc.cn/whatever"),
        None // 无 courseTableForStd 不命中; .webvpn. 分支其余锚也不含
    );
    assert_eq!(
        detect_protocol_from_url("https://vpn.x.edu.cn/http/68747470732f2f/jw.nuit.edu.cn/x"),
        Some("nuit".to_string())
    );
    assert_eq!(
        detect_protocol_from_url("https://vpn.x.edu.cn/webvpn/i.kust.edu.cn/x"),
        Some("kust".to_string())
    );
    assert_eq!(
        detect_protocol_from_url("https://vpn.x.edu.cn/webvpn/x/jwapp/sys/x"),
        Some("wisedu".to_string())
    );
    // webvpn 重写跳过 ⑦-⑩: jwglxt 仍命中(链内), es.bnuz host 锚不查。
    assert_eq!(
        detect_protocol_from_url("https://vpn.x.edu.cn/webvpn/x/jwglxt/kb"),
        Some("zf_new".to_string())
    );
    assert_eq!(
        detect_protocol_from_url("https://vpn.x.edu.cn/webvpn/es.bnuz.edu.cn/x"),
        None
    );
}

// ============ 基线链其余分支逐锚 (:366-487) ============

#[test]
fn url_chain_remaining_anchors_verbatim() {
    let cases: &[(&str, Option<&str>)] = &[
        ("https://jw.nuit.edu.cn/portal", Some("nuit")),
        ("https://i.kust.edu.cn/x", Some("kust")),
        ("https://kmust.edu.cn/x", Some("kust")),
        ("https://zhjwxk.cic.tsinghua.edu.cn/xk", Some("thu")),
        ("https://zhjwxk.cic.tsinghua.edu.cn", Some("thu")),
        ("https://jw.example.edu.cn/jwapp/sys/x", Some("wisedu")),
        (
            "https://jw.example.edu.cn/edu/lesson/std/timetable",
            Some("classic_eams"),
        ),
        (
            "https://jxglstu.hfut.edu.cn/eams5-student/for-std/course-table",
            Some("eams5"),
        ),
        ("https://jw.example.edu.cn/for-std", Some("eams5")),
        ("https://jw.ahu.edu.cn/x", Some("eams5")),
        ("https://jwxt.cumtb.edu.cn/x", Some("eams5")),
        ("https://my.cqu.edu.cn/", Some("cqu")),
        ("https://my.cqu.edu.cn.en/x", None),
        ("https://yhxt.swjtu.edu.cn/api", Some("yethan")),
        ("https://yjspy.xju.edu.cn/x", Some("xju_post")),
        ("https://xju.edu.cn/x", None),
        ("https://jw.example.edu.cn/default2.aspx", Some("zf")),
        ("https://jw.example.edu.cn/jsxsd/xskb", Some("qz")),
        ("https://jw.example.edu.cn/Logon.do", Some("qz")),
        ("https://jw.example.edu.cn/verifycode.servlet", Some("qz")),
        (
            "https://jw.example.edu.cn/thisSemesterCurriculum",
            Some("urp_new"),
        ),
        ("https://jw.example.edu.cn/courseSelect/x", Some("urp_new")),
        (
            "https://jw.example.edu.cn/ajaxStudentSchedule",
            Some("urp_new"),
        ),
        ("https://jw.example.edu.cn/xsgrkbcx", Some("cf")),
        ("https://jw.example.edu.cn/new/xskb", Some("cf")),
        ("https://jxfw.gdut.edu.cn/x", Some("cf")),
        ("https://zhjw.smu.edu.cn/x", Some("cf")),
        ("https://jxgl.wyu.edu.cn/x", Some("cf")),
        ("https://jw.hbmu.edu.cn/x", Some("cf")),
        (
            "https://jw.example.edu.cn/new/student/xsgrkb",
            Some("cf_new"),
        ),
        ("https://jw.example.edu.cn/xsd/pkgl/x", Some("chaoxing")),
        ("https://jw.example.edu.cn/xsd", Some("chaoxing")),
        ("https://jw.example.edu.cn/queryKbForGrdb", Some("chaoxing")),
        ("https://jw.example.edu.cn/sdpkkbList", Some("chaoxing")),
        ("https://elective.pku.edu.cn/x", Some("pku")),
        ("https://iaaa.pku.edu.cn/x", Some("pku")),
        ("https://es.bnuz.edu.cn/x", Some("bnuz")),
        ("https://kdjw.hnust.edu.cn/x", Some("hnust")),
        ("https://xxjw.hnust.edu.cn/x", Some("hnust")),
        ("https://jwgl.nepu.edu.cn/x", Some("hnust")),
        ("https://jw.example.edu.cn/jwtottxuxsysb/x", Some("zf_new")),
    ];
    for (url, want) in cases {
        assert_eq!(detect_protocol_from_url(url).as_deref(), *want, "{url}");
    }
}

// ============ HTML 链其余分支逐锚 (:493-591) ============

#[test]
fn html_chain_remaining_anchors_verbatim() {
    let cases: &[(&str, Option<&str>)] = &[
        ("<html><body>zftal-ui-v5</body></html>", Some("zf_new")),
        ("<title>教学管理信息服务平台</title>", Some("zf_new")),
        ("<html>login_slogin.html</html>", Some("zf_new")),
        (
            "<html><title>统一身份认证</title><body>csrfToken</body></html>",
            Some("zf_new"),
        ),
        ("<html>ASP.NET_SessionId</html>", Some("zf")),
        ("<html>CheckCode.aspx</html>", Some("zf")),
        ("<html>/framework/x.js</html>", Some("qz")),
        ("<html>qzdatasoft.com</html>", Some("qz")),
        ("<title>强智科技</title>", Some("qz")),
        ("<title>教学一体化服务平台</title>", Some("qz")),
        ("<html>randomcode</html>", Some("qz")),
        ("<html>classDateAndPlace</html>", Some("nuit")),
        ("<html>queryAWeekSchedule</html>", Some("kust")),
        ("<html>resultsJsonArr</html>", Some("kust")),
        ("<html>/jwapp/sys/x</html>", Some("wisedu")),
        (
            "<html>authserver/login execution=abc</html>",
            Some("wisedu"),
        ),
        ("<html>/js/sm3/x.js</html>", Some("urp_new")),
        ("<html>sm3web.js</html>", Some("urp_new")),
        ("<html>URPNova</html>", Some("urp_new")),
        ("<html>/js/login/login.js</html>", Some("urp_new")),
        ("<html>getCalendarWeekDatas</html>", Some("cf_new")),
        ("<html>ntsscalendar</html>", Some("cf_new")),
        ("<html>displayTag</html>", Some("urp")),
        ("<html>/checkCode</html>", Some("urp")),
        ("<html>/js/xkAction.js</html>", Some("urp")),
        ("<html>乘方教务</html>", Some("cf")),
        ("<html>乘方科技</html>", Some("cf")),
        ("<html>/new/validatecode</html>", Some("cf")),
        ("<html>Powered by ChaoXing</html>", Some("chaoxing")),
        ("<html>超星综合教务管理系统</html>", Some("chaoxing")),
        ("<html>iaaa.pku.edu.cn</html>", Some("pku")),
        ("<html>pku.edu.cn</html>", Some("pku")),
        ("<title>北京大学选课系统</title>", Some("pku")),
        ("<html>oauth.jsp appid=x</html>", Some("pku")),
        ("<html>syllabus elective</html>", Some("pku")),
        ("<html>es.bnuz.edu.cn</html>", Some("bnuz")),
        ("<html>hnust.cn</html>", Some("hnust")),
        ("<html>form-new-hnkjdx</html>", Some("hnust")),
        ("<html>nothing here</html>", None),
    ];
    for (html, want) in cases {
        assert_eq!(detect_protocol_from_html(html).as_deref(), *want, "{html}");
    }
}

#[test]
fn html_new_urp_super_needs_skzc_kcm_and_flat_schema() {
    // 仅 skzc+kcm 字面存在但无 flat 结构 → 落 urp_new(/js/sm3 缺席时继续链)。
    let no_schema = "<html>\"skzc\" \"kcm\" /js/sm3/x</html>";
    assert_eq!(
        detect_protocol_from_html(no_schema),
        Some("urp_new".to_string())
    );
    // flat 数组结构齐备 → new_urp_super 先于 urp_new。
    let flat = "<html><script>var d=[{\"kcm\":\"高数\",\"id\":{\"skzc\":\"11\"}}];</script>\"skzc\" \"kcm\" /js/sm3/x</html>";
    assert_eq!(
        detect_protocol_from_html(flat),
        Some("new_urp_super".to_string())
    );
}
