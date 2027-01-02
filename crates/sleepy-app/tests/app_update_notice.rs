//! D6 更新红点(修复批 B2 单元 10): 云端新版本检查链移植的纯逻辑 + 宿主会话态锁。
//! 基线: VersionUtils.kt(数字段比较, 缺位补 0), UpdateInfo.kt(parseReleaseJson /
//! 镜像 URL 改写 / parseMirrorPage), UpdateNoticeCore.kt(isVisible 三判据),
//! UpdateNotifier.kt(进程内只查一次 / 关闭检查不发请求 / clearCache / dismiss 按版本)。
//! 真实外呼归 CI; 本文件全部 fixture, 零网络。

use sleepy_app::host::update_notice::{
    build_release_get_request, desktop_abi_asset, fetch_update_info_with, head_request_spec,
    release_request_spec, UpdateNoticeHost,
};
use sleepy_app::screens::mine::update::{
    compare_versions, notice_visible, parse_mirror_page, parse_release_json, to_direct_github_url,
    UpdateInfo,
};

// ---- P1-4 偏差4(修复轮1): ABI 兜底对齐基线 else 分支 ----

#[test]
fn desktop_abi_fallback_matches_baseline_else_branch() {
    // 基线 UpdateManager.kt:25-30 currentAbiAsset: 设备无匹配 ABI 时 else -> "arm64-v8a"(:29)。
    // 桌面无 Build.SUPPORTED_ABIS, 取基线 else 兜底; 控制器裁决 1 要求 1:1 对位。
    assert_eq!(desktop_abi_asset(), "arm64-v8a");
}

// ---- VersionUtils.compare ----

#[test]
fn version_compare_uses_digit_segments_with_zero_padding() {
    assert!(compare_versions("1.1.0", "1.0.69") > 0);
    assert!(compare_versions("v1.2.3", "1.2.3") == 0, "v 前缀剥除");
    assert!(compare_versions("1.2", "1.2.0") == 0, "缺位补 0");
    assert!(
        compare_versions("1.2.3-debug", "1.2.3") == 0,
        "非数字段不参与"
    );
    assert!(compare_versions("", "0") == 0, "空串 parts=[0]");
    assert!(compare_versions("1.10.0", "1.9.9") > 0, "按数值非字典序");
}

// ---- UpdateNoticeCore.isVisible ----

#[test]
fn notice_visible_requires_available_nonblank_and_undismissed() {
    let info = UpdateInfo {
        version: "1.2.0".into(),
        changelog: String::new(),
        download_url: String::new(),
        is_update_available: true,
    };
    assert!(notice_visible(Some(&info), ""));
    assert!(
        !notice_visible(Some(&info), "1.2.0"),
        "同版本已 dismiss 不再显示"
    );
    assert!(notice_visible(Some(&info), "1.1.0"), "新版本自然重新显示");
    assert!(!notice_visible(None, ""));
    let blank = UpdateInfo {
        version: "  ".into(),
        ..info.clone()
    };
    assert!(!notice_visible(Some(&blank), ""), "空白版本不显示");
    let not_available = UpdateInfo {
        is_update_available: false,
        ..info
    };
    assert!(!notice_visible(Some(&not_available), ""));
}

// ---- parseReleaseJson ----

const RELEASE_JSON: &str = r###"{
  "tag_name": "v1.2.0",
  "body": "## 更新\n- 修复课表\n- 液态玻璃",
  "assets": [
    {"name": "app-arm64-v8a-release.apk", "browser_download_url": "https://github.com/lingion/sleepy-desktop/releases/download/v1.2.0/app-arm64-v8a-release.apk"},
    {"name": "other.apk", "browser_download_url": "https://github.com/x/y/z.apk"}
  ]
}"###;

#[test]
fn release_json_picks_abi_asset_and_rewrites_download_to_mirror() {
    let info = parse_release_json(RELEASE_JSON, "1.1.0", "arm64-v8a");
    assert_eq!(info.version, "1.2.0", "tag_name 剥 v");
    assert!(info.is_update_available);
    assert!(info.changelog.contains("修复课表"));
    assert_eq!(
        info.download_url,
        "https://gh.qdp.qzz.io/lingion/sleepy-desktop/releases/download/v1.2.0/app-arm64-v8a-release.apk",
        "github 下载地址一律改写镜像"
    );
    // 同版本不算更新; 缺 asset 时候选拼不出 → 空串(调用方走镜像回退)。
    assert!(!parse_release_json(RELEASE_JSON, "1.2.0", "arm64-v8a").is_update_available);
    assert_eq!(
        parse_release_json(RELEASE_JSON, "1.1.0", "x86_64").download_url,
        ""
    );
}

