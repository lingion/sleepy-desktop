//! 六实体数据模型, 与安卓 v1.1.0 Room 实体逐字段对位。
//! 证据: CourseEntity.kt:13-204, TimeTableEntity.kt:13-79, PeriodTableEntity.kt:22-46,
//! ImportDraftEntity.kt:14-23, CalendarImportRecordEntity.kt:10-29, CourseColorEntity.kt:17-26。
//! 序列化字段名 = 安卓 DB 列名/WakeUp wire 名(camelCase), 保证格式互通。

use serde::{Deserialize, Serialize};

use crate::time_table::DEFAULT_TIME_JSON;

/// CourseEntity.kt:74，缺省时按每周上课处理。
pub const DEFAULT_TYPE: i32 = 0;

fn default_type() -> i32 {
    DEFAULT_TYPE
}

fn now_millis() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn default_time_json() -> String {
    DEFAULT_TIME_JSON.to_string()
}

fn default_color() -> String {
    "#FF6750A4".to_string()
}

fn default_max_week() -> i32 {
    20
}

fn default_nodes_per_day() -> i32 {
    12
}

fn default_true() -> bool {
    true
}

fn default_global_table_key() -> String {
    crate::model::CourseColor::GLOBAL_TABLE_KEY.to_string()
}

/// 课程行(CourseEntity.kt:25-129)。
/// `step` 恒为跨度(持续节数), 终点 = start_node + step - 1, 全仓一致(TimeTableUtils 契约)。
/// `own_time` 与 isIrregularTime 永远同值(CourseEntity.kt:96-98): 单字段存储 + 派生访问器防漂移。
/// DB 读路径取 ownTime 列(两列恒同值), 写路径把同一值写进两列(db::insert_course);
/// JSON wire 只序列化 ownTime, isIrregularTime 由消费端派生。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Course {
    #[serde(default)]
    pub id: i64,
    pub group_id: String,
    pub table_id: i64,
    pub course_name: String,
    #[serde(default)]
    pub teacher: String,
    #[serde(default)]
    pub room: String,
    #[serde(default)]
    pub note: String,
    /// 组级别名; 空串 = 处处显示原名。仅展示场景取用, 身份场景恒原名(CourseEntity.kt:47-52)。
    #[serde(default)]
    pub alias: String,
    /// 周几 1-7, 周一=1
    pub day: i32,
    /// 1-based; 边缘槽位可为 0/-1/N+1
    pub start_node: i32,
    /// 跨度(持续节数), 非终点
    pub step: i32,
    pub start_week: i32,
    pub end_week: i32,
    /// 0=每周 1=单 2=双 3=显式周集; 缺失默认 0(CourseEntity.kt:70-74)。
    /// 存 i32 而非枚举: 旧数据可能存非法 type, inWeek 防御性兜底不丢课。
    #[serde(rename = "type", default = "default_type")]
    pub week_type: i32,
    pub color: String,
    /// 0 GROUP / 1 AUTO(渲染时 golden angle 137.508°) / 2 CUSTOM(CourseEntity.kt:86-92)
    #[serde(default)]
    pub color_mode: i32,
    /// 与 isIrregularTime 永远同值; DB 层写两列同一值。
    #[serde(default)]
    pub own_time: bool,
    #[serde(default)]
    pub is_irregular_node: bool,
    #[serde(default)]
    pub start_time: String,
    #[serde(default)]
    pub end_time: String,
    #[serde(default)]
    pub credit: f32,
    #[serde(default)]
    pub level: i32,
    /// ISO 日期单次课, 绕过调休(CourseEntity.kt:122-123)
    #[serde(default)]
    pub fixed_date: Option<String>,
    /// type=3 显式周集, 逗号分隔升序; 空串 = 未设置沿用区间(CourseEntity.kt:125-129)
    #[serde(default)]
    pub selected_weeks: String,
}

impl Default for Course {
    fn default() -> Self {
        Self {
            id: 0,
            group_id: String::new(),
            table_id: 0,
            course_name: String::new(),
            teacher: String::new(),
            room: String::new(),
            note: String::new(),
            alias: String::new(),
            day: 1,
            start_node: 1,
            step: 1,
            start_week: 1,
            end_week: 1,
            week_type: DEFAULT_TYPE,
            color: default_color(),
            color_mode: 0,
            own_time: false,
            is_irregular_node: false,
            start_time: String::new(),
            end_time: String::new(),
            credit: 0.0,
            level: 0,
            fixed_date: None,
            selected_weeks: String::new(),
        }
    }
}

