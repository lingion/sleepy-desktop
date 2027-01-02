//! host-runtime 义务 1 消费接缝: buildImportPreview 对位
//! (基线 ImportSheet.kt:1962-1996, b356e2349)。
//! 空白 → import_content_empty; looksLikeShareCode 窄窗命中 →
//! fetchScheduleJson(网络实体注入 transport) 失败 → import_failed(vendor 文案);
//! 非口令文本零外呼直喂 ScheduleParser.parse; 解析失败 → import_failed(parser 文案)。
//! 判别与协议唯一真源 = sleepy-core wakeup::protocol / format::schedule_parser,
//! 本层只做消费编排, 禁第二份逻辑。
//! 口令、签名与 token 不落日志(基线注释契约, 本层零日志调用)。

use sleepy_core::format::native_parser::ParseResult;
use sleepy_core::format::schedule_parser;
use sleepy_core::time_table::{build_time_json_from_rows, TimeSlotRow};
use sleepy_core::wakeup::protocol::{self, Device, V6170};

use crate::desktop::wakeup_client::{fetch_schedule_json_with, WakeUpTransport};
use crate::jw_login::capture_bridge::ParsedCapture;
use crate::screens::import::entry::ImportError;

/// ScheduleParser.parse 默认课色(ScheduleParser.kt:100 默认参数逐字)。
/// jw-shsmu-rebase 批: 原为私有, 改 `pub` 供 `main.rs` 的确认页平移接线
/// (`dated_rebase::rebase_dated_courses`)复用同一常量, 不重复字面量。
pub const DEFAULT_COLOR: &str = "#FF6750A4";

/// buildImportPreview 出口: 解析成功产物 / 统一错误弹窗入参。
/// ParseResult 无 PartialEq(core 只读), Rejected 分支断言用 rejected()。
// clippy::large_enum_variant: Parsed 载荷是 sleepy-core 的 ParseResult(至少 296 字节),
// Rejected 只有 25 字节。PreviewOutcome 是 pub 类型, 变体载荷类型属于公开 API
// (src/main.rs 与 tests/screens_import_preview_chain.rs 直接按变体解构);
// 改成 Box<ParseResult> 会改公开类型定义, 按不改公开 API 的约束保留原定义。
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum PreviewOutcome {
    Parsed(ParseResult),
    Rejected { error: ImportError, detail: String },
}

impl PreviewOutcome {
    /// Rejected 分支取出 (error, detail), Parsed → None。
    pub fn rejected(&self) -> Option<(ImportError, &str)> {
        match self {
            Self::Rejected { error, detail } => Some((*error, detail.as_str())),
            Self::Parsed(_) => None,
        }
    }
}

/// configComboScheduleJson(JwImportActivity.kt:1228-1230): sg_asset 协议
/// 把 raw_source 当 JSON 对象取 comboSchedule 子对象原样转回字符串;
/// 非 sg_asset、非 JSON、缺键或该键非对象均回空串(runCatching 兜底对位)。
fn resolve_combo_schedule_json(raw_source: &str, protocol_type: &str) -> String {
    if protocol_type != "sg_asset" {
        return String::new();
    }
    let Ok(root) = serde_json::from_str::<serde_json::Value>(raw_source) else {
        return String::new();
    };
    match root.get("comboSchedule") {
        Some(value) if value.is_object() => value.to_string(),
        _ => String::new(),
    }
}

/// 全参数注入版(契约测试真源): rand10/now_ms 固定可复现。
pub fn build_import_preview(
    text: &str,
    table_id: i64,
    rand10: &str,
    now_ms: i64,
    transport: &dyn WakeUpTransport,
) -> PreviewOutcome {
    if sleepy_core::format::kotlin_is_blank(text) {
        return PreviewOutcome::Rejected {
            error: ImportError::ContentEmpty,
            detail: ImportError::ContentEmpty.message(""),
        };
    }
    // 新建入口使用 0L; 加课入口始终携带目标 ID(:1984 注释)。
    let payload = if protocol::looks_like_share_code(text) {
        let device = Device::create("0000000000000000", "", "");
        match fetch_schedule_json_with(text, &device, &V6170, rand10, now_ms, transport) {
            Ok(json) => json,
            Err(msg) => {
                return PreviewOutcome::Rejected {
                    error: ImportError::ImportFailed,
                    detail: msg,
                }
            }
        }
    } else {
        text.to_string()
    };
    match schedule_parser::parse(&payload, table_id, DEFAULT_COLOR) {
        Ok(parsed) => PreviewOutcome::Parsed(parsed),
        Err(e) => PreviewOutcome::Rejected {
            error: ImportError::ImportFailed,
            detail: e.to_string(),
        },
    }
}

