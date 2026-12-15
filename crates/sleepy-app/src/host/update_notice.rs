//! D6 更新红点宿主会话态(修复批 B2 单元 10): 基线 util/UpdateNotifier.kt 的
//! 宿主对位 — 进程内只查一次、关闭检查不发请求、dismiss 按版本记忆、
//! clearCache 立即消失。拉取器由调用方注入(生产 = 真实外呼归 CI 运行面,
//! 测试 = fixture), 本模块零网络。

use crate::screens::mine::update::{notice_visible, UpdateInfo};

/// UpdateNotifier 对象的宿主等价(进程级单例语义由宿主持有唯一实例保证)。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UpdateNoticeHost {
    update_available: Option<UpdateInfo>,
    /// AppPrefs.getUpdateNoticeDismissedVersion 播种值(启动读一次, dismiss 写回)。
    dismissed_version: String,
    /// _updateAvailable.value != null 即视为"已查到", 后到请求直接忽略。
    checked_with_result: bool,
}

impl UpdateNoticeHost {
    /// loadDismissedVersion: 启动由 prefs 值播种。
    pub fn new(dismissed_version: &str) -> Self {
        Self {
            update_available: None,
            dismissed_version: dismissed_version.to_string(),
            checked_with_result: false,
        }
    }

    /// maybeCheckOnStart: 关闭检查 → 不发请求; 已有结果(inFlight 结束/已查到)→ 忽略;
    /// 否则调一次 fetcher。失败静默: None → cache 保持空, 后到请求仍可再查。
    pub fn maybe_check_on_start<F>(&mut self, update_check_enabled: bool, fetch: F)
    where
        F: FnOnce() -> Option<UpdateInfo>,
    {
        if !update_check_enabled || self.checked_with_result {
            return;
        }
        if let Some(info) = fetch() {
            // 基线: 仅 isUpdateAvailable 才写入 _updateAvailable。
            if info.is_update_available {
                self.apply_result(info);
            }
        }
    }

    /// 外部拉取结果落槽(线程/CI 回调入口), 同 maybeCheckOnStart 写入口径。
    pub fn apply_result(&mut self, info: UpdateInfo) {
        self.update_available = Some(info);
        self.checked_with_result = true;
    }

    /// noticeVisible: UpdateNoticeCore.isVisible(update, dismissed)。
    pub fn visible(&self) -> bool {
        notice_visible(self.update_available.as_ref(), &self.dismissed_version)
    }

    pub fn update_available(&self) -> Option<&UpdateInfo> {
        self.update_available.as_ref()
    }

    /// dismiss(version): 空白版本 no-op; 否则记忆并返回待持久化版本。
    pub fn dismiss(&mut self) -> Option<String> {
        let version = self.update_available.as_ref().map(|u| u.version.clone())?;
        if version.trim().is_empty() {
            return None;
        }
        self.dismissed_version = version.clone();
        Some(version)
    }

    /// clearCache: 关于页关闭检查后立即消失高亮。
    pub fn clear_cache(&mut self) {
        self.update_available = None;
        self.checked_with_result = false;
    }

    pub fn dismissed_version(&self) -> &str {
        &self.dismissed_version
    }
}

// ---- 生产拉取链(UpdateManager.fetchUpdateInfo 对位; 只在生产 main() 线程外调用) ----

const GITHUB_API: &str = "https://api.github.com/repos/lingion/sleepy/releases/latest";
const MIRROR_RELEASE: &str = "https://gh.qdp.qzz.io/lingion/sleepy/releases/latest";
const MIRROR_PREFIX: &str = "https://gh.qdp.qzz.io/lingion/sleepy/releases/download/";

/// 桌面无 Build.SUPPORTED_ABIS 概念: 对齐基线 currentAbiAsset 的 else 兜底分支
/// (UpdateManager.kt:25-30, else -> "arm64-v8a" 在 :29); 控制器裁决 1: 1:1 真相源优先。
/// 桌面 update 资产面本就不存在, download_url 仅随 UpdateInfo 承载, 红点链不消费。
pub fn desktop_abi_asset() -> &'static str {
    "arm64-v8a"
}

/// 请求构造参数(基线 UpdateManager.request()/headOk() 的逐值对位)。
/// read_timeout 在 reqwest blocking 无 per-read 旋钮, 折算为请求级超时
/// (连接+读体共用), 连接段另由 connect_timeout 单独钳; 真实外呼行为归 CI(D6 议程)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseRequestSpec {
    pub connect_timeout: std::time::Duration,
    pub read_timeout: std::time::Duration,
    pub user_agent: String,
    pub accept: &'static str,
}

/// 基线 request()(UpdateManager.kt:152-164): connectTimeout 15_000 /
/// readTimeout 60_000 / User-Agent "Sleepy/<version>" /
/// Accept "application/json,text/html,*/*"; instanceFollowRedirects=true
/// (reqwest 默认跟随重定向, 对位)。
pub fn release_request_spec(current_version: &str) -> ReleaseRequestSpec {
    ReleaseRequestSpec {
        connect_timeout: std::time::Duration::from_secs(15),
        read_timeout: std::time::Duration::from_secs(60),
        user_agent: format!("Sleepy/{current_version}"),
        accept: "application/json,text/html,*/*",
    }
}

/// 基线 headOk()(UpdateManager.kt:70-80): connectTimeout 8_000 / readTimeout 8_000,
/// 不设自定义请求头(user_agent/accept 空串 = 不下发)。
pub fn head_request_spec() -> ReleaseRequestSpec {
    ReleaseRequestSpec {
        connect_timeout: std::time::Duration::from_secs(8),
        read_timeout: std::time::Duration::from_secs(8),
        user_agent: String::new(),
        accept: "",
    }
}

