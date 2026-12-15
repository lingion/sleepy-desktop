//! WakeUpV6170Crypto.kt (b356e2349) 逐字移植 — 拾光 GLOBAL_TOOLS/wake_up.js v6.1.70
//! 的字节原语层。金标向量 tests/fixtures/android/jw/wakeup/vectors.json 锁定。
//!
//! 私有 DES 并非标准 DES(IP/FP/E/P/PC1/PC2 表与位序来自 WakeUP v6.1.70 官方协议,
//! PC2 含重复索引, 位序 LSB-first), 表值逐字抄自基线, 禁替换为标准实现。

use md5::{Digest, Md5};

const HEX_LOWER: &[u8; 16] = b"0123456789abcdef";
const HEX_UPPER: &[u8; 16] = b"0123456789ABCDEF";

/// MessageDigest MD5(UTF-8 字节)。
pub fn md5_bytes(text: &str) -> [u8; 16] {
    let mut hasher = Md5::new();
    hasher.update(text.as_bytes());
    hasher.finalize().into()
}

pub fn md5_hex(text: &str) -> String {
    hex_lower(&md5_bytes(text))
}

pub fn md5_upper(text: &str) -> String {
    md5_hex(text).to_uppercase()
}

fn hex_lower(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX_LOWER[(b >> 4) as usize] as char);
        out.push(HEX_LOWER[(b & 0xF) as usize] as char);
    }
    out
}

/// java.util.Base64.getEncoder()(标准字母表, 带 padding)。
pub fn bytes_to_base64(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// java.util.Base64.getDecoder(): 非法输入抛异常 → None。
pub fn base64_to_bytes(text: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    base64::engine::general_purpose::STANDARD.decode(text).ok()
}

/// String(bytes, ISO_8859_1): 每字节一一映射 U+0000..U+00FF。
pub fn bytes_to_latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|b| *b as char).collect()
}

/// String(bytes, UTF_8): Java 语义非法序列替换 U+FFFD(不失败)。
pub fn bytes_to_utf8(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// JS encodeURIComponent 后按 Android URLEncoder 语义改写: !'()* 转 %XX, 空格转 +。
/// 保留集 a-zA-Z0-9 - _ . ~(WakeUpV6170Crypto.kt:34-47)。
pub fn android_quote(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | '~') {
            out.push(ch);
        } else if ch == ' ' {
            out.push('+');
        } else {
            let mut buf = [0u8; 4];
            for b in ch.encode_utf8(&mut buf).as_bytes() {
                out.push('%');
                out.push(HEX_UPPER[(b >> 4) as usize] as char);
                out.push(HEX_UPPER[(b & 0xF) as usize] as char);
            }
        }
    }
    out
}

/// vendor wakeupFormEncode: 键不编码, 值走 android_quote, & 连接。
pub fn form_encode(items: &[(&str, &str)]) -> String {
    items
        .iter()
        .map(|(k, v)| format!("{k}={}", android_quote(v)))
        .collect::<Vec<_>>()
        .join("&")
}

/// 每字节两个 nibble 各自反序后各写 2 位小写十六进制: 4 字符/字节(:54-60)。
pub fn native_hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 4);
    for b in bytes {
        push_hex_byte(&mut out, reverse_nibble((b & 0x0F) as u32));
        push_hex_byte(&mut out, reverse_nibble(((b >> 4) & 0x0F) as u32));
    }
    out
}

fn push_hex_byte(out: &mut String, v: u32) {
    let v = v & 0xFF;
    out.push(HEX_LOWER[(v >> 4) as usize] as char);
    out.push(HEX_LOWER[(v & 0xF) as usize] as char);
}

fn reverse_nibble(value: u32) -> u32 {
    ((value & 1) << 3) | ((value & 2) << 1) | ((value & 4) >> 1) | ((value & 8) >> 3)
}

/// 只读每组第 2/4 字符; 尾部不足 4 字符的残组丢弃; 非 hex 字符按 0(:63-70)。
pub fn native_hex_decode(text: &str) -> Vec<u8> {
    let chars: Vec<char> = text.chars().collect();
    let usable = chars.len() / 4 * 4;
    (0..usable / 4)
        .map(|i| {
            let low = reverse_nibble(hex_digit(chars[i * 4 + 1]));
            let high = reverse_nibble(hex_digit(chars[i * 4 + 3]));
            (low | (high << 4)) as u8
        })
        .collect()
}

