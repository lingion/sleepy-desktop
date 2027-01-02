//! 通用设置页纯逻辑: 语言列表 / 行序 / 撤回深度三态分段状态机。
//! 基线证据 (冻结 b356e2349):
//! - GeneralSettingsScreen.kt:48 languages 五项列表;
//!   :49-55 undoDepth/customDepth 初值 + setUndoDepth 双写;
//!   :73-84 GlassLanguageMenu (语言切换后 recreate);
//!   :94-114 性能分组 高刷新开关;
//!   :116-158 编辑分组 三段 SegmentedSwitcher + TextField;
//!   :125 selected = depth==0→0 / depth<0→2 / else→1;
//!   :126-131 onSelect: 0→0, 2→-1, else→customDepth.toIntOrNull>0 ?: 5;
//!   mode==1 时 customDepth=next.toString();
//!   :134 TextField 可见 iff undoDepth>0;
//!   :137-141 onValueChange: length<=6 (UTF-16 码元) && 每 char.isDigit (BMP Nd) 才收;
//!   toIntOrNull>0 才持久化;
//!   :145 isError = customDepth.toIntOrNull?.{>0} != true。
//!
//! 上游单点: toIntOrNull/isDigit 走 sleepy_core::format::{java_parse_int},
//! wakeup::compat::grammar::char_is_java_digit (BMP Nd, JDK 28 码点表)。
//! UndoManager.applyMaxDepth 归 core-6 undo (在飞): 本层只产出 persist_depth 决策,
//! 接缝消费方接线时同步双写。协程/Activity recreate 不移植。

use sleepy_core::wakeup::compat::grammar::{char_is_java_digit, java_parse_int};

/// 语言五项 (GeneralSettingsScreen.kt:48)。
pub const LANGUAGE_OPTIONS: [(&str, &str); 5] = [
    ("zh-CN", "简体中文"),
    ("zh-TW", "繁體中文"),
    ("en", "English"),
    ("ja", "日本語"),
    ("es", "Español"),
];

/// 语言码 → 显示名 (:48 第二元)。未收录码回落首项简体中文,
/// 与 AppPrefs.kt:378-379 默认语言同口径。
pub fn language_label(code: &str) -> &'static str {
    LANGUAGE_OPTIONS
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, label)| *label)
        .unwrap_or(LANGUAGE_OPTIONS[0].1)
}

/// 偏好里读出的语言码规整到 LANGUAGE_OPTIONS 收录的静态码;
/// 未收录一律回落 zh-CN (AppPrefs.kt:378-379 默认值口径,
/// 与 render::strings::resolve_string_locale 缺键回落中文同口径)。
pub fn normalize_language_code(code: &str) -> &'static str {
    LANGUAGE_OPTIONS
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(c, _)| *c)
        .unwrap_or(LANGUAGE_OPTIONS[0].0)
}

/// 通用页行/分组序 (锁顺序本身)。
#[derive(Debug, Clone, PartialEq)]
pub struct GeneralPageRow {
    pub key: &'static str,
    pub is_section_title: bool,
    pub show_top_separator: bool,
}

fn row(key: &'static str, is_section_title: bool, show_top_separator: bool) -> GeneralPageRow {
    GeneralPageRow {
        key,
        is_section_title,
        show_top_separator,
    }
}

/// 页面行序: 语言 → 性能(标题+高刷新) → 编辑(标题+撤回标题+三段+输入框)。
/// 输入框行恒在行序内; 实际可见性由 UndoState::field_visible 决定。
pub fn general_page_rows() -> Vec<GeneralPageRow> {
    vec![
        row("settings_language", false, false),
        row("settings_performance", true, false),
        row("settings_high_refresh", false, false),
        row("settings_editing", true, false),
        row("settings_undo_depth", false, false),
        row("settings_undo_mode", false, false),
        row("settings_undo_field", false, false),
    ]
}

