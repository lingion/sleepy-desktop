use sleepy_app::host::jw_fetch_runtime::JwCaptureError;
use sleepy_app::jw_login::frames::{capture_script, FrameCaptureResult, FrameCaptureStatus};
use sleepy_app::jw_login::thu_semester::{
    capture_with, ThuCaptureError, ThuCaptureGuard, ThuPageIdentity, CALENDAR_BODY_CAP,
};
use sleepy_app::render::strings::resolve_string_locale;

fn html(semester: &str) -> String {
    format!("<input name='p_xnxq' value='{semester}'>")
}

fn identity() -> ThuPageIdentity {
    ThuPageIdentity {
        window_generation: 3,
        capture_generation: 7,
        url: "https://example.invalid/timetable".into(),
    }
}

fn result(semester: &str) -> FrameCaptureResult {
    let mut result = JwCaptureError::unknown("").result;
    result.html = html(semester);
    result.status = FrameCaptureStatus::Ok;
    result.selected_frame_path = Some(vec!["schedule".into()]);
    result
}

fn guard() -> ThuCaptureGuard {
    ThuCaptureGuard::new(
        identity(),
        html("2026-2027-1"),
        Some(vec!["schedule".into()]),
    )
}

#[test]
fn thu_final_sample_accepts_only_same_window_url_semester_and_selected_frame() {
    let guard = guard();
    let current = identity();
    let good = result("2026-2027-1");
    assert!(guard.verify(&current, &current.url, &good));
    let mut empty = good.clone();
    empty.status = FrameCaptureStatus::EmptySemester;
    assert!(guard.verify(&current, &current.url, &empty));
    for changed in [
        ThuPageIdentity {
            window_generation: 4,
            ..identity()
        },
        ThuPageIdentity {
            capture_generation: 8,
            ..identity()
        },
        ThuPageIdentity {
            url: "https://example.invalid/other".into(),
            ..identity()
        },
    ] {
        assert!(!guard.verify(&changed, &changed.url, &good));
    }
    assert!(!guard.verify(&current, "https://example.invalid/other", &good));
    assert!(!guard.verify(&current, &current.url, &result("2026-2027-2")));
    let mut wrong_frame = good.clone();
    wrong_frame.selected_frame_path = Some(vec!["other".into()]);
    assert!(!guard.verify(&current, &current.url, &wrong_frame));
    for status in [
        FrameCaptureStatus::WrongPage,
        FrameCaptureStatus::SessionExpired,
        FrameCaptureStatus::Unknown,
    ] {
        let mut rejected = good.clone();
        rejected.status = status;
        assert!(!guard.verify(&current, &current.url, &rejected));
    }
}

#[test]
fn thu_calendar_loader_is_real_production_seam_and_never_falls_back_on_failure() {
    let payload = capture_with(&html("2026-2027-1"), |url| {
        assert_eq!(url, "https://schedule-data.netlify.app/2026-2027-1.json");
        Ok(r#"{"weekCount":18,"reschedule":[]}"#.into())
    })
    .unwrap();
    assert_eq!(
        sleepy_jw::calendar::thu::html_or_original(&payload),
        html("2026-2027-1")
    );
    for invalid in [
        html("../../other"),
        html(""),
        format!("{}{}", html("2026-2027-1"), html("2026-2027-2")),
    ] {
        assert_eq!(
            capture_with(&invalid, |_| panic!("invalid semester must not load")),
            Err(ThuCaptureError::MissingSemester)
        );
    }
    assert_eq!(
        capture_with(&html("2026-2027-1"), |_| Err(
            ThuCaptureError::CalendarFailed
        )),
        Err(ThuCaptureError::CalendarFailed)
    );
    assert_eq!(
        capture_with(&html("2026-2027-1"), |_| Ok("{}".into())),
        Err(ThuCaptureError::InvalidCalendar)
    );
    assert_eq!(CALENDAR_BODY_CAP, 2 * 1024 * 1024);
    assert_eq!(
        capture_with(&html("2026-2027-1"), |_| Ok(
            " ".repeat(CALENDAR_BODY_CAP + 1)
        )),
        Err(ThuCaptureError::ResponseTooLarge)
    );
}

#[test]
fn thu_live_select_snapshot_and_all_error_resources_are_wired() {
    let script = capture_script(Some("thu"));
    assert!(script.contains("saved[i].setAttribute('value', String(live[i].value || ''))"));
    assert!(script.contains("live[i].options[j].selected"));
    for error in [
        ThuCaptureError::MissingSemester,
        ThuCaptureError::CalendarFailed,
        ThuCaptureError::PageChanged,
        ThuCaptureError::Timeout,
    ] {
        let key = error.resource_key();
        for locale in ["zh", "zh-CN", "zh-TW", "en", "es", "ja"] {
            assert_ne!(resolve_string_locale(key, locale), key, "{locale}: {key}");
        }
    }
    let host = include_str!("../src/jw_login/host_wiring.rs");
    assert!(host.contains("self.webview.as_ref()?.url().ok()?"));
    assert!(host.contains("self.handle_thu_verification(raw, *capture, *window)"));
    let main = include_str!("../src/main.rs");
    assert!(main.contains("host.diagnostic_pending() || host.is_capturing()"));
}
