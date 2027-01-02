//! host-runtime 节假日网络拉取层, 对位 HolidayManager.fetchEntries(基线
//! b356e2349 util/HolidayManager.kt:265-297)。
//!
//! - URL 拼接: `BASE_URL + year + ".json"`(:35,266 `https://unpkg.com/
//!   holiday-calendar/data/CN/`)。
//! - 请求头: User-Agent 固定 `"Sleepy/holiday"`(:271), 无其他自定义头。
//! - 状态码判定: `responseCode !in 200..299` → 失败(:278-281)。
//! - 响应体解析: 调用核心层已就绪的 `parse_entries`; 解析结果为空且原始
//!   响应体不含 `"dates"` 子串 → 视为结构异常, 判失败(:283-287); 否则
//!   (含"成功但该年确无数据"的真空列表)算成功。
//! - 连接/读超时: Android 两段独立 `connectTimeout=5000`/`readTimeout=5000`
//!   (:38-39,269-270); `reqwest::blocking` 无原生 connect/read 两段超时
//!   旋钮, 按任务书与 plan_HOLIDAY_DATA.md 第四节取舍, 连接超时钳
//!   5s、整体(含读体)超时钳 10s(两段之和)逼近, 不做比安卓更宽松的超时。
//! - HTTP 传输层可注入(`HolidayHttp` trait), 便于零网络单测; 生产实现见
//!   本文件底部 `ReqwestHolidayHttp`, 真实外呼行为归 CI 运行面验证。
//! - 本模块不读写任何缓存(内存/磁盘), 纯"拉取一年 → 条目或失败"; 缓存
//!   读写归 `host::holiday_cache`, 两者组合(`getYearEntries` 全链路)不在
//!   本批范围。

use std::time::Duration;

use sleepy_core::holiday_manager::parse_entries;
use sleepy_core::prefs::holiday::HolidayEntry;

/// BASE_URL(:35)。
const BASE_URL: &str = "https://unpkg.com/holiday-calendar/data/CN/";
/// User-Agent(:271): 固定值, 非版本号插值, 逐字对位。
const USER_AGENT: &str = "Sleepy/holiday";
/// connectTimeout(:38)。
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Android connectTimeout+readTimeout 两段之和(:38-39), 取舍说明见文件头。
const OVERALL_TIMEOUT: Duration = Duration::from_secs(10);

/// fetchEntries 失败态(:273-276,278-281,284-287,291-293 四条失败分支的统一
/// 对外结果; Android 侧失败态只落 `yearFetchFailed[year]=true` 并返回空列表,
/// 本层不碰缓存, 失败/成功一律由调用方决定如何落槽)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FetchFailed;

/// HolidayHttp 传输层统一错误态(连接失败/超时/IO 异常, 对位 Android 两处
/// `catch (_: Exception)` 不细分异常类型的语义; 具名类型以满足
/// `clippy::result_unit_err`, 行为与原先 `Result<_, ()>` 完全一致)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HolidayHttpError;

/// 可注入的 HTTP 传输层: 一次 GET, 成功返回 `(状态码, 响应体)`;
/// 连接失败/超时等传输层异常统一返回 `Err(HolidayHttpError)`(对位 Android `try { ... }
/// catch (_: Exception)` 两处 catch 块, 异常具体类型在基线里本就不分流)。
pub trait HolidayHttp {
    fn get(&self, url: &str) -> Result<(u16, String), HolidayHttpError>;
}

/// fetchEntries(:265-297) 对位主体: 不含缓存读写, 纯"一次网络拉取"。
pub fn fetch_entries(year: i32, http: &dyn HolidayHttp) -> Result<Vec<HolidayEntry>, FetchFailed> {
    let url = format!("{BASE_URL}{year}.json");
    // openConnection/连接阶段异常(:267-276): 统一按传输层失败处理。
    let (status, body) = http.get(&url).map_err(|_| FetchFailed)?;
    // responseCode !in 200..299(:278-281)。
    if !(200..300).contains(&status) {
        return Err(FetchFailed);
    }
    let entries = parse_entries(&body);
    // 空结果且响应体不含 "dates" 子串 → 结构异常判失败(:284-287)。
    if entries.is_empty() && !body.contains("\"dates\"") {
        return Err(FetchFailed);
    }
    Ok(entries)
}

