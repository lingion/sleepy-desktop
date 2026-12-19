//! Sleepy 临时网页分享链接编解码器, 对位安卓 data/parser/SleepyShareLinkCodec.kt
//! (基线 b356e2349, 185 行, Sleepy Web shareLink.ts 1:1 对称实现)。
//!
//! 线缆协议 v1(头注逐字):
//! 1. 明文 = 原始 sleepy-v1 正文 UTF-8(无 marker/无 chk/不含私有教务来源元数据)。
//! 2. raw DEFLATE(RFC 1951, BEST_COMPRESSION, nowrap=true, 无 zlib 头)。
//! 3. AES-128-GCM: 12 字节随机 IV, 128-bit tag, AAD="sleepy-share-v1";
//!    密钥 = SHA-256("sleepy-web-share-v1-key")[0..15](硬编码字节表逐值)。
//! 4. 封装 [0x01] || [12B IV] || [ciphertext||16B tag]; MIN_ENVELOPE=29;
//!    MAX_COMPRESSED=65536; MAX_DECOMPRESSED=524288(解压炸弹闸)。
//! 5. Base64URL 无 padding。
//! 6. 链接 `https://sleepy.is-my.app/preview/#share=<token>`。
//!
//! 后端选型: flate2 启用 zlib-rs feature(压缩字节与 java.util.zip.Deflater zlib 逐字节
//! 一致, 黄金向量锁定; miniz_oxide 输出不同且更长, 禁回退)。随机 IV = rand OsRng
//! (OS CSPRNG, 12 字节均匀随机, 对位 SecureRandom.nextBytes)。
//!
//! 基线缺陷保留(1:1 含缺陷移植):
//! - DEFLATE 流截断: Java Inflater needsInput 即 break, 返回已解出的部分正文不报错。
//! - 非法 UTF-8: Java String(bytes, UTF_8) 替换 U+FFFD 不失败(源头无此失败分支)。
//! - Base64URL 解码容忍非规范尾位/缺省 padding(JDK decode0 语义逐字移植)。

use std::io::Write;
use std::sync::OnceLock;

use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes128Gcm, KeyInit, Nonce};
use base64::Engine;
use fancy_regex::Regex;
use flate2::write::DeflateEncoder;
use flate2::{Compression, Decompress, FlushDecompress, Status};
use rand::TryRngCore;

use crate::format::kotlin_trim;
use crate::format::native_exporter::{export_raw_body, PeriodTableExport};
use crate::model::Course;
use crate::wakeup::compat::grammar::kotlin_trim_start;

pub const SHARE_LINK_BASE_URL: &str = "https://sleepy.is-my.app/preview/";
pub const SHARE_HASH_PREFIX: &str = "#share=";
pub const SHARE_FORMAT_VERSION: u8 = 0x01;

const IV_LENGTH: usize = 12;
const GCM_TAG_BYTES: usize = 16;
const MIN_ENVELOPE_BYTES: usize = 1 + IV_LENGTH + GCM_TAG_BYTES;
const MAX_COMPRESSED_BYTES: usize = 65_536;
const MAX_DECOMPRESSED_BYTES: usize = 524_288;

/// SHA-256("sleepy-web-share-v1-key")[0..15](基线 :39-44 逐值)。
const SHARE_KEY_BYTES: [u8; 16] = [
    0x63, 0xb5, 0xd1, 0x60, 0x6a, 0x83, 0xe3, 0x01, 0x0a, 0xff, 0x2c, 0x99, 0xcf, 0x70, 0x9b, 0xc4,
];
const SHARE_AAD_BYTES: &[u8] = b"sleepy-share-v1";

