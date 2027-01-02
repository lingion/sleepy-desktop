//! schools.json catalog loader and school metadata semantics.
//! Kotlin parity: JwSchoolInfo.kt + JwImportViewModel.parseSchoolsJson +
//! JwParserRegistry.supports/FACTORIES key set (b356e2349).
//! The vendored asset is a byte-identical copy of
//! app/src/main/assets/schools.json (sha256
//! 9aa159358037c18b1ef2df9bc1da429ce964832402b2449ec873debad4e5aacb).

use serde_json::{Map, Value};

use crate::orgjson;
use crate::script::grammar;

pub const STATUS_UNVERIFIED: &str = "unverified";
pub const STATUS_GRAD_UNVERIFIED: &str = "grad_unverified";
pub const STATUS_SUPPORTED: &str = "supported";
pub const STATUS_PENDING: &str = "pending";
pub const STATUS_GRAD_SUPPORTED: &str = "grad_supported";
pub const STATUS_GRAD_PENDING: &str = "grad_pending";
pub const STATUS_LEGACY: &str = "legacy";

/// JwParserRegistry.FACTORIES keys in linkedMapOf insertion order, resolved
/// from the JwProtocol TYPE_ constants at b356e2349 (184 entries).
pub const FACTORY_KEYS: [&str; 184] = [
    "shuwei_m",
    "xatu_shuwei",
    "sias_shuwei",
    "snut_shuwei",
    "uestc_shuwei",
    "hunnu_shuwei",
    "xsyu_shuwei",
    "nwpu",
    "jmu",
    "shuwei_new",
    "ahnu",
    "hfu",
    "huat",
    "seu_2017",
    "shu2024",
    "tju",
    "hqu",
    "changzhou",
    "sicnu",
    "nuist",
    "sit",
    "sysu",
    "sues",
    "jz_1",
    "jz_x",
    "wist",
    "xmu",
    "swjtu_post",
    "kg_zx",
    "hbut",
    "hnjm",
    "lz",
    "nau",
    "nju",
    "cqupt",
    "xhtd",
    "xytc",
    "cidp",
    "sdpei",
    "shu",
    "jmpt",
    "lngd",
    "vatuu",
    "yzzy",
    "hit",
    "buaa",
    "gxic",
    "gxnu",
    "jxnu",
    "nnutc",
    "shsmu",
    "ygu",
    "xjtu_post",
    "uestc_post",
    "bfa_post",
    "gdbyxy",
    "cupl_post",
    "ysu_post",
    "whu_post",
    "hrbeu_post",
    "shtu_post",
    "ustc_post",
    "xauat_post",
    "zju_post",
    "csv",
    "shuwei_old",
    "jnu",
    "swust",
    "jmucy",
    "nuaajc",
    "qmu",
    "javtc",
    "hitsz",
    "kingo_new",
    "kingo_zx",
    "jz",
    "south_soft",
    "login_chaoxing",
    "shuwei_json",
    "umooc",
    "yl",
    "suda_post",
    "cumtb",
    "xju_post",
    "ecupl",
    "ecupl_script",
    "ecupl_super",
    "new_urp_super",
    "thu",
    "nwpu_post",
    "wisedu",
    "whut",
    "cqu",
    "chaoxing",
    "boya_pp",
    "eams5",
    "classic_eams",
    "nuit",
    "kust",
    "seu",
    "zju",
    "ustc",
    "scu",
    "neu",
    "bjtu",
    "yethan",
    "urp_new",
    "urp_new_ajax",
    "zf_new",
    "zf",
    "zf_1",
    "zf_cls",
    "urp",
    "qz",
    "qz_2017",
    "qz_2024",
    "qz_fspt",
    "qz_ustb",
    "qz_crazy",
    "qz_br",
    "qz_with_node",
    "qz_single_node",
    "qz_njust",
    "qz_wit",
    "qz_ecust",
    "qz_ahut",
    "qz_bjfu",
    "simc",
    "shtu_post_2024",
    "ruc",
    "bfa",
    "hust",
    "aic",
    "hbmzu",
    "nua",
    "stum",
    "ahmu",
    "gdei",
    "jlu_post",
    "ccibe",
    "cppu",
    "shcc",
    "fstvc",
    "gdbh",
    "gliet",
    "cnu",
    "login_xbellsoft",
    "cdut",
    "gzhuyjs",
    "dhu",
    "ecjtu",
    "zptc",
    "ctgu",
    "nyist",
    "jxau",
    "fdu",
    "ztvtit",
    "sdu",
    "seig",
    "kingosoft",
    "chaoxing_share",
    "qz_old",
    "jlict_qz_old",
    "ccut_qz_old",
    "ccsu_qz_old",
    "qz_app",
    "qz_ieas",
    "ucas",
    "cf_new",
    "cf",
    "pku",
    "bnuz",
    "hnust",
    "hniu",
    "sustech",
    "uic",
    "cityu",
    "stu",
    "nfu",
    "scau",
    "sg_asset",
    "jw_home",
    "banner",
    "studip",
];

