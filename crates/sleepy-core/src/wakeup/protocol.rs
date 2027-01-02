//! WakeUpShareProtocol.kt (b356e2349) 逐字移植 — 拾光 GLOBAL_TOOLS/wake_up.js v6.1.70
//! 协议纯函数层。常量冻结自 WakeUP v6.1.70 官渠公开协议参数(厂商公开常量, 非用户凭证)。
//! 网络层(两段 POST)在应用层, 本模块只落纯函数; 金标向量锁定逐字节等价。

use std::collections::BTreeSet;
use std::sync::OnceLock;

use fancy_regex::Regex;
use serde_json::{Map, Value};

use super::crypto;
use crate::format::{kotlin_to_int, kotlin_trim};

/// vendor WAKEUP_V6170 逐字冻结(WakeUpShareProtocol.kt:32-65)。
#[derive(Debug, Clone)]
pub struct Constants {
    pub host: &'static str,
    pub antispam_path: &'static str,
    pub share_path: &'static str,
    pub package_name: &'static str,
    pub version_name: &'static str,
    pub version_code: i32,
    pub channel: &'static str,
    pub public_token: &'static str,
    pub signature_md5: &'static str,
    pub magic: &'static str,
    pub sign_a_key: &'static str,
    pub key_salt: &'static str,
}

pub const V6170: Constants = Constants {
    host: "https://api.wakeup.fun",
    antispam_path: "/pluto/app/antispam",
    share_path: "/share_schedule/getv2",
    package_name: "com.suda.yzune.wakeupschedule",
    version_name: "6.1.70",
    version_code: 450,
    channel: "100271a",
    public_token: "1_XPXQH3c5HRPtFHkSwi3sCCURmT25QfxM",
    signature_md5: "318c6d4f74655d4f032fb0466bcfdfbc",
    magic: "8&%d*",
    sign_a_key: "@fG2SuLA",
    key_salt: "@#AIjd83#@6B",
};

/// vendor WAKEUP_DEVICE_DEFAULTS(:68-87); androidId 为默认伪装值, 可被调用方替换。
#[derive(Debug, Clone)]
pub struct Device {
    pub android_id: String,
    pub sdk: String,
    pub device: String,
    pub brand: String,
    pub screensize: String,
    pub abis: String,
    pub app_bit: String,
    pub app_id: String,
    pub download_type: String,
    pub nt: String,
    pub province: String,
    pub city: String,
    pub area: String,
    pub device_id: String,
    pub operatorid: String,
    pub adid: String,
    pub did: String,
    pub cuid: String,
}

impl Device {
    /// vendor wakeupCreateDevice(:90-96): adid 缺省由 androidId 推导, cuid 恒由 androidId 推导。
    pub fn create(android_id: &str, adid: &str, did: &str) -> Device {
        Device {
            android_id: android_id.to_string(),
            sdk: "35".into(),
            device: "Pixel 7".into(),
            brand: "google".into(),
            screensize: "1080x2400".into(),
            abis: "arm64-v8a".into(),
            app_bit: "64".into(),
            app_id: "wakeup".into(),
            download_type: "1".into(),
            nt: "wifi".into(),
            province: String::new(),
            city: String::new(),
            area: String::new(),
            device_id: String::new(),
            operatorid: String::new(),
            adid: if adid.is_empty() {
                adid_from_android_id(android_id)
            } else {
                adid.to_string()
            },
            did: did.to_string(),
            cuid: cuid_from_android_id(android_id),
        }
    }
}

/// 三个口令 regex 源码字面量 — 与 vendor wake_up.js L48/L62/L65/L68 逐字符相等(测试锁)。
pub const KEY_PATTERN_SRC: &str = "^[A-Za-z0-9_-]{8,200}$";
pub const LABELLED_PATTERN_SRC: &str =
    "分享口令(?:为)?\\s*[「“\"]?\\s*([A-Za-z0-9_-]{1,200})\\s*[」”\"]?";
