//! token 化(:915-1001): 课名切成有序 token。
//! CJK run(直立) / Latin run≥2(整组旋转90°) / Latin=1(直立) / 标点。
//! 标点处理由 use_vert_forms 决定: true→替换为 Vertical Forms 直立;
//! false→逐个旋转90°。

/// token 类型(:920 `private enum class TT { CJK, LATIN, PUNCT }`)。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenType {
    Cjk,
    Latin,
    Punct,
}

/// 一个 token: 类型 + 文本(已按方案处理过标点替换)(:923)。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameToken {
    pub kind: TokenType,
    pub text: String,
}

/// 标点字符集(:926-931) — 横排符号,需特殊处理(旋转或替换)。
/// 44 个去重字符,〈 与 〉 在源中重复出现只计一次。
const PUNCT_CHARS: [char; 44] = [
    '(', ')', '（', '）', '〔', '〕', '【', '】', '《', '》', '〈', '〉', '「', '」', '『', '』', '[', ']',
    '{', '}', '—', '–', '～', '~', '…', '·', '・', '、', '，', '。', '：', '；', '！', '？', '”', '“', '’',
    '‘', '"', '\'', '/', '／', '｜', '|',
];

/// 方案B: 横排符号 → Unicode Vertical Forms (U+FE19–FE44)(:934-955)。
/// 顺序与源一致; '[' ']' 复用 ︻ ︼。
const VERT_FORM_MAP: [(char, char); 22] = [
    ('(', '︵'),
    ('（', '︵'), // U+FE35
    (')', '︶'),
    ('）', '︶'), // U+FE36
    ('〔', '︹'),  // U+FE39
    ('〕', '︺'),  // U+FE3A
    ('【', '︻'),  // U+FE3B
    ('】', '︼'),  // U+FE3C
    ('《', '︽'),  // U+FE3D
    ('》', '︾'),  // U+FE3E
    ('〈', '︿'),  // U+FE3F
    ('〉', '﹀'),  // U+FE40
    ('「', '﹁'),  // U+FE41
    ('」', '﹂'),  // U+FE42
    ('『', '﹃'),  // U+FE43
    ('』', '﹄'),  // U+FE44
    ('[', '︻'),  // 复用
    (']', '︼'),  // 复用
    ('{', '︷'),  // U+FE37
    ('}', '︸'),  // U+FE38
    ('—', '︱'),  // U+FE31
    ('…', '︙'),  // U+FE19
];

/// Latin 判定(:957-958): 仅 ASCII 字母数字。全角拉丁不算。
pub fn is_latin(ch: char) -> bool {
    ch.is_ascii_uppercase() || ch.is_ascii_lowercase() || ch.is_ascii_digit()
}

/// CJK 判定(:960-961): '一'..'鿿'(U+4E00..=U+9FFF) /
/// '㐀'..'䶿'(U+3400..=U+4DBF) / '豈'..'﫿'(U+F900..=U+FAFF)。
/// 不含假名、扩展 B 及以后;区间外字符由 tokenize 的 else 分支兜底。
pub fn is_cjk(ch: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&ch)
        || ('\u{3400}'..='\u{4dbf}').contains(&ch)
        || ('\u{f900}'..='\u{faff}').contains(&ch)
}

/// PUNCT_CHARS 成员判定(:926-931)。
pub fn is_punct(ch: char) -> bool {
    PUNCT_CHARS.contains(&ch)
}

/// 方案B 替换(:985): 命中 VERT_FORM_MAP 的标点返回 Vertical Forms 码位。
pub fn vert_form(ch: char) -> Option<char> {
    VERT_FORM_MAP
        .iter()
        .find(|(k, _)| *k == ch)
        .map(|(_, v)| *v)
}

/// 课名 → token 列表。先去空白,再扫描连续 run(:968-1001)。
///
/// - use_vert_forms=true(方案B): 标点替换为 Vertical Forms → 归 CJK 直立;
/// - use_vert_forms=false(方案A'): 标点保持原样(绘制时逐个旋转);
/// - 后处理: LATIN run 长度=1 → 按 spec 保持直立(改判为 CJK)(:997-1000)。
pub fn tokenize_name(name: &str, use_vert_forms: bool) -> Vec<NameToken> {
    // :969 — Kotlin filter 只删 '\n' 与 ' ';制表符/全角空格保留。
    let s: String = name.chars().filter(|c| *c != '\n' && *c != ' ').collect();
    if s.is_empty() {
        return Vec::new();
    }
    let mut tokens: Vec<NameToken> = Vec::new();
    let mut sb = String::new();
    let mut run_type: Option<TokenType> = None;

    fn flush(tokens: &mut Vec<NameToken>, sb: &mut String, run_type: &mut Option<TokenType>) {
        if !sb.is_empty() {
            if let Some(kind) = *run_type {
                tokens.push(NameToken {
                    kind,
                    text: std::mem::take(sb),
                });
            }
        }
        *run_type = None;
    }

    for ch in s.chars() {
        // :985 方案B: 标点先替换为 Vertical Forms → 归为 CJK 直立。
        let c = if use_vert_forms {
            vert_form(ch).unwrap_or(ch)
        } else {
            ch
        };
        let t = if is_cjk(c) {
            TokenType::Cjk
        } else if is_punct(c) {
            TokenType::Punct
        } else if is_latin(c) {
            TokenType::Latin
        } else {
            TokenType::Cjk // :990 其他字符(含替换后的竖排符号)按 CJK 直立
        };
        if Some(t) != run_type {
            flush(&mut tokens, &mut sb, &mut run_type);
            run_type = Some(t);
        }
        sb.push(c);
    }
    flush(&mut tokens, &mut sb, &mut run_type);

    // :997-1000 后处理: LATIN run 长度=1 → 改判 CJK 直立。
    // 注意源用 Kotlin String.length(UTF-16 码元),本处字符是 ASCII,chars 计数同值。
    tokens
        .into_iter()
        .map(|mut tok| {
            if tok.kind == TokenType::Latin && tok.text.chars().count() == 1 {
                tok.kind = TokenType::Cjk;
            }
            tok
        })
        .collect()
}