/// 三段模式 (:128)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoMode {
    Off,
    Limited,
    Unlimited,
}

/// 状态机一次迁移的持久化决策; None = 不写偏好 (文本过滤拒收或非法值)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoTransition {
    pub persist_depth: Option<i32>,
}

/// 撤回深度状态机 (undoDepth + customDepth)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoState {
    pub depth: i32,
    pub custom_depth: String,
}

impl UndoState {
    /// :49-50 初值。
    pub fn initial(depth: i32) -> Self {
        Self {
            depth,
            custom_depth: if depth > 0 {
                depth.to_string()
            } else {
                "5".to_string()
            },
        }
    }

    /// :128 selected 推导。
    pub fn selected_mode(&self) -> UndoMode {
        if self.depth == 0 {
            UndoMode::Off
        } else if self.depth < 0 {
            UndoMode::Unlimited
        } else {
            UndoMode::Limited
        }
    }

    /// :129-131 onSelect。
    pub fn select_mode(&mut self, mode: UndoMode) -> UndoTransition {
        let next = match mode {
            UndoMode::Off => 0,
            UndoMode::Unlimited => -1,
            UndoMode::Limited => java_parse_int(&self.custom_depth)
                .filter(|v| *v > 0)
                .unwrap_or(5),
        };
        if mode == UndoMode::Limited {
            self.custom_depth = next.to_string();
        }
        self.depth = next;
        UndoTransition {
            persist_depth: Some(next),
        }
    }

    /// :137-141 onValueChange: UTF-16 码元长度 <=6 且逐 UTF-16 char isDigit。
    /// 非 BMP 字符拆代理对逐位判定 (代理位非 Nd → 拒收), 与 Kotlin value.all{it.isDigit()} 一致。
    pub fn on_text_change(&mut self, value: &str) -> UndoTransition {
        let units: Vec<u16> = value.encode_utf16().collect();
        if units.len() <= 6 && units.iter().all(|u| char_is_java_digit(*u)) {
            self.custom_depth = value.to_string();
            if let Some(parsed) = java_parse_int(value).filter(|v| *v > 0) {
                self.depth = parsed;
                return UndoTransition {
                    persist_depth: Some(parsed),
                };
            }
        }
        UndoTransition {
            persist_depth: None,
        }
    }

    /// :145 isError。
    pub fn is_error(&self) -> bool {
        !java_parse_int(&self.custom_depth)
            .map(|v| v > 0)
            .unwrap_or(false)
    }

    /// :134 输入框可见性。
    pub fn field_visible(&self) -> bool {
        self.depth > 0
    }

    /// 当前文本框内容。
    pub fn text(&self) -> &str {
        &self.custom_depth
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (I18N-07/M-156) 五项语言码都能回查到对应展示名(GeneralSettingsScreen.kt:48)。
    #[test]
    fn language_label_matches_each_known_code() {
        for (code, label) in LANGUAGE_OPTIONS {
            assert_eq!(language_label(code), label);
        }
    }

    /// 未收录码(如系统 locale 字符串残留、旧版本写入的坏值)回落首项简体中文,
    /// 与 AppPrefs.kt:378-379 默认语言同口径。
    #[test]
    fn language_label_falls_back_to_simplified_chinese_for_unknown_code() {
        assert_eq!(language_label("fr"), "简体中文");
        assert_eq!(language_label(""), "简体中文");
    }

    /// normalize_language_code 对已收录码恒等, 对未收录码回落 zh-CN 静态码
    /// (供下拉选择器 selected_id 与持久化写值共用同一规整口径)。
    #[test]
    fn normalize_language_code_identity_for_known_rejects_unknown() {
        for (code, _) in LANGUAGE_OPTIONS {
            assert_eq!(normalize_language_code(code), code);
        }
        assert_eq!(normalize_language_code("fr"), "zh-CN");
        assert_eq!(normalize_language_code("zh"), "zh-CN");
    }
}
