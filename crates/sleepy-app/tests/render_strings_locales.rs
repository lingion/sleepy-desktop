//! 多语言覆盖契约: Android 随包的 es / ja / zh-rTW 三套 strings.xml,
//! 桌面语言选择器同样提供 es / ja / zh-TW, 选中后已知键必须解析为对应语言,
//! 不得回落中文。

use sleepy_app::render::strings::{resolve_string, resolve_string_locale};
use std::path::PathBuf;

/// (locale, 键, 基线 values-<locale> 逐字文案)。
const SPOT: &[(&str, &str, &str)] = &[
    ("es", "about_author", "Autor"),
    ("ja", "about_author", "作者"),
    ("zh-TW", "about_author", "作者"),
    (
        "es",
        "settings_grid_show_separators",
        "Mostrar separadores de cuadrícula",
    ),
    (
        "ja",
        "settings_grid_show_separators",
        "グリッド区切り線を表示",
    ),
    ("zh-TW", "settings_grid_show_separators", "顯示網格分隔線"),
    ("es", "schedule_week_prefix", "Semana %1$d"),
    ("ja", "schedule_week_prefix", "第 %1$d 週"),
    ("zh-TW", "schedule_week_prefix", "第 %1$d 週"),
    (
        "es",
        "about_version_detail",
        "Versión %1$s (Compilación %2$d)",
    ),
    (
        "ja",
        "about_version_detail",
        "バージョン %1$s（ビルド %2$d）",
    ),
    ("zh-TW", "about_version_detail", "版本 %1$s（建構 %2$d）"),
];

#[test]
fn es_ja_zh_tw_resolve_baseline_text() {
    for (locale, key, want) in SPOT {
        assert_eq!(resolve_string_locale(key, locale), *want, "{locale} {key}");
    }
}

#[test]
fn locale_aliases_share_one_table() {
    for (a, b) in [("zh-TW", "zh_TW"), ("zh-TW", "zh-Hant"), ("ja", "ja-JP")] {
        assert_eq!(
            resolve_string_locale("about_author", a),
            resolve_string_locale("about_author", b),
            "{a} vs {b}"
        );
    }
    assert_eq!(resolve_string_locale("about_author", "es-MX"), "Autor");
}

#[test]
fn unsupported_locale_and_unknown_key_keep_old_behavior() {
    assert_eq!(
        resolve_string_locale("about_author", "fr"),
        resolve_string("about_author")
    );
    assert_eq!(
        resolve_string_locale("no_such_key_zzz", "ja"),
        "no_such_key_zzz"
    );
}

fn android_res_dir() -> Option<PathBuf> {
    let dir = std::env::var_os("SLEEPY_ANDROID_RES")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/Users/lingion_k/sleepy/app/src/main/res"));
    dir.join("values/strings.xml").exists().then_some(dir)
}

/// 简单 strings.xml 解析: 与 aapt2 运行期口径一致地还原转义。
fn parse_strings(xml: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for chunk in xml.split("<string name=\"").skip(1) {
        let Some((name, rest)) = chunk.split_once('"') else {
            continue;
        };
        let Some((_, body)) = rest.split_once('>') else {
            continue;
        };
        let Some((raw, _)) = body.split_once("</string>") else {
            continue;
        };
        out.push((name.to_string(), unescape(raw)));
    }
    out
}

/// aapt2 StringBuilder 口径: 先解 XML 实体; 未转义的 `"` 切换引号态且不输出;
/// 引号外空白合并为单个空格并去首尾; `\\n` `\\t` `\\uXXXX` 与其余 `\\x` 还原为字面字符。
fn unescape(raw: &str) -> String {
    let s = raw
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&");
    let mut out = String::with_capacity(s.len());
    let mut quoted = false;
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\\' => match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some('u') => {
                    let hex: String = (0..4).filter_map(|_| it.next()).collect();
                    if let Some(ch) = u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32) {
                        out.push(ch);
                    }
                }
                Some(x) => out.push(x),
                None => out.push('\\'),
            },
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            c => out.push(c),
        }
    }
    if !quoted && out.ends_with(' ') {
        out.pop();
    }
    out
}

/// 桌面中文表已有的键, 在每个随包语言(含 en)里有译文时必须逐字等于基线译文。
#[test]
fn every_known_key_matches_android_locale_files() {
    let Some(res) = android_res_dir() else {
        eprintln!("skip: Android res dir not found (set SLEEPY_ANDROID_RES)");
        return;
    };
    for (locale, dir) in [
        ("en", "values-en"),
        ("es", "values-es"),
        ("ja", "values-ja"),
        ("zh-TW", "values-zh-rTW"),
    ] {
        let xml = std::fs::read_to_string(res.join(dir).join("strings.xml")).unwrap();
        let mut checked = 0;
        let mut bad = Vec::new();
        for (key, want) in parse_strings(&xml) {
            if resolve_string(&key) == key {
                continue; // 桌面尚无此键(未移植界面), 由 android_keys 契约兜底
            }
            checked += 1;
            let got = resolve_string_locale(&key, locale);
            if got != want {
                bad.push(format!("{key}: {got:?} != {want:?}"));
            }
        }
        assert!(checked > 300, "{locale} 只核对了 {checked} 个键");
        assert!(
            bad.is_empty(),
            "{locale} 有 {} 个键与基线不一致, 前 5 个: {:?}",
            bad.len(),
            &bad[..bad.len().min(5)]
        );
    }
}