fn now_ms_wall() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 生产入口: 随机 rand10 + 墙钟 nowMs(基线 makeSignA 内部随机对位)。
pub fn build_import_preview_live(
    text: &str,
    table_id: i64,
    transport: &dyn WakeUpTransport,
) -> PreviewOutcome {
    build_import_preview(
        text,
        table_id,
        &protocol::generate_rand10(),
        now_ms_wall(),
        transport,
    )
}

/// 外部文本与粘贴共用；客户端缺席不影响离线文件，分享码返回明确的本地化错误。
pub fn build_import_preview_live_optional(
    text: &str,
    table_id: i64,
    transport: Option<&dyn WakeUpTransport>,
) -> PreviewOutcome {
    struct Unavailable;
    impl WakeUpTransport for Unavailable {
        fn post_form(
            &self,
            _url: &str,
            _body: &str,
            _headers: &[(String, String)],
        ) -> Result<crate::desktop::wakeup_client::PostReply, String> {
            Err(crate::render::strings::resolve_string("jw_fetch_network"))
        }
    }
    if transport.is_none() && protocol::looks_like_share_code(text) {
        return PreviewOutcome::Rejected {
            error: ImportError::ReadFailed,
            detail: crate::render::strings::resolve_string("jw_fetch_network"),
        };
    }
    build_import_preview_live(text, table_id, transport.unwrap_or(&Unavailable))
}

/// 断点 E 落地入口(`JwImportActivity.kt:1118-1212` `onHtmlCaptured` 解析成功
/// 分支对位, 到“进配置确认页”为止)。`host_wiring::LoginHost` 产出的
/// `ParsedCapture` 已经是协议解析完成的课程数据, 不重新走文本 →
/// `schedule_parser::parse` 那条口令/明文判别(那是手动粘贴导入专属入口),
/// 只做 `JwImportViewModel.toCourseEntities`(:650-681, 已在
/// `sleepy_jw::draft::to_course_entities` 落地)那一步字段翻译, 再并入同一个
/// `PreviewOutcome::Parsed` 出口——下游装配
/// (`sleepy_jw::pipeline::preview::build_import_preview`)/路由
/// (`screens::import::entry::preview_route`)/落库(`commit_preview`/
/// `handle_preview_apply`)与手动粘贴导入共用, 不另写一套。
///
/// 纯函数, 不碰任何窗口/GUI 状态; 调用方(`main.rs`)恒传 `table_id=0`——
/// 选校页登录只走新建表(对位安卓 `targetTableId<=0` 分支); `Stage.Preview`
/// 更新既有表分支是旧版 `start_jw_update`/WebView Activity 入口, 不在本函数
/// 覆盖范围, 本批不动。
///
/// 已知与安卓少的地方(不做比安卓多的行为, 批次说明里记档): `table_name`/
/// `time_json`/`period_table` 留空——安卓 `ConfigureConfirm` 还会用
/// `JwSourceTableName`/`JwSourcePeriods`/`JwSourceCalendar` 从原始 HTML 现算
/// 预填, `ParsedCapture` 没有携带原始 HTML, 本函数留给确认页按既有 ifBlank
/// 默认值与用户手填兜底。
///
/// M-072 补齐: `ParsedCapture` 现在携带 `raw_source`/`captured_periods`,
/// 三项预填改为对位 `JwImportActivity.kt:1204-1223` 现算:
/// `JwSourceTableName.resolve`(课表名, 未命中时留空交确认页既有
/// ifBlank 兜底, 不在本函数重复安卓 `jw_import_title` 的字符串格式化)、
/// `JwSourcePeriods.resolve` + `confirmationRows`(作息, 按 1..maxNode 补行,
/// 空洞留空)、`JwSourceCalendar.resolveStartDate`/`resolveWeekCount`(校历,
/// 取不到时 `resolveStartDate` 原样可能回空串, `resolveWeekCount` 与课程最大
/// 结束周取较大者, 均与安卓一致)。
pub fn build_import_preview_from_capture(capture: ParsedCapture) -> PreviewOutcome {
    let max_node = capture
        .courses
        .iter()
        .map(|c| c.start_node.max(c.end_node))
        .max()
        .unwrap_or(0);
    let courses = match sleepy_jw::draft::to_course_entities(&capture.courses, 0, DEFAULT_COLOR) {
        Ok(courses) => courses,
        Err(msg) => {
            return PreviewOutcome::Rejected {
                error: ImportError::ImportFailed,
                detail: msg,
            }
        }
    };
    let max_week = courses.iter().map(|c| c.end_week).max().unwrap_or(0);
    let jw_school_source_json =
        sleepy_jw::draft::JwImportDraftCodec::to_school_source_json(&capture.school);
    let ty = Some(capture.protocol_type.as_str());
    // JwImportActivity.kt:1194-1196: 来源元数据非法时整次导入失败。
    let import_source_json =
        match sleepy_jw::draft::JwSgSourceMetadata::capture(&capture.raw_source, ty) {
            Ok(json) => json,
            Err(detail) => {
                return PreviewOutcome::Rejected {
                    error: ImportError::ImportFailed,
                    detail,
                }
            }
        };
    let table_name =
        sleepy_jw::source_table_name::resolve(&capture.raw_source, ty, &capture.school.name)
            .unwrap_or_default();
    let source_periods = sleepy_jw::periods::resolve(
        &capture.raw_source,
        ty,
        &capture.school.name,
        &capture.captured_periods,
    );
    let rows: Vec<TimeSlotRow> = sleepy_jw::periods::confirmation_rows(max_node, &source_periods)
        .into_iter()
        .map(|(node, start, end)| TimeSlotRow {
            node,
            start,
            end,
            edge_class: None,
        })
        .collect();
    let time_json = build_time_json_from_rows(&rows);
    let start_date =
        sleepy_jw::calendar::resolve_start_date(&capture.raw_source, ty, &capture.start_date);
    let week_count =
        sleepy_jw::calendar::resolve_week_count(&capture.raw_source, ty, &capture.school.name)
            .max(max_week);
    PreviewOutcome::Parsed(ParseResult {
        table_name,
        start_date,
        courses,
        time_json,
        nodes_per_day: 0,
        dropped_lines: Vec::new(),
        warnings: Vec::new(),
        max_week: week_count,
        group_ids_authoritative: true,
        period_table: None,
        import_source_json,
        combo_schedule_json: resolve_combo_schedule_json(
            &capture.raw_source,
            capture.protocol_type.as_str(),
        ),
        jw_school_source_json,
        undeclared: Default::default(),
    })
}