/// 失败分类逐分支对源(Kotlin require/异常一一对应, 禁合并)。
/// 源里"UTF-8 非法"没有失败分支(Java 替换 U+FFFD), 故无对应变体。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShareLinkError {
    /// encodeToken require(trimmed.startsWith("#sleepy-v1"))(基线 :90)。
    #[error("Only #sleepy-v1 body can be encoded into a share token.")]
    NotSleepyBody,
    /// encodeToken require(compressed.size <= MAX_COMPRESSED_BYTES)(基线 :92)。
    #[error("Schedule payload exceeds share link limit.")]
    PayloadTooLarge,
    /// encodeToken require(iv.size == IV_LENGTH)(基线 :95)。
    #[error("IV length must be 12 bytes. (actual {actual})")]
    InvalidIvLength { actual: usize },
    /// decodeToken require(cleaned.isNotEmpty())(基线 :117)。
    #[error("Share token is empty.")]
    EmptyToken,
    /// Base64.getUrlDecoder().decode 抛 IllegalArgumentException(基线 :118), 消息逐字对 JDK。
    #[error("{0}")]
    InvalidBase64(String),
    /// decodeToken require(envelope.size >= MIN_ENVELOPE_BYTES)(基线 :119)。
    #[error("Share token is truncated. (actual {actual})")]
    Truncated { actual: usize },
    /// decodeToken require(envelope[0] == SHARE_FORMAT_VERSION)(基线 :120);
    /// Kotlin Byte 有符号打印: 0xFF → -1。
    #[error("Unsupported share token version: {actual}")]
    UnsupportedVersion { actual: i8 },
    /// decodeToken require(ciphertext.size - GCM_TAG_BYTES <= MAX_COMPRESSED_BYTES)(基线 :124)。
    #[error("Share token exceeds size limit.")]
    CompressedTooLarge,
    /// cipher.doFinal 抛 AEADBadTagException(基线 :129, tag/AAD/密文校验失败)。
    #[error("Share token authentication failed.")]
    AuthenticationFailed,
    /// Inflater 解压炸弹闸(基线 :174-176)。
    #[error("Decompressed payload exceeds safety limit.")]
    DecompressedTooLarge,
    /// Inflater.inflate 抛 DataFormatException(基线 :171, 非法 DEFLATE 流)。
    #[error("Invalid deflate stream: {0}")]
    InflateFailed(String),
    /// decodeToken require(body.trimStart().startsWith("#sleepy-v1"))(基线 :133)。
    #[error("Decoded payload is not valid #sleepy-v1.")]
    InvalidSleepyBody,
}

/// 将课表直接编码为完整的网页预览分享链接(基线 encodeScheduleLink :52-72)。
#[allow(clippy::too_many_arguments)]
pub fn encode_schedule_link(
    table_name: &str,
    start_date: &str,
    max_week: i32,
    nodes_per_day: i32,
    time_json: &str,
    courses: &[Course],
    period_table: Option<&PeriodTableExport>,
    base_url: &str,
) -> Result<String, ShareLinkError> {
    let body = export_raw_body(
        table_name,
        start_date,
        max_week,
        nodes_per_day,
        time_json,
        courses,
        period_table,
    );
    encode_link(&body, base_url)
}

/// 将 sleepy-v1 原始正文编码为完整网页预览分享链接(基线 encodeLink :75-82)。
/// 随机 IV 走 OsRng; base_url 缺省值 = SHARE_LINK_BASE_URL(Kotlin 默认参数, Rust 显式传)。
pub fn encode_link(sleepy_v1_body: &str, base_url: &str) -> Result<String, ShareLinkError> {
    let token = encode_token(sleepy_v1_body)?;
    Ok(format!("{base_url}{SHARE_HASH_PREFIX}{token}"))
}

/// encodeLink 的固定 IV 形态(测试确定性; 安卓 iv 参数非空分支)。
pub fn encode_link_with_iv(
    sleepy_v1_body: &str,
    base_url: &str,
    iv: &[u8],
) -> Result<String, ShareLinkError> {
    let token = encode_token_with_iv(sleepy_v1_body, iv)?;
    Ok(format!("{base_url}{SHARE_HASH_PREFIX}{token}"))
}

/// 将 sleepy-v1 原始正文压缩加密为 Base64URL token(基线 encodeToken :85-112)。
pub fn encode_token(sleepy_v1_body: &str) -> Result<String, ShareLinkError> {
    encode_token_inner(sleepy_v1_body, None)
}

