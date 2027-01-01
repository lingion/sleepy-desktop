//! 抓取后的宿主收口。对位 Android b356e2349 JwImportActivity.kt:1161-1187。
//! 解析可以使用补全/绑定后的输入，诊断与用户主动导出的快照始终保留抓取原文。

use super::capture_bridge::{
    bridge_capture, resolve_protocol_type, CaptureBridgeError, ParsedCapture,
};
use super::frames::{FrameCaptureResult, FrameCaptureStatus};
use super::host_wiring::LoginHostResult;
use crate::host::jw_wisedu::WiseduCapture;
use crate::render::strings::resolve_string_locale;
use sleepy_jw::catalog::School;
use sleepy_jw::diagnostics::{capture_parse_feedback, CaptureParseOutcome, DiagFullResult};
use sleepy_jw::draft::DiagCategory;
use sleepy_jw::registry::ParserOutput;

/// 原文只保存在内存诊断槽，供用户主动导出；此类型不实现 Debug，避免误入日志。
pub struct CaptureDelivery {
    pub result: LoginHostResult,
    pub record: Option<FrameCaptureResult>,
}

impl CaptureDelivery {
    pub fn parse_error(message: String) -> Self {
        Self {
            result: LoginHostResult::ParseError(CaptureBridgeError {
                message,
                attempts: Vec::new(),
            }),
            record: None,
        }
    }
}

/// Frame、Script 和用户补开学日期后的解析共用此入口。
/// `parse_source` 仅替换解析输入，不能覆盖传给 capture_parse_feedback 的原文。
pub fn parse_capture(
    raw: &WiseduCapture,
    parse_source: Option<&str>,
    current_url: &str,
    locale: &str,
) -> CaptureDelivery {
    let mut input = raw.clone();
    // 协议判定同样发生在补全前，避免补全内容改变自动判定。
    input.school.ty = resolve_protocol_type(raw, current_url);
    if let Some(source) = parse_source {
        input.data = source.to_owned();
    }
    match bridge_capture(&input, current_url) {
        Ok(parsed) => finish_parsed_capture(raw, current_url, locale, parsed),
        Err(error) => CaptureDelivery {
            result: LoginHostResult::ParseError(error),
            record: Some(capture_record(&raw.data, 0, FrameCaptureStatus::Ok)),
        },
    }
}

fn finish_parsed_capture(
    raw: &WiseduCapture,
    current_url: &str,
    locale: &str,
    parsed: ParsedCapture,
) -> CaptureDelivery {
    let count = parsed.courses.len();
    let feedback = capture_parse_feedback(
        &raw.data,
        current_url,
        Some(&raw.school),
        Some(&parsed.protocol_type),
        count,
        &parsed.attempts,
    );
    let status = if count == 0 {
        FrameCaptureStatus::EmptySemester
    } else {
        FrameCaptureStatus::Ok
    };
    let result = match feedback.outcome {
        CaptureParseOutcome::ContinueImport => LoginHostResult::Parsed(Box::new(parsed)),
        CaptureParseOutcome::ThuUnsupported => LoginHostResult::FetchError(
            resolve_string_locale("jw_thu_skipped_courses", locale).replacen(
                "%1$d",
                &feedback.thu_skipped_count.to_string(),
                1,
            ),
        ),
        CaptureParseOutcome::ClassifiedEmpty => LoginHostResult::FetchError(
            feedback
                .diagnostic
                .as_ref()
                .map(|diag| diagnostic_message(diag, &raw.school, locale))
                .unwrap_or_else(|| resolve_string_locale("jw_err_empty_semester", locale)),
        ),
        CaptureParseOutcome::EmptySemester => {
            LoginHostResult::FetchError(resolve_string_locale("jw_err_empty_semester", locale))
        }
    };
    CaptureDelivery {
        result,
        record: Some(capture_record(&raw.data, count, status)),
    }
}

