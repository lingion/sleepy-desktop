//! `CoursesSource` 生产实现 (对位 `AndroidBeforeClassDataSource`,
//! widget/notification/CourseNotificationScheduler.kt:515-549, 基线
//! b356e2349)。
//!
//! - `resolveReminderTables` (:522-529) → [`ProductionCoursesSource::reminder_tables`]:
//!   `ReminderTableScope.resolveReminderTableScope` 先定范围 (桌面纯函数
//!   `resolve_reminder_table_scope`, 单点已对位), 再按 Android `hydratedWith`
//!   (`TimeTableEntity.kt`) 用当天日期水合作息 (`PeriodTable::effective_time_json`
//!   逐日生效段展开, core-5 单点真源)。
//! - `coursesForDay` (:531-532) → [`ProductionCoursesSource::courses_for_day`]:
//!   直接按 `day`(周一=1) 过滤, 对位 `repo.getCoursesByDayOnce(tableId, dayOfWeek)`
//!   (仓库层按天查询, 本结构体以内存快照代位, 批次 8 由调用方从真实仓库每次
//!   重新快照注入, 本批不接线仓库/main.rs)。
//! - `allCourseIds` (:534-537) → [`ProductionCoursesSource::all_course_ids`]:
//!   对位 `repo.getAllTables().flatMap { repo.getCourses(it.id) }.map { it.id }`,
//!   本结构体快照已是"全部表→全部课程", 直接拉平取 id, 不额外按提醒范围过滤
//!   (Android 源码此函数本身也不按 `resolveReminderTables` 过滤, 逐字对齐)。
//! - `courseDateForDate` (:539-540) → [`ProductionCoursesSource::course_date_for_date`]:
//!   对位 `HolidayTransferHelper.courseDateForDate`, 取数口径 = 该 `table_id`
//!   的全量调休记录 (`AppPrefs::get_holiday_transfers`, 与节假日提醒适配器
//!   同一份 prefs 读同一张表, 不另开第二份调休数据源), 判定本身用桌面已有
//!   纯函数 `reminder::course_date_for_date` (last-wins, 单点不重复实现)。
//! - `allowsReminder` (:542-544) → [`ProductionCoursesSource::allows_reminder`]:
//!   对位 `HolidayReminderPolicyAdapter.decide(ctx, date, tableId).allowReminder`,
//!   直接复用已并入本分支的 `host::holiday_reminder_adapter::decide_for_date`
//!   (`feat/holiday-reminder-adapter`), 不第二次实现节假日判定。
//!
//! 本文件不接 main.rs、不接真实 `Repo`/文件系统 prefs: 调用方 (批次 8) 负责
//! 从真实仓库/磁盘 prefs 构造出下面这些内存快照字段并定期重建实例; 本批
//! 验收只要求"用仓库同款内存结构(而非 Fake)构造小数据集验证纯逻辑正确"。

use std::cell::RefCell;
use std::collections::BTreeMap;

use chrono::NaiveDate;

use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_core::prefs::store::{AppPrefs, PrefsStore};

use crate::desktop::reminder::{
    course_date_for_date as pure_course_date_for_date, resolve_reminder_table_scope, CoursesSource,
};
use crate::host::holiday_fetch_pipeline::{FetchSpawner, HolidayFetchPipeline};
use crate::host::holiday_network::HolidayHttp;
use crate::host::holiday_reminder_adapter::decide_for_date;

/// 节假日判定所需的可变状态 (管线 + prefs), 与 [`ProductionCoursesSource`]
/// 其余字段分开, 用 `RefCell` 承接 `CoursesSource` trait 的 `&self` 签名
/// (trait 对位 Android `suspend fun`, 本身语义上允许发起副作用取数)。
struct HolidayState<H, Sp, S>
where
    H: HolidayHttp + Clone,
    Sp: FetchSpawner<H>,
    S: PrefsStore,
{
    pipeline: HolidayFetchPipeline<H, Sp>,
    prefs: AppPrefs<S>,
}

/// `CoursesSource` 生产实现: 持有一份课表/课程/作息表内存快照 + 节假日
/// 取数状态。快照由调用方 (批次 8) 从真实仓库取出后构造, 本结构体本身
/// 不做任何 I/O。
pub struct ProductionCoursesSource<H, Sp, S>
where
    H: HolidayHttp + Clone,
    Sp: FetchSpawner<H>,
    S: PrefsStore,
{
    tables: Vec<TimeTable>,
    selected_table_id: Option<i64>,
    courses: BTreeMap<i64, Vec<Course>>,
    period_tables: BTreeMap<i64, PeriodTable>,
    today: NaiveDate,
    holiday: RefCell<HolidayState<H, Sp, S>>,
}