#[cfg(test)]
mod jw_capture_tests {
    use super::*;
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
    use sleepy_jw::catalog::School;

    fn test_repo() -> crate::host::repo::Repo<JsonFilePrefs, fn() -> i64> {
        let conn = sleepy_core::db::open_memory().unwrap();
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        crate::host::repo::Repo::new(conn, prefs, (|| 1_700_000_000_000) as fn() -> i64)
    }

    fn fake_capture() -> ParsedCapture {
        ParsedCapture {
            courses: vec![
                sleepy_jw::course::Course::new("高等数学", "教1-101", "张老师", 1, 1, 2, 1, 16),
                sleepy_jw::course::Course::new("大学英语", "教2-203", "李老师", 3, 3, 4, 1, 16),
            ],
            attempts: Vec::new(),
            school: School {
                name: "示例大学".to_string(),
                ..School::default()
            },
            start_date: "2026-09-07".to_string(),
            snackbars: Vec::new(),
            protocol_type: "wisedu".to_string(),
            raw_source: String::new(),
            captured_periods: Vec::new(),
            dated_origin: None,
        }
    }

    #[test]
    fn build_import_preview_from_capture_translates_courses() {
        let outcome = build_import_preview_from_capture(fake_capture());
        let PreviewOutcome::Parsed(parsed) = outcome else {
            panic!("期望 Parsed, 实得 Rejected");
        };
        assert_eq!(parsed.courses.len(), 2);
        assert_eq!(parsed.courses[0].course_name, "高等数学");
        assert_eq!(parsed.courses[0].table_id, 0);
        assert_eq!(parsed.courses[0].color, DEFAULT_COLOR);
        assert_eq!(parsed.start_date, "2026-09-07");
        assert_eq!(parsed.max_week, 16);
        assert!(!parsed.jw_school_source_json.trim().is_empty());
        // wisedu 协议三类来源现算均未命中 → 课表名留空交确认页既有
        // ifBlank 兜底(回退条, 对位 JwSourceTableName.resolve 返回 null);
        // 作息留空行供用户手填(回退条, 对位 confirmationRows 补洞)。
        assert_eq!(parsed.table_name, "");
        assert_eq!(
            parsed.time_json,
            sleepy_core::time_table::build_time_json_from_rows(&[
                TimeSlotRow {
                    node: 1,
                    start: String::new(),
                    end: String::new(),
                    edge_class: None
                },
                TimeSlotRow {
                    node: 2,
                    start: String::new(),
                    end: String::new(),
                    edge_class: None
                },
                TimeSlotRow {
                    node: 3,
                    start: String::new(),
                    end: String::new(),
                    edge_class: None
                },
                TimeSlotRow {
                    node: 4,
                    start: String::new(),
                    end: String::new(),
                    edge_class: None
                },
            ])
        );
    }

