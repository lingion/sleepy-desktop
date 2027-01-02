use sleepy_app::screens::import::diag_dump::har_query_pairs;

#[test]
fn har_splits_before_decoding_encoded_delimiters_and_chinese() {
    assert_eq!(
        har_query_pairs(
            "https://example.invalid/?%E5%AD%A6%E6%9C%9F=%E6%98%A5%26a%3Db&x=a=b#ignore"
        ),
        vec![("学期".into(), "春&a=b".into()), ("x".into(), "a=b".into())]
    );
}

#[test]
fn har_uri_decoding_preserves_plus_duplicates_empty_and_single_pass() {
    assert_eq!(
        har_query_pairs("https://example.invalid/?a=1+2&a=%2526&flag&="),
        vec![
            ("a".into(), "1+2".into()),
            ("a".into(), "%26".into()),
            ("flag".into(), "".into()),
            ("".into(), "".into())
        ]
    );
    assert!(har_query_pairs("https://example.invalid/#?a=1").is_empty());
    assert_eq!(
        har_query_pairs("https://example.invalid/?x=%ZZ")[0].1,
        "%ZZ"
    );
}