pub const QUOTED_PATTERN_SRC: &str = "[「“\"]\\s*([A-Za-z0-9_-]{8,200})\\s*[」”\"]";
pub const BARE_PATTERN_SRC: &str = "[A-Za-z0-9_-]{8,200}";

/// Java/Kotlin Regex \s/\d 是 ASCII 口径, Rust regex 默认 Unicode —
/// 编译时展开为显式 ASCII 类(\s = [ \t\n\x0B\f\r], \d = [0-9])。
fn java_ascii_regex(src: &str) -> Regex {
    Regex::new(
        &src.replace("\\s", "[ \\t\\n\\x0B\\f\\r]")
            .replace("\\d", "[0-9]"),
    )
    .unwrap()
}

fn key_pattern() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| java_ascii_regex(KEY_PATTERN_SRC))
}
fn labelled_pattern() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| java_ascii_regex(LABELLED_PATTERN_SRC))
}
fn quoted_pattern() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| java_ascii_regex(QUOTED_PATTERN_SRC))
}
fn bare_pattern() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| java_ascii_regex(BARE_PATTERN_SRC))
}

/// vendor validateKey(:108-115): 合法返回 None, 否则返回 vendor 中文文案。
pub fn validate_key(input: Option<&str>) -> Option<String> {
    let key = extract_key_from_text(input);
    if key.is_empty() {
        return Some("输入不能为空！".into());
    }
    if !key_pattern().is_match(&key).unwrap_or(false) {
        return Some("未检测到有效的 WakeUP 分享口令，请粘贴完整分享文本或口令。".into());
    }
    None
}

/// vendor extractKeyFromText 三分支(:118-124): labelled → quoted → 最后一个裸候选。
pub fn extract_key_from_text(value: Option<&str>) -> String {
    let text = kotlin_trim(value.unwrap_or(""));
    if text.is_empty() {
        return String::new();
    }
    if let Ok(Some(caps)) = labelled_pattern().captures(text) {
        if let Some(g) = caps.get(1) {
            return g.as_str().to_string();
        }
    }
    if let Ok(Some(caps)) = quoted_pattern().captures(text) {
        if let Some(g) = caps.get(1) {
            return g.as_str().to_string();
        }
    }
    let mut last: Option<String> = None;
    for m in bare_pattern().find_iter(text).flatten() {
        last = Some(m.as_str().to_string());
    }
    last.unwrap_or_else(|| text.to_string())
}

pub fn cuid_from_android_id(android_id: &str) -> String {
    format!("{}|0", crypto::md5_upper(&format!("com.baidu{android_id}")))
}

/// vendor wakeupAdidFromAndroidId(:130-137): md5 前 16 hex XOR 后 16,
/// 校验和 = (folded >> 32) XOR folded 取低 32 位, 8 位小写 hex 拼到 md5 全文后。
pub fn adid_from_android_id(android_id: &str) -> String {
    let prefix = crypto::md5_hex(&format!("alpha.beta{android_id}"));
    let high = u64::from_str_radix(&prefix[..16], 16).unwrap();
    let low = u64::from_str_radix(&prefix[16..], 16).unwrap();
    let folded = high ^ low;
    let checksum = ((folded >> 32) ^ folded) & 0xFFFF_FFFF;
    format!("{prefix}{checksum:08x}")
}

const RAND10_ALPHABET: &[u8; 62] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// vendor wakeupGenerateRand10(SecureRandom 模 62; 模偏差与 vendor byte%62 同构)。
/// 随机源: uuid v4 的 getrandom 字节(协议只要求不可预测随机, 字节分布同构)。
pub fn generate_rand10() -> String {
    let bytes = uuid::Uuid::new_v4().as_bytes()[..10].to_vec();
    bytes
        .iter()
        .map(|b| RAND10_ALPHABET[(*b as usize) % 62] as char)
        .collect()
}