/// Char.digitToIntOrNull(16) ?: 0
fn hex_digit(ch: char) -> u32 {
    ch.to_digit(16).unwrap_or(0)
}

/// 标准 RC4, KSA 密钥走 UTF-8 字节(:85)。
pub fn rc4(data: &str, key: &str) -> Vec<u8> {
    rc4_raw(data.as_bytes(), key)
}

/// RC4 字节输入版(:88-107)。空密钥在 Kotlin 是除零异常; 调用方保证非空,
/// 此处返回空输出以防 panic(协议链上密钥恒为 120 hex 字符)。
pub fn rc4_raw(data: &[u8], key: &str) -> Vec<u8> {
    let key_bytes = key.as_bytes();
    if key_bytes.is_empty() {
        return Vec::new();
    }
    let mut state = [0u8; 256];
    for (i, s) in state.iter_mut().enumerate() {
        *s = i as u8;
    }
    let mut j = 0usize;
    for i in 0..256 {
        j = (j + state[i] as usize + key_bytes[i % key_bytes.len()] as usize) & 0xFF;
        state.swap(i, j);
    }
    let mut output = Vec::with_capacity(data.len());
    let mut x = 0usize;
    let mut y = 0usize;
    for b in data {
        x = (x + 1) & 0xFF;
        y = (y + state[x] as usize) & 0xFF;
        state.swap(x, y);
        let k = state[(state[x] as usize + state[y] as usize) & 0xFF];
        output.push(b ^ k);
    }
    output
}

// ---- 私有 DES (非标准! 表值与 vendor wake_up.js 逐字相等, :114-130) ----