impl<H, Sp, S> ProductionCoursesSource<H, Sp, S>
where
    H: HolidayHttp + Clone,
    Sp: FetchSpawner<H>,
    S: PrefsStore,
{
    /// `courses` 任意顺序均可 (各方法内部按 `table_id`/`day` 再过滤);
    /// `today` 对位 `LocalDate.now(AppClock)`, 由调用方 (批次 8) 注入生产
    /// `ProductionClock::today()`, 本结构体自身不持有时钟。
    pub fn new(
        tables: Vec<TimeTable>,
        courses: Vec<Course>,
        period_tables: Vec<PeriodTable>,
        selected_table_id: Option<i64>,
        today: NaiveDate,
        pipeline: HolidayFetchPipeline<H, Sp>,
        prefs: AppPrefs<S>,
    ) -> Self {
        let mut by_table: BTreeMap<i64, Vec<Course>> = BTreeMap::new();
        for course in courses {
            by_table.entry(course.table_id).or_default().push(course);
        }
        let periods = period_tables.into_iter().map(|p| (p.id, p)).collect();
        Self {
            tables,
            selected_table_id,
            courses: by_table,
            period_tables: periods,
            today,
            holiday: RefCell::new(HolidayState { pipeline, prefs }),
        }
    }

    fn hydrate(&self, table: TimeTable, date: NaiveDate) -> TimeTable {
        let period = table
            .period_table_id
            .and_then(|id| self.period_tables.get(&id));
        table.hydrated_with(period, date)
    }

    /// 批次 8 整改点 3: 按值取出内部节假日取数管线, 消耗 `self` (丢弃
    /// `prefs` 字段, 调用方重建时会单独重开一份新的 `prefs`)。接线层
    /// (main.rs) 每次重建课程来源快照时, 应该把旧快照这份已经带着内存/
    /// 磁盘缓存、`is_year_fetch_failed` 失败标记的管线原样移交给新快照
    /// (配 [`Self::set_holiday_pipeline`]), 而不是每次都新建一个空白
    /// `HolidayFetchPipeline`——否则缓存/失败标记全部清零, 等价于每次
    /// 重建都重新联网、失败后也会立刻无条件重试。
    pub fn into_holiday_pipeline(self) -> HolidayFetchPipeline<H, Sp> {
        self.holiday.into_inner().pipeline
    }

    /// 把一份 (通常是从旧快照 [`Self::into_holiday_pipeline`] 取出的)
    /// 管线原样换入, 替换掉构造时临时给的那一份; 只换管线, 不动 `prefs`
    /// (由构造参数单独注入)。
    pub fn set_holiday_pipeline(&mut self, pipeline: HolidayFetchPipeline<H, Sp>) {
        self.holiday.get_mut().pipeline = pipeline;
    }

    /// 批次 9: 读出内部节假日取数管线这份 `AppPrefs` 克隆副本里, 当前
    /// 已经写入的节假日年度磁盘缓存键值 (`host::holiday_cache` 的
    /// `holiday_entries_<year>` / `_loaded` 前缀, 由
    /// `host::holiday_fetch_pipeline::write_disk_cache` 写入)。这份克隆
    /// 只是 `main.rs::ReminderWiring::clone_prefs` 从正式 `AppPrefs` 整份
    /// 拷出的内存副本, 它自己 `persist()` 是空操作, 取数成功写进去的
    /// 磁盘缓存键永远不会落到正式偏好文件——接线层 (main.rs) 需要每帧把
    /// 这里读到的键值同步进正式 `AppPrefs`, 否则下一次重建/下一次启动
    /// 读到的仍是空缓存, 等价于每次都要重新联网。本方法只读, 不改动
    /// 自身任何状态, 也不触碰设置页自己那条独立的
    /// `ShellApp::holiday_pipeline`/`AppPrefs`。
    pub fn holiday_disk_cache_entries(
        &self,
    ) -> Vec<(String, sleepy_core::prefs::codec::PrefValue)> {
        self.holiday
            .borrow()
            .prefs
            .store()
            .all()
            .into_iter()
            .filter(|(key, _)| key.starts_with("holiday_entries_"))
            .collect()
    }
}