/// vendor wakeupMakeCommonParams(:151-159) — 键序即 vendor 列表序(测试锁)。
pub fn make_common_params(device: &Device, constants: &Constants) -> Vec<(String, String)> {
    vec![
        ("area".into(), device.area.clone()),
        ("screensize".into(), device.screensize.clone()),
        ("cuid".into(), device.cuid.clone()),
        ("os".into(), "android".into()),
        ("city".into(), device.city.clone()),
        ("abis".into(), device.abis.clone()),
        ("channel".into(), constants.channel.into()),
        ("appBit".into(), device.app_bit.clone()),
        ("vc".into(), constants.version_code.to_string()),
        ("deviceId".into(), device.device_id.clone()),
        ("token".into(), constants.public_token.into()),
        ("adid".into(), device.adid.clone()),
        ("province".into(), device.province.clone()),
        ("pkgName".into(), constants.package_name.into()),
        ("appId".into(), device.app_id.clone()),
        ("download_type".into(), device.download_type.clone()),
        ("vcname".into(), constants.version_name.into()),
        ("sdk".into(), device.sdk.clone()),
        ("device".into(), device.device.clone()),
        ("brand".into(), device.brand.clone()),
        ("operatorid".into(), device.operatorid.clone()),
    ]
}

/// vendor wakeupMakeSignA(:162-172): 返回 signA 与生成它的 rand10。
pub fn make_sign_a(cuid: &str, rand10: &str, constants: &Constants) -> (String, String) {
    let plain = format!(
        "{}##{}##{}##{}",
        constants.magic, rand10, constants.signature_md5, cuid
    );
    let sign_a = crypto::native_hex_encode(&crypto::des_encrypt(&plain, constants.sign_a_key));
    (sign_a, rand10.to_string())
}

/// vendor wakeupTokenFromSignB(:175-184): DES 解密后前 10 字符必须等于 rand10,
/// token = text[12..22]。DES check 异常按基线文案对位 Err。
pub fn token_from_sign_b(sign_b: &str, rand10: &str) -> Result<String, String> {
    let cipher = crypto::native_hex_decode(sign_b);
    if !cipher.len().is_multiple_of(8) || cipher.is_empty() {
        return Err("WakeUP 私有 DES 密文长度无效。".into());
    }
    let key_prefix: String = rand10.chars().take(5).collect();
    let key = format!("{key_prefix}#G4");
    let plain = crypto::des_decrypt(&cipher, &key)
        .ok_or_else(|| "WakeUP 私有 DES 填充无效。".to_string())?;
    let text = crypto::bytes_to_latin1(&plain);
    let chars: Vec<char> = text.chars().collect();
    let rand_chars: Vec<char> = rand10.chars().collect();
    if chars.len() < 22 || chars[..10] != rand_chars[..] {
        return Err("WakeUP antispam token 校验失败。".into());
    }
    Ok(chars[12..22].iter().collect())
}

/// vendor wakeupGetRc4Key(:187-204) — 变形链逐字: 17+反/15-17/前15反、
/// 首尾交换 3 次、拼 md5(自身)、前 60 位对折交换。
pub fn get_rc4_key(token: &str, constants: &Constants) -> String {
    let first = crypto::md5_hex(constants.key_salt);
    let second = crypto::md5_hex(&constants.version_code.to_string());
    let raw = crypto::md5_hex(&format!("[{token}]@"));
    let raw_chars: Vec<char> = raw.chars().collect();
    let rev = |r: std::ops::Range<usize>| -> String { raw_chars[r].iter().rev().collect() };
    let reversed = format!(
        "{}{}{}",
        rev(17..raw_chars.len()),
        raw_chars[15..17].iter().collect::<String>(),
        rev(0..15)
    );
    let mut chars: Vec<char> = format!("{first}{second}{reversed}").chars().collect();
    for i in 0..3 {
        let right = chars.len() - 1 - i;
        chars.swap(i, right);
    }
    let joined: String = chars.iter().collect();
    let mut output: Vec<char> = format!("{joined}{}", crypto::md5_hex(&joined))
        .chars()
        .collect();
    for i in 0..60 {
        let right = output.len() - 1 - i;
        output.swap(i, right);
    }
    output.iter().collect()
}

