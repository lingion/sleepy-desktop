//! host-runtime 义务 1: WakeUp fetchScheduleJson 网络链(app 层实体)。
//! 基线 WakeUpShareClient.kt:56-115(两段 POST/15s 超时/头部/vendor 中文错误文案)
//! + ImportSheet.kt:1962-1996 buildImportPreview 消费链。
//!   网络实体注入假 transport, 本机零真实外呼; reqwest 生产适配器只做编译验证,
//!   真实网络行为列 CI 冒烟清单。

use sleepy_app::desktop::wakeup_client::{
    fetch_schedule_json_with, form_headers, PostReply, WakeUpTransport, CONNECT_TIMEOUT_MS,
    READ_TIMEOUT_MS,
};
use sleepy_core::wakeup::crypto;
use sleepy_core::wakeup::protocol::{self, Device, V6170};

const RAND10: &str = "Ab3dEf6hIj";
const TOKEN: &str = "T0kEnAbCdE";
const NOW_MS: i64 = 1_760_000_000_000;
const CODE: &str = "abcdefgh12345678";

fn five_segments() -> String {
    include_str!(
        "../../sleepy-core/tests/fixtures/android/wakeup/share-five-segments-sanitized.txt"
    )
    .to_string()
}

/// 一次 post_form 调用的记录: (url, body, headers)。
type RecordedCall = (String, String, Vec<(String, String)>);

/// 按 vendor 协议构造两段合法响应的假 transport, 记录请求序与头部。
struct FakeTransport {
    antispam_status: u16,
    antispam_text: String,
    share_status: u16,
    share_text: String,
    calls: std::cell::RefCell<Vec<RecordedCall>>,
}

impl FakeTransport {
    fn happy() -> Self {
        // signB = DES(rand10 + "##" + token, rand10[..5]+"#G4") hex;
        // token_from_sign_b 校验前 10 字符 = rand10, token = text[12..22]。
        let key = format!("{}#G4", &RAND10[..5]);
        let plain = format!("{RAND10}##{TOKEN}");
        let sign_b = crypto::native_hex_encode(&crypto::des_encrypt(&plain, &key));
        let rc4_key = protocol::get_rc4_key(TOKEN, &V6170);
        let inner = serde_json::json!({ "shareData": five_segments() }).to_string();
        let encrypted = crypto::bytes_to_base64(&crypto::rc4(&inner, &rc4_key));
        let share = serde_json::json!({ "data": { "data": encrypted } }).to_string();
        Self {
            antispam_status: 200,
            antispam_text: serde_json::json!({ "data": sign_b }).to_string(),
            share_status: 200,
            share_text: share,
            calls: std::cell::RefCell::new(Vec::new()),
        }
    }
}

impl WakeUpTransport for FakeTransport {
    fn post_form(
        &self,
        url: &str,
        body: &str,
        headers: &[(String, String)],
    ) -> Result<PostReply, String> {
        let nth = self.calls.borrow().len();
        self.calls
            .borrow_mut()
            .push((url.to_string(), body.to_string(), headers.to_vec()));
        Ok(if nth == 0 {
            PostReply {
                status: self.antispam_status,
                text: self.antispam_text.clone(),
            }
        } else {
            PostReply {
                status: self.share_status,
                text: self.share_text.clone(),
            }
        })
    }
}

#[test]
fn timeout_constants_match_baseline_fifteen_seconds() {
    assert_eq!(15_000, CONNECT_TIMEOUT_MS);
    assert_eq!(15_000, READ_TIMEOUT_MS);
}

