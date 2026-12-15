//! host-runtime 义务 1 消费接缝: buildImportPreview 对位
//! (基线 ImportSheet.kt:1962-1996)。looksLikeShareCode 窄窗 →
//! fetchScheduleJson(注入假 transport) → ScheduleParser.parse;
//! 失败 → import_failed 统一错误; 非口令文本零外呼直解析。

use sleepy_app::desktop::wakeup_client::{PostReply, WakeUpTransport};
use sleepy_app::screens::import::entry::{ImportError, MSG_CONTENT_EMPTY};
use sleepy_app::screens::import::preview_chain::{build_import_preview, PreviewOutcome};
use sleepy_core::wakeup::crypto;
use sleepy_core::wakeup::protocol::{self, V6170};

const RAND10: &str = "Ab3dEf6hIj";
const TOKEN: &str = "T0kEnAbCdE";
const NOW_MS: i64 = 1_760_000_000_000;

struct HappyTransport {
    calls: std::cell::Cell<usize>,
}

impl HappyTransport {
    fn new() -> Self {
        Self {
            calls: std::cell::Cell::new(0),
        }
    }
}

impl WakeUpTransport for HappyTransport {
    fn post_form(
        &self,
        _url: &str,
        _body: &str,
        _headers: &[(String, String)],
    ) -> Result<PostReply, String> {
        let nth = self.calls.get();
        self.calls.set(nth + 1);
        if nth == 0 {
            let key = format!("{}#G4", &RAND10[..5]);
            let sign_b = crypto::native_hex_encode(&crypto::des_encrypt(
                &format!("{RAND10}##{TOKEN}"),
                &key,
            ));
            Ok(PostReply {
                status: 200,
                text: serde_json::json!({ "data": sign_b }).to_string(),
            })
        } else {
            let five = include_str!(
                "../../sleepy-core/tests/fixtures/android/wakeup/share-five-segments-sanitized.txt"
            );
            let rc4_key = protocol::get_rc4_key(TOKEN, &V6170);
            let inner = serde_json::json!({ "shareData": five }).to_string();
            let encrypted = crypto::bytes_to_base64(&crypto::rc4(&inner, &rc4_key));
            Ok(PostReply {
                status: 200,
                text: serde_json::json!({ "data": { "data": encrypted } }).to_string(),
            })
        }
    }
}

struct DownTransport;

impl WakeUpTransport for DownTransport {
    fn post_form(
        &self,
        _url: &str,
        _body: &str,
        _headers: &[(String, String)],
    ) -> Result<PostReply, String> {
        Ok(PostReply {
            status: 503,
            text: String::new(),
        })
    }
}

#[test]
fn blank_text_rejects_content_empty_before_any_io() {
    let transport = HappyTransport::new();
    let out = build_import_preview("  \n ", 0, RAND10, NOW_MS, &transport);
    assert_eq!(
        Some((ImportError::ContentEmpty, MSG_CONTENT_EMPTY)),
        out.rejected()
    );
    assert_eq!(0, transport.calls.get());
}

#[test]
fn share_code_goes_online_then_parses_thirty_five_courses() {
    let transport = HappyTransport::new();
    let out = build_import_preview("abcdefgh12345678", 42, RAND10, NOW_MS, &transport);
    match out {
        PreviewOutcome::Parsed(parsed) => {
            assert_eq!(35, parsed.courses.len());
            assert_eq!("WakeUp source term", parsed.table_name);
        }
        other => panic!("expected Parsed, got {other:?}"),
    }
    assert_eq!(2, transport.calls.get());
}

#[test]
fn online_failure_rejects_import_failed_with_vendor_detail() {
    let out = build_import_preview("abcdefgh12345678", 0, RAND10, NOW_MS, &DownTransport);
    assert_eq!(
        Some((
            ImportError::ImportFailed,
            "WakeUP 服务请求失败（HTTP 503）。"
        )),
        out.rejected()
    );
}

#[test]
fn plain_wakeup_json_parses_offline_with_zero_network_calls() {
    let transport = HappyTransport::new();
    let text = r#"{"name":"离线表","courses":[{"name":"高数","day":1,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"},{"node":2,"startTime":"08:55","endTime":"09:40"}],"nodesPerDay":2}}"#;
    let out = build_import_preview(text, 0, RAND10, NOW_MS, &transport);
    match out {
        PreviewOutcome::Parsed(parsed) => {
            assert_eq!(1, parsed.courses.len());
            assert_eq!("离线表", parsed.table_name);
        }
        other => panic!("expected Parsed, got {other:?}"),
    }
    assert_eq!(0, transport.calls.get());
}

#[test]
fn unparseable_text_rejects_import_failed_with_parser_message() {
    let transport = HappyTransport::new();
    // v2 显式拒绝分支(magic 行 sleepy-v2): parser 文案原样进 import_failed。
    let text = "# sleepy-v2\n{\"courses\":[]}";
    let out = build_import_preview(text, 0, RAND10, NOW_MS, &transport);
    match out {
        PreviewOutcome::Rejected {
            error: ImportError::ImportFailed,
            detail,
        } => {
            assert!(detail.contains("升级"), "detail={detail}");
        }
        other => panic!("expected Rejected(ImportFailed), got {other:?}"),
    }
    assert_eq!(0, transport.calls.get());
}
