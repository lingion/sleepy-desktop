//! 导入文件解码契约: 对位安卓 v1.1.3 ImportTextTest.kt 三个用例, 另加 GBK 中文、
//! 上限边界、UTF-16 两种字节序与宽容解码。

use sleepy_core::import_text::{decode, read, ImportTextError, MAX_BYTES};

const TEXT: &str = "BEGIN:VCALENDAR\n课程名,教师";

fn utf16_with_bom(text: &str, big_endian: bool) -> Vec<u8> {
    let mut bytes = if big_endian {
        vec![0xFE, 0xFF]
    } else {
        vec![0xFF, 0xFE]
    };
    for unit in text.encode_utf16() {
        let pair = if big_endian {
            unit.to_be_bytes()
        } else {
            unit.to_le_bytes()
        };
        bytes.extend(pair);
    }
    bytes
}

#[test]
fn byte_order_mark_is_removed_and_selects_the_encoding() {
    let mut utf8 = vec![0xEF, 0xBB, 0xBF];
    utf8.extend_from_slice(TEXT.as_bytes());
    assert_eq!(decode(&utf8), TEXT);
    assert_eq!(decode(&utf16_with_bom(TEXT, false)), TEXT);
    assert_eq!(decode(&utf16_with_bom(TEXT, true)), TEXT);
}

#[test]
fn plain_utf8_and_gbk_both_keep_chinese_text() {
    assert_eq!(decode(TEXT.as_bytes()), TEXT);
    let (gbk, _, _) = encoding_rs::GBK.encode(TEXT);
    assert_eq!(decode(&gbk), TEXT);
}

#[test]
fn oversized_input_is_rejected() {
    let at_limit = vec![b'a'; MAX_BYTES];
    assert_eq!(read(&at_limit[..]).unwrap().len(), MAX_BYTES);
    let mut over = at_limit.clone();
    over.push(b'a');
    assert!(matches!(read(&over[..]), Err(ImportTextError::TooLarge)));
}

#[test]
fn gbk_csv_bytes_decode_to_original_chinese() {
    let (gbk, _, _) = encoding_rs::GBK.encode("语文,数学\n");
    assert_eq!(decode(&gbk), "语文,数学\n");
}

#[test]
fn utf16_both_byte_orders_decode_chinese_without_bom_in_output() {
    assert_eq!(decode(&utf16_with_bom("语文", false)), "语文");
    assert_eq!(decode(&utf16_with_bom("语文", true)), "语文");
}

#[test]
fn bytes_neither_utf8_nor_gb18030_decode_leniently() {
    assert_eq!(decode(b"ab\x80cd"), "ab\u{FFFD}cd");
}
