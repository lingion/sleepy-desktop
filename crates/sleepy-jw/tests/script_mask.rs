//! Contract tests for the equal-length lexical mask.
//! Kotlin parity: JwScriptMask.kt (b356e2349); cases ported from
//! JwStaticScriptVariationsTest / JwScriptBindingResilienceTest where they
//! exercise the mask/source layer rather than a school parser.

use sleepy_jw::script::mask;

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

#[test]
fn mask_preserves_utf16_length_for_both_outputs() {
    for raw in [
        "",
        "const a = 1;",
        "// comment\nconst a = 1;",
        "/* block */ const a = 'str';",
        "const re = /ab+c/gi; const s = \"x\";",
        "中文标识符 = '值'; // 注释\n",
        "const t = `模板 ${x} 字符串`;",
        "const emoji = '🎓';",
    ] {
        let (plain, code) = mask::read(raw);
        assert_eq!(utf16_len(raw), utf16_len(&plain), "plain length: {raw:?}");
        assert_eq!(utf16_len(raw), utf16_len(&code), "code length: {raw:?}");
    }
}

#[test]
fn line_comments_are_hidden_in_both_outputs_but_newlines_survive() {
    let raw = "const a = 1; // fake = 2;\nconst b = 3;";
    let (plain, code) = mask::read(raw);
    assert!(!plain.contains("fake"));
    assert!(!code.contains("fake"));
    assert!(plain.contains("const a = 1;"));
    assert!(plain.contains("const b = 3;"));
    assert_eq!(plain.matches('\n').count(), 1);
    assert_eq!(code.matches('\n').count(), 1);
}

#[test]
fn block_comments_are_hidden_and_unterminated_comment_masks_to_end() {
    let (plain, code) = mask::read("a /* hidden */ b");
    assert_eq!(plain, "a              b");
    assert_eq!(code, "a              b");
    let (plain, code) = mask::read("a /* never closed");
    assert_eq!(plain, "a                ");
    assert_eq!(code, "a                ");
}

#[test]
fn strings_keep_contents_in_plain_but_are_hidden_in_code() {
    let raw = "const s = '秘密'; const t = \"公开\";";
    let (plain, code) = mask::read(raw);
    assert!(plain.contains("秘密"));
    assert!(plain.contains("公开"));
    assert!(!code.contains("秘密"));
    assert!(!code.contains("公开"));
    // Quotes themselves are hidden in code too.
    assert!(!code.contains('\''));
    assert!(!code.contains('"'));
}

#[test]
fn template_literals_are_masked_like_strings() {
    let raw = "const t = `模板${x}尾`;";
    let (plain, code) = mask::read(raw);
    assert!(plain.contains("模板"));
    assert!(!code.contains("模板"));
    assert!(!code.contains('`'));
}

#[test]
fn escaped_quotes_do_not_end_the_string_early() {
    let raw = r#"const s = 'a\'b'; const after = 1;"#;
    let (plain, code) = mask::read(raw);
    assert!(plain.contains("after"));
    assert!(code.contains("after"));
    assert!(!code.contains("a\\'b"));
}

// JwStaticScriptVariationsTest: regular expressions after control flow and
// return are masked as data.
#[test]
fn regex_after_control_flow_and_return_is_masked_as_data() {
    let fake = r#"new TaskActivity("T","王","C","假课","R","A","01")"#;
    for prefix in [
        "const sample=",
        "if (ok) ",
        "while (ok) ",
        "function f(){return ",
        "const sample = ok ? ",
    ] {
        let raw = format!("{prefix}/{fake}/g;");
        let (_, code) = mask::read(&raw);
        assert!(
            !code.contains("TaskActivity"),
            "prefix {prefix:?} leaked regex body"
        );
    }
}

// JwStaticScriptVariationsTest: regex character classes and escaped slash
// cannot reveal fake objects.
#[test]
fn regex_character_classes_and_escaped_slash_stay_masked() {
    for literal in ["/[{]new TaskActivity(1)[}]/gi", r"/\/new TaskActivity(1)/"] {
        let raw = format!("const sample={literal};");
        let (_, code) = mask::read(&raw);
        assert!(!code.contains("TaskActivity"), "literal {literal:?} leaked");
    }
}

// JwStaticScriptVariationsTest: division and division assignment retain source
// coordinates (code == raw).
#[test]
fn division_and_division_assignment_retain_source_coordinates() {
    for code_src in [
        "const ratio=4/2;",
        "ratio/=2;",
        "const ratio=(4+2)/2;",
        "const ratio={value:4}/2;",
        "const ratio=state.return/2;",
    ] {
        let (_, code) = mask::read(code_src);
        assert_eq!(code, code_src, "division form changed: {code_src:?}");
    }
}

#[test]
fn member_access_after_dot_does_not_start_a_regex() {
    // `state.return/2` — `return` after '.' is a member, not a keyword operand.
    let raw = "const ratio=state.return/2;";
    let (_, code) = mask::read(raw);
    assert_eq!(code, raw);
}

#[test]
fn object_literal_after_assignment_is_not_a_block_operand_context() {
    // `{value:4}/2` — the object literal closes with operand=false so '/' is division.
    let raw = "const ratio={value:4}/2;";
    let (_, code) = mask::read(raw);
    assert_eq!(code, raw);
}

#[test]
fn keyword_operands_allow_regex_but_member_keywords_do_not() {
    // `typeof /re/` — typeof is an operand keyword.
    let (_, code) = mask::read("typeof /abc/;");
    assert!(!code.contains("abc"));
    // `x.typeof / 2` — member access, division.
    let raw = "x.typeof / 2;";
    let (_, code) = mask::read(raw);
    assert_eq!(code, raw);
}

#[test]
fn increment_and_decrement_keep_operand_false() {
    let raw = "i++ / 2;";
    let (_, code) = mask::read(raw);
    assert_eq!(code, raw);
}

#[test]
fn arrow_function_body_is_a_block_not_an_object() {
    // `=> {` opens a block; after it closes, '/' is division context.
    let raw = "const f = () => { return 1; }; const r = 4/2;";
    let (_, code) = mask::read(raw);
    assert!(code.contains("4/2"));
}

#[test]
fn numeric_tokens_consume_letter_or_digit_dot_underscore_tail() {
    let raw = "const n = 12.5e3; const m = 0xFF;";
    let (_, code) = mask::read(raw);
    assert_eq!(code, raw);
}

#[test]
fn unicode_identifiers_are_recognized_as_tokens() {
    let raw = "const 旧title='其他学期';";
    let (plain, code) = mask::read(raw);
    assert!(plain.contains("旧title"));
    assert!(code.contains("旧title"));
    assert!(plain.contains("其他学期"));
    assert!(!code.contains("其他学期"));
}

#[test]
fn nbsp_is_kotlin_whitespace_and_skipped() {
    // Char.isWhitespace() includes NBSP via isSpaceChar; the lexer skips it.
    let raw = "const\u{00A0}a=1;";
    let (_, code) = mask::read(raw);
    assert_eq!(code, raw);
}
