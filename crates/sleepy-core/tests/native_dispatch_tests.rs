//! 逐条移植安卓 `SleepyNativeDispatchTest`(b356e2349:SleepyNativeDispatchTest.kt:10-153)的 native 命中路径。
//! 本批(core-3)搬 A/B/H/L/M/N/O/P/Q/R 共 10 例; C/D/F/G(WakeUp/ICS/自由文本/CSV 成功路径)归 core-4。
//! core-3 分派入口只实现 native 命中: 非 native 输入返回 ParseError::NotNative(不劫持)。

use sleepy_core::format::native::{detect_version, AUTO_COLOR};
use sleepy_core::format::native_parser::{parse, ParseError};

fn parse_or_err(text: &str) -> Result<sleepy_core::format::native_parser::ParseResult, ParseError> {
    parse(text, 7, AUTO_COLOR)
}

// §6.3-A: WakeUp 分享文本无 magic → 不被原生分支劫持
#[test]
fn case_a_wakeup_share_text_not_hijacked() {
    let share = "【来自Sleepy】\n课程分享：\n\n{\"name\":\"x\",\"startDate\":\"2026-03-02\",\"courseDetailJson\":\"...\"}";
    let err = parse_or_err(share).unwrap_err();
    assert_eq!(ParseError::NotNative, err);
    let msg = err.to_string();
    assert!(!msg.contains("没进去"));
    assert!(!msg.contains("升级"));
}

// §6.3-B: 备注含未转义 "courseDetailJson" 的原生文档 — 原生先行命中
#[test]
fn case_b_native_doc_containing_course_detail_json_native_wins() {
    let doc = "#sleepy-v1\nC好课|1|1-2|1-16|张三|A101||\"courseDetailJson\"在备注||";
    let pr = parse_or_err(doc).expect("必须走原生分支(链顶)");
    assert_eq!(1, pr.courses.len());
    assert!(pr.courses[0].note.contains("courseDetailJson"));
}

// §6.3-H: marker 变体包裹的 magic → 剥除后命中
#[test]
fn case_h_marker_variants_still_detected() {
    let doc = "{{{SLEEPY-BEGIN}}}\n#sleepy-v1\nC高数|1|1-2|1-16\n{{{SLEEPY-END}}}";
    let pr = parse_or_err(doc).unwrap();
    assert_eq!(1, pr.courses.len());
}

// §6.3-L: v2 → 显式拒绝
#[test]
fn case_l_v2_rejected_with_upgrade_message() {
    let err = parse_or_err("#sleepy-v2\nC高数|1|1-2").unwrap_err();
    let msg = err.to_string();
    assert!(msg.contains("升级"), "msg={msg}");
    assert!(msg.contains("v2"), "msg={msg}");
}

// §6.3-M: magic 容错变体
#[test]
fn case_m_magic_variants_all_hit() {
    let variants = [
        "#SLEEPY-V1",
        "# sleepy-v1",
        "##sleepy-v1",
        "#sleepy v1",
        "＃sleepy-v1",
        "#sleepy－v1",
        "#sleepy-v1。",
    ];
    for v in variants {
        let doc = format!("{v}\nC高数|1|1-2|1-16");
        let pr = parse_or_err(&doc).unwrap_or_else(|e| panic!("variant {v} failed: {e}"));
        assert_eq!(1, pr.courses.len(), "variant {v}");
    }
}

// §6.3-N: 微信长转发头
#[test]
fn case_n_long_forward_header_hit() {
    let chatter = (1..=20)
        .map(|i| format!("转发第 {i} 行"))
        .collect::<Vec<_>>()
        .join("\n");
    let doc = format!("{chatter}\n#sleepy-v1\nC高数|1|1-2|1-16");
    let pr = parse_or_err(&doc).unwrap();
    assert_eq!(1, pr.courses.len());
}

// §6.3-O: GBK 乱码 → 不静默
#[test]
fn case_o_gbk_garbage_never_silent_success() {
    let gbk_bytes: &[u8] = b"#sleepy-v1\nC\xb8\xdf\xca\xfd|1|1-2|1-16";
    let garbled = String::from_utf8_lossy(gbk_bytes);
    if let Ok(pr) = parse_or_err(&garbled) {
        assert!(pr.courses.is_empty() || !pr.dropped_lines.is_empty());
    }
}

// §6.3-P: 两张表拼接
#[test]
fn case_p_two_tables_merged_with_warning() {
    let doc = "#sleepy-v1\nC甲|1|1-2|1-16\n#sleepy-v1\nT第二张表\nC乙|2|1-2|1-16";
    let pr = parse_or_err(doc).unwrap();
    assert_eq!(2, pr.courses.len());
    assert!(pr.warnings.iter().any(|w| w.contains("第 2 张")));
}

// §6.3-Q: chk 篡改 → 警告不硬拒
#[test]
fn case_q_chk_mismatch_warn_not_reject() {
    let doc = "#sleepy-v1\nC高数|1|1-2|1-16\nz|chk=crc32:deadbeef";
    let pr = parse_or_err(doc).unwrap();
    assert!(pr.warnings.iter().any(|w| w.contains("校验")));
}

// §6.3-R: 五路真实样本反向矩阵
#[test]
fn case_r_real_samples_reverse_matrix() {
    let samples = [
        r#"{"courses":[]}"#,
        "BEGIN:VCALENDAR\nEND:VCALENDAR",
        "<html><body><table></table></body></html>",
        "课程,教师,星期\n高数,张三,1",
        "高数 张三 周一 1-2",
    ];
    for s in samples {
        assert_eq!(
            -1,
            detect_version(s.trim()),
            "sample: {}",
            &s.chars().take(30).collect::<String>()
        );
    }
}
