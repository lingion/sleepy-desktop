//! Contract tests for JwScriptSource (Kotlin parity: JwScriptSource.kt:15-167).
//! Cases ported from JwStaticScriptVariationsTest, JwStaticScriptIdentifierRenameTest,
//! JwScriptBindingResilienceTest and JwScriptReferenceResilienceTest at the
//! source layer (school-parser end-to-end cases belong to later batches).

use sleepy_jw::script::source::ScriptSource;

fn resolve_all(src: &ScriptSource, name: &str) -> Option<String> {
    let len = src.text.encode_utf16().count();
    src.resolve_string(name, len, len)
}

#[test]
fn html_script_bodies_are_joined_in_document_order() {
    let src = ScriptSource::new("<script>const a=1;</script><p>x</p><script>const b=2;</script>");
    assert!(src.text.contains("const a=1;"));
    assert!(src.text.contains("const b=2;"));
    assert!(!src.text.contains("<p>"));
}

#[test]
fn non_html_source_is_used_verbatim() {
    let src = ScriptSource::new("const a=1;");
    assert_eq!(src.text, "const a=1;");
}

#[test]
fn static_literal_concatenation_and_alias_snapshots() {
    // JwStaticScriptVariationsTest: concatenation and snapshots through aliases.
    for declarations in [
        "const stride=12;const title='实验'+',甲';",
        "const stride=12;const original='实验,甲';const title=original;",
        "const stride=12;let original='实验,甲';const title=original;original='另一个';",
    ] {
        let src = ScriptSource::new(declarations);
        assert_eq!(
            resolve_all(&src, "title").as_deref(),
            Some("实验,甲"),
            "{declarations}"
        );
    }
}

#[test]
fn member_whitespace_in_declaration_and_reference() {
    let src = ScriptSource::new("const stride=12;state . title='实验,甲';");
    assert_eq!(
        resolve_all(&src, "state . title").as_deref(),
        Some("实验,甲")
    );
    assert_eq!(resolve_all(&src, "state.title").as_deref(), Some("实验,甲"));
}

#[test]
fn unknown_reassignment_invalidates_earlier_string() {
    let src = ScriptSource::new("const stride=12;let title='过期课程';title=getFromServer();");
    assert_eq!(resolve_all(&src, "title"), None);
}

#[test]
fn parenthesized_concatenation_and_append_keep_assignment_time_snapshots() {
    for declarations in [
        "const stride=12;let title=('实验'+(',甲'));",
        "const stride=12;let part='实验';let title=part;part='其他';title+=',甲';",
        "const stride=12;let title='实验';title += (',甲');",
        "const stride=12;state . first='实验';const title=state . first+',甲';",
    ] {
        let src = ScriptSource::new(declarations);
        assert_eq!(
            resolve_all(&src, "title").as_deref(),
            Some("实验,甲"),
            "{declarations}"
        );
    }
}

#[test]
fn unknown_appends_and_aliases_never_resurrect_stale_strings() {
    for statements in [
        "title+=getFromServer();",
        "title=missing;",
        "title=missing+'甲';",
    ] {
        let src = ScriptSource::new(&format!(
            "const stride=12;let title='过期课程';{statements}"
        ));
        assert_eq!(resolve_all(&src, "title"), None, "{statements}");
    }
}

#[test]
fn strings_keep_a_bounded_static_domain() {
    // JwStaticScriptVariationsTest: no numeric coercion, no calls, depth cap 64.
    let src = ScriptSource::new("");
    for expression in ["'x'+1", "makeTitle()", "missing"] {
        assert_eq!(src.string(expression), None, "{expression}");
    }
    let deep = format!("{}'x'{}", "(".repeat(70), ")".repeat(70));
    assert_eq!(src.string(&deep), None);
    // 64 levels of parentheses is still within the cap.
    let ok = format!("{}'x'{}", "(".repeat(64), ")".repeat(64));
    assert_eq!(src.string(&ok).as_deref(), Some("x"));
}

#[test]
fn ascii_suffix_cannot_borrow_a_longer_chinese_binding() {
    // JwStaticScriptIdentifierRenameTest last case, verbatim.
    let src = ScriptSource::new("const 旧title='其他学期';");
    let len = src.text.encode_utf16().count();
    assert_eq!(src.resolve_string("title", len, len), None);
    assert_eq!(
        src.resolve_string("旧title", len, len).as_deref(),
        Some("其他学期")
    );
}

#[test]
fn comma_declarations_and_line_breaks_preserve_initializer_expressions() {
    // JwScriptReferenceResilienceTest: comma declarations, line breaks.
    let src = ScriptSource::new("const slots=13, courseTitle=\"实验,甲\", menu=[1,2];");
    let assignments = src.assignments();
    let targets: Vec<&str> = assignments.iter().map(|a| a.target.as_str()).collect();
    assert_eq!(targets, ["slots", "courseTitle", "menu"]);
    assert_eq!(resolve_all(&src, "courseTitle").as_deref(), Some("实验,甲"));

    let src = ScriptSource::new("const slots =\n 13; const courseTitle =\n \"实验,甲\";");
    assert_eq!(resolve_all(&src, "courseTitle").as_deref(), Some("实验,甲"));
    let assignments = src.assignments();
    assert_eq!(assignments[0].expression, "13");
}