const DES_IP: [usize; 64] = [
    57, 49, 41, 33, 25, 17, 9, 1, 59, 51, 43, 35, 27, 19, 11, 3, 61, 53, 45, 37, 29, 21, 13, 5, 63,
    55, 47, 39, 31, 23, 15, 7, 56, 48, 40, 32, 24, 16, 8, 0, 58, 50, 42, 34, 26, 18, 10, 2, 60, 52,
    44, 36, 28, 20, 12, 4, 62, 54, 46, 38, 30, 22, 14, 6,
];
const DES_FP: [usize; 64] = [
    39, 7, 47, 15, 55, 23, 63, 31, 38, 6, 46, 14, 54, 22, 62, 30, 37, 5, 45, 13, 53, 21, 61, 29,
    36, 4, 44, 12, 52, 20, 60, 28, 35, 3, 43, 11, 51, 19, 59, 27, 34, 2, 42, 10, 50, 18, 58, 26,
    33, 1, 41, 9, 49, 17, 57, 25, 32, 0, 40, 8, 48, 16, 56, 24,
];
const DES_E: [usize; 48] = [
    31, 0, 1, 2, 3, 4, 3, 4, 5, 6, 7, 8, 7, 8, 9, 10, 11, 12, 11, 12, 13, 14, 15, 16, 15, 16, 17,
    18, 19, 20, 19, 20, 21, 22, 23, 24, 23, 24, 25, 26, 27, 28, 27, 28, 29, 30, 31, 0,
];
const DES_P: [usize; 32] = [
    15, 6, 19, 20, 28, 11, 27, 16, 0, 14, 22, 25, 4, 17, 30, 9, 1, 7, 23, 13, 31, 26, 2, 8, 18, 12,
    29, 5, 21, 10, 3, 24,
];
const DES_PC1: [usize; 56] = [
    56, 48, 40, 32, 24, 16, 8, 0, 57, 49, 41, 33, 25, 17, 9, 1, 58, 50, 42, 34, 26, 18, 10, 2, 59,
    51, 43, 35, 62, 54, 46, 38, 30, 22, 14, 6, 61, 53, 45, 37, 29, 21, 13, 5, 60, 52, 44, 36, 28,
    20, 12, 4, 27, 19, 11, 3,
];
const DES_PC2: [usize; 48] = [
    13, 16, 10, 23, 0, 4, 2, 27, 14, 5, 20, 9, 22, 18, 11, 3, 25, 7, 15, 6, 26, 19, 12, 1, 40, 51,
    30, 36, 46, 54, 29, 39, 50, 44, 32, 46, 43, 48, 38, 55, 33, 52, 45, 41, 49, 35, 28, 31,
];
const DES_SHIFTS: [usize; 16] = [1, 1, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 1];
const DES_SBOX: [[[u8; 16]; 4]; 8] = [
    [
        [14, 4, 13, 1, 2, 15, 11, 8, 3, 10, 6, 12, 5, 9, 0, 7],
        [0, 15, 7, 4, 14, 2, 13, 1, 10, 6, 12, 11, 9, 5, 3, 8],
        [4, 1, 14, 8, 13, 6, 2, 11, 15, 12, 9, 7, 3, 10, 5, 0],
        [15, 12, 8, 2, 4, 9, 1, 7, 5, 11, 3, 14, 10, 0, 6, 13],
    ],
    [
        [15, 1, 8, 14, 6, 11, 3, 4, 9, 7, 2, 13, 12, 0, 5, 10],
        [3, 13, 4, 7, 15, 2, 8, 14, 12, 0, 1, 10, 6, 9, 11, 5],
        [0, 14, 7, 11, 10, 4, 13, 1, 5, 8, 12, 6, 9, 3, 2, 15],
        [13, 8, 10, 1, 3, 15, 4, 2, 11, 6, 7, 12, 0, 5, 14, 9],
    ],
    [
        [10, 0, 9, 14, 6, 3, 15, 5, 1, 13, 12, 7, 11, 4, 2, 8],
        [13, 7, 0, 9, 3, 4, 6, 10, 2, 8, 5, 14, 12, 11, 15, 1],
        [13, 6, 4, 9, 8, 15, 3, 0, 11, 1, 2, 12, 5, 10, 14, 7],
        [1, 10, 13, 0, 6, 9, 8, 7, 4, 15, 14, 3, 11, 5, 2, 12],
    ],
    [
        [7, 13, 14, 3, 0, 6, 9, 10, 1, 2, 8, 5, 11, 12, 4, 15],
        [13, 8, 11, 5, 6, 15, 0, 3, 4, 7, 2, 12, 1, 10, 14, 9],
        [10, 6, 9, 0, 12, 11, 7, 13, 15, 1, 3, 14, 5, 2, 8, 4],
        [3, 15, 0, 6, 10, 1, 13, 8, 9, 4, 5, 11, 12, 7, 2, 14],
    ],
    [
        [2, 12, 4, 1, 7, 10, 11, 6, 8, 5, 3, 15, 13, 0, 14, 9],
        [14, 11, 2, 12, 4, 7, 13, 1, 5, 0, 15, 10, 3, 9, 8, 6],
        [4, 2, 1, 11, 10, 13, 7, 8, 15, 9, 12, 5, 6, 3, 0, 14],
        [11, 8, 12, 7, 1, 14, 2, 13, 6, 15, 0, 9, 10, 4, 5, 3],
    ],
    [
        [12, 1, 10, 15, 9, 2, 6, 8, 0, 13, 3, 4, 14, 7, 5, 11],
        [10, 15, 4, 2, 7, 12, 9, 5, 6, 1, 13, 14, 0, 11, 3, 8],
        [9, 14, 15, 5, 2, 8, 12, 3, 7, 0, 4, 10, 1, 13, 11, 6],
        [4, 3, 2, 12, 9, 5, 15, 10, 11, 14, 1, 7, 6, 0, 8, 13],
    ],
    [
        [4, 11, 2, 14, 15, 0, 8, 13, 3, 12, 9, 7, 5, 10, 6, 1],
        [13, 0, 11, 7, 4, 9, 1, 10, 14, 3, 5, 12, 2, 15, 8, 6],
        [1, 4, 11, 13, 12, 3, 7, 14, 10, 15, 6, 8, 0, 5, 9, 2],
        [6, 11, 13, 8, 1, 4, 10, 7, 9, 5, 0, 15, 14, 2, 3, 12],
    ],
    [
        [13, 2, 8, 4, 6, 15, 11, 1, 10, 9, 3, 14, 5, 0, 12, 7],
        [1, 15, 13, 8, 10, 3, 7, 4, 12, 5, 6, 11, 0, 14, 9, 2],
        [7, 11, 4, 1, 9, 12, 14, 2, 0, 6, 10, 13, 15, 3, 5, 8],
        [2, 1, 14, 7, 4, 10, 8, 13, 15, 12, 9, 0, 3, 5, 6, 11],
    ],
];

/// LSB-first 位序(:132-133)。
fn bits_from_bytes(bytes: &[u8]) -> Vec<u8> {
    (0..bytes.len() * 8)
        .map(|i| (bytes[i / 8] >> (i % 8)) & 1)
        .collect()
}

