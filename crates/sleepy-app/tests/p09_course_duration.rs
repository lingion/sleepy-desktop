use sleepy_app::screens::edit::course_editor::{set_irregular_duration, sync_irregular_duration};
use sleepy_app::screens::edit::meeting_block::MeetingBlockDraft;

fn block(start: &str, end: &str) -> MeetingBlockDraft {
    let mut block = MeetingBlockDraft::new(1, vec![1], 1, 1, start, end);
    sync_irregular_duration(&mut block);
    block
}

#[test]
fn m199_duration_updates_end_and_time_edits_recompute_duration() {
    let mut b = block("08:00", "09:00");
    set_irregular_duration(&mut b, "90");
    assert_eq!((&*b.end_time, &*b.duration_text), ("09:30", "90"));
    b.start_time = "08:15".into();
    sync_irregular_duration(&mut b);
    assert_eq!(b.duration_text, "75");
    b.end_time = "09:45".into();
    sync_irregular_duration(&mut b);
    assert_eq!(b.duration_text, "90");
}

#[test]
fn m199_empty_and_nonpositive_input_use_one_minute() {
    for input in ["", "0", "-5"] {
        let mut b = block("08:00", "09:00");
        set_irregular_duration(&mut b, input);
        assert_eq!((&*b.end_time, &*b.duration_text), ("08:01", "1"));
    }
}

#[test]
fn m199_midnight_and_maximum_clear_end_and_duration_for_validation() {
    for (start, input) in [
        ("23:50", "10"),
        ("23:50", "20"),
        ("00:00", "1440"),
        ("00:00", "1441"),
    ] {
        let mut b = block(start, "23:59");
        set_irregular_duration(&mut b, input);
        assert!(b.end_time.is_empty(), "{start}, {input}");
        assert!(b.duration_text.is_empty());
    }
}

#[test]
fn m199_invalid_and_overflowing_integers_keep_last_valid_model() {
    for input in ["abc", "1.5", " 10", "2147483648", "-2147483649"] {
        let mut b = block("08:00", "09:00");
        let original = b.clone();
        set_irregular_duration(&mut b, input);
        assert_eq!(b, original, "{input}");
    }
}

#[test]
fn m199_invalid_start_retains_end_but_accepts_duration_like_android() {
    let mut b = block("bad", "09:00");
    set_irregular_duration(&mut b, "45");
    assert_eq!((&*b.end_time, &*b.duration_text), ("09:00", "45"));
}

#[test]
fn m199_kotlin_integer_digits_and_local_time_seconds_are_preserved() {
    let mut b = block("08:00:30", "09:00:30");
    set_irregular_duration(&mut b, "９０");
    assert_eq!((&*b.end_time, &*b.duration_text), ("09:30:30", "90"));
}

#[test]
fn m199_local_time_fraction_is_retained_and_diff_uses_only_hour_and_minute() {
    for (start, expected) in [
        ("08:00:00.1", "08:45:00.100"),
        ("08:00:30.123456", "08:45:30.123456"),
        ("08:00:30.123456789", "08:45:30.123456789"),
        ("08:00:30.", "08:45:30"),
    ] {
        let mut b = block(start, "09:00");
        assert_eq!(b.duration_text, "60");
        set_irregular_duration(&mut b, "45");
        assert_eq!(b.end_time, expected);
        assert_eq!(b.duration_text, "45");
    }
    let mut b = block("23:59:59.999999999", "23:59:59.999999999");
    set_irregular_duration(&mut b, "1");
    assert!(b.end_time.is_empty());
    assert!(b.duration_text.is_empty());
}

#[test]
fn m199_duration_rejects_non_iso_time_and_leap_seconds() {
    for start in [
        "8:00",
        "08:0",
        "08:00:60",
        "08:00:30.1234567890",
        "08:00:30,1",
    ] {
        let mut b = block(start, "09:00");
        assert!(b.duration_text.is_empty());
        set_irregular_duration(&mut b, "45");
        assert_eq!(b.end_time, "09:00");
        assert_eq!(b.duration_text, "45");
    }
}
