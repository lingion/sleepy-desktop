//! issue #25 host-runtime 义务: typed URL 回映射学校目录条目
//! (SchoolDomainMatchTest.kt 直译子集, 不含 registrableDomain 的两条——
//! 那两条已由 `jw_login::config::registrable_domain` 的既有测试覆盖,
//! 这里不重复)。另补 `looks_like_url`/`normalize_url` 的正反例。

use sleepy_app::jw_login::domain_match::{
    looks_like_url, match_school, normalize_url, selections_for_url,
};
use sleepy_jw::catalog::School;

fn school(sort_key: &str, name: &str, url: &str, ty: Option<&str>) -> School {
    let mut s = School::new(sort_key, name, url, ty);
    s.catalog_id = format!("{sort_key}_{name}");
    s
}

fn load_catalog() -> Vec<School> {
    sleepy_jw::catalog::parse_schools_json(include_str!("../../sleepy-jw/assets/schools.json"))
        .expect("schools.json 应能解析")
}

#[test]
fn looks_like_url_accepts_protocol_prefixed_input() {
    assert!(looks_like_url("https://one.hfut.edu.cn/"));
    assert!(looks_like_url("  http://example.com  "));
}

#[test]
fn looks_like_url_accepts_bare_single_level_domain() {
    assert!(looks_like_url("example.com"));
    assert!(looks_like_url("example.com/path"));
    assert!(looks_like_url("example.com:8080"));
}

#[test]
fn looks_like_url_rejects_bare_multi_level_subdomain_without_protocol() {
    // 安卓现状: 不带协议的多级子域(没有协议前缀)不判成网址,
    // 只认一级点号。本条照搬, 不放宽。
    assert!(!looks_like_url("jw.example.edu.cn"));
}

#[test]
fn looks_like_url_accepts_ipv4_with_optional_port_and_path() {
    assert!(looks_like_url("192.168.1.1"));
    assert!(looks_like_url("192.168.1.1:8080/path"));
}

#[test]
fn looks_like_url_rejects_plain_text() {
    assert!(!looks_like_url(""));
    assert!(!looks_like_url("not a url at all"));
}

#[test]
fn normalize_url_keeps_existing_protocol_and_adds_https_otherwise() {
    assert_eq!(normalize_url("http://a.example"), "http://a.example");
    assert_eq!(normalize_url("https://a.example"), "https://a.example");
    assert_eq!(normalize_url("  a.example  "), "https://a.example");
}

#[test]
fn hfut_portal_url_maps_to_hfut_catalog_entry() {
    let hfut = match_school("https://one.hfut.edu.cn/", &load_catalog())
        .expect("one.hfut.edu.cn 应映射到合肥工业大学目录条目");
    assert_eq!(hfut.name, "合肥工业大学");
    assert_eq!(hfut.ty.as_deref(), Some("eams5"));
    assert_eq!(
        hfut.url,
        "https://jxglstu.hfut.edu.cn/eams5-student/for-std/course-table"
    );
}

#[test]
fn subdomain_forms_all_map_to_hfut() {
    let catalog = load_catalog();
    for host in [
        "https://cas.hfut.edu.cn/cas/login",
        "https://jxglstu.hfut.edu.cn",
        "https://www.hfut.edu.cn",
    ] {
        assert_eq!(match_school(host, &catalog).unwrap().name, "合肥工业大学");
    }
}

#[test]
fn ahu_portal_subdomain_maps_to_ahu_catalog_entry() {
    let ahu = match_school("https://one.ahu.edu.cn/", &load_catalog())
        .expect("one.ahu.edu.cn 应映射到安徽大学目录条目 (同类失败形态预防)");
    assert_eq!(ahu.name, "安徽大学");
    assert_eq!(ahu.ty.as_deref(), Some("eams5"));
}

#[test]
fn webvpn_rewritten_urls_are_excluded_from_domain_mapping() {
    let catalog = load_catalog();
    assert!(
        match_school(
            "https://webvpn.hfut.edu.cn/http/77726476706e697374/eams5-student/for-std/course-table",
            &catalog
        )
        .is_none(),
        "WebVPN 路径重写 host 不可见, 禁映射"
    );
    assert!(match_school(
        "https://webvpn.hfut.edu.cn/webvpn/jxglstu.hfut.edu.cn/eams5-student",
        &catalog
    )
    .is_none());
    assert!(match_school(
        "https://jxglstu.webvpn.whatever.edu.cn/eams5-student/for-std/course-table",
        &catalog
    )
    .is_none());
}

