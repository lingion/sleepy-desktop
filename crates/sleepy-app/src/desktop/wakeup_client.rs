//! host-runtime 义务 1: WakeUp 分享口令在线客户端(app 层网络实体)。
//! 对位基线 data/jw/WakeUpShareClient.kt:56-115(基线 b356e2349):
//! fetchScheduleJson → extractKey/validateKey → fetchRawShareData
//! (antispam POST → signB → token → share POST → RC4 解密) → buildScheduleJson。
//! 协议纯函数唯一真源 = sleepy-core wakeup::protocol(金标向量已锁), 本层只做
//! 网络编排与 vendor 中文错误文案; core 只读, 禁反向改 core。
//! transport 注入: 契约测试走假 transport 零真实外呼; reqwest 生产适配器
//! (15s connect + 15s 总超时, follow redirects)真实网络行为列 CI 冒烟清单。

use sleepy_core::wakeup::protocol::{self, Constants, Device, V6170};

/// 基线 CONNECT_TIMEOUT_MS(:34)。
pub const CONNECT_TIMEOUT_MS: u64 = 15_000;
/// 基线 READ_TIMEOUT_MS(:35)。reqwest blocking 无独立 read 超时,
/// 以每请求总超时对位(read 阶段的墙钟上界), CI 冒烟核对。
pub const READ_TIMEOUT_MS: u64 = 15_000;

/// vendor wakeupPostForm 头部(:101-105): did 非空才带 zyb-did。
pub fn form_headers(device: &Device) -> Vec<(String, String)> {
    let mut headers = vec![
        (
            "Content-Type".into(),
            "application/x-www-form-urlencoded; charset=UTF-8".into(),
        ),
        ("na__zyb_source__".into(), "wakeup".into()),
        ("zyb-cuid".into(), device.cuid.clone()),
        ("zyb-adid".into(), device.adid.clone()),
    ];
    if !device.did.is_empty() {
        headers.push(("zyb-did".into(), device.did.clone()));
    }
    headers
}

/// POST 回执: HTTP 状态 + 响应体文本。
#[derive(Debug, Clone)]
pub struct PostReply {
    pub status: u16,
    pub text: String,
}

/// 网络注入接缝。Err = 连接层失败(IOException 对位), 文案原样上抛。
pub trait WakeUpTransport {
    fn post_form(
        &self,
        url: &str,
        body: &str,
        headers: &[(String, String)],
    ) -> Result<PostReply, String>;
}

/// postForm 对位(:94-115): 非 2xx 抛 vendor 中文文案; 2xx 返回响应文本。
fn post_form(
    transport: &dyn WakeUpTransport,
    url: &str,
    body: &str,
    device: &Device,
) -> Result<String, String> {
    let reply = transport.post_form(url, body, &form_headers(device))?;
    if !(200..=299).contains(&reply.status) {
        return Err(format!("WakeUP 服务请求失败（HTTP {}）。", reply.status));
    }
    Ok(reply.text)
}

/// fetchRawShareData 对位(:68-91)。rand10/now_ms 注入以便契约测试可复现。
pub fn fetch_raw_share_data_with(
    code: &str,
    device: &Device,
    constants: &Constants,
    rand10: &str,
    now_ms: i64,
    transport: &dyn WakeUpTransport,
) -> Result<String, String> {
    let common_params = protocol::make_common_params(device, constants);
    let (sign_a, rand10) = protocol::make_sign_a(&device.cuid, rand10, constants);
    let refs: Vec<(&str, &str)> = common_params
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let antispam_text = post_form(
        transport,
        &format!("{}{}", constants.host, constants.antispam_path),
        &protocol::antispam_body(&sign_a, &refs),
        device,
    )?;
    let antispam_json: serde_json::Value = serde_json::from_str(&antispam_text)
        .map_err(|_| "WakeUP antispam 响应格式无效。".to_string())?;
    let sign_b = protocol::extract_sign_b(&antispam_json);
    if sign_b.is_empty() {
        return Err("WakeUP antispam 响应未包含签名数据。".into());
    }
    let token = protocol::token_from_sign_b(&sign_b, &rand10)?;
    let share_request =
        protocol::build_share_request(code, &token, device, &common_params, now_ms, constants);
    let share_text = post_form(
        transport,
        &format!("{}{}", constants.host, constants.share_path),
        &share_request.body,
        device,
    )?;
    let share_json: serde_json::Value =
        serde_json::from_str(&share_text).map_err(|_| "WakeUP 课表响应格式无效。".to_string())?;
    protocol::decode_share_payload(&share_json, &share_request.rc4_key)
}

/// fetchScheduleJson 对位(:56-65), 全参数注入版(契约测试真源)。
pub fn fetch_schedule_json_with(
    input: &str,
    device: &Device,
    constants: &Constants,
    rand10: &str,
    now_ms: i64,
    transport: &dyn WakeUpTransport,
) -> Result<String, String> {
    let code = protocol::extract_key_from_text(Some(input));
    if let Some(msg) = protocol::validate_key(Some(&code)) {
        return Err(msg);
    }
    let share_data =
        fetch_raw_share_data_with(&code, device, constants, rand10, now_ms, transport)?;
    let parts = protocol::parse_raw_schedule_data(&share_data)?;
    Ok(protocol::build_schedule_json(&parts))
}

fn now_ms_wall() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 生产入口: 默认伪装设备 + 随机 rand10 + 墙钟 nowMs, transport 仍注入。
pub fn fetch_schedule_json(input: &str, transport: &dyn WakeUpTransport) -> Result<String, String> {
    let device = Device::create("0000000000000000", "", "");
    fetch_schedule_json_with(
        input,
        &device,
        &V6170,
        &protocol::generate_rand10(),
        now_ms_wall(),
        transport,
    )
}

/// reqwest blocking 生产适配器: 15s connect + 每请求 15s 总超时,
/// follow redirects(基线 instanceFollowRedirects=true)。
/// 本机(Hackintosh)只做编译验证, 禁真实外呼; 真实网络链列 CI 冒烟。
#[derive(Clone)]
pub struct ReqwestTransport {
    client: reqwest::blocking::Client,
}

impl ReqwestTransport {
    pub fn new() -> Result<Self, String> {
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(std::time::Duration::from_millis(CONNECT_TIMEOUT_MS))
            .timeout(std::time::Duration::from_millis(READ_TIMEOUT_MS))
            .redirect(reqwest::redirect::Policy::limited(10))
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self { client })
    }
}

impl WakeUpTransport for ReqwestTransport {
    fn post_form(
        &self,
        url: &str,
        body: &str,
        headers: &[(String, String)],
    ) -> Result<PostReply, String> {
        let mut req = self.client.post(url).body(body.to_string());
        for (k, v) in headers {
            req = req.header(k.as_str(), v.as_str());
        }
        let resp = req.send().map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        let text = resp.text().map_err(|e| e.to_string())?;
        Ok(PostReply { status, text })
    }
}