/// encodeToken 的固定 IV 形态(iv 必须恰 12 字节, 基线 :94-99)。
pub fn encode_token_with_iv(sleepy_v1_body: &str, iv: &[u8]) -> Result<String, ShareLinkError> {
    encode_token_inner(sleepy_v1_body, Some(iv))
}

fn encode_token_inner(sleepy_v1_body: &str, iv: Option<&[u8]>) -> Result<String, ShareLinkError> {
    let trimmed = kotlin_trim(sleepy_v1_body);
    if !trimmed.starts_with("#sleepy-v1") {
        return Err(ShareLinkError::NotSleepyBody);
    }
    let compressed = deflate_raw(trimmed.as_bytes());
    if compressed.len() > MAX_COMPRESSED_BYTES {
        return Err(ShareLinkError::PayloadTooLarge);
    }

    let mut nonce = [0u8; IV_LENGTH];
    match iv {
        Some(iv) => {
            if iv.len() != IV_LENGTH {
                return Err(ShareLinkError::InvalidIvLength { actual: iv.len() });
            }
            nonce.copy_from_slice(iv);
        }
        None => rand::rngs::OsRng
            .try_fill_bytes(&mut nonce)
            .expect("OS RNG"),
    }

    let cipher = Aes128Gcm::new_from_slice(&SHARE_KEY_BYTES).expect("16-byte key");
    let encrypted = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: &compressed,
                aad: SHARE_AAD_BYTES,
            },
        )
        .expect("AES-GCM encrypt of in-memory payload");

    let mut envelope = Vec::with_capacity(1 + IV_LENGTH + encrypted.len());
    envelope.push(SHARE_FORMAT_VERSION);
    envelope.extend_from_slice(&nonce);
    envelope.extend_from_slice(&encrypted);
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(envelope))
}

/// 解密并解压 Base64URL token 为原始 sleepy-v1 正文(基线 decodeToken :115-135)。
pub fn decode_token(token: &str) -> Result<String, ShareLinkError> {
    let cleaned = kotlin_trim(token);
    if cleaned.is_empty() {
        return Err(ShareLinkError::EmptyToken);
    }
    let envelope = java_base64_url_decode(cleaned)?;
    if envelope.len() < MIN_ENVELOPE_BYTES {
        return Err(ShareLinkError::Truncated {
            actual: envelope.len(),
        });
    }
    if envelope[0] != SHARE_FORMAT_VERSION {
        return Err(ShareLinkError::UnsupportedVersion {
            actual: envelope[0] as i8,
        });
    }

    let nonce = &envelope[1..1 + IV_LENGTH];
    let ciphertext = &envelope[1 + IV_LENGTH..];
    if ciphertext.len() - GCM_TAG_BYTES > MAX_COMPRESSED_BYTES {
        return Err(ShareLinkError::CompressedTooLarge);
    }

    let cipher = Aes128Gcm::new_from_slice(&SHARE_KEY_BYTES).expect("16-byte key");
    let compressed = cipher
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: ciphertext,
                aad: SHARE_AAD_BYTES,
            },
        )
        .map_err(|_| ShareLinkError::AuthenticationFailed)?;

    let decompressed = inflate_raw(&compressed)?;
    // Java String(bytes, UTF_8): 非法序列替换 U+FFFD, 不失败(缺陷保留)。
    let body = String::from_utf8_lossy(&decompressed).into_owned();
    if !kotlin_trim_start(&body).starts_with("#sleepy-v1") {
        return Err(ShareLinkError::InvalidSleepyBody);
    }
    Ok(body)
}

