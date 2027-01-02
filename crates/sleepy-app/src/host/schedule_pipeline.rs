//! host-runtime 义务 11 (数据管线之课表状态机): ScheduleViewModel 宿主装配。
//! 冻结基线 b356e2349 ScheduleViewModel.kt (ui/screen/schedule):
//! - :40-88 ScheduleState/displayMaxWeek/withWeekRange/effectiveCurrentTable/
//!   effectiveRenderTimeJson/currentWeekCourses。
//! - :345-394 loadTables: 空表清选中+clearCurrentTableId; !manualSelectDone &&
//!   pref 命中 → pref; 否则 resolveSelectedTableId; changed → 周语境复位;
//!   withWeekRange(tables, getHolidayTransfers(targetId))。
//! - :397-465 loadCourses: hydratedWith(periodTable) → WeekDisplayResolver.resolve
//!   双开关(schedule/today) → currentWeek=actualWeek?:1; selectedWeek 三分支
//!   (v7.10.16s 手动周保持); nodesPerDay=table?:12。
//! - :469-489 selectTable: manualSelectDone + setCurrentTableId + 周语境复位 +
//!   loadCourses + repo.setDefault(失败静默, 基线 try/catch)。
//! - :719-724 changeWeek: 越界拒绝, 命中 → selectedWeek + weekSelectionManual。
//!   SchedulePresentationCache.kt:112-148 weekGreyDays: startDate blank 空集;
//!   双灰开关全关空集; dateOfWeek(1..7) → HolidayManager.fastComputeGreyDays。
//!   HolidayManager.kt:59-104 getCachedYearEntries: holiday_entries_<year> +
//!   _loaded 同文件缓存, 只读缓存零网络(网络刷新归 CI 平台面)。
//!   基线协程流折算: loadTables/loadCourses 拆为宿主显式两步(单线程等价,
//!   main.rs 帧循环先 load_tables 再 load_courses), 语义分支逐条对位。

use std::collections::{BTreeMap, BTreeSet, HashMap};

use chrono::{Datelike, NaiveDateTime};
use sleepy_core::date_utils::{current_week, date_of_week, semester_status, SemesterStatus};
use sleepy_core::holiday_manager::fast_compute_grey_days;
use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_core::prefs::holiday::HolidayTransferEntry;
use sleepy_core::prefs::store::{AppPrefs, PrefsStore};
use sleepy_core::time_table::sanitize_time_json_for_display;

use crate::host::holiday_fetch_pipeline::{FetchSpawner, HolidayFetchPipeline};
use crate::host::holiday_network::HolidayHttp;
use crate::host::repo::{resolve_selected_table_id, Repo};
use crate::render::pages::ScheduleCardStyle;
use crate::screens::mine::model::MineCourse;
use crate::widgets::week_display::{self, NearestBusyDayTrigger, WeekDisplayContext};

/// ScheduleState 宿主对位(对话框/错误字段归详情弹层批, 此处只装数据域)。
#[derive(Debug, Clone)]
pub struct SchedulePipeline {
    tables: Vec<TimeTable>,
    selected_table_id: Option<i64>,
    courses: Vec<Course>,
    current_week: i32,
    selected_week: i32,
    week_display_context: Option<WeekDisplayContext>,
    today_display_context: Option<WeekDisplayContext>,
    week_selection_manual: bool,
    initial_week_settled: bool,
    nodes_per_day: i32,
    effective_period_table: Option<PeriodTable>,
    transfers: Vec<HolidayTransferEntry>,
    manual_select_done: bool,
    effective_current_table: Option<TimeTable>,
    /// 修复轮 1 F5: VM 层 WidgetUpdater.notifyDataChanged 请求计数
    /// (:461 loadCourses 发射面/:488 selectTable/:527 duplicateTable 消费点),
    /// 形态沿用 backup_chain.refresh_widgets_requests 先例, 平台批消费。
    refresh_widgets_requests: usize,
}

impl Default for SchedulePipeline {
    fn default() -> Self {
        Self {
            tables: Vec::new(),
            selected_table_id: None,
            courses: Vec::new(),
            current_week: 1,
            selected_week: 1,
            week_display_context: None,
            today_display_context: None,
            week_selection_manual: false,
            initial_week_settled: false,
            nodes_per_day: 12,
            effective_period_table: None,
            transfers: Vec::new(),
            manual_select_done: false,
            effective_current_table: None,
            refresh_widgets_requests: 0,
        }
    }
}

