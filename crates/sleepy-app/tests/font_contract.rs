//! 字体安装契约锁 (task app-font P0-2)。
//! 锁的不变量: install_fonts 后三个 Name 族在场; Proportional 链首尾都是
//! NotoSansSC; Monospace 链尾追加 NotoSansSC; '课'/'︙'(U+FE19)/'︰'(U+FE30)
//! 等中文与竖排标点在各 family 下可解析且 Proportional 首选 NotoSansSC。
//! 全部用 egui::Context::default() 纯内存构造, 不开窗口不建渲染上下文。

use egui::{Context, FontFamily, FontId};
use sleepy_app::theme::fonts::{
    bold_family, install_fonts, medium_family, NOTO_BOLD, NOTO_MEDIUM, NOTO_REGULAR,
};

/// 应用样例用字: 中文 + 竖排省略号 U+FE19 + 竖排冒号 U+FE30 + 全角标点。
const SAMPLE_CHARS: [char; 6] = ['课', '表', '︙', '︰', '，', '。'];

#[test]
fn embedded_constants_are_cff_otf() {
    for bytes in [NOTO_REGULAR, NOTO_MEDIUM, NOTO_BOLD] {
        assert!(!bytes.is_empty());
        assert_eq!(&bytes[..4], b"OTTO");
    }
}

#[test]
fn install_registers_three_named_families() {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx.fonts(|fonts| {
        let defs = fonts.definitions();
        for name in ["NotoSansSC", "NotoSansSC-Medium", "NotoSansSC-Bold"] {
            assert!(defs.font_data.contains_key(name), "font_data 缺 {name}");
            let family = FontFamily::Name(name.into());
            assert_eq!(
                defs.families.get(&family).map(Vec::as_slice),
                Some([name.to_owned()].as_slice()),
                "Name 族 {name} 应只含自身数据"
            );
        }
    });
}

#[test]
fn proportional_chain_has_noto_first_and_last() {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx.fonts(|fonts| {
        let chain = &fonts.definitions().families[&FontFamily::Proportional];
        assert_eq!(chain.first().map(String::as_str), Some("NotoSansSC"));
        assert_eq!(chain.last().map(String::as_str), Some("NotoSansSC"));
    });
}

#[test]
fn monospace_chain_ends_with_noto_fallback() {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx.fonts(|fonts| {
        let chain = &fonts.definitions().families[&FontFamily::Monospace];
        assert_eq!(chain.last().map(String::as_str), Some("NotoSansSC"));
    });
}

#[test]
fn default_context_cannot_render_cjk() {
    // 负对照: 不装字体时默认 egui 字体链没有中文/竖排标点, 证明下面的
    // 阳性断言测的是 install_fonts 的效果而不是环境本来就有的能力。
    let ctx = Context::default();
    ctx.fonts_mut(|fonts| {
        for c in SAMPLE_CHARS {
            assert!(
                !fonts.has_glyph(&FontId::proportional(14.0), c),
                "默认字体链不应有 {c:?} (U+{:04X})",
                c as u32
            );
        }
    });
}

#[test]
fn proportional_resolves_sample_chars_to_noto() {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx.fonts_mut(|fonts| {
        for c in SAMPLE_CHARS {
            assert!(
                fonts.has_glyph(&FontId::proportional(14.0), c),
                "Proportional 链解析不到 {c:?} (U+{:04X})",
                c as u32
            );
        }
        let owners = fonts.characters(&FontFamily::Proportional);
        for c in SAMPLE_CHARS {
            assert_eq!(
                owners.get(&c).and_then(|v| v.first()).map(String::as_str),
                Some("NotoSansSC"),
                "{c:?} 的首选 face 应是 NotoSansSC"
            );
        }
    });
}

#[test]
fn monospace_renders_sample_chars_via_noto_fallback() {
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx.fonts_mut(|fonts| {
        for c in SAMPLE_CHARS {
            assert!(
                fonts.has_glyph(&FontId::monospace(14.0), c),
                "Monospace 链解析不到 {c:?} (U+{:04X})",
                c as u32
            );
        }
        let owners = fonts.characters(&FontFamily::Monospace);
        for c in SAMPLE_CHARS {
            assert!(
                owners
                    .get(&c)
                    .is_some_and(|v| v.iter().any(|n| n == "NotoSansSC")),
                "{c:?} 的候选 face 应含 NotoSansSC 兜底"
            );
        }
    });
}

#[test]
fn medium_and_bold_families_render_cjk() {
    let ctx = Context::default();
    install_fonts(&ctx);
    assert_eq!(
        medium_family(),
        FontFamily::Name("NotoSansSC-Medium".into())
    );
    assert_eq!(bold_family(), FontFamily::Name("NotoSansSC-Bold".into()));
    ctx.fonts_mut(|fonts| {
        for (family, face_name) in [
            (medium_family(), "NotoSansSC-Medium"),
            (bold_family(), "NotoSansSC-Bold"),
        ] {
            for c in SAMPLE_CHARS {
                assert!(
                    fonts.has_glyph(&FontId::new(14.0, family.clone()), c),
                    "{face_name} 解析不到 {c:?}"
                );
            }
            let owners = fonts.characters(&family);
            for c in SAMPLE_CHARS {
                assert_eq!(
                    owners.get(&c).and_then(|v| v.first()).map(String::as_str),
                    Some(face_name)
                );
            }
        }
    });
}

#[test]
fn install_is_idempotent() {
    let ctx = Context::default();
    install_fonts(&ctx);
    let once = ctx.fonts(|fonts| fonts.definitions().clone());
    install_fonts(&ctx);
    let twice = ctx.fonts(|fonts| fonts.definitions().clone());
    assert_eq!(once, twice);
}