/// 从完整链接或 hash 提取 share token(基线 extractToken :138-144)。
pub fn extract_token(input: &str) -> Option<&str> {
    let trimmed = kotlin_trim(input);
    let hash_idx = trimmed.find('#')?;
    let hash = &trimmed[hash_idx..];
    // HASH_TOKEN_REGEX(基线 :49): Kotlin RegexOption.IGNORE_CASE = CASE_INSENSITIVE
    // | UNICODE_CASE, 折叠作用于整个模式含捕获组。JDK17 全字符域(U+0000..U+10FFFF)
    // 枚举: 字面量 share 仅 s 多出 U+017F; 捕获组 [A-Za-z0-9_-] 额外闭包恰为
    // U+0130(İ→i) U+0131(ı→I) U+017F(ſ→S) U+212A(K→k)。fancy-regex 不支持
    // (?i-u), 以显式字符类表达同一语义; 捕获返回原文(group(1) 不转写)。
    // `.` 排除 Java 行终止符 \n \r U+0085 U+2028 U+2029; matchEntire = 全串匹配。
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        Regex::new(r"^#/?[sS\u{017F}][hH][aA][rR][eE]=([A-Za-z0-9_\-\u{0130}\u{0131}\u{017F}\u{212A}]+={0,2})(?:&[^\n\r\u{0085}\u{2028}\u{2029}]*)?$")
            .expect("hash token regex")
    });
    let caps = re.captures(hash).ok().flatten()?;
    let whole = caps.get(0)?;
    if whole.start() != 0 || whole.end() != hash.len() {
        return None;
    }
    Some(caps.get(1)?.as_str())
}

/// java.util.Base64.getUrlDecoder().decode(String) 逐字移植(JDK17 decode0 慢路径,
/// 快路径与慢路径字节/异常语义等价)。String→bytes 走 String.getBytes(ISO_8859_1):
/// 码点 <=0xFF 取原字节, 否则整体替换 '?'(0x3F)(代理对作为一个码点替换一次,
/// JDK CharsetEncoder REPLACE 语义, 非低 8 位截断)。
/// 容忍非规范尾位(低位丢弃)与缺省 padding; 错误消息逐字对 JDK。
pub fn java_base64_url_decode(text: &str) -> Result<Vec<u8>, ShareLinkError> {
    fn val(b: u8) -> i32 {
        match b {
            b'A'..=b'Z' => (b - b'A') as i32,
            b'a'..=b'z' => (b - b'a' + 26) as i32,
            b'0'..=b'9' => (b - b'0' + 52) as i32,
            b'-' => 62,
            b'_' => 63,
            b'=' => -2,
            _ => -1,
        }
    }
    let src: Vec<u8> = text
        .chars()
        .map(|c| {
            if (c as u32) <= 0xFF {
                c as u32 as u8
            } else {
                b'?'
            }
        })
        .collect();
    let sl = src.len();
    if sl == 0 {
        return Ok(Vec::new());
    }
    if sl < 2 {
        return Err(ShareLinkError::InvalidBase64(
            "Input byte[] should at least have 2 bytes for base64 bytes".into(),
        ));
    }
    let mut out: Vec<u8> = Vec::with_capacity(sl / 4 * 3 + 3);
    let mut sp = 0usize;
    let mut bits: i32 = 0;
    let mut shiftto: i32 = 18;
    while sp < sl {
        let raw = src[sp];
        sp += 1;
        let b = val(raw);
        if b < 0 {
            if b == -2 {
                // '=': shiftto==18 多余 padding; shiftto==6 且缺尾 '=' 或后随非 '=' → 错。
                if (shiftto == 6
                    && (sp == sl || {
                        let n = src[sp];
                        sp += 1;
                        n != b'='
                    }))
                    || shiftto == 18
                {
                    return Err(ShareLinkError::InvalidBase64(
                        "Input byte array has wrong 4-byte ending unit".into(),
                    ));
                }
                break;
            }
            // Integer.toString(byte, 16): 负 byte 输出 "-" + 绝对值 hex
            // (JDK 实测 0xFF→-1, 0x80→-80, 0xA5→-5b), 非补码 hex。
            let sb = raw as i8;
            let hex = if sb < 0 {
                format!("-{:x}", sb.unsigned_abs())
            } else {
                format!("{:x}", sb)
            };
            return Err(ShareLinkError::InvalidBase64(format!(
                "Illegal base64 character {hex}"
            )));
        }
        bits |= b << shiftto;
        shiftto -= 6;
        if shiftto < 0 {
            out.push((bits >> 16) as u8);
            out.push((bits >> 8) as u8);
            out.push(bits as u8);
            shiftto = 18;
            bits = 0;
        }
    }
    if shiftto == 6 {
        out.push((bits >> 16) as u8);
    } else if shiftto == 0 {
        out.push((bits >> 16) as u8);
        out.push((bits >> 8) as u8);
    } else if shiftto == 12 {
        return Err(ShareLinkError::InvalidBase64(
            "Last unit does not have enough valid bits".into(),
        ));
    }
    if sp < sl {
        return Err(ShareLinkError::InvalidBase64(format!(
            "Input byte array has incorrect ending byte at {sp}"
        )));
    }
    Ok(out)
}

