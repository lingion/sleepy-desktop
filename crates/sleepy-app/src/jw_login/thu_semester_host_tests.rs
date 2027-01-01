use super::*;

type TestHost = LoginHost<fn() -> i64>;

fn staged_host() -> (TestHost, Sender<Result<String, ThuCaptureError>>) {
    let school = School {
        name: "Fixture".into(),
        url: "https://example.invalid/timetable".into(),
        ty: Some("thu".into()),
        ..School::default()
    };
    let mut host = LoginHost::new_without_window(school.clone(), (|| 0) as fn() -> i64);
    host.frame_generation = 7;
    let capture = WiseduCapture {
        data: "<input name='p_xnxq' value='2026-2027-1'>".into(),
        school,
        periods: Vec::new(),
        start_date: String::new(),
        snackbars: Vec::new(),
    };
    let identity = ThuPageIdentity {
        window_generation: 0,
        capture_generation: 7,
        url: "https://example.invalid/timetable".into(),
    };
    let (tx, rx) = channel();
    host.thu_capture = Some(ThuCaptureJob {
        guard: ThuCaptureGuard::new(identity, capture.data.clone(), None),
        capture,
        calendar: Some(rx),
        payload: None,
        capture_generation: 7,
        window_generation: 0,
        deadline_ms: 100,
    });
    (host, tx)
}

#[test]
fn thu_old_verification_cannot_consume_current_job() {
    let (mut host, _tx) = staged_host();
    host.handle_thu_verification("{}", 6, 0);
    host.handle_thu_verification("{}", 7, 1);
    assert!(host.thu_capture.is_some());
    assert!(matches!(host.result(), LoginHostResult::Pending));
}

#[test]
fn thu_close_and_cancel_drop_calendar_receiver_and_ignore_late_samples() {
    for closing in [false, true] {
        let (mut host, tx) = staged_host();
        assert!(host.is_capturing());
        if closing {
            host.close();
        } else {
            host.cancel_capture();
        }
        assert!(!host.is_capturing());
        assert!(tx.send(Ok("private-body".into())).is_err());
        host.handle_thu_verification("private-body", 7, 0);
        assert!(matches!(
            host.result(),
            LoginHostResult::Pending | LoginHostResult::Closed
        ));
    }
}

#[test]
fn thu_navigation_rejects_delivery_and_keeps_retry_available() {
    let (mut host, tx) = staged_host();
    host.handle_page_started();
    assert!(host.thu_capture.is_none());
    assert!(tx.send(Ok("private-body".into())).is_err());
    assert_eq!(
        host.take_retryable_error(),
        Some(resolve_string_locale("jw_thu_capture_changed", "zh-CN"))
    );
    assert!(matches!(host.result(), LoginHostResult::Pending));
}