#[test]
fn release_json_force_flag_overrides_version_comparison() {
    let json = r#"{"tag_name":"v1.0.0","body":"SLEEPY_FORCE_UPDATE=true","assets":[]}"#;
    let info = parse_release_json(json, "1.1.0", "arm64-v8a");
    assert!(info.is_update_available, "force flag 压过版本比较");
    // assets 缺席分支: 仍算版本比较, download_url 空。
    let plain = r#"{"tag_name":"v1.3.0","body":""}"#;
    let info = parse_release_json(plain, "1.1.0", "arm64-v8a");
    assert!(info.is_update_available);
    assert_eq!(info.download_url, "");
}

#[test]
fn mirror_and_direct_download_urls_round_trip_only_on_sleepy_download_prefix() {
    let mirror = "https://gh.qdp.qzz.io/lingion/sleepy-desktop/releases/download/v1/app.apk";
    assert_eq!(
        to_direct_github_url(mirror),
        "https://github.com/lingion/sleepy-desktop/releases/download/v1/app.apk"
    );
    let other = "https://example.com/a.apk";
    assert_eq!(to_direct_github_url(other), other, "非镜像前缀原样返回");
}

// ---- parseMirrorPage ----

#[test]
fn mirror_page_extracts_markdown_body_and_converts_to_markdown() {
    let html = r#"<html><body><div class="markdown-body entry-content"><h2>更新</h2>
<ul><li><p>修复课表</p></li><li>玻璃 <strong>优化</strong> &amp; 提速</li></ul>
<p>详见 <a href="https://example.com/a">说明</a></p></div><div>ignored</div></body></html>"#;
    let md = parse_mirror_page(html, "v1.2.0");
    assert!(md.contains("## 更新"), "{md}");
    assert!(md.contains("- 修复课表"), "li 内 p 解包: {md}");
    assert!(md.contains("**优化**"));
    assert!(md.contains("& 提速"), "实体解码: {md}");
    assert!(md.contains("[说明](https://example.com/a)"));
    assert!(!md.contains("ignored"), "只取第一个 markdown-body 块");
    assert!(!md.contains("\n\n\n"), "多余空行收敛");
    assert_eq!(
        parse_mirror_page("<html>404</html>", "v1"),
        "",
        "无块返回空串"
    );
}

// ---- UpdateNotifier 宿主会话态 ----

#[test]
fn host_checks_once_per_process_and_respects_disabled_switch() {
    let mut host = UpdateNoticeHost::new("");
    let mut calls = 0;
    host.maybe_check_on_start(true, || {
        calls += 1;
        Some(fixture_update())
    });
    host.maybe_check_on_start(true, || {
        calls += 1;
        Some(fixture_update())
    });
    assert_eq!(calls, 1, "同一进程只查一次");
    assert!(host.visible());

    let mut off = UpdateNoticeHost::new("");
    let mut off_calls = 0;
    off.maybe_check_on_start(false, || {
        off_calls += 1;
        Some(fixture_update())
    });
    assert_eq!(off_calls, 0, "关闭检查不发请求");
    assert!(!off.visible());
}

#[test]
fn host_dismiss_is_version_scoped_and_clear_cache_hides_immediately() {
    let mut host = UpdateNoticeHost::new("");
    host.maybe_check_on_start(true, || Some(fixture_update()));
    assert!(host.visible());
    let dismissed = host.dismiss();
    assert_eq!(
        dismissed.as_deref(),
        Some("1.2.0"),
        "dismiss 返回待持久化版本"
    );
    assert!(!host.visible());
    // 新版本自然重新显示。
    let mut newer = fixture_update();
    newer.version = "1.3.0".into();
    host.apply_result(newer);
    assert!(host.visible());
    // 关于页关闭检查 → clearCache 立即消失。
    host.clear_cache();
    assert!(!host.visible());
}

#[test]
fn host_seeds_dismissed_version_from_prefs_value() {
    let mut host = UpdateNoticeHost::new("1.2.0");
    host.maybe_check_on_start(true, || Some(fixture_update()));
    assert!(!host.visible(), "已 dismiss 的同版本启动即不显示");
}

