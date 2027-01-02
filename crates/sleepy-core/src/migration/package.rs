//! MigrationPackageCodec.kt 直译 (基线 b356e2349)。
//! .sleepybackup ZIP 容器读写。坏包在写入本机数据前被拒绝。
//! 失败消息逐字保留: illegal zip entry / duplicate zip entry / manifest unreadable /
//! backup ZIP unreadable / manifest.json missing / unknown backup format /
//! backup made by newer Sleepy (vN) / migration package needs at least one module。

use std::collections::HashSet;
use std::io::{Cursor, Read, Write};

use indexmap::IndexMap;

use super::{Manifest, MigrationModule, ENTRY_MANIFEST, ENTRY_MODULES_DIR, FORMAT, VERSION};

/// 导入失败分类: 界面按类别给出不同提示; message 只进日志。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MigrationFailureReason {
    NotBackup,
    NewerVersion,
    Damaged,
}

/// 容器读写失败。message 逐字对齐安卓 MigrationPackageException。
#[derive(Debug)]
pub struct MigrationPackageException {
    message: String,
    source: Option<Box<dyn std::error::Error + Send + Sync>>,
    reason: MigrationFailureReason,
}

impl MigrationPackageException {
    pub fn new(message: impl Into<String>) -> Self {
        Self::with_reason(message, MigrationFailureReason::Damaged)
    }

    pub fn with_reason(message: impl Into<String>, reason: MigrationFailureReason) -> Self {
        Self {
            message: message.into(),
            source: None,
            reason,
        }
    }

