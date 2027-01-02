//! 字体资产契约锁 (task app-font P0-2)。
//! 锁的不变量: 三档 NotoSansSC 子集 OTF 以 include 字节嵌入且为合法 CFF OTF
//! (magic 'OTTO'); assets/fonts/OFL.txt 含 SIL OFL 全文与 notofonts/noto-cjk 来源注记。
//! 资产缺失/损坏/换字体丢许可时本文件变红。纯文件断言, 不开窗口。

const REGULAR: &[u8] = include_bytes!("../assets/fonts/NotoSansSC-Regular.otf");
const MEDIUM: &[u8] = include_bytes!("../assets/fonts/NotoSansSC-Medium.otf");
const BOLD: &[u8] = include_bytes!("../assets/fonts/NotoSansSC-Bold.otf");
const OFL: &str = include_str!("../assets/fonts/OFL.txt");

#[test]
fn regular_is_nonempty_cff_otf() {
    assert!(
        REGULAR.len() > 1_000_000,
        "Regular 子集应约 3.6MB, 实际 {} 字节",
        REGULAR.len()
    );
    assert_eq!(&REGULAR[..4], b"OTTO", "OTF magic 必须是 CFF 'OTTO'");
}

#[test]
fn medium_is_nonempty_cff_otf() {
    assert!(
        MEDIUM.len() > 1_000_000,
        "Medium 子集应约 3.6MB, 实际 {} 字节",
        MEDIUM.len()
    );
    assert_eq!(&MEDIUM[..4], b"OTTO");
}

#[test]
fn bold_is_nonempty_cff_otf() {
    assert!(
        BOLD.len() > 1_000_000,
        "Bold 子集应约 3.6MB, 实际 {} 字节",
        BOLD.len()
    );
    assert_eq!(&BOLD[..4], b"OTTO");
}

#[test]
fn three_weights_are_distinct_font_files() {
    assert_ne!(REGULAR, MEDIUM);
    assert_ne!(REGULAR, BOLD);
    assert_ne!(MEDIUM, BOLD);
}

#[test]
fn ofl_license_text_present_with_provenance() {
    assert!(
        OFL.contains("SIL OPEN FONT LICENSE Version 1.1"),
        "OFL 全文缺失"
    );
    assert!(OFL.contains("notofonts/noto-cjk"), "来源注记缺失");
}