/// vendor wakeupGetSign(:207-210)。
pub fn get_sign(base64_params: &str, token: &str, constants: &Constants) -> String {
    crypto::md5_hex(&format!(
        "{}[{}]@{}",
        constants.magic,
        crypto::md5_hex(token),
        base64_params
    ))
}

/// vendor wakeupBuildShareRequest 的排序签名串(:213-231)。
/// JS Array.sort 默认 UTF-16 码元序; Rust str Ord 为码点序 — ASCII 键值域两者等价
/// (协议参数键全 ASCII; 含辅助平面字符的值属协议外输入)。
pub fn sign_base64(
    data_value: &str,
    common_params: &[(String, String)],
    did: &str,
    nt: &str,
    server_time: i64,
    kakorr: i64,
) -> String {
    let mut items = vec![format!("data={data_value}")];
    items.extend(common_params.iter().map(|(k, v)| format!("{k}={v}")));
    if !did.is_empty() {
        items.push(format!("did={did}"));
    }
    items.push(format!("nt={nt}"));
    items.push(format!("_t_={server_time}"));
    items.push(format!("kakorrhaphiophobia={kakorr}"));
    items.sort();
    crypto::bytes_to_base64(items.concat().as_bytes())
}

#[derive(Debug, Clone)]
pub struct ShareRequest {
    pub rc4_key: String,
    pub body: String,
}

/// vendor wakeupBuildShareRequest(:236-258): nowMs 注入以便向量回归可复现。
pub fn build_share_request(
    code: &str,
    token: &str,
    device: &Device,
    common_params: &[(String, String)],
    now_ms: i64,
    constants: &Constants,
) -> ShareRequest {
    let rc4_key = get_rc4_key(token, constants);
    let data_value = crypto::bytes_to_base64(&crypto::rc4(
        &format!("key={}", crypto::android_quote(code)),
        &rc4_key,
    ));
    let server_time = now_ms / 1000;
    let sign = get_sign(
        &sign_base64(
            &data_value,
            common_params,
            &device.did,
            &device.nt,
            server_time,
            now_ms,
        ),
        token,
        constants,
    );
    let mut pairs: Vec<(String, String)> = vec![("data".into(), data_value)];
    pairs.extend(common_params.iter().cloned());
    if !device.did.is_empty() {
        pairs.push(("did".into(), device.did.clone()));
    }
    pairs.push(("nt".into(), device.nt.clone()));
    let refs: Vec<(&str, &str)> = pairs
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let body = format!(
        "&{}&sign={sign}&_t_={server_time}&kakorrhaphiophobia={now_ms}",
        crypto::form_encode(&refs)
    );
    ShareRequest { rc4_key, body }
}

/// vendor wakeupAntispamBody(:261-262)。
pub fn antispam_body(sign_a: &str, common_params: &[(&str, &str)]) -> String {
    let mut items = vec![("data", sign_a)];
    items.extend_from_slice(common_params);
    format!("{}&", crypto::form_encode(&items))
}

/// JsonPrimitive 非 null 且 isString 且非空 → content(:267-271)。
fn non_empty_string(el: Option<&Value>) -> Option<&str> {
    match el {
        Some(Value::String(s)) if !s.is_empty() => Some(s.as_str()),
        _ => None,
    }
}

/// vendor wakeupExtractSignB 容错取串(:265-276)。
pub fn extract_sign_b(root: &Value) -> String {
    let Some(obj) = root.as_object() else {
        return String::new();
    };
    let data = obj.get("data");
    let candidate = non_empty_string(data)
        .or_else(|| {
            data.and_then(|d| d.as_object())
                .and_then(|d| non_empty_string(d.get("data")))
        })
        .or_else(|| {
            obj.get("result")
                .and_then(|r| r.as_object())
                .and_then(|r| non_empty_string(r.get("data")))
        });
    candidate.unwrap_or("").to_string()
}

