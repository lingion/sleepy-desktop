//! 关于页契约 (screens-4 批, 单元 10)。
//! 安卓对照 (逐类映射):
//! - WidgetMiscOrganizationContractTest.aboutGroupsUpdateControlsThenSupportThenProjectInformation
//!   → page_cards_follow_contract_order / external_links_order_is_source_privacy_licenses_in_both_styles
//! - VersionUtilsTest.comparesNumericVersionsAndIgnoresBuildSuffix → version_compare_*
//! - UpdateInfoParseTest 16 例 → parse_release_* / mirror_rewrite_* / mirror_page_*
//! - UpdateNoticeCoreTest 3 例 → notice_visible_*
//! - MarkdownBlocksTest 12 例 → markdown_*
//! - ReleaseNotesContractTest.publishedBodyPreservesBothLanguagesAndSelectsEachApk
//!   → release_notes_asset_* (消费本仓 assets 实物, sha256 对参照树核验一致)
//! - AboutUnlockTest 2 例 (Robolectric UI) → unlock_counter_* 折算为同步计数回放
//! - FeedbackComposerTest 7 例 → feedback_*
//! - QqJoinTest 4 例 → qq_*
//! - UpdateChangelogDialog 状态机 (无独立测试类, 源码抽取) → update_state_* / update_dialog_*
//!   基线证据 (冻结 b356e2349): AboutScreen.kt:318-608 卡序, :657-659 三外链常量,
//!   :129-137 七次连点, :207-258 更新状态机, :429-435 自动检查开关;
//!   UpdateChangelogDialog.kt:36-44 状态定义, :56-83 弹窗门与 dismiss 闸,
//!   :132-216 按钮布局; UpdateInfo.kt:32-52 parseReleaseJson (assets 序优先,
//!   镜像改写), :80-139 parseMirrorPage; MarkdownBlocks.kt 全文;
//!   UnlockTapCounter.kt:14-41 (7 次 / 60000ms 滑动窗, > 才重置);
//!   FeedbackComposer.kt / QqJoin.kt / VersionUtils.kt 全文。
//!   资产实物: assets/ATTRIBUTIONS.json (193 条) + PARSERS_NOTICE.json (1 条) +
//!   notices/ 6 份 + release-notes-v1.1.0.md, sha256 与参照树逐一相同。

// 测试内 SHA-256 (FIPS 180-4 参考实现): 资产逐字节锁用, 不引入新依赖
// (根 Cargo.toml 归控制器)。以 FIPS 已知向量自校后再消费。
mod sha256_test_support {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];

    pub fn sha256_hex(input: &[u8]) -> String {
        let mut h: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19,
        ];
        let bit_len = (input.len() as u64) * 8;
        let mut msg = input.to_vec();
        msg.push(0x80);
        while msg.len() % 64 != 56 {
            msg.push(0);
        }
        msg.extend_from_slice(&bit_len.to_be_bytes());
        for chunk in msg.as_chunks::<64>().0 {
            let mut w = [0u32; 64];
            for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
                w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }
            let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ ((!e) & g);
                let t1 = hh
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let t2 = s0.wrapping_add(maj);
                hh = g;
                g = f;
                f = e;
                e = d.wrapping_add(t1);
                d = c;
                c = b;
                b = a;
                a = t1.wrapping_add(t2);
            }
            for (slot, v) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
                *slot = slot.wrapping_add(v);
            }
        }
        h.iter().map(|v| format!("{v:08x}")).collect()
    }
}