fn bytes_from_bits(bits: &[u8]) -> Vec<u8> {
    (0..bits.len() / 8)
        .map(|i| {
            let mut v = 0u8;
            for b in 0..8 {
                v |= (bits[i * 8 + b] & 1) << b;
            }
            v
        })
        .collect()
}

fn permute(bits: &[u8], table: &[usize]) -> Vec<u8> {
    table.iter().map(|t| bits[*t] & 1).collect()
}

/// 密钥非 8 字节 → None(Kotlin check 异常对位)。
fn subkeys(key: &str) -> Option<Vec<Vec<u8>>> {
    let key_bytes = key.as_bytes();
    if key_bytes.len() != 8 {
        return None;
    }
    let scheduled = permute(&bits_from_bytes(key_bytes), &DES_PC1);
    let mut left = scheduled[..28].to_vec();
    let mut right = scheduled[28..56].to_vec();
    let mut keys = Vec::with_capacity(16);
    for shift in DES_SHIFTS {
        left.rotate_left(shift);
        right.rotate_left(shift);
        let mut combined = left.clone();
        combined.extend_from_slice(&right);
        keys.push(permute(&combined, &DES_PC2));
    }
    Some(keys)
}

fn des_function(right: &[u8], subkey: &[u8]) -> Vec<u8> {
    let expanded = permute(right, &DES_E);
    let mixed: Vec<u8> = (0..48).map(|i| expanded[i] ^ subkey[i]).collect();
    let mut output = vec![0u8; 32];
    for bx in 0..8 {
        let row = (mixed[bx * 6] * 2 + mixed[bx * 6 + 5]) as usize;
        let column = (mixed[bx * 6 + 1] * 8
            + mixed[bx * 6 + 2] * 4
            + mixed[bx * 6 + 3] * 2
            + mixed[bx * 6 + 4]) as usize;
        let value = DES_SBOX[bx][row][column];
        output[bx * 4] = (value >> 3) & 1;
        output[bx * 4 + 1] = (value >> 2) & 1;
        output[bx * 4 + 2] = (value >> 1) & 1;
        output[bx * 4 + 3] = value & 1;
    }
    permute(&output, &DES_P)
}

fn des_block(block: &[u8], keys: &[Vec<u8>]) -> Vec<u8> {
    let bits = permute(&bits_from_bytes(block), &DES_IP);
    let mut left = bits[..32].to_vec();
    let mut right = bits[32..64].to_vec();
    for subkey in keys {
        let mixed = des_function(&right, subkey);
        let next_right: Vec<u8> = (0..32).map(|i| left[i] ^ mixed[i]).collect();
        left = right;
        right = next_right;
    }
    let mut combined = right;
    combined.extend_from_slice(&left);
    bytes_from_bits(&permute(&combined, &DES_FP))
}

/// 填充: 补齐到 8 的倍数(整块也补满一块), 末字节 = 填充长度(:192-204)。
/// 密钥非 8 字节 → 空输出(Kotlin check 异常; 协议链密钥恒合法)。
pub fn des_encrypt(plain: &str, key: &str) -> Vec<u8> {
    let Some(keys) = subkeys(key) else {
        return Vec::new();
    };
    let source = plain.as_bytes();
    let padded_length = (source.len() / 8 * 8) + 8;
    let mut padded = vec![0u8; padded_length];
    padded[..source.len()].copy_from_slice(source);
    padded[padded_length - 1] = (padded_length - source.len()) as u8;
    let mut out = Vec::with_capacity(padded_length);
    for offset in (0..padded_length).step_by(8) {
        out.extend_from_slice(&des_block(&padded[offset..offset + 8], &keys));
    }
    out
}

/// 密文长度非 8 倍数 / 填充非法 → None(Kotlin check 异常对位, :206-217)。
pub fn des_decrypt(cipher: &[u8], key: &str) -> Option<Vec<u8>> {
    if !cipher.len().is_multiple_of(8) || cipher.is_empty() {
        return None;
    }
    let mut keys = subkeys(key)?;
    keys.reverse();
    let mut plain = Vec::with_capacity(cipher.len());
    for offset in (0..cipher.len()).step_by(8) {
        plain.extend_from_slice(&des_block(&cipher[offset..offset + 8], &keys));
    }
    let pad_length = plain[plain.len() - 1] as usize;
    if !(1..=plain.len()).contains(&pad_length) {
        return None;
    }
    plain.truncate(plain.len() - pad_length);
    Some(plain)
}
