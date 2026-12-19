//! 草稿箱列表 UI 状态 (安卓 v1.1.0 b356e2349 直译, 纯状态层)。
//!
//! 基线真源:
//! - ImportDraftDao.kt: `observeAll()` ORDER BY updatedAt DESC;
//! - ImportDraftRepository.kt: `get(id)` = getById + JwImportDraftCodec.fromJson,
//!   实体缺失与载荷损坏同为 null (:22);
//! - JwImportActivity.kt:659-662 恢复失败 → R.string.import_drafts_empty;
//! - strings.xml:1098-1102 草稿箱五串。
//!
//! 去重边界: draft codec、restore_draft_config、退出三键 reducer 已由 jw-1 落地
//! (crates/sleepy-jw/src/draft.rs), 本模块只消费, 不重写。
//!
//! 时间显示: 基线 import_draft_saved_at 的 %1$s 由 UI 层格式化后传入,
//! 本层只提供模板函数 `saved_at_text`, 不发明日期格式。

use sleepy_jw::draft::{
    restore_draft_config, JwImportDraftCodec, JwImportDraftSnapshot, RestoredDraftConfig,
};

pub const DRAFT_BOX_TITLE: &str = "导入草稿";
pub const DRAFT_BOX_EMPTY: &str = "暂无保存的导入草稿";
pub const DRAFT_RESTORE_LABEL: &str = "恢复草稿";
pub const DRAFT_DELETE_LABEL: &str = "删除草稿";

/// strings.xml:1100 `保存于 %1$s`。
pub fn saved_at_text(display: &str) -> String {
    format!("保存于 {display}")
}

/// import_drafts 表行 (ImportDraftEntity.kt 字段镜像; payloadJson 对数据库不透明)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredDraft {
    pub id: String,
    pub source_type: String,
    pub source_url: String,
    pub payload_json: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// 列表行 (渲染面数据: 动作标签 + 时间戳; 显示串由 saved_at_text 生成)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftRow {
    pub id: String,
    pub source_type: String,
    pub source_url: String,
    pub updated_at: i64,
    pub restore_label: &'static str,
    pub delete_label: &'static str,
}

/// 草稿箱状态: 内存镜像 DAO 语义 (纯逻辑, 文件/数据库写入归壳层)。
#[derive(Debug, Clone, Default)]
pub struct DraftBox {
    drafts: Vec<StoredDraft>,
}

impl DraftBox {
    pub fn new() -> Self {
        Self { drafts: Vec::new() }
    }

    /// dao.insert(REPLACE): 同 id 覆盖整行, createdAt=updatedAt=now
    /// (ImportDraftRepository.save 语义)。
    pub fn save(
        &mut self,
        id: &str,
        snapshot: &JwImportDraftSnapshot,
        source_type: &str,
        source_url: &str,
        now: i64,
    ) {
        let row = StoredDraft {
            id: id.to_string(),
            source_type: source_type.to_string(),
            source_url: source_url.to_string(),
            payload_json: JwImportDraftCodec::to_json(snapshot),
            created_at: now,
            updated_at: now,
        };
        self.insert_row(row);
    }

    /// DAO 层 insert(REPLACE) 直通道 (壳层从数据库读出的既有行 / 坏载荷夹具)。
    pub fn insert_raw(&mut self, id: String, payload_json: String, now: i64) {
        self.insert_row(StoredDraft {
            id,
            source_type: String::new(),
            source_url: String::new(),
            payload_json,
            created_at: now,
            updated_at: now,
        });
    }

    fn insert_row(&mut self, row: StoredDraft) {
        match self.drafts.iter_mut().find(|d| d.id == row.id) {
            Some(existing) => *existing = row,
            None => self.drafts.push(row),
        }
    }

    /// dao.update: 行不存在 → 无操作 false; 存在 → 换载荷并刷新 updatedAt,
    /// createdAt/sourceType/sourceUrl 保留 (ImportDraftRepository.update 语义)。
    pub fn update(&mut self, id: &str, snapshot: &JwImportDraftSnapshot, now: i64) -> bool {
        let Some(existing) = self.drafts.iter_mut().find(|d| d.id == id) else {
            return false;
        };
        existing.payload_json = JwImportDraftCodec::to_json(snapshot);
        existing.updated_at = now;
        true
    }

    /// dao.deleteById: 不存在也幂等。
    pub fn delete(&mut self, id: &str) {
        self.drafts.retain(|d| d.id != id);
    }

    pub fn is_empty(&self) -> bool {
        self.drafts.is_empty()
    }

    /// observeAll ORDER BY updatedAt DESC; 平票稳定排序保持插入顺序
    /// (Room 对平票无定义序, 模型取确定性序)。
    pub fn rows(&self) -> Vec<DraftRow> {
        let mut rows: Vec<DraftRow> = self
            .drafts
            .iter()
            .map(|d| DraftRow {
                id: d.id.clone(),
                source_type: d.source_type.clone(),
                source_url: d.source_url.clone(),
                updated_at: d.updated_at,
                restore_label: DRAFT_RESTORE_LABEL,
                delete_label: DRAFT_DELETE_LABEL,
            })
            .collect();
        rows.sort_by_key(|r| std::cmp::Reverse(r.updated_at));
        rows
    }

    /// repository.get: 实体缺失或载荷解码失败 → None。
    pub fn snapshot(&self, id: &str) -> Option<JwImportDraftSnapshot> {
        self.drafts
            .iter()
            .find(|d| d.id == id)
            .and_then(|d| JwImportDraftCodec::from_json(&d.payload_json))
    }

    /// JwImportActivity.kt:656-705 恢复决策 (jw-1 restore_draft_config 消费)。
    pub fn restore(&self, id: &str) -> Option<RestoredDraftConfig> {
        self.snapshot(id).map(|s| restore_draft_config(&s))
    }

    /// JwImportActivity.kt:660-662: 恢复失败文案 = import_drafts_empty。
    pub fn restore_error(&self, id: &str) -> Option<&'static str> {
        self.snapshot(id).is_none().then_some(DRAFT_BOX_EMPTY)
    }

    /// 空态文案 (非空时无文案)。
    pub fn empty_message(&self) -> Option<&'static str> {
        self.is_empty().then_some(DRAFT_BOX_EMPTY)
    }
}
