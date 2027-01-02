//! NotoSansSC 子集字体安装 (task app-font P0-2)。
//!
//! 三档字重(Regular/Medium/Bold)以 `include_bytes!` 编译期嵌入,运行时零读盘。
//! API 依据 vendored egui/epaint 0.38.0 源码:
//! - `epaint-0.38.0/src/text/font_definitions.rs`(`FontDefinitions.font_data/families`)
//! - `epaint-0.38.0/src/text/family.rs`(fallback 链首字形命中即用该 face)
//! - `egui-0.38.0/src/context.rs`(`Context::set_fonts`,下一 pass 生效)

use egui::{Context, FontData, FontDefinitions, FontFamily};

/// GB2312 全集 + 假名 + 应用 strings 用字的 NotoSansSC 子集(8246 字形,
/// 保留 vert/vrt2 竖排特性)。来源 notofonts/noto-cjk,SIL OFL 1.1
/// 全文见 assets/fonts/OFL.txt。
pub const NOTO_REGULAR: &[u8] = include_bytes!("../../assets/fonts/NotoSansSC-Regular.otf");
pub const NOTO_MEDIUM: &[u8] = include_bytes!("../../assets/fonts/NotoSansSC-Medium.otf");
pub const NOTO_BOLD: &[u8] = include_bytes!("../../assets/fonts/NotoSansSC-Bold.otf");

/// egui 无 per-text weight 轴(FontId 源码注释 TODO weight):medium 文本显式选族。
pub fn medium_family() -> FontFamily {
    FontFamily::Name("NotoSansSC-Medium".into())
}

/// bold 文本显式选族。
pub fn bold_family() -> FontFamily {
    FontFamily::Name("NotoSansSC-Bold".into())
}

/// 安装三档字体族,并保证中文/竖排标点在任意 family 下可渲染:
/// - `NotoSansSC` 同时置于 Proportional 链首尾:首选保证中文与拉丁共用同一
///   字面(避免 Ubuntu-Light 拉丁与 Noto 中文混排),链尾保证 Noto 独有字形
///   在任何 family 下兜底;
/// - Monospace 链尾追加 NotoSansSC,等宽拉丁仍走 Hack,中文落 Noto。
pub fn install_fonts(ctx: &Context) {
    let mut defs = FontDefinitions::default();
    defs.font_data.insert(
        "NotoSansSC".to_owned(),
        FontData::from_static(NOTO_REGULAR).into(),
    );
    defs.font_data.insert(
        "NotoSansSC-Medium".to_owned(),
        FontData::from_static(NOTO_MEDIUM).into(),
    );
    defs.font_data.insert(
        "NotoSansSC-Bold".to_owned(),
        FontData::from_static(NOTO_BOLD).into(),
    );

    defs.families.insert(
        FontFamily::Name("NotoSansSC".into()),
        vec!["NotoSansSC".to_owned()],
    );
    defs.families
        .insert(medium_family(), vec!["NotoSansSC-Medium".to_owned()]);
    defs.families
        .insert(bold_family(), vec!["NotoSansSC-Bold".to_owned()]);

    let proportional = defs
        .families
        .get_mut(&FontFamily::Proportional)
        .expect("egui 默认 FontDefinitions 必有 Proportional 链");
    proportional.insert(0, "NotoSansSC".to_owned());
    proportional.push("NotoSansSC".to_owned());
    defs.families
        .get_mut(&FontFamily::Monospace)
        .expect("egui 默认 FontDefinitions 必有 Monospace 链")
        .push("NotoSansSC".to_owned());

    ctx.set_fonts(defs);
}
