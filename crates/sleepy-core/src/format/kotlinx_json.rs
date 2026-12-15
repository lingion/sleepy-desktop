//! kotlinx.serialization-json 1.13.0 `Json { isLenient = true }`(ScheduleParser.kt:33)
//! parseToJsonElement 的逐字移植 + JsonPrimitive/jsonObject/jsonArray/contentOrNull 访问语义。
//! 真源 = 基线 pin 版本官方 sources jar(maven aliyun 取回, 解包 /tmp/kx_probe/kx113):
//!   lexer/AbstractJsonLexer.kt / lexer/StringJsonLexer.kt / JsonTreeReader.kt / JsonElement.kt
//! 关键行为(与 serde_json 的分歧面, 全部已用 jshell 对 1.13.0 实测):
//!   - lenient 未加引号值/键收为字面量(TC_OTHER 逐字符), 数字保原始字面量
//!     ("1.50"/"+5"/"007" 原样进 content, intOrNull 再按 Kotlin toIntOrNull 解析);
//!   - 未加引号 "null" → JsonNull(content="null"); 未加引号 nullX 是字面量 "nullX"
//!     (JsonNull 判别 = 字面量恰为 null, 见 JsonTreeReader.readValue);
//!   - 引号字符串接受未转义控制字符(consumeKeyString 只扫引号/反斜杠, 无 JSON 控制字符闸);
//!   - allowTrailingComma/allowComments 默认 false(拒尾逗号/注释), 全量消费 expectEof;
//!   - .jsonObject/.jsonArray/.jsonPrimitive 对错误类型抛 IllegalArgumentException
//!     (含 JsonNull → "Element ... is not a JsonObject"), 显式 null ≠ 缺省;
//!   - .content 对 JsonNull 是字面串 "null"(JsonElement.kt:194), contentOrNull 才是 None。
//! serde_json::Value 无"字面量原文"概念, 故本模块自带 KxValue 树与原始字面量保真。
//! 已知不可对位面: Kotlin String 可存孤立 UTF-16 代理 unit, Rust String 不可;
//! 成对代理按 decode_utf16 合成补平面字符, 孤立代理以 U+FFFD 占位(现实课表数据不可达)。

use super::kotlin_to_int;

/// JsonElement 对位。Primitive 存原始字面量 + isString(kotlinx JsonLiteral),
/// Null 独立(JsonNull), 对象保插入序(kotlinx linkedMapOf, 重复键后写覆盖先写)。
#[derive(Debug, Clone, PartialEq)]
pub enum KxValue {
    Null,
    /// (原始字面量, 是否引号字符串)
    Primitive(String, bool),
    Array(Vec<KxValue>),
    Object(Vec<(String, KxValue)>),
}