#[test]
fn pending_or_legacy_entries_are_not_matched() {
    let catalog = vec![school("X", "某待适配大学", "", None)];
    assert!(match_school("https://portal.example.edu.cn/", &catalog).is_none());
}

#[test]
fn supported_entry_without_url_is_not_matched() {
    let catalog = vec![school("X", "无URL大学", "", None)];
    assert!(match_school("https://portal.example.edu.cn/", &catalog).is_none());
}

#[test]
fn unknown_domain_returns_none() {
    assert!(match_school(
        "https://portal.someother-university.edu.cn/",
        &load_catalog()
    )
    .is_none());
}

#[test]
fn blank_host_returns_none() {
    let catalog = load_catalog();
    assert!(match_school("", &catalog).is_none());
    assert!(match_school("not a url at all", &catalog).is_none());
}

#[test]
fn sibling_undergraduate_and_graduate_entries_never_use_first_match_fallback() {
    let undergraduate = school("T", "本科", "https://jw.example.edu.cn/ug", Some("qz"));
    let mut graduate = undergraduate.clone();
    graduate.name = "研究生".to_string();
    graduate.url = "https://grad.example.edu.cn/".to_string();
    graduate.catalog_id = "T_研究生".to_string();
    let catalog = vec![undergraduate.clone(), graduate.clone()];

    assert_eq!(
        match_school(&graduate.url, &catalog),
        Some(graduate.clone())
    );
    assert_eq!(
        match_school("https://jw.example.edu.cn/other", &catalog),
        Some(undergraduate.clone())
    );
    assert!(match_school("https://portal.example.edu.cn/", &catalog).is_none());

    let mut same_host = graduate.clone();
    same_host.url = "https://jw.example.edu.cn/grad".to_string();
    let catalog2 = vec![undergraduate.clone(), same_host.clone()];
    assert_eq!(
        match_school(&same_host.url, &catalog2),
        Some(same_host.clone())
    );
    assert!(match_school("https://jw.example.edu.cn/other", &catalog2).is_none());
}

#[test]
fn unverified_sibling_cannot_redirect_to_supported_undergraduate_entry() {
    let undergraduate = school("T", "本科", "https://jw.example.edu.cn/", Some("qz"));
    let mut graduate = undergraduate.clone();
    graduate.name = "研究生".to_string();
    graduate.url = "https://grad.example.edu.cn/".to_string();
    graduate.catalog_id = "T_研究生".to_string();
    graduate.status = sleepy_jw::catalog::STATUS_GRAD_UNVERIFIED.to_string();
    let catalog = vec![undergraduate.clone(), graduate.clone()];

    assert!(match_school(&graduate.url, &catalog).is_none());
    assert!(match_school("https://portal.example.edu.cn/", &catalog).is_none());
    assert_eq!(
        match_school(&undergraduate.url, &catalog),
        Some(undergraduate.clone())
    );
    assert!(match_school(&graduate.url, std::slice::from_ref(&graduate)).is_none());
}

#[test]
fn non_web_and_credential_bearing_urls_never_map() {
    let catalog = load_catalog();
    assert!(match_school("file://jw.hfut.edu.cn/timetable", &catalog).is_none());
    assert!(match_school("https://person@one.hfut.edu.cn/", &catalog).is_none());
}

fn select(url: &str, catalog: &[School]) -> Vec<School> {
    selections_for_url(url, catalog, Some("zf_new"), "Custom")
}

#[test]
fn typed_exact_unverified_url_retains_admission_status_and_identity() {
    let mut target = school("T", "测试大学", "https://jw.example.edu/login", Some("qz"));
    target.status = sleepy_jw::catalog::STATUS_UNVERIFIED.to_string();
    target.catalog_id = "test:one".to_string();

    let selected = select(&target.url, std::slice::from_ref(&target));
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0], target);
    assert_eq!(selected[0].ty.as_deref(), Some("qz"));
    assert!(selected[0].is_unverified());
    assert!(!selected[0].is_supported());

    let upper = select(
        "https://JW.EXAMPLE.EDU:443/login",
        std::slice::from_ref(&target),
    );
    assert_eq!(upper.len(), 1);
    assert_eq!(upper[0], target);

    let mut pending = target.clone();
    pending.status = sleepy_jw::catalog::STATUS_PENDING.to_string();
    let selected_pending = select(&pending.url, std::slice::from_ref(&pending));
    assert!(!selected_pending[0].can_import());
}