/// JwParserRegistry.supports: registration check only, no parser construction.
pub fn supports(ty: Option<&str>) -> bool {
    ty.map(|t| FACTORY_KEYS.contains(&t)).unwrap_or(false)
}

/// Missing status keeps old assets compatible; unknown values never enable import.
pub fn normalize_status(raw: Option<&str>) -> String {
    match raw {
        None | Some("") | Some(STATUS_SUPPORTED) => STATUS_SUPPORTED,
        Some(STATUS_GRAD_SUPPORTED) => STATUS_GRAD_SUPPORTED,
        Some(STATUS_GRAD_PENDING) => STATUS_GRAD_PENDING,
        Some(STATUS_UNVERIFIED) => STATUS_UNVERIFIED,
        Some(STATUS_GRAD_UNVERIFIED) => STATUS_GRAD_UNVERIFIED,
        Some(STATUS_LEGACY) => STATUS_LEGACY,
        Some(_) => STATUS_PENDING,
    }
    .to_string()
}

/// JwSchoolInfo. Field order mirrors the Kotlin data class; cities are filled
/// by the picker layer later, the loader itself never reads them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct School {
    pub sort_key: String,
    pub name: String,
    pub url: String,
    pub ty: Option<String>,
    pub status: String,
    pub aliases: Vec<String>,
    pub sort_key_full: String,
    pub enable_fetch: bool,
    pub cities: Vec<String>,
    pub catalog_id: String,
}

impl Default for School {
    fn default() -> Self {
        Self {
            sort_key: String::new(),
            name: String::new(),
            url: String::new(),
            ty: None,
            status: STATUS_SUPPORTED.to_string(),
            aliases: Vec::new(),
            sort_key_full: String::new(),
            enable_fetch: false,
            cities: Vec::new(),
            catalog_id: String::new(),
        }
    }
}

impl School {
    pub fn new(sort_key: &str, name: &str, url: &str, ty: Option<&str>) -> Self {
        Self {
            sort_key: sort_key.to_string(),
            name: name.to_string(),
            url: url.to_string(),
            ty: ty.map(str::to_string),
            ..Self::default()
        }
    }

    pub fn stable_key(&self) -> String {
        if grammar::kotlin_trim(&self.catalog_id).is_empty() {
            format!("{}_{}", self.sort_key, self.name)
        } else {
            self.catalog_id.clone()
        }
    }

    pub fn is_unverified(&self) -> bool {
        self.status == STATUS_UNVERIFIED || self.status == STATUS_GRAD_UNVERIFIED
    }

    pub fn is_supported(&self) -> bool {
        self.status == STATUS_SUPPORTED || self.status == STATUS_GRAD_SUPPORTED
    }

    pub fn is_grad(&self) -> bool {
        self.status == STATUS_GRAD_SUPPORTED
            || self.status == STATUS_GRAD_PENDING
            || self.status == STATUS_GRAD_UNVERIFIED
    }

    pub fn is_pending(&self) -> bool {
        self.status == STATUS_PENDING || self.status == STATUS_GRAD_PENDING
    }

    pub fn can_import(&self) -> bool {
        (self.is_supported() || (self.is_unverified() && supports(self.ty.as_deref())))
            && self.has_url()
    }