#[test]
fn host_swallows_failed_check_and_keeps_notice_hidden() {
    let mut host = UpdateNoticeHost::new("");
    host.maybe_check_on_start(true, || None);
    assert!(!host.visible(), "失败静默, cache 保持空");
    // 失败不置 checked 锁? 基线 inFlight 结束后 _updateAvailable 仍 null → 允许再查。
    let mut calls = 0;
    host.maybe_check_on_start(true, || {
        calls += 1;
        Some(fixture_update())
    });
    assert_eq!(calls, 1, "上次无结果时后到请求可再查");
    assert!(host.visible());
}

// ---- P1-4 偏差1(修复轮1): GitHub 分支异常语义 runCatching 整链回退镜像 ----

const MIRROR_PAGE: &str = r#"<html><a href="/lingion/sleepy-desktop/releases/tag/v9.9.9">v9.9.9</a>
<div class="markdown-body entry-content"><p>镜像更新</p></div></html>"#;

/// GitHub 分支失败/坏 JSON/空 tag 时必须回退镜像; 否则吞掉 JSON 直接出结果。
fn fetch_fixture(github: Result<&str, &str>) -> Option<UpdateInfo> {
    fetch_update_info_with(
        "1.1.0",
        |url| match url {
            "https://api.github.com/repos/lingion/sleepy-desktop/releases/latest" => {
                github.map(str::to_string).map_err(str::to_string)
            }
            "https://gh.qdp.qzz.io/lingion/sleepy-desktop/releases/latest" => {
                Ok(MIRROR_PAGE.to_string())
            }
            other => panic!("意外 URL: {other}"),
        },
        |_| false,
    )
}

#[test]
fn fetch_github_success_returns_release_json() {
    let info = fetch_fixture(Ok(RELEASE_JSON)).expect("GitHub 成功即返回");
    assert_eq!(info.version, "1.2.0");
    assert_eq!(info.changelog, "## 更新\n- 修复课表\n- 液态玻璃");
    assert!(info.is_update_available);
}

#[test]
fn fetch_bad_json_falls_back_to_mirror() {
    // 基线 JSONObject(json) 抛 JSONException -> runCatching -> 镜像回退。
    let info = fetch_fixture(Ok("{not json")).expect("坏 JSON 走镜像");
    assert_eq!(info.version, "9.9.9");
    assert_eq!(info.changelog, "镜像更新");
}

#[test]
fn fetch_blank_tag_constructs_empty_version_without_mirror_fallback() {
    // 控制器裁决更正(2026-12-15): 基线 optString 对空 tag 不抛异常 —
    // 照常构造 UpdateInfo(空版本), isUpdateAvailable 按字段算(空版本 -> ifBlank "0"
    // -> 无更新), 不回退镜像。镜像 URL 一旦被探即 panic, 锁"不回退"本身。
    let no_mirror = |github_json: &str| {
        fetch_update_info_with(
            "1.1.0",
            |url| match url {
                "https://api.github.com/repos/lingion/sleepy-desktop/releases/latest" => {
                    Ok(github_json.to_string())
                }
                other => panic!("空 tag 不得回退镜像, 却请求了: {other}"),
            },
            |_| panic!("空 tag 不得探测镜像资产"),
        )
    };
    let blank = r#"{"tag_name":"","body":"","assets":[]}"#;
    let info = no_mirror(blank).expect("空 tag 照常构造 UpdateInfo");
    assert_eq!(info.version, "");
    assert!(
        !info.is_update_available,
        "空版本 ifBlank \"0\" 比较 -> 无更新"
    );
    assert!(!notice_visible(Some(&info), ""), "空版本无红点");

    let missing = r#"{"body":""}"#;
    let info = no_mirror(missing).expect("缺 tag_name 同 optString 空串语义");
    assert_eq!(info.version, "");
    assert!(!info.is_update_available);
}

#[test]
fn fetch_http_failure_falls_back_to_mirror() {
    let info = fetch_fixture(Err("HTTP 403")).expect("HTTP 失败走镜像");
    assert_eq!(info.version, "9.9.9");
    assert!(info.is_update_available);
    assert_eq!(info.download_url, "", "head 全失败 -> 空串(基线 :62-65)");
}

#[test]
fn fetch_both_sources_failing_returns_none() {
    let info = fetch_update_info_with("1.1.0", |_| Err("offline".to_string()), |_| false);
    assert!(
        info.is_none(),
        "双源失败静默 None(基线 runCatching 失败静默)"
    );
}

// ---- P1-4 偏差2(修复轮1): 镜像第三候选用本机版名而非远端 tag 版名 ----