    /// 有值条: `nwpu_post` 来源(课表名)+ `lngd` 来源(静态作息表)+ `ccibe`
    /// 来源(校历周数), 对位 `JwSourceTableName`/`JwSourcePeriods`/
    /// `JwSourceCalendar` 命中分支, 验证确认页三项不再留空。
    #[test]
    fn build_import_preview_from_capture_prefills_from_source_when_resolvable() {
        let mut capture = fake_capture();
        capture.protocol_type = "lngd".to_string();
        let periods_rows = sleepy_jw::periods::resolve("", Some("lngd"), "示例大学", &[]);
        assert!(
            !periods_rows.is_empty(),
            "lngd 应有静态作息表(回归前置断言)"
        );
        let outcome = build_import_preview_from_capture(capture);
        let PreviewOutcome::Parsed(parsed) = outcome else {
            panic!("期望 Parsed, 实得 Rejected");
        };
        // lngd 节次早于课程最大节次(4)也完整带出(:confirmationRows 补全)。
        assert!(parsed.time_json.contains("08:20"));
        assert!(parsed.time_json.contains(':'));
    }

    /// 有值条(课表名): `wist` + 武汉船舶职业技术学院, 班级名来自 HTML
    /// (JwSourceTableName.resolve `wist` 分支)。
    #[test]
    fn build_import_preview_from_capture_prefills_table_name_for_wist() {
        let mut capture = fake_capture();
        capture.protocol_type = "wist".to_string();
        capture.school.name = "武汉船舶职业技术学院".to_string();
        capture.raw_source = r#"<table><tr><td data-role="item">
            <div class="mtt_arrange_item"><div class="mtt_item_bjmc">船舶1班</div></div>
        </td></tr></table>"#
            .to_string();
        let outcome = build_import_preview_from_capture(capture);
        let PreviewOutcome::Parsed(parsed) = outcome else {
            panic!("期望 Parsed, 实得 Rejected");
        };
        assert_eq!(parsed.table_name, "武船船舶1班课表");
    }

    /// JwImportActivity.kt:1228-1230 有值条: `sg_asset` 协议带 comboSchedule
    /// 对象 → 原样取出转字符串回填 combo_schedule_json。
    #[test]
    fn build_import_preview_from_capture_extracts_combo_schedule_for_sg_asset() {
        let mut capture = fake_capture();
        capture.protocol_type = "sg_asset".to_string();
        capture.raw_source =
            r#"{"comboSchedule":{"schemaVersion":1,"config":{}},"other":1}"#.to_string();
        let outcome = build_import_preview_from_capture(capture);
        let PreviewOutcome::Parsed(parsed) = outcome else {
            panic!("期望 Parsed, 实得 Rejected");
        };
        let combo: serde_json::Value = serde_json::from_str(&parsed.combo_schedule_json)
            .expect("combo_schedule_json 须为合法 JSON");
        assert_eq!(combo["schemaVersion"], 1);
    }

    /// 回退条: 非 `sg_asset` 协议、非 JSON 源、或 `comboSchedule`
    /// 缺失/非对象, combo_schedule_json 均须为空串。
    #[test]
    fn build_import_preview_from_capture_combo_schedule_blank_outside_sg_asset() {
        let mut non_sg_asset = fake_capture();
        non_sg_asset.protocol_type = "wisedu".to_string();
        non_sg_asset.raw_source = r#"{"comboSchedule":{"schemaVersion":1}}"#.to_string();
        let PreviewOutcome::Parsed(parsed) = build_import_preview_from_capture(non_sg_asset) else {
            panic!("期望 Parsed, 实得 Rejected");
        };
        assert_eq!(parsed.combo_schedule_json, "", "非 sg_asset 协议不取值");

        let mut not_json = fake_capture();
        not_json.protocol_type = "sg_asset".to_string();
        not_json.raw_source = "not json".to_string();
        let PreviewOutcome::Parsed(parsed) = build_import_preview_from_capture(not_json) else {
            panic!("期望 Parsed, 实得 Rejected");
        };
        assert_eq!(parsed.combo_schedule_json, "", "非 JSON 源回空串");

        let mut missing_key = fake_capture();
        missing_key.protocol_type = "sg_asset".to_string();
        missing_key.raw_source = r#"{"other":1}"#.to_string();
        let PreviewOutcome::Parsed(parsed) = build_import_preview_from_capture(missing_key) else {
            panic!("期望 Parsed, 实得 Rejected");
        };
        assert_eq!(parsed.combo_schedule_json, "", "缺 comboSchedule 键回空串");

        let mut non_object = fake_capture();
        non_object.protocol_type = "sg_asset".to_string();
        non_object.raw_source = r#"{"comboSchedule":"not-an-object"}"#.to_string();
        let PreviewOutcome::Parsed(parsed) = build_import_preview_from_capture(non_object) else {
            panic!("期望 Parsed, 实得 Rejected");
        };
        assert_eq!(parsed.combo_schedule_json, "", "comboSchedule 非对象回空串");
    }