/// vendor 双层解包后 RC4 解密(:279-300), 失败文案与 vendor 同。
pub fn decode_share_payload(share_json_root: &Value, rc4_key: &str) -> Result<String, String> {
    let data_field = share_json_root.as_object().and_then(|o| o.get("data"));
    let encrypted = data_field
        .and_then(|d| d.as_object())
        .and_then(|d| non_empty_string(d.get("data")))
        .or_else(|| non_empty_string(data_field))
        .ok_or_else(|| "WakeUP 课表响应未包含加密数据。".to_string())?;
    let decrypted_text = rc4_decrypt_to_string(encrypted, rc4_key);
    let decrypted: Value = serde_json::from_str(&decrypted_text)
        .map_err(|_| "WakeUP 课表响应解密失败。".to_string())?;
    match decrypted.as_object().and_then(|o| o.get("shareData")) {
        Some(Value::String(s)) => Ok(s.clone()),
        _ => Err("WakeUP 解密数据中未找到 shareData。".into()),
    }
}

/// base64→bytes→rc4→utf8(:303-308); base64 非法 → 空串(下游 JSON 解析必失败,
/// 与 Java Base64 异常被 runCatching 折叠为「解密失败」同一出口)。
pub fn rc4_decrypt_to_string(encrypted_base64: &str, rc4_key: &str) -> String {
    match crypto::base64_to_bytes(encrypted_base64) {
        Some(bytes) => crypto::bytes_to_utf8(&crypto::rc4_raw(&bytes, rc4_key)),
        None => String::new(),
    }
}

// ---- shareData 五段解析与课程转换 (vendor parseRawScheduleData / convertToCourseJsonModel) ----

pub type JsonObject = Map<String, Value>;

#[derive(Debug, Clone)]
pub struct ShareParts {
    pub base_config: JsonObject,
    pub time_slots_raw: Vec<Value>,
    pub ui_config: JsonObject,
    pub courses_raw: Vec<Value>,
    pub course_detail_raw: Vec<Value>,
}

/// (:325-335) trim + split "\n", <5 段抛 vendor 文案; 段 JSON 形态不符 → Err。
pub fn parse_raw_schedule_data(raw_data: &str) -> Result<ShareParts, String> {
    let parts: Vec<&str> = kotlin_trim(raw_data).split('\n').collect();
    if parts.len() < 5 {
        return Err("数据格式不完整，预期至少包含 5 个部分。".into());
    }
    fn obj(part: &str) -> Result<JsonObject, String> {
        serde_json::from_str::<Value>(part)
            .ok()
            .and_then(|v| v.as_object().cloned())
            .ok_or_else(|| "WakeUP 分享数据段解析失败。".to_string())
    }
    fn arr(part: &str) -> Result<Vec<Value>, String> {
        serde_json::from_str::<Value>(part)
            .ok()
            .and_then(|v| v.as_array().cloned())
            .ok_or_else(|| "WakeUP 分享数据段解析失败。".to_string())
    }
    Ok(ShareParts {
        base_config: obj(parts[0])?,
        time_slots_raw: arr(parts[1])?,
        ui_config: obj(parts[2])?,
        courses_raw: arr(parts[3])?,
        course_detail_raw: arr(parts[4])?,
    })
}

/// kotlinx JsonPrimitive.intOrNull: content.toIntOrNull() — 数字/字符串都按字面量
/// 严格 Kotlin 解析; bool/浮点字面量/对象/数组/null → None。
pub(crate) fn kotlinx_int_or_null(el: Option<&Value>) -> Option<i32> {
    match el? {
        Value::String(s) => kotlin_to_int(s),
        Value::Number(n) => kotlin_to_int(&n.to_string()),
        _ => None,
    }
}