impl SchedulePipeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn tables(&self) -> &[TimeTable] {
        &self.tables
    }

    /// 修复轮 1 F5: 小组件刷新请求累计数(平台批取走消费, 形态同 backup_chain)。
    pub fn refresh_widgets_requests(&self) -> usize {
        self.refresh_widgets_requests
    }

    /// VM 层 notifyDataChanged 对位: 请求计数 +1。宿主消费点
    /// (duplicateTable :527 → confirm_copy)亦经此单点。
    pub fn request_widgets_refresh(&mut self) {
        self.refresh_widgets_requests += 1;
    }

    /// course-edit 修复轮 1: manualSelectDone 只读面(宿主不变量锁消费)。
    pub fn manual_select_done(&self) -> bool {
        self.manual_select_done
    }

    /// ScheduleViewModel.deleteTable(:694-699) 第二行: `manualSelectDone = false` —
    /// 常规删表后选中态交回 loadTables 流按 prefs/default 自动解析;
    /// 不 selectTable 不 setDefault(回退选表只属 discardNewTableAndAwait :707-717)。
    pub fn reset_manual_selection(&mut self) {
        self.manual_select_done = false;
    }

    pub fn selected_table_id(&self) -> Option<i64> {
        self.selected_table_id
    }

    pub fn courses(&self) -> &[Course] {
        &self.courses
    }

    pub fn current_week(&self) -> i32 {
        self.current_week
    }

    pub fn selected_week(&self) -> i32 {
        self.selected_week
    }

    pub fn week_display_context(&self) -> Option<&WeekDisplayContext> {
        self.week_display_context.as_ref()
    }

    pub fn today_display_context(&self) -> Option<&WeekDisplayContext> {
        self.today_display_context.as_ref()
    }

    pub fn week_selection_manual(&self) -> bool {
        self.week_selection_manual
    }

    pub fn initial_week_settled(&self) -> bool {
        self.initial_week_settled
    }

    pub fn nodes_per_day(&self) -> i32 {
        self.nodes_per_day
    }

    pub fn transfers(&self) -> &[HolidayTransferEntry] {
        &self.transfers
    }

    /// 调休映射写入后重读缓存(对位 Android `saveTransfer` 写入 AppPrefs 后,
    /// `transfers` 状态源自同一 StateFlow 自动重组; 桌面无响应式状态,
    /// 由调用方(parity100 批次E)写入 prefs 后显式调用本方法同步, 不改变
    /// 落槽语义, 只补发射口径的桌面等价形状)。
    pub fn refresh_transfers<S: PrefsStore>(&mut self, prefs: &mut AppPrefs<S>) {
        if let Some(id) = self.selected_table_id {
            self.transfers = prefs.get_holiday_transfers(id);
        }
    }

    pub fn effective_period_table(&self) -> Option<&PeriodTable> {
        self.effective_period_table.as_ref()
    }

    /// 原始行(库内数据, timeJson 兼容列可能过期)。
    pub fn current_table(&self) -> Option<&TimeTable> {
        self.tables
            .iter()
            .find(|t| Some(t.id) == self.selected_table_id)
    }

    /// issue#40 水合后的当前表(loadCourses 时按当日水合)。
    pub fn effective_current_table(&self) -> Option<&TimeTable> {
        self.effective_current_table.as_ref()
    }

    /// effectiveTableFor(date): 指定日期的有效时间表。
    pub fn effective_table_for(&self, date: chrono::NaiveDate) -> Option<TimeTable> {
        self.current_table()
            .map(|t| t.hydrated_with(self.effective_period_table.as_ref(), date))
    }

    /// effectiveRenderTimeJson(:98-100): 水合表 timeJson → 展示消毒。
    pub fn effective_render_time_json(&self) -> Option<String> {
        self.effective_current_table
            .as_ref()
            .map(|t| sanitize_time_json_for_display(&t.time_json))
    }

    /// displayMaxWeek(:73-78): 在学期内调休的目标周扩张; 无表 20。
    pub fn display_max_week(&self) -> i32 {
        match self.current_table() {
            None => 20,
            Some(table) => {
                let transfer_max = self
                    .transfers
                    .iter()
                    .filter(|t| {
                        semester_status(&table.start_date, table.max_week, t.source_date)
                            == SemesterStatus::InRange
                    })
                    .map(|t| current_week(&table.start_date, t.target_date))
                    .max()
                    .unwrap_or(table.max_week);
                1.max(table.max_week).max(transfer_max)
            }
        }
    }

    /// withWeekRange(:80-88): selectedWeek coerceIn(1, displayMaxWeek)。
    fn clamp_week_range(&mut self) {
        self.selected_week = self.selected_week.clamp(1, self.display_max_week());
    }

    /// currentWeekCourses(:62-68): inWeek 过滤, 渲染 tj 存在才 normalizeNode。
    pub fn current_week_courses(&self) -> Vec<Course> {
        let list: Vec<Course> = self
            .courses
            .iter()
            .filter(|c| c.in_week(self.selected_week))
            .cloned()
            .collect();
        match self.effective_render_time_json() {
            None => list,
            Some(tj) => list.iter().map(|c| c.normalize_node(&tj)).collect(),
        }
    }

    /// loadTables(:345-394) 的表发射分支(课程流由宿主接 load_courses)。
    pub fn load_tables<S: PrefsStore, F: Fn() -> i64 + Clone>(&mut self, repo: &mut Repo<S, F>) {
        let tables = repo.get_all_tables();
        if tables.is_empty() {
            // 没有课表就老实空着, 不强行造占位表。
            repo.prefs_mut().clear_current_table_id();
            self.tables = Vec::new();
            self.selected_table_id = None;
            self.week_display_context = None;
            self.week_selection_manual = false;
            return;
        }
        let pref_table_id = repo.prefs().get_current_table_id();
        let previous_default = self.tables.iter().find(|t| t.is_default).map(|t| t.id);
        let target_id = if !self.manual_select_done
            && pref_table_id.is_some()
            && tables.iter().any(|t| Some(t.id) == pref_table_id)
        {
            pref_table_id
        } else {
            resolve_selected_table_id(
                &tables,
                self.selected_table_id,
                previous_default,
                self.manual_select_done,
            )
        };
        let Some(target_id) = target_id else { return };
        let changed = self.selected_table_id != Some(target_id);
        self.tables = tables;
        self.selected_table_id = Some(target_id);
        if changed {
            self.initial_week_settled = false;
            self.week_selection_manual = false;
            self.week_display_context = None;
        }
        self.transfers = repo.prefs_mut().get_holiday_transfers(target_id);
        self.clamp_week_range();
    }

    /// WeekDisplayResolver.resolve 双开关(课表页/今日页触发语义各一次)的共用
    /// 点(ScheduleViewModel.kt:397-465): load_courses 与 refresh_week_display
    /// 共用, 入参顺序/字段源与原两处调用逐一对齐, 不分叉实现。
    fn resolve_week_display_pair<S: PrefsStore>(
        table: &TimeTable,
        now: NaiveDateTime,
        courses: &[Course],
        transfers: &[HolidayTransferEntry],
        prefs: &AppPrefs<S>,
        trigger: NearestBusyDayTrigger,
    ) -> (WeekDisplayContext, WeekDisplayContext) {
        let display_context = week_display::resolve(
            &table.start_date,
            table.max_week,
            now,
            courses,
            &table.time_json,
            prefs.is_nearest_busy_day_enabled_for_schedule(),
            transfers,
            trigger,
        );
        let today_context = week_display::resolve(
            &table.start_date,
            table.max_week,
            now,
            courses,
            &table.time_json,
            prefs.is_nearest_busy_day_enabled_for_today(),
            transfers,
            trigger,
        );
        (display_context, today_context)
    }

    /// loadCourses(:397-465) 的课程+时间表合并发射分支。
    pub fn load_courses<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        repo: &mut Repo<S, F>,
        now: NaiveDateTime,
    ) {
        let Some(table_id) = self.selected_table_id else {
            return;
        };
        let courses = repo.get_courses(table_id);
        let raw_table = self.tables.iter().find(|t| t.id == table_id);
        let period_table = raw_table
            .and_then(|t| t.period_table_id)
            .and_then(|pid| repo.get_period(pid));
        // 水合: 绑定存在时 nodesPerDay/timeJson/smartConfigJson 以时间节次表为准。
        let table = raw_table.map(|t| t.hydrated_with(period_table.as_ref(), now.date()));
        let trigger = if repo.prefs().is_nearest_busy_day_empty_day_trigger() {
            NearestBusyDayTrigger::EmptyDay
        } else {
            NearestBusyDayTrigger::AfterClasses
        };
        let (display_context, today_context) = match table.as_ref() {
            Some(t) => {
                let (display, today) = Self::resolve_week_display_pair(
                    t,
                    now,
                    &courses,
                    &self.transfers,
                    repo.prefs(),
                    trigger,
                );
                (Some(display), Some(today))
            }
            None => (None, None),
        };
        let week = display_context.as_ref().map(|c| c.actual_week).unwrap_or(1);
        // v7.10.16s: 只更新真实周; 首次加载/非手动仍落 targetWeek, 手动保持。
        self.selected_week = if !self.initial_week_settled || !self.week_selection_manual {
            display_context
                .as_ref()
                .map(|c| c.target_week)
                .unwrap_or(week)
        } else {
            self.selected_week
        };
        self.courses = courses;
        self.current_week = week;
        self.week_display_context = display_context;
        self.today_display_context = today_context;
        self.initial_week_settled = true;
        self.nodes_per_day = table.as_ref().map(|t| t.nodes_per_day).unwrap_or(12);
        self.effective_period_table = period_table;
        self.effective_current_table = table;
        // :459-464 课程数据变更后刷新所有 widget(每次发射各一次)。
        self.request_widgets_refresh();
    }

    /// ScheduleViewModel.kt:726-767 recalculateWeekDisplay 等价:
    /// ScheduleScreen.kt:170-179/TodayScreen.kt:69-82,233-246 进页+回前台
    /// 时按当前时间重算周显示, 用已有课程/课表, 不重查课程、不发
    /// request_widgets_refresh(安卓同一处不发 WidgetUpdater 事件)。没有
    /// effective_current_table(未选表/表已删)直接返回。
    pub fn refresh_week_display<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        repo: &Repo<S, F>,
        now: NaiveDateTime,
    ) {
        let Some(table) = self.effective_current_table.clone() else {
            return;
        };
        let trigger = if repo.prefs().is_nearest_busy_day_empty_day_trigger() {
            NearestBusyDayTrigger::EmptyDay
        } else {
            NearestBusyDayTrigger::AfterClasses
        };
        let (display_context, today_context) = Self::resolve_week_display_pair(
            &table,
            now,
            &self.courses,
            &self.transfers,
            repo.prefs(),
            trigger,
        );
        self.current_week = display_context.actual_week;
        self.selected_week = if self.week_selection_manual {
            self.selected_week
        } else {
            display_context.target_week
        };
        self.week_display_context = Some(display_context);
        self.today_display_context = Some(today_context);
    }

    /// selectTable(:469-489): 切表 = 新学期语境 + prefs 写入 + isDefault 同步。
    pub fn select_table<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        repo: &mut Repo<S, F>,
        id: i64,
        now: NaiveDateTime,
    ) {
        self.manual_select_done = true;
        repo.prefs_mut().set_current_table_id(id);
        self.selected_table_id = Some(id);
        self.initial_week_settled = false;
        self.week_selection_manual = false;
        self.week_display_context = None;
        self.transfers = repo.prefs_mut().get_holiday_transfers(id);
        self.clamp_week_range();
        self.load_courses(repo, now);
        // 基线 try/catch 静默: setDefault 失败不阻断切表。
        let _ = repo.set_default(id);
        // :486-488 setDefault 成功后再通知(链合计三次: :461 + repo :512 + 此处)。
        // 桌面 set_default 恒 Ok, 通知无条件对位成功路径。
        self.request_widgets_refresh();
    }

    /// undoLastChange(:773-777): restoreLastSnapshot 成功 →
    /// manualSelectDone=false(选中态交回 default 表), 宿主重跑装载链。
    pub fn undo_last_change<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        repo: &mut Repo<S, F>,
        now: NaiveDateTime,
    ) -> bool {
        let ok = repo.restore_last_snapshot();
        if ok {
            self.manual_select_done = false;
            self.load_tables(repo);
            self.load_courses(repo, now);
        }
        ok
    }

    /// redoLastUndo(:783-787): 取消最近一次撤回, 成功同 reset manual。
    pub fn redo_last_undo<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &mut self,
        repo: &mut Repo<S, F>,
        now: NaiveDateTime,
    ) -> bool {
        let ok = repo.redo_last_undo();
        if ok {
            self.manual_select_done = false;
            self.load_tables(repo);
            self.load_courses(repo, now);
        }
        ok
    }

    /// changeWeek(:719-724): 防呆下限 1 上限 displayMaxWeek。
    pub fn change_week(&mut self, week: i32) -> bool {
        if week < 1 || week > self.display_max_week() {
            return false;
        }
        self.selected_week = week;
        self.week_selection_manual = true;
        true
    }

    /// SchedulePresentationCache.buildWeekCourses(:51-70): 有表 → 按日
    /// coursesForDate(dateOfWeek) 投影 + copy(day=列日) + 按日作息 normalizeNode
    /// (组合季节作息按周内实际日期解析); 无表 → inWeek 过滤 +
    /// effectiveCurrentTable.timeJson normalize(未 sanitize, 按实码)。
    pub fn week_courses<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &self,
        _repo: &mut Repo<S, F>,
        week: i32,
    ) -> Vec<Course> {
        match self.current_table() {
            None => {
                let tj = self
                    .effective_current_table
                    .as_ref()
                    .map(|t| t.time_json.clone());
                self.courses
                    .iter()
                    .filter(|c| c.in_week(week))
                    .map(|c| match &tj {
                        Some(tj) => c.normalize_node(tj),
                        None => c.clone(),
                    })
                    .collect()
            }
            Some(table) => {
                let mut out = Vec::new();
                for day in 1..=7 {
                    let date = date_of_week(&table.start_date, week, day);
                    let tj = self.effective_table_for(date).map(|t| t.time_json);
                    for course in week_display::courses_for_date(
                        date,
                        &table.start_date,
                        table.max_week,
                        &self.courses,
                        &self.transfers,
                    ) {
                        let projected = Course { day, ..course };
                        out.push(match &tj {
                            Some(tj) => projected.normalize_node(tj),
                            None => projected,
                        });
                    }
                }
                out
            }
        }
    }

    /// TodayScreen.kt:83-101 输入装配: todayDisplayContext + renderTj
    /// (effectiveTableFor(displayDate) sanitize, 回退 effectiveCurrentTable
    /// 未 sanitize)。displayDate 三分支与 nearestTarget 判定同 build_today_view_model。
    pub fn today_input<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &self,
        repo: &mut Repo<S, F>,
        today: chrono::NaiveDate,
        show_today_override: bool,
    ) -> crate::screens::today::model::TodayInput {
        use crate::screens::today::model::TodayInput;
        use crate::widgets::models::WeekDisplayStatus;
        let ctx = self.today_display_context.as_ref();
        let nearest_target = ctx
            .filter(|c| c.status == WeekDisplayStatus::NearestBusyDay && c.today == today)
            .map(|c| c.target_date);
        let display_date = match nearest_target {
            Some(target) if !show_today_override => target,
            _ => today,
        };
        let render_tj = self
            .effective_table_for(display_date)
            .map(|t| sanitize_time_json_for_display(&t.time_json))
            .or_else(|| {
                self.effective_current_table
                    .as_ref()
                    .map(|t| t.time_json.clone())
            });
        let trigger = if repo.prefs().is_nearest_busy_day_empty_day_trigger() {
            NearestBusyDayTrigger::EmptyDay
        } else {
            NearestBusyDayTrigger::AfterClasses
        };
        TodayInput {
            today,
            current_table: self.current_table().cloned(),
            current_week: self.current_week,
            courses: self.courses.clone(),
            transfers: self.transfers.clone(),
            time_json: render_tj,
            week_display: self.today_display_context.clone(),
            show_today_override,
            trigger,
        }
    }

    /// MineScreen.kt:147-156 StatsCard 输入装配: tableCount=tables.size,
    /// courseCount=当前表 courses distinctBy, periodTableCount=periodTables.size。
    #[allow(clippy::too_many_arguments)]
    pub fn mine_input<S: PrefsStore, F: Fn() -> i64 + Clone>(
        &self,
        repo: &mut Repo<S, F>,
        liquid_glass: bool,
        start_view: String,
        version_name: String,
        update_notice_visible: bool,
    ) -> crate::screens::mine::model::MineInput {
        use crate::screens::mine::model::MineInput;
        MineInput {
            table_count: self.tables.len(),
            courses: mine_input_courses(&self.courses),
            period_table_count: repo.get_all_period_tables().len(),
            liquid_glass,
            start_view,
            reminder_enabled: repo.prefs().is_reminder_enabled(),
            language: repo.prefs().get_language(),
            // D6: 更新提醒可见态由宿主 UpdateNoticeHost 注入(基线 UpdateNotifier.noticeVisible)。
            update_notice_visible,
            version_name,
        }
    }

    /// SchedulePresentationCache.weekGreyDays(:112-148)。
    /// 批次D: 年份数据改经节假日取数管线(`HolidayFetchPipeline::get_year_entries`,
    /// 对位 `HolidayManager.getYearEntries` 全链路——内存→磁盘→网络, 对位
    /// `HolidayManager.kt:200-213`), 不再止步于磁盘只读分支(此前实现对位
    /// `getCachedYearEntries` :97-104, 缺失网络兜底一环, 已在
    /// plan_HOLIDAY_DATA.md "缺失一" 记录), 课表灰显/调休由此真正拿到网络
    /// 数据而非永远空的磁盘缓存。
    pub fn week_grey_days<S: PrefsStore, F: Fn() -> i64 + Clone, H, Sp>(
        &self,
        repo: &mut Repo<S, F>,
        holiday_pipeline: &mut HolidayFetchPipeline<H, Sp>,
        week: i32,
    ) -> BTreeSet<i32>
    where
        H: HolidayHttp + Clone,
        Sp: FetchSpawner<H>,
    {
        let start_date = self.current_table().map(|t| t.start_date.clone());
        let Some(start_date) = start_date else {
            return BTreeSet::new();
        };
        if sleepy_core::format::kotlin_is_blank(&start_date) {
            return BTreeSet::new();
        }
        let grey_holiday = repo.prefs().is_holiday_grey_holiday();
        let grey_weekend = repo.prefs().is_holiday_grey_weekend();
        if !grey_holiday && !grey_weekend {
            return BTreeSet::new();
        }
        let ignore_workday = repo.prefs().is_holiday_ignore_workday();
        let ranges = repo.prefs_mut().get_holiday_ranges();
        let table_id = self
            .effective_current_table
            .as_ref()
            .or_else(|| self.current_table())
            .map(|t| t.id);
        let mut dates_by_day = BTreeMap::new();
        for day in 1..=7 {
            dates_by_day.insert(day, date_of_week(&start_date, week, day));
        }
        let mut year_entries = BTreeMap::new();
        for year in dates_by_day.values().map(|d| d.year()) {
            year_entries
                .entry(year)
                .or_insert_with(|| holiday_pipeline.get_year_entries(repo.prefs_mut(), year));
        }
        fast_compute_grey_days(
            &dates_by_day,
            grey_holiday,
            grey_weekend,
            ignore_workday,
            table_id,
            &self.transfers,
            &ranges,
            &year_entries,
        )
    }
}

/// MineScreen.kt:149-151 distinctBy{courseName.ifBlank{"#$groupId"}} 的输入映射:
/// Course.group_id 是字符串, MineCourse.group_id 是 i64 — 按首现顺序分配稳定
/// 索引, 等值关系逐条保持(同串同索引, 异串异索引), 去重键语义不变。
pub fn mine_input_courses(courses: &[Course]) -> Vec<MineCourse> {
    let mut ids: HashMap<&str, i64> = HashMap::new();
    courses
        .iter()
        .map(|c| {
            let next = ids.len() as i64;
            let group_id = *ids.entry(c.group_id.as_str()).or_insert(next);
            MineCourse {
                course_name: c.course_name.clone(),
                group_id,
            }
        })
        .collect()
}

/// ScheduleScreen 卡片样式单点: grid_sub_info、holiday_style 与网格文字偏好从 prefs 读。
pub fn schedule_card_style<S: PrefsStore>(prefs: &mut AppPrefs<S>) -> ScheduleCardStyle {
    ScheduleCardStyle {
        sub_info: prefs.get_grid_sub_info(),
        holiday_style: prefs.get_holiday_style(),
        card_text: prefs.get_grid_card_text(),
    }
}