/// Deflater(BEST_COMPRESSION, nowrap=true)(基线 deflateRaw :146-161)。
/// flate2 zlib-rs 后端输出与 Java zlib 逐字节一致(黄金向量锁定)。
fn deflate_raw(input: &[u8]) -> Vec<u8> {
    let mut encoder = DeflateEncoder::new(Vec::with_capacity(input.len()), Compression::best());
    encoder.write_all(input).expect("in-memory deflate write");
    encoder.finish().expect("in-memory deflate finish")
}

/// Inflater(nowrap=true)(基线 inflateRaw :163-184)逐循环移植:
/// - 4096 字节缓冲, 每块写出前检查累计尺寸 > 524288 即抛(粒度与 Java 相同)。
/// - count==0 且 needsInput/needsDictionary → break 返回部分输出(截断缺陷保留)。
/// - 非法流 → InflateFailed(对位 DataFormatException)。
fn inflate_raw(input: &[u8]) -> Result<Vec<u8>, ShareLinkError> {
    let mut decompress = Decompress::new(false);
    let mut out: Vec<u8> = Vec::with_capacity(input.len() * 2);
    let mut buf = [0u8; 4096];
    loop {
        let before_in = decompress.total_in();
        let before_out = decompress.total_out();
        let remaining = &input[before_in as usize..];
        let status = decompress.decompress(remaining, &mut buf, FlushDecompress::None);
        let count = (decompress.total_out() - before_out) as usize;
        if count > 0 {
            if out.len() + count > MAX_DECOMPRESSED_BYTES {
                return Err(ShareLinkError::DecompressedTooLarge);
            }
            out.extend_from_slice(&buf[..count]);
        }
        match status {
            Ok(Status::StreamEnd) => return Ok(out),
            Ok(Status::Ok) => {
                if count == 0 && decompress.total_in() == input.len() as u64 {
                    // needsInput: 输入耗尽仍未 finished → break(部分输出, 缺陷保留)。
                    return Ok(out);
                }
            }
            Ok(Status::BufError) => {
                // 输出缓冲未满仍 BufError = 输入耗尽(needsInput)→ break。
                return Ok(out);
            }
            Err(e) if e.needs_dictionary().is_some() => return Ok(out),
            Err(e) => return Err(ShareLinkError::InflateFailed(e.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    /// 硬编码密钥表 = SHA-256("sleepy-web-share-v1-key")[0..15](头注声明的派生关系)。
    #[test]
    fn hardcoded_key_matches_sha256_derivation() {
        let digest = Sha256::digest(b"sleepy-web-share-v1-key");
        assert_eq!(&digest[..16], &SHARE_KEY_BYTES);
    }

    #[test]
    fn envelope_constants_match_baseline() {
        assert_eq!(29, MIN_ENVELOPE_BYTES);
        assert_eq!(65_536, MAX_COMPRESSED_BYTES);
        assert_eq!(524_288, MAX_DECOMPRESSED_BYTES);
        assert_eq!(1, SHARE_FORMAT_VERSION);
    }
}
