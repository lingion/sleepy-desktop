//! 安卓 Kotlin 三引号原始字符串(`"""..."""`)字面值的还原工具, 供
//! `jw_fetch_script_*` 系列字节级夹具测试复用。规则对照 Kotlin 语言规范:
//! 原始字符串内字符按字面值使用, 不处理反斜杠转义; 唯一的特殊记号是
//! `$` 后跟标识符起始字符或 `{` 时引入模板表达式, 要表示字面 `$` 需写成
//! `${'$'}`。若字面量后紧跟 `.trimIndent()`, 按该函数语义剥离公共缩进
//! 并丢弃首尾空白行。

/// 在 Kotlin 源码全文 `source` 中定位 `const val {const_name} = """ ... """`
/// (可带 `private`/`internal` 等修饰符, 不关心), 还原出该原始字符串字面值
/// 的真实运行时内容(即 Kotlin 编译器会产出的 String)。
///
/// 找不到该常量, 或找不到配对的结束 `"""` 时 panic 并给出可读信息——
/// 这是测试夹具用途, 快速失败优于静默返回空串。
#[allow(dead_code)]
pub fn extract_kotlin_triple_quoted(source: &str, const_name: &str) -> String {
    let needle = format!("const val {const_name} = \"\"\"");
    let start_marker = source
        .find(&needle)
        .unwrap_or_else(|| panic!("未在 Kotlin 源码中找到 `const val {const_name} = \"\"\"`"));
    let body_start = start_marker + needle.len();
    let rest = &source[body_start..];
    let end_rel = rest
        .find("\"\"\"")
        .unwrap_or_else(|| panic!("`{const_name}` 的三引号字符串缺少配对的结束 `\"\"\"`"));
    let raw_body = &rest[..end_rel];
    let after = &rest[end_rel + 3..];

    let restored = if after.trim_start_matches(' ').starts_with(".trimIndent()") {
        kotlin_trim_indent(raw_body)
    } else if after.trim_start_matches(' ').starts_with(".trimMargin()") {
        kotlin_trim_margin(raw_body, "|")
    } else {
        raw_body.to_string()
    };

    // 唯一的转义记号: `${'$'}` 代表字面 `$`。
    restored.replace("${'$'}", "$")
}

/// Kotlin `String.trimIndent()`: 去掉所有行的公共前导空白缩进(取非空白行
/// 缩进宽度的最小值), 并丢弃整体收尾的纯空白首行/末行。
fn kotlin_trim_indent(s: &str) -> String {
    let lines: Vec<&str> = s.split('\n').collect();
    if lines.is_empty() {
        return String::new();
    }

    let first_blank = lines.first().map(|l| l.trim().is_empty()).unwrap_or(false);
    let last_blank = lines.len() > 1 && lines.last().map(|l| l.trim().is_empty()).unwrap_or(false);

    let body_start = if first_blank && lines.len() > 1 { 1 } else { 0 };
    let body_end = if last_blank {
        lines.len() - 1
    } else {
        lines.len()
    };
    let body = &lines[body_start..body_end];

    let min_indent = body
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.len() - l.trim_start_matches(' ').len())
        .min()
        .unwrap_or(0);

    body.iter()
        .map(|l| {
            if l.trim().is_empty() {
                String::new()
            } else if l.len() >= min_indent {
                l[min_indent..].to_string()
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Kotlin `String.trimMargin(marginPrefix)`: 每行去掉前导空白后若以
/// `marginPrefix` 开头则连同前缀一并去掉; 同样丢弃首尾纯空白行。
#[allow(dead_code)]
fn kotlin_trim_margin(s: &str, margin_prefix: &str) -> String {
    let lines: Vec<&str> = s.split('\n').collect();
    if lines.is_empty() {
        return String::new();
    }

    let first_blank = lines.first().map(|l| l.trim().is_empty()).unwrap_or(false);
    let last_blank = lines.len() > 1 && lines.last().map(|l| l.trim().is_empty()).unwrap_or(false);

    let body_start = if first_blank && lines.len() > 1 { 1 } else { 0 };
    let body_end = if last_blank {
        lines.len() - 1
    } else {
        lines.len()
    };
    let body = &lines[body_start..body_end];

    body.iter()
        .map(|l| {
            let trimmed = l.trim_start();
            if let Some(rest) = trimmed.strip_prefix(margin_prefix) {
                rest.to_string()
            } else {
                trimmed.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod self_test {
    use super::*;

    #[test]
    fn extracts_plain_raw_string_verbatim() {
        let src = "private const val X = \"\"\"\nhello\nworld\n\"\"\"\n";
        assert_eq!(extract_kotlin_triple_quoted(src, "X"), "\nhello\nworld\n");
    }

    #[test]
    fn restores_escaped_dollar() {
        let src = "const val X = \"\"\"a${'$'}b\"\"\"";
        assert_eq!(extract_kotlin_triple_quoted(src, "X"), "a$b");
    }

    #[test]
    fn applies_trim_indent() {
        let src = "const val X = \"\"\"\n    line1\n      line2\n    \"\"\".trimIndent()";
        assert_eq!(extract_kotlin_triple_quoted(src, "X"), "line1\n  line2");
    }
}