impl Course {
    /// ownTime == isIrregularTime 不变量: 派生, 永不独立存储(CourseEntity.kt:96-98)。
    pub fn is_irregular_time(&self) -> bool {
        self.own_time
    }

    /// 终点节次由跨度派生, 永不落库。
    pub fn end_node(&self) -> i32 {
        self.start_node + self.step - 1
    }

    /// 显式周集; 未设置或全部落在区间外 → None(CourseEntity.kt:131-136)。
    pub fn explicit_weeks(&self) -> Option<Vec<i32>> {
        let weeks = decode_selected_weeks(&self.selected_weeks)?;
        let filtered: Vec<i32> = weeks
            .into_iter()
            .filter(|w| *w >= self.start_week && *w <= self.end_week)
            .collect();
        if filtered.is_empty() {
            None
        } else {
            Some(filtered)
        }
    }

    /// 第 N 周是否上这门课(CourseEntity.kt:139-149):
    /// 先钳 [startWeek, endWeek]; type=3 且显式集非空以集合为准; 非法 type 防御性返回 true。
    pub fn in_week(&self, week: i32) -> bool {
        if week < self.start_week || week > self.end_week {
            return false;
        }
        if self.week_type == 3 {
            if let Some(weeks) = self.explicit_weeks() {
                return weeks.contains(&week);
            }
        }
        match self.week_type {
            1 => week % 2 == 1,
            2 => week % 2 == 0,
            _ => true, // 0 每周 / 3 无集合按区间 / 非法 type 兜底不丢课
        }
    }

    /// 渲染前归一化(CourseEntity.kt:178-185):
    /// isIrregularNode 直接返回(边缘槽位编号即网格位置, 禁按时间重映射);
    /// ownTime 课经 timeToNode 反算等效 startNode/step; 不可映射原样返回。
    pub fn normalize_node(&self, time_json: &str) -> Course {
        if self.is_irregular_node {
            return self.clone();
        }
        if !self.own_time || self.start_time.trim().is_empty() || self.end_time.trim().is_empty() {
            return self.clone();
        }
        let Some((start_node, step)) =
            crate::time_table::time_to_node(&self.start_time, &self.end_time, time_json)
        else {
            return self.clone();
        };
        let mut mapped = self.clone();
        mapped.start_node = start_node;
        mapped.step = step;
        mapped
    }
}

/// 颜色模式常量(CourseEntity.kt:189-193)。
pub mod course_color_mode {
    pub const GROUP: i32 = 0;
    pub const AUTO: i32 = 1;
    pub const CUSTOM: i32 = 2;
}

/// 把周集合编码为存储串: 去重、升序、逗号分隔, 滤 w>0; 空集合 → 空串(CourseEntity.kt:195-197)。
pub fn encode_selected_weeks(weeks: &[i32]) -> String {
    let mut sorted: Vec<i32> = weeks.iter().copied().filter(|w| *w > 0).collect();
    sorted.sort_unstable();
    sorted.dedup();
    sorted
        .iter()
        .map(i32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// 解码存储串为周集合(按首次出现顺序去重); 空或无有效项 → None(CourseEntity.kt:199-204)。
/// 逐项 trim 后按 Kotlin toIntOrNull 严格解析, w>0 才收。Kotlin `toSet()` 是
/// LinkedHashSet, 保留迭代顺序而非排序; 桌面不得额外升序排序(乱序重复输入的原始
/// 顺序必须保留, G14C-076)。
pub fn decode_selected_weeks(raw: &str) -> Option<Vec<i32>> {
    if raw.trim().is_empty() {
        return None;
    }
    let mut seen = std::collections::HashSet::new();
    let set: Vec<i32> = raw
        .split(',')
        .filter_map(|part| crate::format::kotlin_to_int(part.trim()).filter(|w| *w > 0))
        .filter(|w| seen.insert(*w))
        .collect();
    if set.is_empty() {
        None
    } else {
        Some(set)
    }
}

/// 课表行(TimeTableEntity.kt:14-79)。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeTable {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    /// 学期开始日期 yyyy-MM-dd
    #[serde(default)]
    pub start_date: String,
    #[serde(default = "default_max_week")]
    pub max_week: i32,
    #[serde(default = "default_nodes_per_day")]
    pub nodes_per_day: i32,
    #[serde(default = "default_time_json")]
    pub time_json: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default)]
    pub is_default: bool,
    /// 空串 = 手动模式(timeJson)
    #[serde(default)]
    pub smart_config_json: String,
    #[serde(default = "now_millis")]
    pub created_at: i64,
    /// 单向指向 period_tables.id; null = 未绑定(用兼容列)。一作息表可被多课表引用。
    #[serde(default)]
    pub period_table_id: Option<i64>,
    /// 首绑写入一次的 {t,n,s} 三元组快照, 换绑不刷新, 解绑恢复(TimeTableEntity.kt:55-61)。
    #[serde(default)]
    pub pre_bind_snapshot_json: String,
    #[serde(default = "default_true")]
    pub reminder_enabled: bool,
    /// None = 无手动选择; 三态语义(TimeTableEntity.kt:69-70)。
    #[serde(default)]
    pub reminder_override: Option<bool>,
    #[serde(default)]
    pub import_source_json: String,
    #[serde(default)]
    pub jw_school_source_json: String,
    #[serde(default)]
    pub jw_school_source_verified: bool,
}