    pub fn with_source(
        message: impl Into<String>,
        source: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        Self {
            message: message.into(),
            source: Some(Box::new(source)),
            reason: MigrationFailureReason::Damaged,
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    pub fn reason(&self) -> MigrationFailureReason {
        self.reason
    }
}

impl std::fmt::Display for MigrationPackageException {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for MigrationPackageException {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.source
            .as_deref()
            .map(|e| e as &(dyn std::error::Error + 'static))
    }
}

/// 解码后的包内容。
#[derive(Debug, Clone, PartialEq)]
pub struct MigrationPackageContent {
    pub manifest: Manifest,
    /// 已知模块 → JSON 文本。IndexMap 保插入序 (安卓 LinkedHashMap 对位)。
    pub modules: IndexMap<MigrationModule, String>,
    pub unknown_modules: Vec<String>,
}

pub fn encode_manifest(manifest: &Manifest) -> String {
    serde_json::to_string(manifest).expect("Manifest serialization is infallible")
}

pub fn decode_manifest(text: &str) -> Result<Manifest, serde_json::Error> {
    serde_json::from_str(text)
}

pub fn module_entry_name(module: MigrationModule) -> String {
    format!("{}/{}.json", ENTRY_MODULES_DIR, module.entry_name())
}

/// 条目文本解码 = 安卓 `zip.readBytes().toString(Charsets.UTF_8)`:
/// 非法 UTF-8 字节替换为 U+FFFD 后继续解析 (manifest 与 modules/*.json 共用)。
pub fn decode_entry_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// 打包: manifest.modules 与条目序 = entryName 字典序; 空模块集合拒绝。
pub fn write(
    modules: &IndexMap<MigrationModule, String>,
    created_at: i64,
) -> Result<Vec<u8>, MigrationPackageException> {
    if modules.is_empty() {
        return Err(MigrationPackageException::new(
            "migration package needs at least one module",
        ));
    }
    let mut sorted: Vec<(MigrationModule, &String)> =
        modules.iter().map(|(m, s)| (*m, s)).collect();
    sorted.sort_by_key(|(m, _)| m.entry_name());
    let manifest = Manifest {
        created_at,
        modules: sorted
            .iter()
            .map(|(m, _)| m.entry_name().to_string())
            .collect(),
        ..Default::default()
    };
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    let write_entry = |writer: &mut zip::ZipWriter<Cursor<Vec<u8>>>,
                       name: &str,
                       text: &str|
     -> Result<(), MigrationPackageException> {
        writer
            .start_file(name, options)
            .map_err(|e| MigrationPackageException::with_source("backup ZIP unreadable", e))?;
        writer
            .write_all(text.as_bytes())
            .map_err(|e| MigrationPackageException::with_source("backup ZIP unreadable", e))?;
        Ok(())
    };
    write_entry(&mut writer, ENTRY_MANIFEST, &encode_manifest(&manifest))?;
    for (module, text) in sorted {
        write_entry(&mut writer, &module_entry_name(module), text)?;
    }
    writer
        .finish()
        .map(|cursor| cursor.into_inner())
        .map_err(|e| MigrationPackageException::with_source("backup ZIP unreadable", e))
}

/// 解包: 路径越界/重名条目/manifest 不可读 → 逐字错误; 未知模块记录并忽略;
/// 未来版本 (version > VERSION) 拒绝, 旧版本接受。
pub fn read(bytes: &[u8]) -> Result<MigrationPackageContent, MigrationPackageException> {
    let mut known: IndexMap<MigrationModule, String> = IndexMap::new();
    let mut unknown: Vec<String> = Vec::new();
    let mut manifest: Option<Manifest> = None;
    let mut seen: HashSet<String> = HashSet::new();
    // 流式逐条目读取 = 安卓 ZipInputStream 对位: 重名条目不被中心目录去重吞掉,
    // 按出现顺序逐条检查 (duplicate zip entry 逐字错误)。
    let mut cursor = Cursor::new(bytes);
    loop {
        let entry = zip::read::read_zipfile_from_stream(&mut cursor)
            .map_err(|e| MigrationPackageException::with_source("backup ZIP unreadable", e))?;
        let Some(mut entry) = entry else { break };
        let name = entry
            .name()
            .map_err(|e| MigrationPackageException::with_source("backup ZIP unreadable", e))?
            .to_string();
        if name.starts_with('/') || name.contains("..") {
            return Err(MigrationPackageException::new(format!(
                "illegal zip entry: {name}"
            )));
        }
        if !seen.insert(name.clone()) {
            return Err(MigrationPackageException::new(format!(
                "duplicate zip entry: {name}"
            )));
        }
        let is_manifest = name == ENTRY_MANIFEST;
        let module_prefix = format!("{ENTRY_MODULES_DIR}/");
        let is_module = name.starts_with(&module_prefix) && name.ends_with(".json");
        if is_manifest || is_module {
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| MigrationPackageException::with_source("backup ZIP unreadable", e))?;
            let text = decode_entry_text(&buf);
            if is_manifest {
                let decoded = decode_manifest(&text).map_err(|e| {
                    MigrationPackageException::with_source("manifest unreadable", e)
                })?;
                manifest = Some(decoded);
            } else {
                // removePrefix/removeSuffix 只剥一次 (Kotlin 语义)。
                let base = name
                    .strip_prefix(&module_prefix)
                    .and_then(|rest| rest.strip_suffix(".json"))
                    .unwrap_or(&name);
                match MigrationModule::from_entry_name(base) {
                    None => unknown.push(base.to_string()),
                    Some(module) => {
                        known.insert(module, text);
                    }
                }
            }
        } else {
            // 非关注条目排空 (ZipInputStream.closeEntry 对位), 保证流指针推进到下一条目。
            std::io::copy(&mut entry, &mut std::io::sink())
                .map_err(|e| MigrationPackageException::with_source("backup ZIP unreadable", e))?;
        }
    }
    let m = manifest.ok_or_else(|| {
        MigrationPackageException::with_reason(
            "manifest.json missing",
            MigrationFailureReason::NotBackup,
        )
    })?;
    if m.format != FORMAT {
        return Err(MigrationPackageException::with_reason(
            format!("unknown backup format: {}", m.format),
            MigrationFailureReason::NotBackup,
        ));
    }
    if m.version > VERSION {
        return Err(MigrationPackageException::with_reason(
            format!("backup made by newer Sleepy (v{})", m.version),
            MigrationFailureReason::NewerVersion,
        ));
    }
    unknown.sort();
    Ok(MigrationPackageContent {
        manifest: m,
        modules: known,
        unknown_modules: unknown,
    })
}