#[test]
fn sha256_support_matches_fips_known_vectors() {
    // FIPS 180-4 / NIST 示例: "abc" 与空串。
    assert_eq!(
        sha256_test_support::sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        sha256_test_support::sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
}

use sleepy_app::screens::mine::about::{
    about_external_links, about_page_cards, about_top_version_label, about_update_button_text_key,
    attributions_entries, attributions_groups, check_update_guard, compare_versions,
    download_progress, github_issue_url, markdown_parse, markdown_parse_inline,
    mirror_download_url, notice_visible, official_join_component_uri, parse_mirror_page,
    parse_release_json, parsers_notices, qq_group_card_uri, qq_group_card_uri_alt,
    qq_web_fallback_uri, release_notes_markdown, release_notes_version, to_direct_github_url,
    update_check_toggle, update_dialog_view, version_code_of, Diagnostic, MarkdownBlock,
    MarkdownInline, UnlockTapCounter, UpdateDialogButton, UpdateInfo, UpdateUiState,
    ABOUT_AUTHOR_GITHUB_URL, ABOUT_LICENSE_URL, ABOUT_PRIVACY_URL, ABOUT_SOURCE_URL, VERSION_CODE,
    VERSION_NAME,
};

// ── 卡序 (WidgetMiscOrganizationContractTest) ─────────────────────────

#[test]
fn page_cards_follow_contract_order() {
    // AboutScreen.kt:318-608: 版本信息 → 获取更新 → 自动检查 → 反馈 → QQ 群 → 作者 → 外链组。
    let cards = about_page_cards();
    let keys: Vec<&str> = cards.iter().map(|c| c.key).collect();
    assert_eq!(
        keys,
        vec![
            "about_version_detail",
            "about_update",
            "about_update_check",
            "about_feedback",
            "about_qq_title",
            "about_author",
            "about_external_links",
        ]
    );
}

#[test]
fn external_links_order_is_source_privacy_licenses_in_both_styles() {
    // :670-712 source → AboutPrivacyCard(privacy) → license; glass 与 else 两分支同序。
    for glass in [true, false] {
        let links = about_external_links(glass);
        let keys: Vec<&str> = links.iter().map(|l| l.key).collect();
        assert_eq!(
            keys,
            vec!["about_source", "about_privacy", "about_license_title"]
        );
        let urls: Vec<&str> = links.iter().map(|l| l.destination).collect();
        assert_eq!(
            urls,
            vec![ABOUT_SOURCE_URL, ABOUT_PRIVACY_URL, ABOUT_LICENSE_URL]
        );
    }
    assert_eq!(
        ABOUT_SOURCE_URL,
        "https://github.com/lingion/sleepy-desktop"
    );
    assert_eq!(ABOUT_PRIVACY_URL, "https://sleepy.qdp.qzz.io/privacy");
    assert_eq!(ABOUT_LICENSE_URL, "https://sleepy.is-my.app/licenses/");
}

// ── 版本 (VersionUtilsTest + build.gradle 派生) ────────────────────────

#[test]
fn version_compare_ignores_prefix_and_suffix() {
    // VersionUtilsTest.comparesNumericVersionsAndIgnoresBuildSuffix
    assert_eq!(compare_versions("1.0.25-debug", "1.0.25"), 0);
    assert_eq!(compare_versions("v1.0.26", "1.0.26"), 0);
    assert!(compare_versions("1.0.25", "1.0.26") < 0);
    assert!(compare_versions("1.0.10", "1.0.9") > 0);
    // 空数字段 → [0] (VersionUtils.parts ifEmpty)。
    assert_eq!(compare_versions("abc", ""), 0);
    // 段数不齐补 0。
    assert_eq!(compare_versions("1.0", "1.0.0"), 0);
    assert!(compare_versions("1.0.0.1", "1.0.0") > 0);
}

#[test]
#[should_panic(expected = "NumberFormatException: For input string: \"9999999999\"")]
fn version_parts_overflow_panics_like_kotlin_to_int() {
    // VersionUtils.kt:5-7 每段 it.value.toInt(): 超 Int 范围抛 NumberFormatException。
    // 病态 tag (10 位以上数字段) 基线崩溃, 不得饱和继续比较。
    compare_versions("v9999999999.0.0", "1.0.0");
}

#[test]
fn version_constants_come_from_release_notes_asset() {
    // build.gradle.kts:18-19 versionName=tag 去 v, versionCode=major*10000+minor*100+patch。
    assert_eq!(release_notes_version(), "1.1.0");
    assert_eq!(VERSION_NAME, "0.1.0");
    assert_eq!(VERSION_CODE, 100);
    assert_eq!(version_code_of("1.1.0"), 10100);
    assert_eq!(version_code_of("1.0.66"), 10066);
}

#[test]
fn version_code_follows_version_name() {
    let parts: Vec<i32> = VERSION_NAME
        .split('.')
        .map(|part| part.parse::<i32>().expect("version part is numeric"))
        .collect();
    assert_eq!(parts.len(), 3, "VERSION_NAME 应为 主.次.修订 三段");
    assert_eq!(parts[0] * 10000 + parts[1] * 100 + parts[2], VERSION_CODE);
}

// ── parseReleaseJson (UpdateInfoParseTest) ────────────────────────────

const SAMPLE_BODY: &str = "{\"tag_name\":\"v1.0.32\",\"body\":\"## v1.0.32\\n\\n修复 bug\",\"assets\":[\
{\"name\":\"app-arm64-v8a-release.apk\",\"browser_download_url\":\"https://example.com/a.apk\"},\
{\"name\":\"app-armeabi-v7a-release.apk\",\"browser_download_url\":\"https://example.com/b.apk\"}]}";

#[test]
fn parse_release_extracts_version_changelog_url() {
    // parses_version_changelog_url_from_github_json
    let info = parse_release_json(SAMPLE_BODY, "1.0.31", "arm64-v8a").unwrap();
    assert_eq!(info.version, "1.0.32");
    assert_eq!(info.changelog, "## v1.0.32\n\n修复 bug");
    assert_eq!(info.download_url, "https://example.com/a.apk");
    assert!(info.is_update_available);
}

#[test]
fn parse_release_older_remote_is_not_update_and_force_flag_overrides() {
    // older_remote_version_is_not_an_update / same_version_with_force_flag_is_update
    let info = parse_release_json(SAMPLE_BODY, "1.0.33", "arm64-v8a").unwrap();
    assert!(!info.is_update_available);
    let forced = SAMPLE_BODY.replace("修复 bug", "修复 bug SLEEPY_FORCE_UPDATE=true");
    let info = parse_release_json(&forced, "1.0.32", "arm64-v8a").unwrap();
    assert!(info.is_update_available);
}

#[test]
fn parse_release_picks_abi_asset_and_missing_abi_returns_blank() {
    // picks_correct_abi_asset / missing_asset_for_abi_returns_blank_url
    let info = parse_release_json(SAMPLE_BODY, "1.0.31", "armeabi-v7a").unwrap();
    assert_eq!(info.download_url, "https://example.com/b.apk");
    let no_x86 = "{\"tag_name\":\"v2.0.0\",\"body\":\"x\",\"assets\":[\
{\"name\":\"app-arm64-v8a-release.apk\",\"browser_download_url\":\"https://example.com/a.apk\"}]}";
    let info = parse_release_json(no_x86, "1.0.0", "x86_64").unwrap();
    assert_eq!(info.download_url, "");
    // assets 键缺失 → 空 url 但版本比较仍走 (ifBlank{"0"})。
    let no_assets = "{\"tag_name\":\"v9.9.9\",\"body\":\"x\"}";
    let info = parse_release_json(no_assets, "1.0.0", "arm64-v8a").unwrap();
    assert_eq!(info.download_url, "");
    assert!(info.is_update_available);
}

const NEW_NAMING_BODY: &str = "{\"tag_name\":\"v1.0.58\",\"body\":\"x\",\"assets\":[\
{\"name\":\"Sleepy-v1.0.58-arm64-v8a.apk\",\"browser_download_url\":\"https://example.com/new-arm64.apk\"},\
{\"name\":\"Sleepy-v1.0.58-armeabi-v7a.apk\",\"browser_download_url\":\"https://example.com/new-armv7.apk\"},\
{\"name\":\"Sleepy-v1.0.58-x86_64.apk\",\"browser_download_url\":\"https://example.com/new-x86.apk\"}]}";

#[test]
fn parse_release_accepts_new_naming_and_prefers_legacy_when_both() {
    // new_naming_arm64_picked_when_legacy_absent / new_naming_x86_64_picked_when_legacy_absent
    let info = parse_release_json(NEW_NAMING_BODY, "1.0.57", "arm64-v8a").unwrap();
    assert_eq!(info.download_url, "https://example.com/new-arm64.apk");
    assert!(info.is_update_available);
    let info = parse_release_json(NEW_NAMING_BODY, "1.0.57", "x86_64").unwrap();
    assert_eq!(info.download_url, "https://example.com/new-x86.apk");
    // legacy_naming_preferred_when_both_present: 按 assets 数组序取第一个命中, 非按候选名序。
    let both = "{\"tag_name\":\"v1.0.59\",\"body\":\"x\",\"assets\":[\
{\"name\":\"app-arm64-v8a-release.apk\",\"browser_download_url\":\"https://example.com/legacy.apk\"},\
{\"name\":\"Sleepy-v1.0.59-arm64-v8a.apk\",\"browser_download_url\":\"https://example.com/new.apk\"}]}";
    let info = parse_release_json(both, "1.0.58", "arm64-v8a").unwrap();
    assert_eq!(info.download_url, "https://example.com/legacy.apk");
    // 数组序优先的缺陷保留: 新命名在前时即便 legacy 存在也取新命名。
    let reversed = "{\"tag_name\":\"v1.0.59\",\"body\":\"x\",\"assets\":[\
{\"name\":\"Sleepy-v1.0.59-arm64-v8a.apk\",\"browser_download_url\":\"https://example.com/new.apk\"},\
{\"name\":\"app-arm64-v8a-release.apk\",\"browser_download_url\":\"https://example.com/legacy.apk\"}]}";
    let info = parse_release_json(reversed, "1.0.58", "arm64-v8a").unwrap();
    assert_eq!(info.download_url, "https://example.com/new.apk");
}

// optstring-microfix 断言重写: 原断言 body=null 得 "" 系 JVM 测试面;
// 安卓 API35 optString 对显式 null 返回 "null", 缺失才 ""。
// vts-fold 再重写: 原断言键字母序/斜杠不转义系 serde 序列化面; 安卓
// JSONObject.toString 保 LinkedHashMap 插入序 + quote('/' 恒转义)。
// 基线 UpdateInfo.kt:34-35, 双 oracle optstring_null_android_sdk35.txt。
#[test]
fn android_parse_release_opt_string_coerces_containers_to_insertion_order_json_and_null_to_literal()
{
    // UpdateInfo.kt:34-35 org.json optString 安卓口径: 嵌套对象/数组返回其
    // toString 紧凑文本(插入序), 显式 null → "null", 缺失 → ""。
    let nested = "{\"tag_name\":\"v1.0.32\",\"body\":{\"zh\":\"修复\",\"en\":\"fix\"},\"assets\":[\
{\"name\":\"app-arm64-v8a-release.apk\",\"browser_download_url\":{\"path\":\"/a.apk\",\"host\":\"https://example.com\"}}]}";
    let info = parse_release_json(nested, "1.0.31", "arm64-v8a").unwrap();
    // 键序判别: zh 前 en 后(serde 字母序实现会输出 en 在前, 红)。
    assert_eq!(info.changelog, "{\"zh\":\"修复\",\"en\":\"fix\"}");
    // quote 判别: '/' 恒转义(serde 面不转义, 红); path 前 host 后保插入序。
    assert_eq!(
        info.download_url,
        "{\"path\":\"\\/a.apk\",\"host\":\"https:\\/\\/example.com\"}"
    );
    let arr = "{\"tag_name\":\"v1.0.32\",\"body\":[1,\"a\",null],\"assets\":[]}";
    let info = parse_release_json(arr, "1.0.31", "arm64-v8a").unwrap();
    assert_eq!(info.changelog, "[1,\"a\",null]");
    let null_body = "{\"tag_name\":\"v1.0.32\",\"body\":null}";
    let info = parse_release_json(null_body, "1.0.31", "arm64-v8a").unwrap();
    assert_eq!(info.changelog, "null");
    let missing_body = "{\"tag_name\":\"v1.0.32\"}";
    let info = parse_release_json(missing_body, "1.0.31", "arm64-v8a").unwrap();
    assert_eq!(info.changelog, "", "缺失键才回空串");
}

// vts-fold 数字判别: 容器内 numberToString(1.0→1, -0.0→-0, 1e21→1.0E21
// 走 Double.toString); 标量 tag_name Double 面保留 ".0"(getString 口径)。
#[test]
fn android_parse_release_numbers_follow_number_to_string_in_containers_and_double_to_string_scalar()
{
    let json = "{\"tag_name\":\"v1.0.32\",\"body\":{\"a\":1.0,\"b\":-0.0,\"c\":1e21,\"d\":1.5},\"assets\":[]}";
    let info = parse_release_json(json, "1.0.31", "arm64-v8a").unwrap();
    assert_eq!(
        info.changelog, "{\"a\":1,\"b\":-0,\"c\":1.0E21,\"d\":1.5}",
        "numberToString: 1.0→1, -0.0→-0; 1e21 非 long 回环走 Double.toString=1.0E21"
    );
    // 标量数字 tag_name: Double.toString 保留 ".0"(容器 numberToString 才折整)。
    let scalar = "{\"tag_name\":2.0,\"body\":\"x\",\"assets\":[]}";
    let info = parse_release_json(scalar, "1.0.31", "arm64-v8a").unwrap();
    assert_eq!(info.version, "2.0", "标量 Double → Double.toString 保留 .0");
}

// vts-fold 控制字符 quote 判别: \t \n \b \f \r 缩写, 其余 C0 \u00xx 小写。
#[test]
fn android_parse_release_container_strings_quote_control_chars() {
    let json = "{\"tag_name\":\"v1.0.32\",\"body\":{\"k\":\"a\\tb\\nc\\u0001d\"},\"assets\":[]}";
    let info = parse_release_json(json, "1.0.31", "arm64-v8a").unwrap();
    assert_eq!(
        info.changelog, "{\"k\":\"a\\tb\\nc\\u0001d\"}",
        "JSONStringer.string: \\t/\\n 缩写, U+0001 → \\u0001 小写"
    );
}

// vts-fold 构造词法判别: 安卓 JSONObject(text) 拒对象尾逗号(基线 catch →
// Err); 尾部垃圾容忍(只取 nextValue)。serde_json::from_str 双向都偏。
#[test]
fn android_parse_release_constructor_rejects_object_trailing_comma_and_tolerates_trailing_garbage()
{
    let trailing_comma = "{\"tag_name\":\"v1.0.32\",\"body\":\"x\",}";
    assert!(
        parse_release_json(trailing_comma, "1.0.31", "arm64-v8a").is_err(),
        "对象尾逗号安卓构造抛 JSONException → Err; serde/JVM 面接受"
    );
    let garbage = "{\"tag_name\":\"v1.0.32\",\"body\":\"x\"} 尾部垃圾";
    let info = parse_release_json(garbage, "1.0.31", "arm64-v8a").unwrap();
    assert_eq!(info.changelog, "x", "安卓构造只取 nextValue, 尾部垃圾容忍");
}

#[test]
fn mirror_rewrite_only_touches_release_download_paths() {
    // github_asset_url_is_rewritten_to_mirror / non_github_asset_url_passes_through_untouched
    let body = "{\"tag_name\":\"v1.0.47\",\"body\":\"x\",\"assets\":[\
{\"name\":\"app-arm64-v8a-release.apk\",\"browser_download_url\":\"https://github.com/lingion/sleepy-desktop/releases/download/v1.0.47/app-arm64-v8a-release.apk\"}]}";
    let info = parse_release_json(body, "1.0.46", "arm64-v8a").unwrap();
    assert_eq!(
        info.download_url,
        "https://gh.qdp.qzz.io/lingion/sleepy-desktop/releases/download/v1.0.47/app-arm64-v8a-release.apk"
    );
    let foreign = "{\"tag_name\":\"v1.0.47\",\"body\":\"x\",\"assets\":[\
{\"name\":\"app-arm64-v8a-release.apk\",\"browser_download_url\":\"https://example.com/a.apk\"}]}";
    let info = parse_release_json(foreign, "1.0.46", "arm64-v8a").unwrap();
    assert_eq!(info.download_url, "https://example.com/a.apk");
    // 非下载路径不改写。
    assert_eq!(
        mirror_download_url("https://github.com/lingion/sleepy-desktop/releases/tag/v1.0.47"),
        "https://github.com/lingion/sleepy-desktop/releases/tag/v1.0.47"
    );
}

#[test]
fn mirror_to_direct_fallback_is_idempotent_and_path_scoped() {
    // github_direct_url_is_derived_from_mirror_url_for_fallback
    let mirror =
        "https://gh.qdp.qzz.io/lingion/sleepy-desktop/releases/download/v1.0.47/app-arm64-v8a-release.apk";
    let direct =
        "https://github.com/lingion/sleepy-desktop/releases/download/v1.0.47/app-arm64-v8a-release.apk";
    assert_eq!(to_direct_github_url(mirror), direct);
    assert_eq!(to_direct_github_url(direct), direct);
    assert_eq!(
        to_direct_github_url("https://gh.qdp.qzz.io/other/page"),
        "https://gh.qdp.qzz.io/other/page"
    );
}

// ── parseMirrorPage (UpdateInfoParseTest mirrorPage_*) ────────────────

const MIRROR_PAGE: &str = r#"<html><head><title>Release v1.0.39</title></head><body>
<div data-pjax="true" data-test-selector="body-content" data-view-component="true" class="markdown-body tmp-my-3"><h2>v1.0.39</h2>
<p>Two changes: bug reported in <a class="issue-link" href="https://github.com/lingion/sleepy-desktop/issues/5">#5</a> is fixed.</p>
<h3>New</h3>
<p><strong>Each time slot keeps its own week range</strong></p>
<ul>
<li>Every time slot carries its own start week.</li>
<li>Slots that share a day stay separate.</li>
</ul>
<h3>Fixes</h3>
<ul>
<li><strong>Weekday header wrong date</strong> is fixed.</li>
</ul>
</div>
</body></html>"#;

#[test]
fn mirror_page_extracts_and_converts_headings_lists_bold_links() {
    // mirrorPage_extracts_markdown_body_block / mirrorPage_converts_headings_lists_bold_links
    let md = parse_mirror_page(MIRROR_PAGE, "v1.0.39");
    assert!(md.contains("Each time slot keeps its own week range"));
    assert!(md.contains("start week"));
    assert!(md.contains("## v1.0.39"));
    assert!(md.contains("### New"));
    assert!(md.contains("### Fixes"));
    assert!(md.contains("- Every time slot carries its own start week."));
    assert!(md.contains("**Each time slot keeps its own week range**"));
    assert!(md.contains("[#5](https://github.com/lingion/sleepy-desktop/issues/5)"));
}

#[test]
fn mirror_page_strips_tags_returns_empty_without_body_and_stops_at_first_div() {
    // mirrorPage_strips_unsafe_tags_and_keeps_text / no_markdown_body / multiple_bodies / multiline
    let md = parse_mirror_page(MIRROR_PAGE, "v1.0.39");
    assert!(!md.contains("<div"));
    assert!(!md.contains("class="));
    assert!(!md.contains("data-pjax"));
    assert!(!md.contains("</body>"));
    assert!(!md.contains("</html>"));
    assert_eq!(
        parse_mirror_page("<html><body>404</body></html>", "v1.0.39"),
        ""
    );
    let two = MIRROR_PAGE.replace(
        "</body>",
        "<div class=\"markdown-body\"><h2>comment</h2></div></body>",
    );
    let md = parse_mirror_page(&two, "v1.0.39");
    assert!(md.contains("Each time slot keeps its own week range"));
    assert!(!md.contains("comment"));
}

// ── UpdateNoticeCore (UpdateNoticeCoreTest) ───────────────────────────

#[test]
fn notice_visible_rules_match_version_scoped_dismissal() {
    let update = UpdateInfo {
        version: "1.2.0".into(),
        changelog: "notes".into(),
        download_url: "url".into(),
        is_update_available: true,
    };
    // new_update_is_visible_without_dismissal
    assert!(notice_visible(Some(&update), None));
    // dismissal_hides_only_the_same_version
    assert!(!notice_visible(Some(&update), Some("1.2.0")));
    let newer = UpdateInfo {
        version: "1.3.0".into(),
        ..update.clone()
    };
    assert!(notice_visible(Some(&newer), Some("1.2.0")));
    // no_update_or_blank_version_is_not_visible
    let unavailable = UpdateInfo {
        is_update_available: false,
        ..update.clone()
    };
    assert!(!notice_visible(Some(&unavailable), None));
    let blank = UpdateInfo {
        version: "".into(),
        ..update.clone()
    };
    assert!(!notice_visible(Some(&blank), None));
    assert!(!notice_visible(None, None));
}

// ── MarkdownBlocks (MarkdownBlocksTest) ───────────────────────────────

#[test]
fn markdown_heading_levels_and_paragraphs() {
    // parsesHeadingLevels / plainTextYieldsSingleParagraph
    assert_eq!(
        markdown_parse("## New\n\nbody"),
        vec![
            MarkdownBlock::Heading(2, "New".into()),
            MarkdownBlock::Paragraph("body".into())
        ]
    );
    let blocks = markdown_parse("v1.0.40\n\nThree additions and one fix.");
    assert_eq!(blocks.len(), 2);
    assert!(blocks
        .iter()
        .all(|b| matches!(b, MarkdownBlock::Paragraph(_))));
}

#[test]
fn markdown_consecutive_items_group_and_split_from_paragraph() {
    // parsesConsecutiveListItemsIntoOneGroup / keepsListSplitFromParagraph
    assert_eq!(
        markdown_parse("- a\n- b\n- c"),
        vec![MarkdownBlock::Bullet(vec![
            "a".into(),
            "b".into(),
            "c".into()
        ])]
    );
    assert_eq!(
        markdown_parse("intro:\n\n- a\n- b"),
        vec![
            MarkdownBlock::Paragraph("intro:".into()),
            MarkdownBlock::Bullet(vec!["a".into(), "b".into()]),
        ]
    );
}

#[test]
fn markdown_inline_bold_code_link_split() {
    // inlineBoldAndCodeAndLinkSplit
    let spans = markdown_parse_inline("看 **加粗** 和 `code` 与 [链接](https://x.y)");
    assert_eq!(
        spans,
        vec![
            MarkdownInline::Text("看 ".into()),
            MarkdownInline::Bold("加粗".into()),
            MarkdownInline::Text(" 和 ".into()),
            MarkdownInline::Code("code".into()),
            MarkdownInline::Text(" 与 ".into()),
            MarkdownInline::Link("链接".into(), "https://x.y".into()),
        ]
    );
}

#[test]
fn markdown_nested_indent_flattens_and_html_anchors_ignored() {
    // githubBulletWithNestedIndentIsTreatedAsListItem / htmlAnchorMetadataIsIgnoredInsteadOfRenderedAsText
    assert_eq!(
        markdown_parse("- a\n  - b"),
        vec![MarkdownBlock::Bullet(vec!["a".into(), "b".into()])]
    );
    assert_eq!(
        markdown_parse("<a id=\"zh-glass-menu\"></a>\n\n- visible fix"),
        vec![MarkdownBlock::Bullet(vec!["visible fix".into()])]
    );
}

#[test]
fn markdown_inline_html_tags_ignored_while_code_keeps_tag_text() {
    // inlineHtmlTagsAreIgnoredWhileTextAndCodeRemain
    let spans = markdown_parse_inline("<span>visible</span> text and `<tag>`");
    let rendered: String = spans.iter().map(|s| s.text()).collect();
    assert_eq!(rendered, "visible text and <tag>");
}

const PROBE_BODY: &str = "# 渲染探针一级标题\n\n## 二级标题: 粗体和代码\n\n这一段里有 **粗体片段**、`inline_code` 和 [一个链接](https://github.com/lingion/sleepy-desktop) 混排, 用来验证行内三种 span 共存时的切分顺序。\n\n### 三级标题: 列表形态\n\n- 纯文本列表项一\n- 含 **加粗** 的列表项二\n- 含 `代码` 的列表项三\n- 含 [链接文字](https://github.com) 的列表项四\n  - 带缩进的子项(应当被拍平成同级)\n* 星号列表项(另一种列表符)\n+ 加号列表项(第三种列表符)\n\n#### 四级标题: 段落折行\n\n第一行文字,\n第二行文字会被合并进同一个段落,\n第三行同样。\n\n##### 五级标题: 边界之前\n\n下面是奇葩边界:\n\n**未闭合的粗体段\n单独一个反引号 ` 出现在行中\n空方括号链接 []() 应原样保留\n嵌套括号 URL [文字](https://en.wikipedia.org/wiki/Sleep_(disorder))\n行首**粗体**紧贴行首\n行尾粗体紧贴行尾**\n###### 六级标题: 尽头\n\n连续多个空行上方, 下方是缩进列表:\n\n  - 缩进两个空格的项\n\t- tab 开头的项(注意这是 tab)\n\n普通文字恢复。本段结束后整个探针结束。";

#[test]
fn markdown_probe_all_nine_list_items_survive() {
    // probeMixedListMarkersAllBecomeBulletItems (9 项含缩进/tab/星号/加号)
    let blocks = markdown_parse(PROBE_BODY);
    let items: Vec<&str> = blocks
        .iter()
        .filter_map(|b| match b {
            MarkdownBlock::Bullet(items) => {
                Some(items.iter().map(|s| s.as_str()).collect::<Vec<_>>())
            }
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(items.len(), 9);
    assert!(items.iter().any(|i| i.starts_with("带缩进的子项")));
    assert!(items.iter().any(|i| i.starts_with("星号列表项")));
    assert!(items.iter().any(|i| i.starts_with("加号列表项")));
    assert!(items.iter().any(|i| i.starts_with("缩进两个空格的项")));
    assert!(items.iter().any(|i| i.starts_with("tab 开头的项")));
}

#[test]
fn markdown_probe_unclosed_bold_and_nested_paren_url_do_not_lose_text() {
    // probeUnclosedBoldStaysAsText / probeNestedParenUrlLinkParses
    let spans = markdown_parse_inline("**未闭合的粗体段");
    let joined: String = spans.iter().map(|s| s.text()).collect();
    assert_eq!(joined, "**未闭合的粗体段");
    let spans = markdown_parse_inline("[文字](https://en.wikipedia.org/wiki/Sleep_(disorder))");
    let joined: String = spans.iter().map(|s| s.text()).collect();
    assert!(joined.contains("文字"));
}

#[test]
fn markdown_probe_cjk_charset_survives_round_trip() {
    // probeNoContentLossAcrossWholeBody: 中文字符集合 parse+parseInline 前后一致。
    use std::collections::BTreeSet;
    let cjk = |s: &str| -> BTreeSet<char> {
        s.chars()
            .filter(|c| ('\u{4E00}'..'\u{9FFF}').contains(c))
            .collect()
    };
    let rendered: String = markdown_parse(PROBE_BODY)
        .iter()
        .flat_map(|b| match b {
            MarkdownBlock::Heading(_, t) => vec![t.clone()],
            MarkdownBlock::Bullet(items) => items.clone(),
            MarkdownBlock::Paragraph(t) => vec![t.clone()],
        })
        .flat_map(|t| markdown_parse_inline(&t))
        .map(|s| s.text().to_string())
        .collect();
    assert_eq!(cjk(PROBE_BODY), cjk(&rendered));
}

// ── ReleaseNotesContractTest (assets 实物) ────────────────────────────

#[test]
fn release_notes_asset_selects_each_apk_and_preserves_both_languages() {
    // publishedBodyPreservesBothLanguagesAndSelectsEachApk, 版本从实物 regex 提取。
    let markdown = release_notes_markdown();
    let version = release_notes_version();
    for abi in ["arm64-v8a", "armeabi-v7a", "x86_64", "universal"] {
        let assets: Vec<String> = ["arm64-v8a", "armeabi-v7a", "x86_64", "universal"]
            .iter()
            .map(|arch| {
                format!(
                    "{{\"name\":\"app-{arch}-release.apk\",\"browser_download_url\":\"https://github.com/lingion/sleepy-desktop/releases/download/v{version}/app-{arch}-release.apk\"}}"
                )
            })
            .collect();
        let json = serde_json::json!({
            "tag_name": format!("v{version}"),
            "body": markdown,
            "assets": serde_json::from_str::<serde_json::Value>(&format!("[{}]", assets.join(","))).unwrap(),
        })
        .to_string();
        let info = parse_release_json(&json, "1.0.66", abi).unwrap();
        assert!(info.is_update_available);
        assert_eq!(info.version, version);
        assert_eq!(info.changelog, markdown);
        assert_eq!(
            info.download_url,
            format!("https://gh.qdp.qzz.io/lingion/sleepy-desktop/releases/download/v{version}/app-{abi}-release.apk")
        );
    }
    // 双语: 恰好两个一级标题 (# Sleepy v1.1.0 英中各一)。
    let blocks = markdown_parse(markdown);
    let h1 = blocks
        .iter()
        .filter(|b| matches!(b, MarkdownBlock::Heading(1, _)))
        .count();
    assert_eq!(h1, 2);
    // 每个非空白源行经块+行内解析后可见文本不丢。
    let visible =
        |t: &str| -> String { markdown_parse_inline(t).iter().map(|s| s.text()).collect() };
    let rendered: Vec<String> = blocks
        .iter()
        .flat_map(|b| match b {
            MarkdownBlock::Heading(_, t) => vec![t.clone()],
            MarkdownBlock::Bullet(items) => items.clone(),
            MarkdownBlock::Paragraph(t) => vec![t.clone()],
        })
        .map(|t| visible(t.as_str()))
        .collect();
    let expected: Vec<String> = markdown
        .lines()
        .filter(|l| !sleepy_core::format::kotlin_is_blank(l))
        .map(|l| {
            let re = fancy_regex::Regex::new(r"^(#{1,6}|-)\s+").unwrap();
            re.replace(l, "").to_string()
        })
        .map(|l| visible(l.as_str()))
        .collect();
    assert_eq!(expected, rendered);
}

/// ReleaseNotesContractTest.websiteHtmlAlsoSurvivesTheMirrorFallback
/// (ReleaseNotesContractTest.kt:32-44)。
/// 基线用 Assume.assumeNotNull(SLEEPY_RELEASE_MIRROR_FIXTURE) 显式跳过夹具缺失的
/// 环境; Rust 侧选运行时环境变量门控: 夹具未设置时打印 skip 标记后早退, 存在时
/// 跑完整断言 — 输出里的 SKIP 行是显式跳过证据, 非静默通过。
/// CI 编排: 由 sleepy-site marked 真实产物产出镜像页 HTML, 设置
/// SLEEPY_RELEASE_MIRROR_FIXTURE=<路径> 后 cargo test -p sleepy-app
/// --test screens_mine_about 即启用本例。
#[test]
fn website_html_also_survives_the_mirror_fallback() {
    let Some(fixture) = std::env::var("SLEEPY_RELEASE_MIRROR_FIXTURE").ok() else {
        println!("SKIP website_html_also_survives_the_mirror_fallback: requires SLEEPY_RELEASE_MIRROR_FIXTURE");
        return;
    };
    let html = std::fs::read_to_string(&fixture).expect("mirror fixture 读取失败");
    let mirrored = parse_mirror_page(&html, &format!("v{}", release_notes_version()));
    // HTML 折行可把同一列表切成相邻 Bullet 块: 比较逐项保留类型与行内格式,
    // 不比分组细节 (与基线 items() 摊平一致)。
    fn items(markdown: &str) -> Vec<MarkdownBlock> {
        markdown_parse(markdown)
            .into_iter()
            .flat_map(|block| match block {
                MarkdownBlock::Bullet(list) => list
                    .into_iter()
                    .map(|item| MarkdownBlock::Bullet(vec![item]))
                    .collect::<Vec<_>>(),
                other => vec![other],
            })
            .collect()
    }
    assert_eq!(items(release_notes_markdown()), items(&mirrored));
}

#[test]
fn attribution_assets_are_reference_tree_verbatim() {
    // 实物锁: 193 条 attributions + 9 分组 + 1 条 parsers notice。
    let entries = attributions_entries();
    assert_eq!(entries.len(), 193);
    assert_eq!(
        attributions_groups(),
        vec![
            "sources",
            "libraries",
            "dependencies",
            "data",
            "design",
            "glass-research",
            "vendor",
            "background",
            "protocol-research"
        ]
    );
    let notices = parsers_notices();
    assert_eq!(notices.len(), 1);
    assert_eq!(
        notices[0].name,
        "本数据基于 dIT8Zv/WakeupSchedule_BUPT 修改"
    );
    assert_eq!(notices[0].license, "Apache License 2.0");
}

#[test]
fn asset_bytes_match_reference_tree_sha256() {
    // 审查 M-6: verbatim 锁内容本身, 不只条数。sha256 与冻结参照树
    // (android-v110-reference b356e2349) 逐文件一致 (审查轮人工核验同值)。
    let hash = sha256_test_support::sha256_hex;
    assert_eq!(
        hash(include_str!("../src/screens/mine/assets/ATTRIBUTIONS.json").as_bytes()),
        "650232f7c2b446ebc6b886d8a71aefd1f5d115bed45be1dc22e787604fc6dd0f"
    );
    assert_eq!(
        hash(include_str!("../src/screens/mine/assets/PARSERS_NOTICE.json").as_bytes()),
        "1674dd9cc504678d1759e04416b357813c6185578e140f3eface933efe85dfc1"
    );
    assert_eq!(
        hash(release_notes_markdown().as_bytes()),
        "2d81ea1f8e288c035b3727f00b967bccdc5d87a7c1c796d005370f8ec4a0c8cc"
    );
    assert_eq!(
        hash(include_str!("../src/screens/mine/assets/ChinaGeoJson-LICENSE.txt").as_bytes()),
        "a6389ee4eb9a6f2fc34e3c062c7341dfa96d0640f2a5d264354984f10bb63bd9"
    );
    assert_eq!(
        hash(include_str!("../src/screens/mine/assets/NLSC-NOTICE.txt").as_bytes()),
        "e0984e983702a71bf6438c86a6118803a0630d8d8c8fc489430ebe7d2e8037ee"
    );
    // notices/ 6 份逐文件锁 (参照树 diff -rq 一致的实物哈希)。
    let notices: [(&str, &str); 6] = [
        (
            include_str!("../src/screens/mine/assets/notices/FLClash-GPL-3.0.txt"),
            "3972dc9744f6499f0f9b2dbf76696f2ae7ad8af9b23dde66d6af86c9dfb36986",
        ),
        (
            include_str!("../src/screens/mine/assets/notices/Flutter-BSD-3-Clause.txt"),
            "89519eca6f7b9529b35bdddd623a58c3af06a88c458dbd6531ddb4675acf75a9",
        ),
        (
            include_str!("../src/screens/mine/assets/notices/Kyant-Backdrop-Apache-2.0.txt"),
            "cf96a8b6ffc27b4d1e184d80afec475b09fe921c1dcc491ad74c0e8478a77d31",
        ),
        (
            include_str!("../src/screens/mine/assets/notices/NexioSchedule-AGPL-3.0.txt"),
            "0d96a4ff68ad6d4b6f1f30f713b18d5184912ba8dd389f86aa7710db079abcb0",
        ),
        (
            include_str!("../src/screens/mine/assets/notices/SleepDown-LICENSE.md"),
            "f4c89976e3986b7105d7a6d2d509fe4baa845f3a033f58bb8021629d34731023",
        ),
        (
            include_str!("../src/screens/mine/assets/notices/SleepDown-THIRD_PARTY_NOTICES.md"),
            "a24cd028cbc6677d941b59891809cf13e4d9f1f9b604cf7350e7dbd2d007ae68",
        ),
    ];
    for (i, (text, expected)) in notices.iter().enumerate() {
        assert_eq!(
            hash(text.as_bytes()),
            *expected,
            "notices 文件 {i} 内容与参照树哈希不符"
        );
    }
}

// ── UnlockTapCounter (AboutUnlockTest 折算) ───────────────────────────

#[test]
fn unlock_counter_seventh_tap_arms_and_reset_allows_retry() {
    // seventhVersionTapShowsPasswordDialogAndCancelAllowsRetry:
    // 6 次不触发, 第 7 次触发; 取消复位后再 7 次仍触发。
    let mut counter = UnlockTapCounter::default();
    for i in 0..6 {
        assert!(!counter.register_tap(1000 + i * 100));
    }
    assert!(counter.register_tap(1600));
    counter.reset();
    for i in 0..6 {
        assert!(!counter.register_tap(2000 + i * 100));
    }
    assert!(counter.register_tap(2600));
}

#[test]
fn unlock_counter_window_expiry_restarts_count() {
    // :22 nowMs - firstTapAt > 60000 才重置 (恰 60000 不重置)。
    let mut counter = UnlockTapCounter::default();
    assert!(!counter.register_tap(0));
    // 窗口内第 2 次。
    assert!(!counter.register_tap(60_000));
    // 超窗 → 重置为第 1 次; 之后再 6 次才 armed。
    assert!(!counter.register_tap(60_001));
    for i in 1..6 {
        assert!(!counter.register_tap(60_001 + i));
    }
    assert!(counter.register_tap(60_007));
    // versionInformationCardAlsoOpensPasswordDialog: 两处入口共享同一计数器
    // (结构锁: AboutScreen :129-131/:343 都调 tapVersion → 同一 counter 实例)。
}

// ── FeedbackComposer (FeedbackComposerTest) ───────────────────────────

fn diagnostic() -> Diagnostic {
    Diagnostic {
        version_name: "1.0.42".into(),
        version_code: 42,
        android_version: "14".into(),
        brand: "Google".into(),
        model: "Pixel 7".into(),
        resolution: "1080x2400".into(),
        locale: "zh-CN".into(),
        is_debug: true,
    }
}

#[test]
fn feedback_github_url_encodes_and_orders_template_title_body() {
    // githubUrl_encodesTitleBodyAndAppendsDiagnostics / githubUrl_includesTemplateBeforeTitle
    let url = github_issue_url("Bug: 中文 & 符号", "描述\n含 & 符号", &diagnostic(), None);
    assert!(url.starts_with("https://github.com/lingion/sleepy-desktop/issues/new?"));
    assert!(url.contains("title="));
    assert!(url.contains("body="));
    assert!(!url.contains(' '));
    assert!(url.contains("VersionCode%3A"));
    assert!(url.contains("Android%3A"));
    let url = github_issue_url("Test", "Desc", &diagnostic(), Some("bug_report"));
    assert!(url.find("template=").unwrap() < url.find("title=").unwrap());
    assert!(!url.ends_with('&'));
    // 空模板不产出 template= 段。
    let url = github_issue_url("Test", "Desc", &diagnostic(), Some(""));
    assert!(!url.contains("template="));
}

#[test]
fn feedback_mailto_uses_confirmed_address_and_encodes() {
    // mailtoUri_usesConfirmedAddressAndEncodesFields / urls_haveNoTrailingAmpersand
    let url =
        sleepy_app::screens::mine::about::mailto_uri("中文标题", "内容\n和&符号", &diagnostic());
    assert!(url.starts_with("mailto:lingion@hrbeu.edu.cn?subject="));
    assert!(url.contains("body="));
    assert!(!url.contains(' '));
    assert!(url.contains("VersionCode%3A"));
    assert!(!url.ends_with('&'));
}

#[test]
fn feedback_diagnostic_block_contains_all_fields_and_escapes_markdown() {
    // diagnosticBlock_containsAllFieldsAndBuildType / releaseBuild / escapesMarkdownCharacters
    let block = sleepy_app::screens::mine::about::format_diagnostic(&diagnostic());
    assert!(block.contains("**Version:** 1.0.42"));
    assert!(block.contains("**VersionCode:** 42"));
    assert!(block.contains("**Android:** 14"));
    assert!(block.contains("**Device:** Google Pixel 7"));
    assert!(block.contains("**Resolution:** 1080x2400"));
    assert!(block.contains("**Locale:** zh-CN"));
    assert!(block.contains("**Build:** Debug"));
    let release = Diagnostic {
        is_debug: false,
        ..diagnostic()
    };
    let block = sleepy_app::screens::mine::about::format_diagnostic(&release);
    assert!(block.contains("**Build:** Release"));
    assert!(!block.contains("**Build:** Debug"));
    let injected = Diagnostic {
        version_name: "**injected**".into(),
        ..diagnostic()
    };
    let block = sleepy_app::screens::mine::about::format_diagnostic(&injected);
    assert!(block.contains("\\*\\*injected\\*\\*"));
}

// ── QqJoin (QqJoinTest) ───────────────────────────────────────────────

#[test]
fn qq_group_card_uris_carry_group_number() {
    // groupCardScheme_carriesGroupNumberAsUin / groupCardSchemeAlternate_acceptsGroupNumber
    assert_eq!(
        qq_group_card_uri("1063407652"),
        "mqqapi://card/show_pslcard?src_type=internal&version=1&card_type=group&uin=1063407652"
    );
    assert_eq!(
        qq_group_card_uri_alt("1063407652"),
        "mqqapi://card/show_pslg?src_type=internal&version=1&groupuin=1063407652"
    );
}

#[test]
fn qq_official_component_requires_key_and_web_fallback_opens_qm() {
    // officialComponentUri_requiresKey_neverBuiltFromGroupNumberAlone / webFallbackUri_opensQmGroupPage
    assert_eq!(official_join_component_uri("1063407652", None), None);
    assert_eq!(official_join_component_uri("1063407652", Some("  ")), None);
    let with_key = official_join_component_uri("1063407652", Some("lTKabc123HTg")).unwrap();
    assert!(with_key.starts_with("mqqopensdkapi://bizAgent/qm/qr?url="));
    assert!(with_key.contains("k%3DlTKabc123HTg"));
    assert!(with_key.contains("qm.qq.com"));
    assert_eq!(
        qq_web_fallback_uri("1063407652"),
        "https://qm.qq.com/cgi-bin/qm/qr?from=app&jump_from=webapi&href=1063407652"
    );
}

// ── 更新状态机 (AboutScreen + UpdateChangelogDialog 源码抽取) ─────────

#[test]
fn update_state_check_guard_and_dialog_visibility() {
    // AboutScreen :207-209 Checking 时重入直接 return;
    // UpdateChangelogDialog :56-58/:220 只有四态弹窗。
    assert!(check_update_guard(&UpdateUiState::Idle));
    assert!(!check_update_guard(&UpdateUiState::Checking));
    assert!(check_update_guard(&UpdateUiState::UpdateAvailable {
        version: "1".into(),
        changelog: "".into(),
        url: "".into()
    }));
    let available = UpdateUiState::UpdateAvailable {
        version: "1.2.0".into(),
        changelog: "notes".into(),
        url: "u".into(),
    };
    let view = update_dialog_view(&available, false);
    assert!(view.visible);
    assert!(view.dismiss_enabled);
    assert_eq!(view.title_key, "update_found_title");
    assert_eq!(view.version, "1.2.0");
    assert_eq!(
        view.buttons,
        vec![UpdateDialogButton::Cancel, UpdateDialogButton::Download]
    );
    // Idle/Checking/NoUpdate 不弹窗。
    assert!(!update_dialog_view(&UpdateUiState::Idle, false).visible);
    assert!(!update_dialog_view(&UpdateUiState::Checking, false).visible);
    assert!(!update_dialog_view(&UpdateUiState::NoUpdate("1.2.0".into()), false).visible);
}

#[test]
fn update_state_downloading_blocks_dismiss_and_installing_has_no_buttons() {
    // :82-84 Downloading 时 dismiss 被吞; :168-180 只有取消下载;
    // :215 Installing 无按钮; :77 progress 仅 Downloading 有值否则 -1。
    let downloading = UpdateUiState::Downloading(42);
    let view = update_dialog_view(&downloading, false);
    assert!(view.visible);
    assert!(!view.dismiss_enabled);
    assert_eq!(view.title_key, "update_downloading");
    assert_eq!(view.progress, Some(42));
    assert_eq!(view.buttons, vec![UpdateDialogButton::CancelDownload]);
    let installing = UpdateUiState::Installing;
    let view = update_dialog_view(&installing, false);
    assert_eq!(view.title_key, "update_installing");
    assert!(view.buttons.is_empty());
    assert_eq!(view.progress, None);
    assert_eq!(view.version, "");
}

#[test]
fn update_state_failed_retry_routes_by_is_check_failure() {
    // :619-623 Failed.isCheckFailure → 重查, 否则重下载; :181-213 取消+重试。
    let check_fail = UpdateUiState::Failed {
        message: "HTTP 500".into(),
        version: "".into(),
        changelog: "".into(),
        url: "".into(),
        is_check_failure: true,
    };
    let view = update_dialog_view(&check_fail, false);
    assert_eq!(
        view.buttons,
        vec![UpdateDialogButton::Cancel, UpdateDialogButton::Retry]
    );
    assert_eq!(view.fail_message.as_deref(), Some("HTTP 500"));
    assert_eq!(view.retry_is_recheck, Some(true));
    let download_fail = UpdateUiState::Failed {
        message: "timeout".into(),
        version: "1.2.0".into(),
        changelog: "notes".into(),
        url: "u".into(),
        is_check_failure: false,
    };
    let view = update_dialog_view(&download_fail, false);
    assert_eq!(view.retry_is_recheck, Some(false));
    assert_eq!(view.version, "1.2.0");
}

#[test]
fn update_check_toggle_off_clears_notice_cache() {
    // AboutScreen :429-435 写偏好, 关闭时 UpdateNotifier.clearCache。
    let on = update_check_toggle(true);
    assert!(on.persist_value);
    assert!(!on.clear_cache);
    let off = update_check_toggle(false);
    assert!(!off.persist_value);
    assert!(off.clear_cache);
}

#[test]
fn download_progress_clamps_and_coerces_total() {
    // UpdateManager :107 total coerceAtLeast(1); :119 (downloaded*100/total) coerceIn(0,100)。
    assert_eq!(download_progress(0, 0), 0);
    assert_eq!(download_progress(50, 100), 50);
    assert_eq!(download_progress(100, 100), 100);
    assert_eq!(download_progress(200, 100), 100);
    assert_eq!(download_progress(1, 0), 100);
}

// ── 批次 5: 关于页细节收尾 (G10-001 / G10-004 / G10-007) ───────────────

#[test]
fn top_version_label_shares_version_name_source() {
    // AboutScreen.kt:330-339 "v${BuildConfig.VERSION_NAME}", 与
    // about_version_detail 卡片内版本串同一真源常量, 不允许各自硬编码。
    assert_eq!(about_top_version_label(), format!("v{VERSION_NAME}"));
    assert_eq!(about_top_version_label(), "v0.1.0");
}

#[test]
fn update_button_text_key_switches_on_checking_state() {
    // AboutScreen.kt:402-406: Checking 态显示 about_update_checking, 否则
    // about_update, 与 SleepyGlassActionButton enabled = uiState !is Checking
    // 共享同一 checking 真值。
    assert_eq!(about_update_button_text_key(false), "about_update");
    assert_eq!(about_update_button_text_key(true), "about_update_checking");
}

#[test]
fn author_link_target_is_github_profile_not_repo() {
    // AboutScreen.kt:589 固定字面量 "https://github.com/lingion" 是作者个人主页,
    // 与仓库地址 ABOUT_SOURCE_URL("https://github.com/lingion/sleepy-desktop")不同,
    // 不得合并复用同一常量。
    assert_eq!(ABOUT_AUTHOR_GITHUB_URL, "https://github.com/lingion");
    assert_ne!(ABOUT_AUTHOR_GITHUB_URL, ABOUT_SOURCE_URL);
}
