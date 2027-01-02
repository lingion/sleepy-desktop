//! `JwWebViewLoginScreen.kt:698-721`(b356e2349)对位: `TYPE_SEU` 分支在
//! `onCapturePage` 里复用 `WISEDU_FETCH_JS` 做两处字面量替换(东南大学
//! ehall.seu.edu.cn/jwapp 网关, 课表数据与 wisedu 同形态, 但入口页面路径
//! 判定与"取当前学期"的 DOM 读取方式不同), 本身不是独立脚本常量。
//!
//! 替换一(:702-705): `pathOk` 判定追加 `location.hostname.toLowerCase()
//! === 'ehall.seu.edu.cn'` 这一支, 因为东南大学网关路径不一定含
//! `/jwapp/`。
//! 替换二(:706-719): 原 wisedu 脚本直接从页面 `<select>` 里猜当前学期;
//! seu 先尝试 `#dqxnxq2`(本页或同源 iframe, 跨域 iframe 读取失败时吞掉
//! 异常继续走原逻辑), 取到则把 `xnxq` 覆盖成该下拉框的值, 再落回原
//! `var selects = document.querySelectorAll('select');` 这一行继续走
//! 原脚本后续的学期匹配。
//!
//! 两处替换的目标串在 `WISEDU_FETCH_JS` 里都只出现一次, 与安卓侧
//! `String.replace(old, new)` 的单次整串替换语义一致。替换后的全文逐
//! 字节锁进夹具(`seu_fetch.js`), 下方测试在运行时对
//! `parsers::wisedu::FETCH_JS` 重新做同样的两次替换并与夹具比对, 替换
//! 落空(目标串改名/消失)会让 assert 失败而不是悄悄吞掉。

/// 逐字节锁进夹具的替换结果(与运行时重新替换 `wisedu::FETCH_JS` 的结果
/// 互为校核, 见下方测试)。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/seu_fetch.js");

/// `onCapturePage` 对 `TYPE_SEU` 命中时的脚本选择: 直接给锁定夹具的
/// `FETCH_JS`, 其余类型返回 `None`(调用方落回既有 Frame 抓取)。
pub fn script_for(school_type: Option<&str>) -> Option<&'static str> {
    if school_type == Some("seu") {
        Some(FETCH_JS)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // 两处替换的目标串/替换文本及重放函数只在测试里用来和锁定夹具互相
    // 校核, 挪进本模块避免非测试构建(release/clippy 对 lib 的检查不带
    // cfg(test))把它们当死代码报错。
    const PATH_OK_OLD: &str = "var pathOk = location.pathname.indexOf('/jwapp/') >= 0;";
    const PATH_OK_NEW: &str = "var pathOk = location.pathname.indexOf('/jwapp/') >= 0 || location.hostname.toLowerCase() === 'ehall.seu.edu.cn';";

    const SELECTS_OLD: &str = "var selects = document.querySelectorAll('select');";
    const SELECTS_NEW: &str = "var selected = document.querySelector('#dqxnxq2');
  if (!selected) {
    var frames = document.querySelectorAll('iframe');
    for (var fi = 0; fi < frames.length && !selected; fi++) {
      try { selected = frames[fi].contentDocument.querySelector('#dqxnxq2'); }
      catch(e) { /* cross-origin frame cannot expose its selected term */ }
    }
  }
  var selectedCode = selected && (selected.value || selected.getAttribute('value'));
  if (selectedCode) xnxq = String(selectedCode);
  var selects = document.querySelectorAll('select');";

    /// 在运行时对 `wisedu::FETCH_JS` 重放安卓 `TYPE_SEU` 分支的两次
    /// `String.replace`, 用于和锁定夹具的 `FETCH_JS` 互相校核(两处目标
    /// 串任一在上游变动导致替换落空, 测试会先发现)。
    fn rebuild_from_wisedu() -> String {
        let once = super::super::wisedu::FETCH_JS.replacen(PATH_OK_OLD, PATH_OK_NEW, 1);
        once.replacen(SELECTS_OLD, SELECTS_NEW, 1)
    }

    #[test]
    fn script_for_seu_returns_fetch_js() {
        assert_eq!(script_for(Some("seu")), Some(FETCH_JS));
    }

    #[test]
    fn script_for_other_types_returns_none() {
        for ty in ["wisedu", "neu", "other"] {
            assert_eq!(script_for(Some(ty)), None, "type={ty}");
        }
        assert_eq!(script_for(None), None);
    }

    #[test]
    fn fetch_js_matches_replay_of_wisedu_replacements() {
        // 锁定夹具必须与"对 wisedu::FETCH_JS 重放安卓两次 replace"的结果
        // 逐字节一致; 任一目标串改名会让 rebuild 结果与夹具不同, 而不是
        // 吞掉差异。
        assert_eq!(FETCH_JS, rebuild_from_wisedu());
    }

    #[test]
    fn fetch_js_carries_both_substitutions_exactly_once() {
        assert_eq!(
            FETCH_JS.matches("ehall.seu.edu.cn").count(),
            1,
            "pathOk 替换应恰好引入一次 ehall.seu.edu.cn 字面量"
        );
        assert_eq!(
            FETCH_JS.matches("#dqxnxq2").count(),
            2,
            "selects 替换引入的注入块里 #dqxnxq2 出现两次(本页 querySelector 一次, \
             同源 iframe contentDocument.querySelector 兜底一次)"
        );
        // 替换后的原 selects 行仍保留在替换块末尾, 原脚本后续逻辑未被破坏。
        assert_eq!(FETCH_JS.matches(SELECTS_OLD).count(), 1);
        assert_eq!(FETCH_JS.matches(PATH_OK_OLD).count(), 0);
    }
}