/// vendor fetchAndParseData 的 uiConfig.nodes 归一(:338-346)。
pub fn normalize_nodes(ui_config: &JsonObject) -> BTreeSet<i32> {
    match ui_config.get("nodes") {
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|el| kotlinx_int_or_null(Some(el)))
            .collect(),
        other => {
            if let Some(n) = kotlinx_int_or_null(other) {
                if n > 0 {
                    return (1..=n).collect();
                }
            }
            BTreeSet::new()
        }
    }
}

/// vendor timeSlots 双过滤(:349-357): 00:00 端点 + node 白名单。
pub fn convert_time_slots(
    time_slots_raw: &[Value],
    valid_nodes: &BTreeSet<i32>,
) -> Vec<(i32, String, String)> {
    time_slots_raw
        .iter()
        .filter_map(|el| {
            let slot = el.as_object()?;
            let content = |key: &str| match slot.get(key) {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Number(n)) => n.to_string(),
                Some(Value::Bool(b)) => b.to_string(),
                _ => String::new(),
            };
            let start = content("startTime");
            let end = content("endTime");
            let node = kotlinx_int_or_null(slot.get("node"))?;
            if start == "00:00" || end == "00:00" || !valid_nodes.contains(&node) {
                return None;
            }
            Some((node, start, end))
        })
        .collect()
}

/// vendor convertToSemesterStartDate(:363-378): 斜杠转横线, Y-M-D 优先、M-D-Y 回退,
/// 越界与空串 → None。
pub fn convert_to_semester_start_date(raw_date: Option<&str>) -> Option<String> {
    let text = kotlin_trim(raw_date.unwrap_or(""));
    if text.is_empty() {
        return None;
    }
    let text = text.replace('/', "-");
    let re = java_ascii_regex("^(\\d{1,4})-(\\d{1,2})-(\\d{1,4})T?");
    let caps = re.captures(&text).ok()??;
    let a = caps.get(1)?.as_str();
    let b = caps.get(2)?.as_str();
    let c = caps.get(3)?.as_str();
    let (y, m, d) = if a.len() == 4 {
        (kotlin_to_int(a)?, kotlin_to_int(b)?, kotlin_to_int(c)?)
    } else {
        (kotlin_to_int(c)?, kotlin_to_int(a)?, kotlin_to_int(b)?)
    };
    let date = chrono::NaiveDate::from_ymd_opt(y, m as u32, d as u32)?;
    Some(date.format("%Y-%m-%d").to_string())
}

/// vendor convertToCourseJsonModel 输出对象 — 键序即 vendor 输出键序
/// (name,teacher,position,day,startSection,endSection,weeks), to_json_string 保序。
#[derive(Debug, Clone, PartialEq)]
pub struct CourseJson {
    pub name: String,
    pub teacher: String,
    pub position: String,
    pub day: i32,
    pub start_section: i32,
    pub end_section: i32,
    pub weeks: Vec<i32>,
}

impl CourseJson {
    pub fn to_json_string(&self) -> String {
        let s = |v: &str| serde_json::to_string(v).unwrap();
        let weeks: Vec<String> = self.weeks.iter().map(|w| w.to_string()).collect();
        format!(
            "{{\"name\":{},\"teacher\":{},\"position\":{},\"day\":{},\"startSection\":{},\"endSection\":{},\"weeks\":[{}]}}",
            s(&self.name),
            s(&self.teacher),
            s(&self.position),
            self.day,
            self.start_section,
            self.end_section,
            weeks.join(","),
        )
    }
}

/// JsonPrimitive 非 null → content 非空才收(contentOrNullSafe, :310-313)。
fn content_or_null_safe(el: Option<&Value>) -> Option<String> {
    match el {
        Some(Value::String(s)) if !s.is_empty() => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    }
}

