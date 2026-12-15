//! Contract tests for JwScriptJson (Kotlin parity: JwScriptJson.kt:6-61).
//! Schema-based discovery: no JS execution, no dependence on variable names.
//! Cases ported from JwStaticScriptVariationsTest (UCAS/regex cases) at the
//! literal-discovery layer.

use sleepy_jw::script::json;

#[test]
fn finds_object_literal_by_schema_not_variable_name() {
    let rows = r#"[{"courseName":"专题","coursePlace":"A","courseWeek":5,"courseTime":8193}]"#;
    let source = format!(r#"{{"courseTimeList":{rows}}}"#);
    let lit =
        json::find(&source, |l| l.value.get("courseTimeList").is_some()).expect("literal found");
    assert_eq!(lit.json, source);
    assert!(lit.binding.is_none());
}

#[test]
fn renamed_bindings_and_nested_layouts_still_match_schema() {
    // JwStaticScriptVariationsTest UCAS case: unrelated objects skipped,
    // nested courseTimeList found, binding name irrelevant.
    let rows = r#"[{"courseName":"专题","coursePlace":"A","courseWeek":5,"courseTime":8193}]"#;
    for source in [
        format!(
            r#"<script>const menu={{unrelated:true}};const payload={{"courseTimeList":{rows}}};</script>"#
        ),
        format!(r#"<script>const payload={{nested:{{courseTimeList:{rows}}}}};</script>"#),
        format!(r#"<script>const 任意名={{"courseTimeList":{rows}}};</script>"#),
    ] {
        let lit = json::find(&source, |l| l.value.get("courseTimeList").is_some())
            .unwrap_or_else(|| panic!("schema not found in {source}"));
        assert!(lit.json.contains("courseTimeList"));
    }
}

#[test]
fn binding_is_extracted_from_the_assignment_prefix() {
    let source = r#"<script>const payload={"a":1};</script>"#;
    let lit = json::find(source, |l| l.value.get("a").is_some()).expect("found");
    assert_eq!(lit.binding.as_deref(), Some("payload"));
    // Member path binding with whitespace collapses.
    let source = r#"<script>state . payload = {"a":1};</script>"#;
    let lit = json::find(source, |l| l.value.get("a").is_some()).expect("found");
    assert_eq!(lit.binding.as_deref(), Some("state.payload"));
}

#[test]
fn regex_literals_cannot_create_structured_json() {
    // JwStaticScriptVariationsTest: regular expression literals cannot create
    // structured JSON schedules.
    let rows = r#"[{"kcmc":"假课","xqj":1,"jc":"1","zcd":"1周"}]"#;
    let source = format!("<script>const example=/{rows}/;</script>");
    assert!(json::find(&source, |l| l.value.is_array()).is_none());
}

#[test]
fn comments_and_strings_cannot_supply_json_literals() {
    let rows = r#"[{"kcmc":"假课"}]"#;
    for source in [
        format!("<script>/*{rows}*/</script>"),
        format!("<script>const s='{rows}';</script>"),
        format!("<script>// {rows}\n</script>"),
    ] {
        assert!(
            json::find(&source, |l| l.value.is_array()).is_none(),
            "{source}"
        );
    }
}

#[test]
fn depth_limit_rejects_deeply_nested_literals() {
    let deep = format!("{}1{}", "[".repeat(70), "]".repeat(70));
    assert!(json::find(&deep, |_| true).is_none());
    let ok = format!("{}1{}", "[".repeat(64), "]".repeat(64));
    assert!(json::find(&ok, |_| true).is_some());
}

#[test]
fn parsed_chars_budget_skips_repeated_nested_candidates() {
    // Budget = script length * 3. Many nested objects each re-parse their
    // contents; once the budget is exhausted later candidates are skipped.
    let inner = r#"{"k":1}"#;
    let mut nested = inner.to_string();
    for _ in 0..40 {
        nested = format!("{{\"w\":{nested}}}");
    }
    // The outermost literal parses first (sorted by start); with 41 levels the
    // total parsed chars exceed 3x length quickly, so the deepest accept-all
    // search still returns the first (outermost) literal.
    let lit = json::find(&nested, |_| true).expect("outermost literal");
    assert_eq!(lit.json, nested);
}

#[test]
fn accepts_predicate_controls_which_literal_is_returned() {
    let source = r#"{"a":1};{"b":2}"#;
    let lit = json::find(source, |l| l.value.get("b").is_some()).expect("second literal");
    assert_eq!(lit.json, r#"{"b":2}"#);
}

#[test]
fn unquoted_keys_and_single_quotes_follow_org_json_leniency() {
    let source = "{kcmc:'课程',xqj:1}";
    let lit = json::find(source, |l| l.value.get("kcmc").is_some()).expect("lenient parse");
    assert_eq!(lit.value["kcmc"], "课程");
    assert_eq!(lit.value["xqj"], 1);
}