    /// java.net.URI subset: scheme http/https (case-insensitive), a non-blank
    /// host, and no raw user info. Invalid URI syntax throws in Kotlin and
    /// yields false here.
    pub fn has_url(&self) -> bool {
        let url = &self.url;
        if url.chars().any(|c| c.is_whitespace() || (c as u32) < 0x20) {
            return false;
        }
        let Some((scheme, rest)) = url.split_once(':') else {
            return false;
        };
        let scheme = scheme.to_ascii_lowercase();
        if scheme != "http" && scheme != "https" {
            return false;
        }
        let Some(rest) = rest.strip_prefix("//") else {
            return false;
        };
        let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let authority = &rest[..authority_end];
        if authority.is_empty() || authority.contains('@') {
            return false;
        }
        let host = if let Some(stripped) = authority.strip_prefix('[') {
            // IPv6 literal: [address] with an optional :port suffix.
            let Some((host, tail)) = stripped.split_once(']') else {
                return false;
            };
            if !tail.is_empty() && !valid_port(tail) {
                return false;
            }
            host
        } else {
            match authority.rsplit_once(':') {
                Some((host, port)) => {
                    if !valid_port(&format!(":{port}")) {
                        return false;
                    }
                    host
                }
                None => authority,
            }
        };
        !grammar::kotlin_trim(host).is_empty()
    }

    /// First letter of sortKey (uppercase when Character.isLetter) plus the
    /// full pinyin, falling back to the name when sortKeyFull is blank.
    pub fn sort_order_key(&self) -> String {
        let first_unit = self.sort_key.encode_utf16().next();
        let letter = first_unit
            .filter(|c| grammar::char_is_java_letter(*c))
            .and_then(|c| char::from_u32(c as u32))
            .map(|c| c.to_uppercase().collect::<String>())
            .unwrap_or_else(|| "★".to_string());
        let full = if grammar::kotlin_trim(&self.sort_key_full).is_empty() {
            &self.name
        } else {
            &self.sort_key_full
        };
        format!("{letter}|{full}")
    }
}

/// `java.net.URI` 对端口写法的判定: 冒号后为空合法(等于没写端口);
/// 全是 ASCII 数字且数值不超过 `i32::MAX` 合法(可以大于 65535); 含任
/// 何非数字字符或数值超出范围一律非法。
fn valid_port(suffix: &str) -> bool {
    match suffix.strip_prefix(':') {
        Some(digits) => {
            if digits.is_empty() {
                return true;
            }
            if !digits.chars().all(|c| c.is_ascii_digit()) {
                return false;
            }
            matches!(digits.parse::<i64>(), Ok(n) if n <= i32::MAX as i64)
        }
        None => false,
    }
}

/// org.json optString(key, "") 安卓 API35 生产面: 缺失 -> "";
/// 显式 JSON null -> NULL.toString()="null"(JVM 测试面才回 ""); 其余 toString()。
fn opt_string(map: &Map<String, Value>, key: &str) -> String {
    match map.get(key) {
        None => String::new(),
        Some(other) => orgjson::value_to_string(other),
    }
}

/// JwImportViewModel.parseSchoolsJson. The JSONArray constructor and
/// getJSONObject/getString throw on malformed input; the Rust port returns
/// None for the whole catalog instead of a partial list.
pub fn parse_schools_json(text: &str) -> Option<Vec<School>> {
    let items = orgjson::strict_array(text)?;
    let mut list = Vec::with_capacity(items.len());
    for item in items {
        let Value::Object(obj) = item else {
            return None;
        };
        // T12: objects with any "_"-prefixed key are audit metadata.
        if obj.keys().any(|k| k.starts_with('_')) {
            continue;
        }
        let aliases = match obj.get("aliases") {
            Some(Value::Array(items)) => {
                let mut out = Vec::with_capacity(items.len());
                for alias in items {
                    match alias {
                        Value::String(s) => out.push(s.clone()),
                        // 安卓 getString: null/数字/布尔/嵌套容器全部 toString,
                        // 不抛(JVM 20260814 才对非字符串抛, 双 oracle
                        // jsonarray_null_android_sdk35.txt)。
                        other => out.push(orgjson::value_to_string(other)),
                    }
                }
                out
            }
            _ => Vec::new(),
        };
        let ty = match obj.get("type") {
            None | Some(Value::Null) => None,
            Some(_) => {
                let raw = opt_string(&obj, "type");
                if grammar::kotlin_trim(&raw).is_empty() {
                    None
                } else {
                    Some(raw)
                }
            }
        };
        list.push(School {
            sort_key: opt_string(&obj, "sortKey"),
            name: opt_string(&obj, "name"),
            url: opt_string(&obj, "url"),
            ty,
            status: normalize_status(Some(&opt_string(&obj, "status"))),
            aliases,
            sort_key_full: opt_string(&obj, "sortKeyFull"),
            enable_fetch: match obj.get("enableFetch") {
                Some(Value::Bool(b)) => *b,
                Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
                _ => false,
            },
            cities: Vec::new(),
            catalog_id: opt_string(&obj, "catalogId"),
        });
    }
    Some(list)
}