/// vendor convertToCourseJsonModel(:382-417): coursesRaw id→courseName 映射 + detail 展开。
/// id 以 JSON 字面量 content 作键 — 数字与字符串 id 的命中行为与 JS 对象键一致。
pub fn convert_to_course_json_model(parts: &ShareParts) -> Vec<CourseJson> {
    let mut course_map: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    for el in &parts.courses_raw {
        let Some(course) = el.as_object() else {
            continue;
        };
        let Some(id) = primitive_content(course.get("id")) else {
            continue;
        };
        course_map.insert(
            id,
            content_or_null_safe(course.get("courseName")).unwrap_or_default(),
        );
    }
    parts
        .course_detail_raw
        .iter()
        .filter_map(|el| {
            let detail = el.as_object()?;
            let id = primitive_content(detail.get("id"))?;
            let course_info = course_map.get(&id)?;
            let day = kotlinx_int_or_null(detail.get("day"))?;
            let start_node = kotlinx_int_or_null(detail.get("startNode"))?;
            let step = kotlinx_int_or_null(detail.get("step"))?;
            let start_week = kotlinx_int_or_null(detail.get("startWeek"))?;
            let end_week = kotlinx_int_or_null(detail.get("endWeek"))?;
            let ty = kotlinx_int_or_null(detail.get("type"))?;
            let mut weeks = Vec::new();
            for i in start_week..=end_week {
                if ty == 0 || (ty == 1 && i % 2 != 0) || (ty == 2 && i % 2 == 0) {
                    weeks.push(i);
                }
            }
            Some(CourseJson {
                name: course_info.clone(),
                teacher: content_or_null_safe(detail.get("teacher")).unwrap_or_default(),
                position: content_or_null_safe(detail.get("room")).unwrap_or_default(),
                day,
                start_section: start_node,
                end_section: start_node + step - 1,
                weeks,
            })
        })
        .collect()
}