#[test]
fn comments_and_strings_cannot_create_activities() {
    // JwScriptBindingResilienceTest: comments/strings/page examples stay inert.
    // The contract is that no TaskActivity is visible, not that zero bindings
    // exist — a quoted example still binds its own `example` variable.
    let body = "var unitCount = 13; activity = new TaskActivity();";
    for source in [
        format!("<pre>{body}</pre>"),
        format!("<script>/*{body}*/</script>"),
        format!("<script>const example='{body}';</script>"),
    ] {
        let src = ScriptSource::new(&source);
        assert!(src.matches(r"new\s+TaskActivity").is_empty(), "{source}");
    }
    // The comment and <pre> forms expose no bindings at all.
    assert!(ScriptSource::new(&format!("<pre>{body}</pre>"))
        .assignments()
        .is_empty());
    assert!(ScriptSource::new(&format!("<script>/*{body}*/</script>"))
        .assignments()
        .is_empty());
    // The quoted example exposes exactly its own binding, whose value is data.
    let src = ScriptSource::new(&format!("<script>const example='{body}';</script>"));
    let assignments = src.assignments();
    assert_eq!(assignments.len(), 1);
    assert_eq!(assignments[0].target, "example");
}

#[test]
fn arguments_split_top_level_commas_and_balance_nesting() {
    let src = ScriptSource::new("f(1, [2,3], {a:4,b:5}, g(6,7))");
    let open = src.text.find('(').unwrap();
    let (args, close) = src.arguments(open).expect("balanced arguments");
    assert_eq!(args, ["1", "[2,3]", "{a:4,b:5}", "g(6,7)"]);
    assert_eq!(close, src.text.encode_utf16().count() - 1);
    // Empty argument list.
    let src = ScriptSource::new("f()");
    let (args, _) = src.arguments(1).expect("empty args");
    assert!(args.is_empty());
    // Mismatched brackets reject.
    let src = ScriptSource::new("f(1, [2)");
    assert!(src.arguments(1).is_none());
    // Depth cap 64.
    let deep = format!("f({}1{})", "[".repeat(70), "]".repeat(70));
    let src = ScriptSource::new(&deep);
    assert!(src.arguments(1).is_none());
}

#[test]
fn marshal_arguments_bind_the_receiver_that_receives_activities() {
    // JwStaticScriptIdentifierRenameTest: stops at marshal before unrelated
    // numeric assignments; receiver filtering from JwScriptReferenceResilienceTest.
    let src = ScriptSource::new(
        "table0.activities[index][0]=activity;table0.marshalTable(2,1,20);menu.marshalTable(3,1,20);",
    );
    assert_eq!(src.marshal_arguments(), Some(vec![2, 1, 20]));
    // No receivers at all: any marshal call counts.
    let src = ScriptSource::new("table0.marshalTable(2,1,20);");
    assert_eq!(src.marshal_arguments(), Some(vec![2, 1, 20]));
    // Two distinct argument triples on the same receiver: ambiguous -> None.
    let src = ScriptSource::new("t.marshalTable(2,1,20);t.marshalTable(3,1,20);");
    assert_eq!(src.marshal_arguments(), None);
    // Non-integer arguments reject.
    let src = ScriptSource::new("t.marshalTable(2,x,20);");
    assert_eq!(src.marshal_arguments(), None);
    // Wrong arity rejects.
    let src = ScriptSource::new("t.marshalTable(2,1);");
    assert_eq!(src.marshal_arguments(), None);
}

#[test]
fn resolve_string_before_and_until_limit_assignment_visibility() {
    let text = "let title='甲';title='乙';";
    let src = ScriptSource::new(text);
    let second = src.assignments()[1].start;
    assert_eq!(
        src.resolve_string("title", second, second).as_deref(),
        Some("甲")
    );
    let len = text.encode_utf16().count();
    assert_eq!(src.resolve_string("title", len, len).as_deref(), Some("乙"));
    // Deferred binding: no assignment before `before`, look ahead to `until`.
    let text = "let title;title='丙';";
    let src = ScriptSource::new(text);
    let len = text.encode_utf16().count();
    assert_eq!(src.resolve_string("title", 0, len).as_deref(), Some("丙"));
}

#[test]
fn this_prefix_is_stripped_from_binding_keys() {
    let src = ScriptSource::new("this.courseNameLessonNo='实验';");
    assert_eq!(
        resolve_all(&src, "courseNameLessonNo").as_deref(),
        Some("实验")
    );
    assert_eq!(
        resolve_all(&src, "this.courseNameLessonNo").as_deref(),
        Some("实验")
    );
}

#[test]
fn expansion_bound_rejects_runaway_concatenation() {
    // 1_048_576 UTF-16 unit cap on static string expansion.
    let big = "x".repeat(600_000);
    let src = ScriptSource::new(&format!("let a='{big}';let b=a+a;"));
    assert_eq!(resolve_all(&src, "b"), None);
}

#[test]
fn regex_literals_cannot_create_task_activities_or_assignments() {
    // JwStaticScriptVariationsTest: regex bodies stay data.
    let fake = r#"new TaskActivity("T","王","C","假课","R","A","01")"#;
    let src = ScriptSource::new(&format!(
        "<script>const stride=12;const pattern=/{fake}/;slot=0*stride+0;table.marshalTable();</script>"
    ));
    assert!(src.matches(r"new\s+TaskActivity").is_empty());
}

#[test]
fn matches_filter_out_masked_regions() {
    let src = ScriptSource::new("const s='new TaskActivity';new TaskActivity();");
    let hits = src.matches(r"new\s+TaskActivity");
    assert_eq!(hits.len(), 1);
}