#[test]
fn fetch_mirror_candidates_use_local_version_name_in_third_form() {
    // 基线 UpdateManager.kt:41-45 candidatesFor(abi): 第三形态 Sleepy-v${BuildConfig.VERSION_NAME}-$abi.apk
    // 用本机版名(此处 1.1.0), 不是远端 tag 9.9.9; GitHub 分支内候选才用远端版名(UpdateInfo.kt:39)。
    let probed = std::cell::RefCell::new(Vec::<String>::new());
    let info = fetch_update_info_with(
        "1.1.0",
        |url| match url {
            "https://api.github.com/repos/lingion/sleepy-desktop/releases/latest" => {
                Err("offline".to_string())
            }
            _ => Ok(MIRROR_PAGE.to_string()),
        },
        |url| {
            probed.borrow_mut().push(url.to_string());
            // 第三候选命中, 验证前两条确实按序先探。
            url.ends_with("/Sleepy-v1.1.0-arm64-v8a.apk")
        },
    )
    .expect("镜像成功");
    let prefix = "https://gh.qdp.qzz.io/lingion/sleepy-desktop/releases/download/v9.9.9/";
    assert_eq!(
        probed.borrow().as_slice(),
        [
            format!("{prefix}app-arm64-v8a-release.apk"),
            format!("{prefix}app-arm64-v8a.apk"),
            format!("{prefix}Sleepy-v1.1.0-arm64-v8a.apk"),
        ],
        "候选序与拼名逐字(legacy 两形态在前, 第三形态本机版名)"
    );
    assert_eq!(
        info.download_url,
        format!("{prefix}Sleepy-v1.1.0-arm64-v8a.apk")
    );
    assert_eq!(info.version, "9.9.9", "版本比较仍用远端 tag 版名");
    assert!(info.is_update_available);
}

// ---- P1-4 偏差3(修复轮1): 请求构造参数逐值对齐基线 request()/headOk() ----

#[test]
fn release_request_spec_matches_baseline_values() {
    // 基线 UpdateManager.kt:152-164 request(): connectTimeout 15_000, readTimeout 60_000,
    // User-Agent "Sleepy/<BuildConfig.VERSION_NAME>", Accept "application/json,text/html,*/*"。
    let spec = release_request_spec("1.1.0");
    assert_eq!(spec.connect_timeout, std::time::Duration::from_secs(15));
    assert_eq!(
        spec.read_timeout,
        std::time::Duration::from_secs(60),
        "8s 总超时撤掉, 读超时 60s"
    );
    assert_eq!(spec.user_agent, "Sleepy/1.1.0");
    assert_eq!(spec.accept, "application/json,text/html,*/*");
}

#[test]
fn built_release_request_carries_headers_and_read_timeout() {
    // 构造参数锁: 真实建 Client/Request(零外呼, 不发 send), 断言头与请求级超时。
    let spec = release_request_spec("1.1.0");
    let request = build_release_get_request(
        "https://api.github.com/repos/lingion/sleepy-desktop/releases/latest",
        &spec,
    )
    .expect("request 构造成功");
    assert_eq!(request.method(), reqwest::Method::GET);
    assert_eq!(
        request
            .headers()
            .get(reqwest::header::USER_AGENT)
            .map(|v| v.to_str().unwrap()),
        Some("Sleepy/1.1.0"),
        "GitHub API 无 UA 直接 403, 主链必须带 UA"
    );
    assert_eq!(
        request
            .headers()
            .get(reqwest::header::ACCEPT)
            .map(|v| v.to_str().unwrap()),
        Some("application/json,text/html,*/*")
    );
    assert_eq!(
        request.timeout(),
        Some(&std::time::Duration::from_secs(60)),
        "读超时 60s 挂在请求级(reqwest blocking 无 per-read 旋钮)"
    );
}

#[test]
fn head_request_spec_matches_baseline_head_ok() {
    // 基线 UpdateManager.kt:70-80 headOk: connectTimeout 8_000 / readTimeout 8_000。
    let spec = head_request_spec();
    assert_eq!(spec.connect_timeout, std::time::Duration::from_secs(8));
    assert_eq!(spec.read_timeout, std::time::Duration::from_secs(8));
}

fn fixture_update() -> UpdateInfo {
    UpdateInfo {
        version: "1.2.0".into(),
        changelog: "## 更新".into(),
        download_url: String::new(),
        is_update_available: true,
    }
}