pub(super) fn capture_record(
    html: &str,
    course_count: usize,
    status: FrameCaptureStatus,
) -> FrameCaptureResult {
    FrameCaptureResult {
        selected_frame_path: None,
        html: html.to_owned(),
        matched_anchors: Vec::new(),
        course_count,
        status,
        blocked_frames: Vec::new(),
        retry_count: 0,
        max_depth_reached: 0,
        skipped_frames: Vec::new(),
        diagnostic_hint: String::new(),
        all_frames: Vec::new(),
    }
}

/// 送往既有确认页/预览页警告条的数据，不能在重建导入会话时丢弃。
pub fn preview_attempts(parsed: &ParsedCapture) -> Vec<(String, ParserOutput)> {
    parsed
        .attempts
        .iter()
        .map(|attempt| {
            (
                attempt.ty.clone().unwrap_or_default(),
                ParserOutput {
                    courses: Vec::new(),
                    confidence: attempt.confidence,
                    matched_features: attempt.matched_features.clone(),
                    exception: attempt.exception.clone(),
                },
            )
        })
        .collect()
}

/// DiagMapper.mapImpl(:1623-1678) 的资源分支；不把 HTML、URL 或解析异常拼进文案。
fn diagnostic_message(diag: &DiagFullResult, school: &School, locale: &str) -> String {
    let key = match diag.category {
        DiagCategory::SessionExpired => "jw_diag_session_expired",
        DiagCategory::NoTableContainer => "jw_diag_no_container",
        DiagCategory::HeaderNoNode => "jw_diag_header_no_node",
        DiagCategory::ImageOrEmptyCells => "jw_diag_image_cells",
        DiagCategory::EmptySemester => "jw_diag_empty_semester",
        DiagCategory::WrongProtocol => "jw_diag_wrong_protocol",
        DiagCategory::UnknownEmpty => "jw_diag_unknown_empty",
    };
    let features = diag
        .matched_features
        .iter()
        .take(5)
        .cloned()
        .collect::<Vec<_>>()
        .join("/");
    let mut message = resolve_string_locale(key, locale)
        .replacen("%1$s", &school.name, 1)
        .replacen("%2$s", &features, 1);
    if diag.category == DiagCategory::UnknownEmpty {
        message.push_str(&format!("（{features}）"));
    }
    // Android DiagMapper:1635-1670，校园网提示优先于强智提示。
    const CAMPUS_HOSTS: [&str; 25] = [
        "jwgl.lyu.edu.cn",
        "jwxt.lyu.edu.cn",
        "jwxt.neu.edu.cn",
        "newxk.urp.seu.edu.cn",
        "xsjw2018.jw.scut.edu.cn",
        "jxglstu.hfut.edu.cn",
        "zdbk.zju.edu.cn",
        "jw.ustc.edu.cn",
        "jwms.bit.edu.cn",
        "jxzxehallapp.bit.edu.cn",
        "csujwc.its.csu.edu.cn",
        "jwxt.whut.edu.cn",
        "jwxt.scnu.edu.cn",
        "hdjw.hnu.edu.cn",
        "jw.ruc.edu.cn",
        "jw.dhu.edu.cn",
        "jw.ahu.edu.cn",
        "jwxt.cumtb.edu.cn",
        "jwxt.ybu.edu.cn",
        "jwgl.shzu.edu.cn",
        "eams.uestc.edu.cn",
        "eams.sufe.edu.cn",
        "jwglnew.hunnu.edu.cn",
        "aao-eas.nuaa.edu.cn",
        "jwgl.gzhmu.edu.cn",
    ];
    let hint = if CAMPUS_HOSTS.iter().any(|host| school.url.contains(host))
        || school.url == "https://scu.edu.cn/"
    {
        Some("jw_diag_campus_vpn_hint")
    } else if matches!(
        school.ty.as_deref(),
        Some("qz" | "qz_crazy" | "qz_br" | "qz_with_node" | "qz_old")
    ) {
        Some("jw_diag_qz_vpn_hint")
    } else {
        None
    };
    if let Some(key) = hint {
        message.push_str("\n\n");
        message.push_str(&resolve_string_locale(key, locale));
    }
    message
}
