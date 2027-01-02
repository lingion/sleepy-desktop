//! M-148 / FMT-04: 备份包文本读取的非法 UTF-8 容错 (基线 b356e2349)。
//! 安卓 `MigrationPackageCodec.read` 对 manifest 与 modules/*.json 一律走
//! `zip.readBytes().toString(Charsets.UTF_8)`: 非法字节替换为 U+FFFD 后继续解析,
//! 不因字节非法而报 `manifest unreadable` / `backup ZIP unreadable`。

use std::io::Write;

use sleepy_core::migration::package;
use sleepy_core::migration::{Manifest, MigrationModule};

/// 非法 UTF-8 单字节: 安卓替换为 U+FFFD (EF BF BD), 桌面 from_utf8_lossy 同值。
const REPLACEMENT: &str = "\u{FFFD}";

fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, data) in entries {
        w.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(data).unwrap();
    }
    w.finish().unwrap().into_inner()
}

#[test]
fn decode_entry_text_replaces_illegal_bytes_with_fffd() {
    assert_eq!(
        package::decode_entry_text(b"{\"a\":\"x\xFFy\"}"),
        format!("{{\"a\":\"x{REPLACEMENT}y\"}}")
    );
    // 截断的多字节序列同样替换 (与 Java 解码器一致: 非法段一个 U+FFFD)。
    assert_eq!(
        package::decode_entry_text(b"ok\xE4\xB8"),
        format!("ok{REPLACEMENT}")
    );
    assert_eq!(package::decode_entry_text(b"plain"), "plain");
}

#[test]
fn module_text_with_illegal_bytes_is_decoded_lossy_and_kept() {
    let manifest = Manifest {
        created_at: 7,
        modules: vec!["preferences".into()],
        ..Default::default()
    };
    let mut payload = b"{\"files\":{\"sleepy_prefs\":{\"entries\":{\"name\":\"".to_vec();
    payload.push(0xFF);
    payload.extend_from_slice(b"\"}}}}");
    let bytes = zip_bytes(&[
        (
            "manifest.json",
            package::encode_manifest(&manifest).as_bytes(),
        ),
        ("modules/preferences.json", &payload),
    ]);

    let content = package::read(&bytes).unwrap();
    let text = &content.modules[&MigrationModule::Preferences];
    assert!(text.contains(REPLACEMENT));
    assert!(!text.contains('\u{FF}'));
    // 文本仍以字符串原样进入内容, 交由下游 prefs 解码。
    assert!(text.ends_with("\"}}}}"));
}

#[test]
fn manifest_with_illegal_bytes_is_parsed_after_replacement() {
    // 安卓先 toString(UTF_8) 再 decodeManifest: 非法字节不构成 manifest unreadable。
    // 非法字节放在未知字段的字符串值里 (ignoreUnknownKeys 容忍), 替换为 U+FFFD 后照常解析。
    let mut text = b"{\"format\":\"sleepy-migration\",\"version\":1,\"createdAt\":3,\"modules\":[\"database\"],\"note\":\"x".to_vec();
    text.push(0xFF);
    text.extend_from_slice(b"y\"}");
    let bytes = zip_bytes(&[("manifest.json", &text)]);

    let content = package::read(&bytes).unwrap();
    assert_eq!(content.manifest.created_at, 3);
    assert_eq!(content.manifest.modules, vec!["database".to_string()]);
}

#[test]
fn module_with_illegal_bytes_does_not_fail_as_unreadable_zip() {
    // 旧实现在这里报 backup ZIP unreadable; 安卓以 U+FFFD 继续, 读取整体成功。
    let manifest = Manifest {
        created_at: 1,
        modules: vec!["database".into()],
        ..Default::default()
    };
    let bytes = zip_bytes(&[
        (
            "manifest.json",
            package::encode_manifest(&manifest).as_bytes(),
        ),
        ("modules/database.json", b"{\"x\":\"\xFF\"}"),
    ]);

    let content = package::read(&bytes).unwrap();
    assert_eq!(
        content.modules[&MigrationModule::Database],
        format!("{{\"x\":\"{REPLACEMENT}\"}}")
    );
}