impl KxValue {
    /// kotlinx Map.get: 构造期已按 linkedMapOf put 语义去重(后值覆盖, 保首插位置)。
    pub fn get(&self, key: &str) -> Option<&KxValue> {
        match self {
            KxValue::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// JsonPrimitive.content: Null → 字面 "null"; Primitive → 原始字面量; 容器 → None。
    pub fn content(&self) -> Option<&str> {
        match self {
            KxValue::Null => Some("null"),
            KxValue::Primitive(lit, _) => Some(lit),
            _ => None,
        }
    }

    /// JsonPrimitive.contentOrNull: JsonNull → None, 其余同 content。
    pub fn content_or_null(&self) -> Option<&str> {
        match self {
            KxValue::Null => None,
            _ => self.content(),
        }
    }

    /// JsonElement.jsonPrimitive 访问闸: 非 Primitive(JsonNull 合法) → Err。
    pub fn check_primitive(&self) -> Result<(), String> {
        match self {
            KxValue::Null | KxValue::Primitive(..) => Ok(()),
            _ => Err("Element is not a JsonPrimitive".to_string()),
        }
    }

    /// JsonElement.jsonObject 访问闸: 非对象(含 JsonNull) → Err。
    pub fn check_object(&self) -> Result<(), String> {
        match self {
            KxValue::Object(_) => Ok(()),
            KxValue::Null => Err(
                "Element class kotlinx.serialization.json.JsonNull is not a JsonObject".to_string(),
            ),
            _ => Err("Element is not a JsonObject".to_string()),
        }
    }

    /// JsonElement.jsonArray 访问闸: 非数组(含 JsonNull) → Err。
    pub fn as_array(&self) -> Result<&[KxValue], String> {
        match self {
            KxValue::Array(items) => Ok(items),
            KxValue::Null => Err(
                "Element class kotlinx.serialization.json.JsonNull is not a JsonArray".to_string(),
            ),
            _ => Err("Element is not a JsonArray".to_string()),
        }
    }

    /// kotlinx intOrNull = content.toIntOrNull()(Kotlin 严格整数); JsonNull "null" → None。
    pub fn int_or_null(&self) -> Option<i32> {
        self.content().and_then(kotlin_to_int)
    }

    /// 基线 ScheduleParser.kt:1446 intOrZero = content.toIntOrNull() ?: 0。
    pub fn int_or_zero(&self) -> i32 {
        self.int_or_null().unwrap_or(0)
    }
}

/// Json.parseToJsonElement: 全量消费, 失败给错误文案(基线 JsonDecodingException 消息
/// 不逐字锚定, 形态语义锚定: 非法输入一律 Err, 无部分接受)。
pub fn parse_to_json_element(text: &str) -> Result<KxValue, String> {
    let mut lexer = Lexer { src: text, pos: 0 };
    let value = lexer.read_element(0)?;
    // expectEof(AbstractJsonLexer.kt:191)
    if lexer.consume_next_token() != TC_EOF {
        return Err(format!(
            "Unexpected JSON token at offset {}: Expected EOF after parsing",
            lexer.pos
        ));
    }
    Ok(value)
}

// token classes(AbstractJsonLexer.kt:39-49)
const TC_OTHER: u8 = 0;
const TC_STRING: u8 = 1;
const TC_STRING_ESC: u8 = 2;
const TC_COMMA: u8 = 4;
const TC_COLON: u8 = 5;
const TC_BEGIN_OBJ: u8 = 6;
const TC_END_OBJ: u8 = 7;
const TC_BEGIN_LIST: u8 = 8;
const TC_END_LIST: u8 = 9;
const TC_EOF: u8 = 10;
const TC_INVALID: u8 = 127;

/// CharMappings.initCharToToken(AbstractJsonLexer.kt:105-126):
/// 0x00..0x20 → INVALID(空白由 is_ws 先行吞掉), 标点各归位,
/// c.code < 0x7e 之外(含 '~' 与全部非 ASCII)→ OTHER。
fn char_to_token_class(c: char) -> u8 {
    match c {
        ',' => TC_COMMA,
        ':' => TC_COLON,
        '{' => TC_BEGIN_OBJ,
        '}' => TC_END_OBJ,
        '[' => TC_BEGIN_LIST,
        ']' => TC_END_LIST,
        '"' => TC_STRING,
        '\\' => TC_STRING_ESC,
        c if (c as u32) < 0x7e => {
            if (c as u32) <= 0x20 {
                TC_INVALID
            } else {
                TC_OTHER
            }
        }
        _ => TC_OTHER,
    }
}

fn is_ws(c: char) -> bool {
    matches!(c, ' ' | '\n' | '\r' | '\t')
}

/// isValidValueStart(AbstractJsonLexer.kt:183): '}' ']' ':' ',' 之外皆可开值。
fn is_valid_value_start(c: char) -> bool {
    !matches!(c, '}' | ']' | ':' | ',')
}

/// escapeToChar 映射(CharMappings.initEscape): b t n f r / " \\ u。
fn escape_to_char(c: char) -> Option<char> {
    match c {
        'b' => Some('\u{0008}'),
        't' => Some('\t'),
        'n' => Some('\n'),
        'f' => Some('\u{000C}'),
        'r' => Some('\r'),
        '/' => Some('/'),
        '"' => Some('"'),
        '\\' => Some('\\'),
        _ => None,
    }
}

/// 嵌套上限 = kotlinx maxNestingDepth 默认 400(JsonConfiguration.kt:49)。
/// 基线对象深度 200 走 DeepRecursive 只是防爆栈实现细节, 行为上限同为 400。
const MAX_NESTING_DEPTH: usize = 400;

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Lexer<'a> {
    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn skip_whitespaces(&mut self) {
        while let Some(c) = self.rest().chars().next() {
            if is_ws(c) {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
    }

    /// StringJsonLexer.consumeNextToken: 跳空白返回当前字符 token 类, 位置留在字符后。
    fn consume_next_token(&mut self) -> u8 {
        for c in self.rest().chars() {
            if is_ws(c) {
                self.pos += c.len_utf8();
                continue;
            }
            self.pos += c.len_utf8();
            return char_to_token_class(c);
        }
        self.pos = self.src.len();
        TC_EOF
    }

    /// peekNextToken(AbstractJsonLexer.kt:242): 落位到首个非空白字符前, 不消费该字符。
    fn peek_next_token(&mut self) -> u8 {
        self.skip_whitespaces();
        match self.rest().chars().next() {
            None => TC_EOF,
            Some(c) => char_to_token_class(c),
        }
    }

    fn fail<T>(&self, message: &str) -> Result<T, String> {
        Err(format!("Unexpected JSON token at offset {}: {}", self.pos, message))
    }

    /// consumeNextToken(expected: Char)(StringJsonLexer.kt:59)。
    fn expect(&mut self, expected: char) -> Result<(), String> {
        for c in self.rest().chars() {
            if is_ws(c) {
                self.pos += c.len_utf8();
                continue;
            }
            self.pos += c.len_utf8();
            if c == expected {
                return Ok(());
            }
            return self.fail(&format!("Expected '{}' but had '{}' instead", expected, c));
        }
        self.pos = self.src.len();
        self.fail(&format!("Expected '{}' but had EOF instead", expected))
    }

    /// canConsumeValue(StringJsonLexer.kt:30): 落位到下一个非空白字符, 返回是否可开值。
    fn can_consume_value(&mut self) -> bool {
        self.skip_whitespaces();
        match self.rest().chars().next() {
            None => false,
            Some(c) => is_valid_value_start(c),
        }
    }

    /// consumeStringLenient(AbstractJsonLexer.kt:444): 引号 → consumeString;
    /// 非 TC_OTHER 开 → fail; TC_OTHER 逐字符收到非 OTHER 止。
    fn consume_string_lenient(&mut self) -> Result<String, String> {
        self.skip_whitespaces();
        let Some(c) = self.rest().chars().next() else {
            return self.fail("EOF");
        };
        let token = char_to_token_class(c);
        if token == TC_STRING {
            return self.consume_string();
        }
        if token != TC_OTHER {
            return self.fail(&format!("Expected beginning of the string, but got {}", c));
        }
        let start = self.pos;
        while let Some(c) = self.rest().chars().next() {
            if char_to_token_class(c) == TC_OTHER {
                self.pos += c.len_utf8();
            } else {
                break;
            }
        }
        Ok(self.src[start..self.pos].to_string())
    }

    /// consumeKeyString(StringJsonLexer.kt:79): 期望引号, 扫到下一个引号;
    /// 途中有反斜杠走 consumeString 转义慢路; 无引号收尾 fail。
    /// 快路不做控制字符检查 — 引号串内裸控制字符原样保留(kotlinx 同)。
    fn consume_string(&mut self) -> Result<String, String> {
        self.expect('"')?;
        let start = self.pos;
        let Some(closing) = self.rest().find('"') else {
            self.pos = self.src.len();
            return self.fail("Expected quotation mark '\"' but had EOF instead");
        };
        let closing_abs = self.pos + closing;
        if self.src[start..closing_abs].contains('\\') {
            return self.consume_string_escaped(start);
        }
        self.pos = closing_abs + 1;
        Ok(self.src[start..closing_abs].to_string())
    }

    /// consumeString(source,startPosition,current)(AbstractJsonLexer.kt:381):
    /// 从首段起逐字符到收尾引号; \uXXXX 四 hex 转 UTF-16 code unit,
    /// 高低代理对合成补平面字符(Kotlin String 语义), 孤立代理 U+FFFD 占位。
    fn consume_string_escaped(&mut self, start: usize) -> Result<String, String> {
        let mut out = String::new();
        let mut last = start;
        loop {
            let Some(c) = self.rest().chars().next() else {
                return self.fail("Unexpected EOF");
            };
            match c {
                '"' => {
                    out.push_str(&self.src[last..self.pos]);
                    self.pos += 1;
                    return Ok(out);
                }
                '\\' => {
                    out.push_str(&self.src[last..self.pos]);
                    self.pos += 1;
                    let Some(esc) = self.rest().chars().next() else {
                        return self.fail("Expected escape sequence to continue, got EOF");
                    };
                    self.pos += esc.len_utf8();
                    if esc == 'u' {
                        let code = self.read_hex4()?;
                        if (0xD800..=0xDBFF).contains(&code)
                            && self.rest().starts_with("\\u")
                        {
                            // 高代理 + 后续 \u 低代理 → 合成(Kotlin 代理对即一个字符)
                            let save = self.pos;
                            self.pos += 2;
                            let low = self.read_hex4()?;
                            if (0xDC00..=0xDFFF).contains(&low) {
                                let combined =
                                    0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                out.push(char::from_u32(combined).unwrap_or('\u{FFFD}'));
                            } else {
                                // 非低代理: 高代理孤立占位, 回退让下轮正常处理该转义
                                self.pos = save;
                                out.push('\u{FFFD}');
                            }
                        } else {
                            out.push(char::from_u32(code).unwrap_or('\u{FFFD}'));
                        }
                    } else {
                        let Some(mapped) = escape_to_char(esc) else {
                            return self.fail(&format!("Invalid escaped char '{}'", esc));
                        };
                        out.push(mapped);
                    }
                    last = self.pos;
                }
                _ => {
                    self.pos += c.len_utf8();
                }
            }
        }
    }

    /// appendHex: 恰 4 个 hex 字符(fromHexChar 只收 0-9a-fA-F)。
    fn read_hex4(&mut self) -> Result<u32, String> {
        let Some(hex) = self.rest().get(..4) else {
            return self.fail("Unexpected EOF during unicode escape");
        };
        let mut code = 0u32;
        for h in hex.chars() {
            let Some(v) = h.to_digit(16) else {
                return self.fail(&format!("Invalid toHexChar char '{}' in unicode escape", h));
            };
            code = (code << 4) | v;
        }
        self.pos += 4;
        Ok(code)
    }

    /// JsonTreeReader.readValue(:88): isLenient 恒 true → consumeStringLenient;
    /// !isString 且字面量恰为 "null" → JsonNull。
    fn read_value(&mut self, is_string: bool) -> Result<KxValue, String> {
        let string = self.consume_string_lenient()?;
        if !is_string && string == "null" {
            return Ok(KxValue::Null);
        }
        Ok(KxValue::Primitive(string, is_string))
    }

    /// JsonTreeReader.read(:97)。
    fn read_element(&mut self, depth: usize) -> Result<KxValue, String> {
        if depth >= MAX_NESTING_DEPTH {
            return Err("Json input is too nested".to_string());
        }
        match self.peek_next_token() {
            TC_STRING => self.read_value(true),
            TC_OTHER => self.read_value(false),
            TC_BEGIN_OBJ => self.read_object(depth),
            TC_BEGIN_LIST => self.read_array(depth),
            _ => self.fail("Cannot read Json element because of unexpected token"),
        }
    }

    /// JsonTreeReader.readObjectImpl(:30): 拒前导逗号, 键 lenient, 尾逗号拒。
    fn read_object(&mut self, depth: usize) -> Result<KxValue, String> {
        let mut last_token = self.consume_next_token(); // TC_BEGIN_OBJ
        if self.peek_next_token() == TC_COMMA {
            return self.fail("Unexpected leading comma");
        }
        let mut entries: Vec<(String, KxValue)> = Vec::new();
        while self.can_consume_value() {
            let key = self.consume_string_lenient()?;
            self.expect(':')?;
            let element = self.read_element(depth + 1)?;
            // linkedMapOf put: 重复键后写覆盖先写, 保首插位置
            match entries.iter_mut().find(|(k, _)| *k == key) {
                Some(slot) => slot.1 = element,
                None => entries.push((key, element)),
            }
            last_token = self.consume_next_token();
            match last_token {
                TC_COMMA => {}
                TC_END_OBJ => break,
                _ => return self.fail("Expected end of the object or comma"),
            }
        }
        if last_token == TC_BEGIN_OBJ {
            self.expect('}')?;
        } else if last_token == TC_COMMA {
            return self.fail("Unexpected trailing comma");
        }
        Ok(KxValue::Object(entries))
    }

    /// JsonTreeReader.readArray(:63)。
    fn read_array(&mut self, depth: usize) -> Result<KxValue, String> {
        let mut last_token = self.consume_next_token(); // TC_BEGIN_LIST
        if self.peek_next_token() == TC_COMMA {
            return self.fail("Unexpected leading comma");
        }
        let mut items = Vec::new();
        while self.can_consume_value() {
            items.push(self.read_element(depth + 1)?);
            last_token = self.consume_next_token();
            if last_token != TC_COMMA {
                if last_token != TC_END_LIST {
                    return self.fail("Expected end of the array or comma");
                }
                break;
            }
        }
        if last_token == TC_BEGIN_LIST {
            self.expect(']')?;
        } else if last_token == TC_COMMA {
            return self.fail("Unexpected trailing comma in array");
        }
        Ok(KxValue::Array(items))
    }
}