#[test]
fn happy_chain_posts_antispam_then_share_and_yields_parseable_json() {
    let transport = FakeTransport::happy();
    let device = Device::create("0000000000000000", "", "");
    let json = fetch_schedule_json_with(CODE, &device, &V6170, RAND10, NOW_MS, &transport).unwrap();
    let calls = transport.calls.borrow();
    assert_eq!(2, calls.len());
    assert_eq!("https://api.wakeup.fun/pluto/app/antispam", calls[0].0);
    assert_eq!("https://api.wakeup.fun/share_schedule/getv2", calls[1].0);
    // 第二段 body 必含 sign/_t_/kakorrhaphiophobia(baseline buildShareRequest)。
    assert!(calls[1].1.contains("&sign="));
    assert!(calls[1].1.contains("&_t_=1760000000"));
    assert!(calls[1].1.contains("&kakorrhaphiophobia=1760000000000"));
    // 产物直接喂 ScheduleParser.parse(core 消费面)。
    let parsed = sleepy_core::format::schedule_parser::parse(&json, 0, "#FF6750A4").unwrap();
    assert_eq!(35, parsed.courses.len());
    assert_eq!("WakeUp source term", parsed.table_name);
}

#[test]
fn headers_match_vendor_form_contract_and_did_is_conditional() {
    let device = Device::create("0000000000000000", "", "");
    let headers = form_headers(&device);
    let get = |k: &str| {
        headers
            .iter()
            .find(|(name, _)| name == k)
            .map(|(_, v)| v.clone())
    };
    assert_eq!(
        Some("application/x-www-form-urlencoded; charset=UTF-8".to_string()),
        get("Content-Type")
    );
    assert_eq!(Some("wakeup".to_string()), get("na__zyb_source__"));
    assert_eq!(Some(device.cuid.clone()), get("zyb-cuid"));
    assert_eq!(Some(device.adid.clone()), get("zyb-adid"));
    assert_eq!(None, get("zyb-did"));
    let with_did = Device::create("0000000000000000", "", "did-42");
    let headers = form_headers(&with_did);
    assert!(headers.iter().any(|(k, v)| k == "zyb-did" && v == "did-42"));
}

#[test]
fn antispam_invalid_json_yields_vendor_message() {
    let mut transport = FakeTransport::happy();
    transport.antispam_text = "not json".into();
    let device = Device::create("0000000000000000", "", "");
    let err =
        fetch_schedule_json_with(CODE, &device, &V6170, RAND10, NOW_MS, &transport).unwrap_err();
    assert_eq!("WakeUP antispam 响应格式无效。", err);
    assert_eq!(1, transport.calls.borrow().len());
}

#[test]
fn antispam_missing_sign_yields_vendor_message() {
    let mut transport = FakeTransport::happy();
    transport.antispam_text = "{\"data\":\"\"}".into();
    let device = Device::create("0000000000000000", "", "");
    let err =
        fetch_schedule_json_with(CODE, &device, &V6170, RAND10, NOW_MS, &transport).unwrap_err();
    assert_eq!("WakeUP antispam 响应未包含签名数据。", err);
}

#[test]
fn share_invalid_json_yields_vendor_message() {
    let mut transport = FakeTransport::happy();
    transport.share_text = "<html>gateway</html>".into();
    let device = Device::create("0000000000000000", "", "");
    let err =
        fetch_schedule_json_with(CODE, &device, &V6170, RAND10, NOW_MS, &transport).unwrap_err();
    assert_eq!("WakeUP 课表响应格式无效。", err);
}

#[test]
fn non_2xx_yields_vendor_http_message_and_stops_chain() {
    let mut transport = FakeTransport::happy();
    transport.antispam_status = 500;
    let device = Device::create("0000000000000000", "", "");
    let err =
        fetch_schedule_json_with(CODE, &device, &V6170, RAND10, NOW_MS, &transport).unwrap_err();
    assert_eq!("WakeUP 服务请求失败（HTTP 500）。", err);
    assert_eq!(1, transport.calls.borrow().len());
}

#[test]
fn invalid_share_key_fails_before_any_network_call() {
    let transport = FakeTransport::happy();
    let device = Device::create("0000000000000000", "", "");
    // 「分享口令」labelled 分支命中但 key 太短 → validateKey vendor 文案。
    let err = fetch_schedule_json_with(
        "分享口令：「abc」",
        &device,
        &V6170,
        RAND10,
        NOW_MS,
        &transport,
    )
    .unwrap_err();
    assert_eq!(
        "未检测到有效的 WakeUP 分享口令，请粘贴完整分享文本或口令。",
        err
    );
    assert_eq!(0, transport.calls.borrow().len());
}
