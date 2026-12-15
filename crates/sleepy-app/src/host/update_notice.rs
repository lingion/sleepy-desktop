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

fn http_get_text(url: &str) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
        .map_err(|e| e.to_string())?;
    let resp = client.get(url).send().map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {}", resp.status()));
    }
    resp.text().map_err(|e| e.to_string())
}

fn head_ok(url: &str) -> bool {
    let Ok(client) = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .build()
    else {
        return false;
    };
    client
        .head(url)
        .send()
        .map(|r| r.status().is_success())
        .unwrap_or(false)
}

/// UpdateManager.fetchUpdateInfo: 只拉 release 信息; GitHub API 不通回退镜像页
/// (正则取 tag, changelog 走 parseMirrorPage, asset 候选名按序找 200)。
pub fn fetch_update_info(current_version: &str) -> Option<UpdateInfo> {
    if let Ok(json) = http_get_text(GITHUB_API) {
        return Some(crate::screens::mine::update::parse_release_json(
            &json,
            current_version,
            desktop_abi_asset(),
        ));
    }
    let page = http_get_text(MIRROR_RELEASE).ok()?;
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
    let candidates = [
        format!("app-{abi}-release.apk"),
        format!("app-{abi}.apk"),
        format!("Sleepy-v{version}-{abi}.apk"),
    ];
    let download_url = candidates
        .iter()
        .map(|c| format!("{MIRROR_PREFIX}{tag}/{c}"))
        .find(|u| head_ok(u))
        .unwrap_or_default();
    let is_update_available = crate::screens::mine::update::compare_versions(&version, current_version) > 0;
    Some(UpdateInfo {
        version,
        changelog: crate::screens::mine::update::parse_mirror_page(&page, &tag),
        download_url,
        is_update_available,
    })
}
