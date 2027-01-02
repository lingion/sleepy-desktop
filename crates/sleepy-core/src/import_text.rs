//! 外部导入文件的字节读取与解码 (Android v1.1.3 ImportText 对位)。
//! 文件选择器与「用本应用打开」两条入口共用。解码顺序: BOM 指明的编码 ->
//! 严格 UTF-8 -> 严格 GB18030 (国内 Excel 另存的 CSV 常为 GBK) -> UTF-8 宽容解码。
//! 返回值不含 BOM, 解析器按行首识别格式时不会被它挡住。

use std::fs::File;
use std::io::Read;
use std::path::Path;

pub const MAX_MEGABYTES: usize = 5;
pub const MAX_BYTES: usize = MAX_MEGABYTES * 1024 * 1024;

#[derive(Debug)]
pub enum ImportTextError {
    TooLarge,
    Io(std::io::Error),
}

impl std::fmt::Display for ImportTextError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge => write!(f, "file larger than {MAX_MEGABYTES} MB"),
            Self::Io(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for ImportTextError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::TooLarge => None,
            Self::Io(error) => Some(error),
        }
    }
}

/// 读到上限即停: 读满 MAX_BYTES + 1 字节仍未结束则超限; 恰好 MAX_BYTES 可以通过。
pub fn read(input: impl Read) -> Result<String, ImportTextError> {
    let mut bytes = Vec::new();
    input
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(ImportTextError::Io)?;
    if bytes.len() > MAX_BYTES {
        return Err(ImportTextError::TooLarge);
    }
    Ok(decode(&bytes))
}

pub fn read_file(path: &Path) -> Result<String, ImportTextError> {
    let file = File::open(path).map_err(ImportTextError::Io)?;
    read(file)
}

pub fn decode(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        return encoding_rs::UTF_16LE
            .decode_without_bom_handling(rest)
            .0
            .into_owned();
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return encoding_rs::UTF_16BE
            .decode_without_bom_handling(rest)
            .0
            .into_owned();
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_string();
    }
    if let Some(text) =
        encoding_rs::GB18030.decode_without_bom_handling_and_without_replacement(bytes)
    {
        return text.into_owned();
    }
    String::from_utf8_lossy(bytes).into_owned()
}