#[test]
fn shared_exact_url_offers_distinct_identities_without_selecting_a_winner() {
    let first = school("T", "本科", "https://jw.example.edu/", Some("qz"));
    let mut second = first.clone();
    second.name = "研究生".to_string();
    second.catalog_id = "two".to_string();
    second.status = sleepy_jw::catalog::STATUS_GRAD_UNVERIFIED.to_string();

    assert_eq!(
        select(&first.url, &[first.clone(), second.clone()]),
        vec![first.clone(), second.clone()]
    );
    assert_eq!(
        select(&first.url, &[second.clone(), first.clone()]),
        vec![second.clone(), first.clone()]
    );
}

#[test]
fn unverified_identity_matching_never_expands_to_host_path_query_or_fragment() {
    let mut target = school(
        "T",
        "测试大学",
        "https://jw.example.edu/login?app=one#student",
        Some("qz"),
    );
    target.status = sleepy_jw::catalog::STATUS_UNVERIFIED.to_string();
    target.catalog_id = "one".to_string();
    let catalog = vec![target];

    for url in [
        "https://jw.example.edu/other",
        "https://portal.example.edu/",
        "https://jw.example.edu/login?app=two#student",
        "https://jw.example.edu/login?app=one#teacher",
    ] {
        let selected = select(url, &catalog);
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].name, "Custom");
        assert_eq!(selected[0].url, url);
        assert!(selected[0].can_import());
    }
}

#[test]
fn typed_custom_unknown_url_and_supported_portal_fallback_remain_available() {
    let custom = select("https://unknown.example.edu/", &[]);
    assert_eq!(custom.len(), 1);
    assert_eq!(custom[0].name, "Custom");
    assert!(custom[0].can_import());

    let known = school("T", "大学", "https://jw.example.edu.cn/", Some("qz"));
    let matched = select(
        "https://portal.example.edu.cn/",
        std::slice::from_ref(&known),
    );
    assert_eq!(matched, vec![known]);
}

/// `java.net.URI` 端口写法判定(SchoolDomainMatch.kt:19-31 依赖
/// `java.net.URI` 解析的规则): 冒号后为空或全是数字(不超过
/// `i32::MAX`)合法, 其余写法(非数字字符、超出范围)整体判成无主机,
/// 与一个本就无效的网址同一结果。只经 `selections_for_url` 这个公开
/// 函数验证, 不引用私有函数。
#[test]
fn port_suffix_follows_java_net_uri_rules() {
    let target = school("T", "测试大学", "https://jw.example.edu.cn/", Some("qz"));
    let catalog = [target.clone()];

    // 合法写法: 空端口与默认端口 443 等价, 都能映射到该校。
    for url in [
        "https://jw.example.edu.cn/",
        "https://jw.example.edu.cn:443/",
        "https://jw.example.edu.cn:/",
    ] {
        let selected = select(url, &catalog);
        assert_eq!(selected, vec![target.clone()], "{url} 应映射到目录条目");
    }

    // 一个本就无效的网址(空主机)的结果, 作为"判成无主机"的对照组:
    // selections_for_url 在 parsed/match_school 都失败时, 退回造一个
    // Custom 自定义条目。
    let invalid_baseline = select("not a url at all", &catalog);
    assert_eq!(invalid_baseline.len(), 1);
    assert_eq!(invalid_baseline[0].name, "Custom");

    // 非法端口写法(含非数字字符、或数值超过 i32::MAX)应与上面的无效
    // 网址同一结果形态: 都落到 Custom 兜底, 而不是丢掉端口继续匹配到
    // 该校。
    for url in [
        "https://jw.example.edu.cn:abc/",
        "https://jw.example.edu.cn:+80/",
        "https://jw.example.edu.cn:99999999999/",
    ] {
        let selected = select(url, &catalog);
        assert_eq!(selected.len(), 1, "{url} 的结果数量应与无效网址一致");
        assert_eq!(
            selected[0].name, "Custom",
            "{url} 的端口写法非法, 不应映射到目录条目"
        );
        assert_eq!(selected[0].url, url);
    }
}