/// JsonPrimitive 非 JsonNull 的 content(数字/字符串/bool 的字面量)。
fn primitive_content(el: Option<&Value>) -> Option<String> {
    match el {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        Some(Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    }
}
// ---- shareData → WakeUp JSON(WakeUpShareClient.kt:45-50/127-200, core-4) ----

/// 粘贴文本是否为 WakeUP 分享口令形态(在线拉取通路唯一入口)。
/// 窄窗: 全文 trim 后恰为裸口令, 或含「分享口令」且 validateKey 通过。
pub fn looks_like_share_code(text: &str) -> bool {
    let trimmed = kotlin_trim(text);
    if trimmed.is_empty() {
        return false;
    }
    if key_pattern().is_match(trimmed).unwrap_or(false) && trimmed.len() >= 8 {
        // KEY_PATTERN 是全匹配语义(Regex.matches) — 检查整串覆盖
        if let Ok(Some(m)) = key_pattern().find(trimmed) {
            if m.start() == 0 && m.end() == trimmed.len() {
                return true;
            }
        }
    }
    trimmed.contains("分享口令") && validate_key(Some(trimmed)).is_none()
}

/// contentOrNullSafe2(:196-200): JsonPrimitive 非 JsonNull 的 content, 空串视为 None。
fn content_or_null_safe2(el: Option<&Value>) -> Option<String> {
    content_or_null_safe(el).filter(|s| !s.is_empty())
}

fn json_escape(s: &str) -> String {
    serde_json::to_string(s).unwrap()
}

/// 五段 ShareParts → {"name","startDate","courses":[...],"tableInfo":{...}}。
/// 键序逐字(:167-193): name, startDate(可省略), courses, tableInfo;
/// 课程 name,teacher,position,note,day,startNode,step,startWeek,endWeek,type[,startTime,endTime];
/// tableInfo timeList, nodesPerDay(validNodes.max), maxWeek(可省略)。
/// ownTime 判定 = detail.ownTime 的 content == "true" 字面比较(:157)。
/// startDate 为 null 省略字段 — parseWakeUpJson 自带当日兜底, 不伪造 1970。
pub fn build_schedule_json(parts: &ShareParts) -> String {
    let valid_nodes = normalize_nodes(&parts.ui_config);
    let time_list = convert_time_slots(&parts.time_slots_raw, &valid_nodes);
    // coursesRaw id → courseName(首条命中)
    let mut course_map: std::collections::HashMap<String, String> =
        std::collections::HashMap::new();
    for el in &parts.courses_raw {
        let Some(obj) = el.as_object() else { continue };
        let Some(id) = primitive_content(obj.get("id")) else {
            continue;
        };
        if let std::collections::hash_map::Entry::Vacant(e) = course_map.entry(id) {
            if let Some(name) = content_or_null_safe2(obj.get("courseName")) {
                e.insert(name);
            }
        }
    }
    let mut courses_json: Vec<String> = Vec::new();
    for el in &parts.course_detail_raw {
        let Some(detail) = el.as_object() else {
            continue;
        };
        let Some(id) = primitive_content(detail.get("id")) else {
            continue;
        };
        let Some(course_name) = course_map.get(&id) else {
            continue;
        };
        let (Some(day), Some(start_node), Some(step), Some(start_week), Some(end_week), Some(ty)) = (
            kotlinx_int_or_null(detail.get("day")),
            kotlinx_int_or_null(detail.get("startNode")),
            kotlinx_int_or_null(detail.get("step")),
            kotlinx_int_or_null(detail.get("startWeek")),
            kotlinx_int_or_null(detail.get("endWeek")),
            kotlinx_int_or_null(detail.get("type")),
        ) else {
            continue;
        };
        let mut s = format!(
            "{{\"name\":{},\"teacher\":{},\"position\":{},\"note\":{},\"day\":{day},\"startNode\":{start_node},\"step\":{step},\"startWeek\":{start_week},\"endWeek\":{end_week},\"type\":{ty}",
            json_escape(course_name),
            json_escape(&content_or_null_safe2(detail.get("teacher")).unwrap_or_default()),
            json_escape(&content_or_null_safe2(detail.get("room")).unwrap_or_default()),
            json_escape(&content_or_null_safe2(detail.get("courseNote")).unwrap_or_default()),
        );
        if primitive_content(detail.get("ownTime")).as_deref() == Some("true") {
            s.push_str(&format!(
                ",\"startTime\":{},\"endTime\":{}",
                json_escape(&content_or_null_safe2(detail.get("startTime")).unwrap_or_default()),
                json_escape(&content_or_null_safe2(detail.get("endTime")).unwrap_or_default()),
            ));
        }
        s.push('}');
        courses_json.push(s);
    }
    let start_date = convert_to_semester_start_date(
        content_or_null_safe2(parts.ui_config.get("startDate")).as_deref(),
    );
    let max_week = kotlinx_int_or_null(parts.ui_config.get("maxWeek"));
    let name = content_or_null_safe2(parts.ui_config.get("tableName"))
        .unwrap_or_else(|| "WakeUP 分享课表".into());
    let mut sb = format!("{{\"name\":{}", json_escape(&name));
    if let Some(date) = start_date {
        sb.push_str(&format!(",\"startDate\":{}", json_escape(&date)));
    }
    sb.push_str(&format!(",\"courses\":[{}]", courses_json.join(",")));
    let mut slots = String::new();
    for (i, (node, start, end)) in time_list.iter().enumerate() {
        if i > 0 {
            slots.push(',');
        }
        slots.push_str(&format!(
            "{{\"node\":{node},\"startTime\":{},\"endTime\":{}}}",
            json_escape(start),
            json_escape(end)
        ));
    }
    sb.push_str(&format!(",\"tableInfo\":{{\"timeList\":[{slots}]"));
    if let Some(max_node) = valid_nodes.iter().next_back() {
        sb.push_str(&format!(",\"nodesPerDay\":{max_node}"));
    }
    if let Some(mw) = max_week {
        sb.push_str(&format!(",\"maxWeek\":{mw}"));
    }
    sb.push_str("}}");
    sb
}
