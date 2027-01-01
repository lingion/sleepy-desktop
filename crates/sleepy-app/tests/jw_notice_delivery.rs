//! G05-061: production ordering must preserve notices emitted with a terminal result.
#[test]
fn terminal_notices_are_drained_before_host_is_taken() {
    let source = include_str!("../src/main.rs");
    let pump = source.find("            host.pump();").unwrap();
    let terminal = source[pump..].find("self.jw_login_host.take()").unwrap() + pump;
    let drain = source[pump..terminal].find("while let Some(notice) = host.take_notice()");
    assert!(
        drain.is_some(),
        "all notices, including the terminal one, must be drained"
    );
    assert!(source[pump..terminal].contains("self.import_notice_queue.push_back(notice)"));
}

#[test]
fn notices_wait_for_the_visible_message_and_use_fifo() {
    let source = include_str!("../src/main.rs");
    let paint = source.split("fn paint_import_message(").nth(1).unwrap();
    let paint = paint.split("/// C06b").next().unwrap();
    assert!(paint.contains("if self.import_toast.is_none()"));
    assert!(paint.contains("self.import_notice_queue.pop_front()"));
    assert!(!source.contains("let notice = host.take_notice();"));
}