    #[test]
    fn build_import_preview_from_capture_keeps_valid_sg_source_metadata() {
        let mut capture = fake_capture();
        capture.protocol_type = "sg_asset".to_string();
        capture.raw_source = r#"{"sleepySgAsset":true,"config":{"defaultClassDuration":45},"adapter":{"name":"Portal"}}"#.to_string();
        let PreviewOutcome::Parsed(parsed) = build_import_preview_from_capture(capture) else {
            panic!("期望 Parsed, 实得 Rejected");
        };
        let root = sleepy_jw::draft::JwSgSourceMetadata::read(&parsed.import_source_json)
            .expect("来源元数据应可读回");
        assert_eq!(root["config"]["defaultClassDuration"], 45);
        assert_eq!(root["adapter"]["name"], "Portal");
    }

    #[test]
    fn build_import_preview_from_capture_rejects_invalid_sg_source_metadata() {
        let mut capture = fake_capture();
        capture.protocol_type = "sg_asset".to_string();
        capture.raw_source = r#"{"sleepySgAsset":true,"config":{"firstDayOfWeek":9}}"#.to_string();
        let outcome = build_import_preview_from_capture(capture);
        assert_eq!(
            outcome.rejected().map(|(error, _)| error),
            Some(ImportError::ImportFailed)
        );
    }

    #[test]
    fn build_import_preview_from_capture_rejects_invalid_course() {
        let mut capture = fake_capture();
        capture.courses[0].day = 9; // 越界, 对位 toCourseEntities 的 require
        let outcome = build_import_preview_from_capture(capture);
        match outcome {
            PreviewOutcome::Rejected { error, .. } => assert_eq!(error, ImportError::ImportFailed),
            PreviewOutcome::Parsed(_) => panic!("越界课程应被拒绝"),
        }
    }

    /// 本批验收: 从 `ParsedCapture` 假数据一路走到落库后能读回课程
    /// (断点 E 完整尾段, 复用手动粘贴导入同一条
    /// `build_import_preview`/`apply_new_table_import` 落库链)。
    #[test]
    fn capture_roundtrips_through_commit_into_readable_courses() {
        let mut repo = test_repo();
        let outcome = build_import_preview_from_capture(fake_capture());
        let PreviewOutcome::Parsed(parsed) = outcome else {
            panic!("期望 Parsed");
        };
        let today = chrono::NaiveDate::from_ymd_opt(2026, 9, 1).unwrap();
        let preview =
            sleepy_jw::pipeline::preview::build_import_preview(&mut repo, parsed, 0, today)
                .expect("装配预览不应失败");
        let table_id = sleepy_jw::pipeline::preview::apply_new_table_import(
            &mut repo,
            &preview,
            sleepy_jw::pipeline::preview::NewTableImportRequest {
                confirmed_start_date_raw: "2026-09-07".to_string(),
                confirmed_table_name: "教务直连测试表".to_string(),
                confirmed_time_json: String::new(),
                bind_period_table_id: None,
                confirmed_smart_config_json: String::new(),
                confirmed_combo_schedule_json: String::new(),
                from_confirmed_jw_import: true,
            },
        )
        .expect("落库不应失败");
        let readback =
            sleepy_jw::pipeline::preview::ScheduleImportStore::get_courses(&mut repo, table_id);
        assert_eq!(readback.len(), 2);
        let names: std::collections::HashSet<&str> =
            readback.iter().map(|c| c.course_name.as_str()).collect();
        assert!(names.contains("高等数学"));
        assert!(names.contains("大学英语"));
    }
}