impl<H, Sp, S> CoursesSource for ProductionCoursesSource<H, Sp, S>
where
    H: HolidayHttp + Clone,
    Sp: FetchSpawner<H>,
    S: PrefsStore,
{
    fn reminder_tables(&self) -> Vec<TimeTable> {
        resolve_reminder_table_scope(&self.tables, self.selected_table_id)
            .into_iter()
            .filter(|t| t.reminder_enabled)
            .map(|t| self.hydrate(t, self.today))
            .collect()
    }

    fn courses_for_day(&self, table_id: i64, day_of_week: i32) -> Vec<Course> {
        self.courses
            .get(&table_id)
            .into_iter()
            .flatten()
            .filter(|c| c.day == day_of_week)
            .cloned()
            .collect()
    }

    fn all_course_ids(&self) -> Vec<i64> {
        self.courses.values().flatten().map(|c| c.id).collect()
    }

    fn course_date_for_date(&self, table_id: i64, date: NaiveDate) -> Option<NaiveDate> {
        let transfers = self
            .holiday
            .borrow_mut()
            .prefs
            .get_holiday_transfers(table_id);
        pure_course_date_for_date(date, &transfers)
    }

    fn allows_reminder(&self, table_id: i64, date: NaiveDate) -> bool {
        let mut state = self.holiday.borrow_mut();
        let HolidayState { pipeline, prefs } = &mut *state;
        decide_for_date(pipeline, prefs, date, table_id).allow_reminder
    }

    fn effective_time_json(&self, table: &TimeTable, date: NaiveDate) -> String {
        self.hydrate(table.clone(), date).time_json
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::holiday_network::{fetch_entries, FetchFailed, HolidayHttpError};
    use sleepy_core::prefs::holiday::HolidayTransferEntry;
    use sleepy_core::prefs::store::JsonFilePrefs;

    /// 不发真实网络请求: 固定传输层失败, 测试只关心缓存/内存快照路径
    /// (与 `host::holiday_reminder_adapter` 单测同款约定)。
    #[derive(Clone)]
    struct AlwaysFailHttp;

    impl HolidayHttp for AlwaysFailHttp {
        fn get(&self, _url: &str) -> Result<(u16, String), HolidayHttpError> {
            Err(HolidayHttpError)
        }
    }

    #[derive(Clone, Copy, Default)]
    struct ImmediateSpawner;

    impl<H: HolidayHttp> FetchSpawner<H> for ImmediateSpawner {
        fn spawn(
            &self,
            http: H,
            year: i32,
            on_done: Box<dyn FnOnce(Result<Vec<HolidayEntryAlias>, FetchFailed>) + Send>,
        ) {
            let result = fetch_entries(year, &http);
            on_done(result);
        }
    }

    use sleepy_core::prefs::holiday::HolidayEntry as HolidayEntryAlias;

    fn table(id: i64, reminder_enabled: bool, is_default: bool) -> TimeTable {
        TimeTable {
            id,
            name: format!("table-{id}"),
            start_date: "2026-09-01".to_string(),
            max_week: 20,
            nodes_per_day: 12,
            time_json: "[]".to_string(),
            color: "#000000".to_string(),
            is_default,
            smart_config_json: String::new(),
            created_at: 0,
            period_table_id: None,
            pre_bind_snapshot_json: String::new(),
            reminder_enabled,
            ..Default::default()
        }
    }

    fn course(id: i64, table_id: i64, day: i32) -> Course {
        Course {
            id,
            table_id,
            day,
            start_week: 1,
            end_week: 20,
            ..Default::default()
        }
    }

    fn pipeline() -> HolidayFetchPipeline<AlwaysFailHttp, ImmediateSpawner> {
        HolidayFetchPipeline::new(AlwaysFailHttp, ImmediateSpawner)
    }

    fn prefs() -> AppPrefs<JsonFilePrefs> {
        AppPrefs::new(JsonFilePrefs::in_memory())
    }

    /// 批次 8 整改点 3: 重建时移交旧快照的取数管线, 而不是新建一个空白
    /// 管线——失败标记 (`is_year_fetch_failed`) 应该原样跟着管线移动到
    /// 新快照, 不因为"重建"这件事本身被清零。
    #[test]
    fn rebuild_reuses_pipeline_instead_of_discarding_failure_state() {
        let today = NaiveDate::from_ymd_opt(2026, 10, 7).unwrap();
        let mut store_a = prefs();
        enable_holiday_rules(&mut store_a);
        let old_source = ProductionCoursesSource::new(
            vec![],
            vec![],
            Vec::new(),
            None,
            today,
            pipeline(),
            store_a,
        );
        // 触发一次取数并再调一次 (ImmediateSpawner 同步发起, 但结果经
        // 通道回投, 要等下一次任意管线方法调用的 `drain_results` 才落槽,
        // 与下面 `allows_reminder_defaults_to_true_without_holiday_data`
        // 测试同一套"连调两次"约定), 固定失败传输层必然落下失败标记。
        let _ = old_source.allows_reminder(1, today);
        let _ = old_source.allows_reminder(1, today);
        assert!(
            old_source
                .holiday
                .borrow()
                .pipeline
                .is_year_fetch_failed(2026),
            "固定失败传输层应该已经标记该年份取数失败"
        );

        // 批次 8 接线层的真实移交手法: 取出旧管线, 换入新快照。
        let moved_pipeline = old_source.into_holiday_pipeline();
        assert!(
            moved_pipeline.is_year_fetch_failed(2026),
            "移交出来的管线应该还带着原来的失败标记(同一个 cache 实例)"
        );
        let mut store_b = prefs();
        enable_holiday_rules(&mut store_b);
        let mut new_source = ProductionCoursesSource::new(
            vec![],
            vec![],
            Vec::new(),
            None,
            today,
            pipeline(), // 构造时的占位管线, 立刻被下面 set_holiday_pipeline 换掉。
            store_b,
        );
        new_source.set_holiday_pipeline(moved_pipeline);
        assert!(
            new_source
                .holiday
                .borrow()
                .pipeline
                .is_year_fetch_failed(2026),
            "新快照换入的应该是移交过来的那个带失败标记的管线, 不是新建的空白管线"
        );
    }

    fn enable_holiday_rules(prefs: &mut AppPrefs<JsonFilePrefs>) {
        prefs.set_holiday_reminder_rules_enabled(true);
        prefs.set_holiday_reminder_public_holiday_enabled(true);
        prefs.set_holiday_reminder_transfer_holiday_enabled(true);
        prefs.set_holiday_reminder_makeup_workday_enabled(true);
        prefs.set_holiday_reminder_ordinary_weekend_enabled(true);
    }

    fn source(
        tables: Vec<TimeTable>,
        courses: Vec<Course>,
        selected_table_id: Option<i64>,
        today: NaiveDate,
        prefs: AppPrefs<JsonFilePrefs>,
    ) -> ProductionCoursesSource<AlwaysFailHttp, ImmediateSpawner, JsonFilePrefs> {
        ProductionCoursesSource::new(
            tables,
            courses,
            Vec::new(),
            selected_table_id,
            today,
            pipeline(),
            prefs,
        )
    }

    /// `resolveReminderTableScope` 单选场景: 未自定义 (`reminder_override`
    /// 全空) 时只有被选中的表 `reminder_enabled`, 其余表即便自身字段为真
    /// 也在范围裁决后被关闭 (`resolve_reminder_table_scope` 既有语义),
    /// `reminder_tables()` 只回范围裁决后仍开启的表。
    #[test]
    fn reminder_tables_scopes_to_selected_table() {
        let today = NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
        let tables = vec![table(1, true, true), table(2, true, false)];
        let mut prefs = prefs();
        enable_holiday_rules(&mut prefs);
        let src = source(tables, Vec::new(), Some(1), today, prefs);

        let result = src.reminder_tables();

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].id, 1);
    }

    /// `coursesForDay` 按 `day` 过滤, 跨表课程互不污染。
    #[test]
    fn courses_for_day_filters_by_table_and_day() {
        let today = NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
        let tables = vec![table(1, true, true)];
        let courses = vec![course(10, 1, 1), course(11, 1, 2), course(12, 2, 1)];
        let mut prefs = prefs();
        enable_holiday_rules(&mut prefs);
        let src = source(tables, courses, Some(1), today, prefs);

        let monday = src.courses_for_day(1, 1);
        let other_table = src.courses_for_day(2, 1);

        assert_eq!(monday.len(), 1);
        assert_eq!(monday[0].id, 10);
        assert_eq!(other_table.len(), 1);
        assert_eq!(other_table[0].id, 12);
    }

    /// `allCourseIds` 拉平全部表的全部课程 id, 不按提醒范围过滤 (对位
    /// Android 源码本函数不调用 `resolveReminderTables`)。
    #[test]
    fn all_course_ids_flattens_every_table() {
        let today = NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
        let tables = vec![table(1, true, true), table(2, false, false)];
        let courses = vec![course(10, 1, 1), course(20, 2, 3)];
        let mut prefs = prefs();
        enable_holiday_rules(&mut prefs);
        let src = source(tables, courses, Some(1), today, prefs);

        let mut ids = src.all_course_ids();
        ids.sort();

        assert_eq!(ids, vec![10, 20]);
    }

    /// 调休反查: 补班日 (`target_date` 命中) 取课按 `source_date`。
    #[test]
    fn course_date_for_date_follows_makeup_transfer() {
        let today = NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
        let target = NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
        let src_date = NaiveDate::from_ymd_opt(2026, 9, 5).unwrap();
        let mut prefs = prefs();
        enable_holiday_rules(&mut prefs);
        prefs.set_holiday_transfers(
            1,
            vec![HolidayTransferEntry {
                source_date: src_date,
                target_date: target,
                segment_id: "seg-1".to_string(),
            }],
        );
        let src = source(
            vec![table(1, true, true)],
            Vec::new(),
            Some(1),
            today,
            prefs,
        );

        let result = src.course_date_for_date(1, target);

        assert_eq!(result, Some(src_date));
    }

    /// 放假日 (`source_date` 命中) 取课结果为 `None` (无课)。
    #[test]
    fn course_date_for_date_blocks_holiday_source_date() {
        let today = NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
        let target = NaiveDate::from_ymd_opt(2026, 9, 10).unwrap();
        let holiday_date = NaiveDate::from_ymd_opt(2026, 9, 8).unwrap();
        let mut prefs = prefs();
        enable_holiday_rules(&mut prefs);
        prefs.set_holiday_transfers(
            1,
            vec![HolidayTransferEntry {
                source_date: holiday_date,
                target_date: target,
                segment_id: "seg-1".to_string(),
            }],
        );
        let src = source(
            vec![table(1, true, true)],
            Vec::new(),
            Some(1),
            today,
            prefs,
        );

        let result = src.course_date_for_date(1, holiday_date);

        assert_eq!(result, None);
    }

    /// `allowsReminder` 无节假日数据 (管线固定拉取失败且无缓存) →
    /// `DataUnavailable` 恒放行, 对位节假日适配器单测同一场景, 这里只
    /// 验证本结构体正确转发到 `decide_for_date` (不重复实现判定逻辑)。
    #[test]
    fn allows_reminder_defaults_to_true_without_holiday_data() {
        let today = NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
        let mut prefs = prefs();
        enable_holiday_rules(&mut prefs);
        let src = source(
            vec![table(1, true, true)],
            Vec::new(),
            Some(1),
            today,
            prefs,
        );

        // 首次调用只发起后台拉取 (同步执行器, 但结果经通道回投, 要等下一次
        // 调用的 drain 才落槽), 对位适配器单测的两次调用约定。
        let _ = src.allows_reminder(1, today);
        let allowed = src.allows_reminder(1, today);

        assert!(allowed);
    }

    /// 固定成功的假传输层, 专供
    /// [`holiday_disk_cache_entries_reflects_successful_fetch`] 验证"取数
    /// 成功后能从这份内部克隆偏好里读出磁盘缓存键"这一步, 不关心具体
    /// 年份数据内容。
    #[derive(Clone)]
    struct AlwaysSucceedHttp;

    impl HolidayHttp for AlwaysSucceedHttp {
        fn get(&self, _url: &str) -> Result<(u16, String), HolidayHttpError> {
            Ok((
                200,
                r#"{"dates":[{"date":"2026-01-01","name":"元旦","type":"public_holiday"}]}"#
                    .to_string(),
            ))
        }
    }

    /// 批次 9①: 取数成功后, [`ProductionCoursesSource::holiday_disk_cache_entries`]
    /// 应该能读到落进内部克隆偏好的 `holiday_entries_<year>`/`_loaded`
    /// 这组键——main.rs 接线层正是靠这个方法把结果同步回正式偏好(本测试
    /// 只验证数据可读, 不测接线层本身, 那部分需要真实 `Repo`/sqlite,
    /// 不在本文件单测范围)。
    #[test]
    fn holiday_disk_cache_entries_reflects_successful_fetch() {
        let today = NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
        let mut prefs = prefs();
        enable_holiday_rules(&mut prefs);
        let success_pipeline = HolidayFetchPipeline::new(AlwaysSucceedHttp, ImmediateSpawner);
        let src = ProductionCoursesSource::new(
            vec![table(1, true, true)],
            Vec::new(),
            Vec::new(),
            Some(1),
            today,
            success_pipeline,
            prefs,
        );

        assert!(
            src.holiday_disk_cache_entries().is_empty(),
            "取数完成前不该凭空出现磁盘缓存键"
        );
        // 首次调用只发起后台拉取, 结果要等下一次调用的 drain 才落槽
        // (与本文件其它用例同一套"连调两次"约定)。
        let _ = src.allows_reminder(1, today);
        let _ = src.allows_reminder(1, today);

        let entries = src.holiday_disk_cache_entries();
        assert!(
            entries.iter().any(|(k, _)| k == "holiday_entries_2026"),
            "取数成功后应该能读到 2026 年的磁盘缓存键, 实际: {entries:?}"
        );
    }
}