impl Default for TimeTable {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            start_date: String::new(),
            max_week: default_max_week(),
            nodes_per_day: default_nodes_per_day(),
            time_json: default_time_json(),
            color: default_color(),
            is_default: false,
            smart_config_json: String::new(),
            created_at: now_millis(),
            period_table_id: None,
            pre_bind_snapshot_json: String::new(),
            reminder_enabled: true,
            reminder_override: None,
            import_source_json: String::new(),
            jw_school_source_json: String::new(),
            jw_school_source_verified: false,
        }
    }
}

impl TimeTable {
    /// issue#40 有效时间表水合(TimeTableEntity.kt:89-94): 绑定存在 →
    /// nodesPerDay/timeJson(按日 effectiveTimeJson)/smartConfigJson 以所绑
    /// periodTable 覆盖; 未绑定或 None → 原样返回(读兼容列)。
    /// 课程行 startNode/step 不因水合而变。
    pub fn hydrated_with(
        &self,
        period_table: Option<&PeriodTable>,
        date: chrono::NaiveDate,
    ) -> TimeTable {
        match period_table {
            None => self.clone(),
            Some(p) => TimeTable {
                nodes_per_day: p.nodes_per_day,
                time_json: p.effective_time_json(date),
                smart_config_json: p.smart_config_json.clone(),
                ..self.clone()
            },
        }
    }

    /// C2 首绑快照(TimeTableEntity.kt:101-109): 兼容列不变, 只写 periodTableId
    /// 并把绑定前 {t,n,s} 三元组存进快照列。键序 = 插入序 t,n,s。
    pub fn snapshot_for_bind(&self, target_id: i64) -> TimeTable {
        TimeTable {
            period_table_id: Some(target_id),
            pre_bind_snapshot_json: format!(
                "{{\"t\":{},\"n\":{},\"s\":{}}}",
                serde_json::to_string(&self.time_json).unwrap(),
                self.nodes_per_day,
                serde_json::to_string(&self.smart_config_json).unwrap()
            ),
            ..self.clone()
        }
    }

    /// C2 解绑(TimeTableEntity.kt:116-127): 快照存在则恢复绑定前兼容列再清空;
    /// 快照缺失(空白/损坏/非对象)按原样解绑, 兼容列保持绑定期间最后一次已知值。
    /// 字段回退 = org.json optInt("n")/optString("t"/"s") 逐字段。
    pub fn restored_for_unbind(&self) -> TimeTable {
        // 基线 runCatching { JSONObject(preBindSnapshotJson) }: 安卓 API35 构造
        // 词法(拒对象尾逗号/NaN/Inf, 尾部垃圾容忍), LinkedHashMap 插入序。
        let snapshot = if crate::format::kotlin_is_blank(&self.pre_bind_snapshot_json) {
            None
        } else {
            crate::wakeup::compat::orgjson::android_object_construct(&self.pre_bind_snapshot_json)
        };
        let Some((snapshot, order)) = snapshot else {
            return TimeTable {
                period_table_id: None,
                pre_bind_snapshot_json: String::new(),
                ..self.clone()
            };
        };
        // optString(key, fallback) 安卓 API35 口径: 缺失才 fallback,
        // 显式 null → "null"(JVM 测试面才把 null 折 fallback);
        // 容器 → toString 插入序紧凑文本(vts-fold 保序)。
        let opt_string = |key: &str, fallback: &str| match snapshot.get(key) {
            None => fallback.to_string(),
            Some(_) => crate::wakeup::compat::orgjson::opt_string_ordered(&snapshot, &order, key),
        };
        let nodes = match snapshot.get("n") {
            Some(serde_json::Value::Number(n)) => n
                .as_i64()
                .map(|i| i as i32)
                .unwrap_or_else(|| n.as_f64().map(|f| f as i32).unwrap_or(self.nodes_per_day)),
            Some(serde_json::Value::String(s)) => {
                crate::format::kotlin_to_int(s).unwrap_or(self.nodes_per_day)
            }
            _ => self.nodes_per_day,
        };
        TimeTable {
            period_table_id: None,
            nodes_per_day: nodes,
            time_json: opt_string("t", &self.time_json),
            smart_config_json: opt_string("s", &self.smart_config_json),
            pre_bind_snapshot_json: String::new(),
            ..self.clone()
        }
    }
}