/// 按 spec 组装 GET RequestBuilder(不发网络)。客户端级总超时显式关掉
/// (reqwest 默认 30s 总超时非基线语义), 超时挂请求级 read_timeout。
fn release_get_builder(
    url: &str,
    spec: &ReleaseRequestSpec,
) -> Result<reqwest::blocking::RequestBuilder, String> {
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(spec.connect_timeout)
        .timeout(None)
        .build()
        .map_err(|e| e.to_string())?;
    let mut rb = client.get(url).timeout(spec.read_timeout);
    if !spec.user_agent.is_empty() {
        rb = rb.header(reqwest::header::USER_AGENT, spec.user_agent.as_str());
    }
    if !spec.accept.is_empty() {
        rb = rb.header(reqwest::header::ACCEPT, spec.accept);
    }
    Ok(rb)
}

/// 构造 GET 请求供契约测试断言头/超时(纯构造, 零外呼)。
pub fn build_release_get_request(
    url: &str,
    spec: &ReleaseRequestSpec,
) -> Result<reqwest::blocking::Request, String> {
    release_get_builder(url, spec)?
        .build()
        .map_err(|e| e.to_string())
}

fn http_get_text(url: &str, spec: &ReleaseRequestSpec) -> Result<String, String> {
    let resp = release_get_builder(url, spec)?
        .send()
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    resp.text().map_err(|e| e.to_string())
}

fn head_ok(url: &str) -> bool {
    let spec = head_request_spec();
    let Ok(client) = reqwest::blocking::Client::builder()
        .connect_timeout(spec.connect_timeout)
        .timeout(None)
        .build()
    else {
        return false;
    };
    client
        .head(url)
        .timeout(spec.read_timeout)
        .send()
        .map(|r| r.status().is_success())
        .unwrap_or(false)
}

/// UpdateManager.fetchUpdateInfo(UpdateManager.kt:48-68) 对位, 生产入口:
/// 只拉 release 信息; GitHub API 成功即返回, 失败/坏 JSON/空 tag 回退镜像页。
pub fn fetch_update_info(current_version: &str) -> Option<UpdateInfo> {
    let spec = release_request_spec(current_version);
    fetch_update_info_with(
        current_version,
        |url| http_get_text(url, &spec),
        head_ok,
    )
}

/// 拉取链主干(供测试注入 fixture 传输, 生产由 fetch_update_info 绑定真实网络)。
///
/// 基线 runCatching 整链(:51-54): readText + parseReleaseJson 任一抛异常即回退镜像;
/// 坏 JSON 在 JSONObject(json) 处抛 JSONException, 空 tag 由控制器裁决 2 归入
/// 异常语义(serde 容错 Null 静默吞掉属偏差, 修法对齐 解析失败=异常=回退)。
pub fn fetch_update_info_with<G, H>(
    current_version: &str,
    get_text: G,
    head_ok: H,
) -> Option<UpdateInfo>
where
    G: Fn(&str) -> Result<String, String>,
    H: Fn(&str) -> bool,
{
    if let Ok(json) = get_text(GITHUB_API) {
        if let Some(info) = parse_github_release(&json, current_version) {
            return Some(info);
        }
    }
    let page = get_text(MIRROR_RELEASE).ok()?;
    let tag = fancy_regex::Regex::new(r"/lingion/sleepy/releases/tag/(v[0-9A-Za-z.+_-]+)")
        .ok()?
        .find(&page)
        .ok()
        .flatten()
        .and_then(|m| {
            let whole = m.as_str().to_string();
            whole.rsplit('/').next().map(|s| s.to_string())
        })?;
    let version = tag.strip_prefix('v').unwrap_or(&tag).to_string();
    let abi = desktop_abi_asset();
    // 基线 candidatesFor(UpdateManager.kt:41-45): 第三形态用本机版名
    // BuildConfig.VERSION_NAME(= current_version), 不是远端 tag 版名;
    // GitHub 分支内候选才用远端版名(UpdateInfo.kt:36-40 parseReleaseJson)。
    let candidates = [
        format!("app-{abi}-release.apk"),
        format!("app-{abi}.apk"),
        format!("Sleepy-v{current_version}-{abi}.apk"),
    ];
    let download_url = candidates
        .iter()
        .map(|c| format!("{MIRROR_PREFIX}{tag}/{c}"))
        .find(|u| head_ok(u))
        .unwrap_or_default();
    let is_update_available =
        crate::screens::mine::update::compare_versions(&version, current_version) > 0;
    Some(UpdateInfo {
        version,
        changelog: crate::screens::mine::update::parse_mirror_page(&page, &tag),
        download_url,
        is_update_available,
    })
}

/// GitHub API 分支: JSONObject(json) 语义 = 非对象/坏 JSON 抛异常 → 回退镜像;
/// tag_name 缺失/空白(optString 得空串)按控制器裁决 2 同归异常语义 → 回退镜像。
/// 非字符串 tag_name 按 optString 的 toString 语义取原文。
fn parse_github_release(json: &str, current_version: &str) -> Option<UpdateInfo> {
    let release: serde_json::Value = serde_json::from_str(json).ok()?;
    let obj = release.as_object()?;
    let tag = match obj.get("tag_name") {
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(serde_json::Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    };
    let version = tag.strip_prefix('v').unwrap_or(&tag);
    if version.trim().is_empty() {
        return None;
    }
    Some(crate::screens::mine::update::parse_release_json(
        json,
        current_version,
        desktop_abi_asset(),
    ))
}