/// 生产 HTTP 实现: workspace 已有的 `reqwest::blocking`(rustls, 复用
/// `update_notice.rs` 的 ClientBuilder 风格 — 关闭客户端级总超时, 超时
/// 显式挂在 connect_timeout + 单次请求 timeout 两处)。
#[derive(Debug, Default, Clone, Copy)]
pub struct ReqwestHolidayHttp;

impl HolidayHttp for ReqwestHolidayHttp {
    fn get(&self, url: &str) -> Result<(u16, String), HolidayHttpError> {
        let client = reqwest::blocking::Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(None)
            .build()
            .map_err(|_| HolidayHttpError)?;
        let resp = client
            .get(url)
            .timeout(OVERALL_TIMEOUT)
            .header(reqwest::header::USER_AGENT, USER_AGENT)
            .send()
            .map_err(|_| HolidayHttpError)?;
        let status = resp.status().as_u16();
        let body = resp.text().map_err(|_| HolidayHttpError)?;
        Ok((status, body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 假 HTTP 层: 按 URL 返回预设结果, 单测绝不发真实网络请求。
    struct FakeHttp(Result<(u16, String), HolidayHttpError>);

    impl HolidayHttp for FakeHttp {
        fn get(&self, _url: &str) -> Result<(u16, String), HolidayHttpError> {
            self.0.clone()
        }
    }

    #[test]
    fn success_parses_entries_via_core_parse_entries() {
        let body = r#"{"year":2025,"region":"CN","dates":[{"date":"2025-01-01","name":"元旦","type":"public_holiday"}]}"#;
        let http = FakeHttp(Ok((200, body.to_string())));
        let entries = fetch_entries(2025, &http).expect("should succeed");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "元旦");
        assert_eq!(entries[0].kind, "public_holiday");
    }

    #[test]
    fn success_with_genuinely_empty_year_is_not_a_failure() {
        let body = r#"{"year":2099,"region":"CN","dates":[]}"#;
        let http = FakeHttp(Ok((200, body.to_string())));
        assert_eq!(fetch_entries(2099, &http), Ok(Vec::new()));
    }

    #[test]
    fn non_2xx_status_is_a_failure() {
        let http = FakeHttp(Ok((404, "not found".to_string())));
        assert_eq!(fetch_entries(2025, &http), Err(FetchFailed));

        let http = FakeHttp(Ok((500, String::new())));
        assert_eq!(fetch_entries(2025, &http), Err(FetchFailed));
    }

    #[test]
    fn transport_timeout_or_connection_failure_is_a_failure() {
        let http = FakeHttp(Err(HolidayHttpError));
        assert_eq!(fetch_entries(2025, &http), Err(FetchFailed));
    }

    #[test]
    fn malformed_body_without_dates_key_is_a_failure() {
        let http = FakeHttp(Ok((200, "<html>not json</html>".to_string())));
        assert_eq!(fetch_entries(2025, &http), Err(FetchFailed));
    }

    #[test]
    fn url_uses_base_and_year_json_suffix() {
        struct CapturingHttp(std::cell::RefCell<Option<String>>);
        impl HolidayHttp for CapturingHttp {
            fn get(&self, url: &str) -> Result<(u16, String), HolidayHttpError> {
                *self.0.borrow_mut() = Some(url.to_string());
                Ok((200, r#"{"dates":[]}"#.to_string()))
            }
        }
        let http = CapturingHttp(std::cell::RefCell::new(None));
        let _ = fetch_entries(2030, &http);
        assert_eq!(
            http.0.borrow().as_deref(),
            Some("https://unpkg.com/holiday-calendar/data/CN/2030.json")
        );
    }
}