/// 独立时间节次表(PeriodTableEntity.kt:22-46)。
/// combo 夏令冬令解析(EffectivePeriodResolver)归 core-5; 本切片只存列与默认值。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodTable {
    #[serde(default)]
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_nodes_per_day")]
    pub nodes_per_day: i32,
    #[serde(default = "default_time_json")]
    pub time_json: String,
    #[serde(default)]
    pub smart_config_json: String,
    /// 空串 = 无组合, base 作息适用。
    #[serde(default)]
    pub combo_schedule_json: String,
    #[serde(default = "now_millis")]
    pub created_at: i64,
    #[serde(default = "now_millis")]
    pub updated_at: i64,
}

impl PeriodTable {
    /// effectiveTimeJson(PeriodTableEntity.kt:48-55): combo 非空白则按日解析;
    /// 解析失败只可能是损坏存量数据 — 回退 base timeJson(缺陷保留, Log.w 归壳层)。
    pub fn effective_time_json(&self, date: chrono::NaiveDate) -> String {
        if crate::format::kotlin_is_blank(&self.combo_schedule_json) {
            return self.time_json.clone();
        }
        crate::effective_period::resolve(&self.time_json, &self.combo_schedule_json, date)
            .unwrap_or_else(|_| self.time_json.clone())
    }
}

impl Default for PeriodTable {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            nodes_per_day: default_nodes_per_day(),
            time_json: default_time_json(),
            smart_config_json: String::new(),
            combo_schedule_json: String::new(),
            created_at: now_millis(),
            updated_at: now_millis(),
        }
    }
}

/// 导入草稿(ImportDraftEntity.kt:14-23)。id 由导入流显式给出, 幂等重试。
/// payloadJson 对 DB 层不透明, 契约演进免迁移。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportDraft {
    pub id: String,
    #[serde(default)]
    pub source_type: String,
    #[serde(default)]
    pub source_url: String,
    pub payload_json: String,
    pub created_at: i64,
    pub updated_at: i64,
}

/// 日历导入记录(CalendarImportRecordEntity.kt:10-29)。只记 Sleepy 自建日历事件防重复同步。
/// 唯一索引 (tableId, courseId, eventDate, calendarId)。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarImportRecord {
    #[serde(default)]
    pub id: i64,
    pub table_id: i64,
    pub course_id: i64,
    pub event_date: String,
    pub calendar_id: i64,
    pub event_id: i64,
    pub batch_id: String,
    pub fingerprint: String,
    pub alarm_requested: bool,
    #[serde(default)]
    pub created_at: i64,
}

/// 课程持久色相(CourseColorEntity.kt:17-26)。hue 绑 groupId 跨导入/改名稳定。
/// tableKey 现阶段恒 "__global__", 主键保留每表配色维度。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CourseColor {
    #[serde(default = "default_global_table_key")]
    pub table_key: String,
    pub group_id: String,
    pub hue: f32,
}

impl Default for CourseColor {
    fn default() -> Self {
        Self {
            table_key: Self::GLOBAL_TABLE_KEY.to_string(),
            group_id: String::new(),
            hue: 0.0,
        }
    }
}

impl CourseColor {
    pub const GLOBAL_TABLE_KEY: &'static str = "__global__";
}
