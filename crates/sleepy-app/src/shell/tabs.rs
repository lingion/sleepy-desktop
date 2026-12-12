//! 主壳四个 tab 的会话态与顺序 (DESIGN.md 不变量 3/5/6)。
//! 基线: SleepyNavHost.kt:611-616 与各 CombinedRailItem 分支。

/// 四个主页签。判别值稳定, 状态按 tab 而非按当前显示顺序存放。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Schedule,
    Today,
    Manage,
    Mine,
}

/// tab 顺序 (:612-614): 「默认课表视图=今日」时今日首位, 否则课表首位;
/// 管理/我的恒居三/四位。
pub fn ordered_tabs(today_first: bool) -> [Tab; 4] {
    if today_first {
        [Tab::Today, Tab::Schedule, Tab::Manage, Tab::Mine]
    } else {
        [Tab::Schedule, Tab::Today, Tab::Manage, Tab::Mine]
    }
}

/// 默认主页 tab (:611): today_first → Today, 否则 Schedule。
pub fn home_tab(today_first: bool) -> Tab {
    if today_first {
        Tab::Today
    } else {
        Tab::Schedule
    }
}

/// start_view 设置值 → today_first (:610 startView == "today")。
/// AppPrefs.kt:94 出厂默认 cards; 其余值一律课表主页。
pub fn today_first_from_start_view(start_view: &str) -> bool {
    start_view == "today"
}

/// 更新红点 (:616): badge = updateNoticeVisible && tab == Mine。
pub fn show_update_dot(tab: Tab, update_notice_visible: bool) -> bool {
    update_notice_visible && tab == Tab::Mine
}

/// 主壳路由态: 主页签壳 / 子页。子页全屏覆盖双栏壳,
/// 与窗口类别无关 (DESIGN.md 不变量 5; 基线 NavHost 子路由压栈语义)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellRoute {
    Main,
    Subpage,
}

impl ShellRoute {
    /// 子页是否全屏覆盖主壳 (双栏/单栏皆然)。
    pub fn covers_main_shell(self) -> bool {
        self == ShellRoute::Subpage
    }
}

/// 单个 tab 的会话态: 滚动位置 + 草稿。对位安卓
/// SaveableStateProvider(tab.name) 保存的离场页面状态
/// (MainActivity.kt:332-377)。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TabState {
    pub scroll: f32,
    pub draft: String,
}

/// 壳层持有的 tab 会话态。窗口几何突变 (双栏↔单栏) 时布局重建,
/// 本结构不随布局重建: 选择/各 tab 滚动/草稿全部保留。
#[derive(Debug, Clone)]
pub struct TabSessionState {
    today_first: bool,
    selected: Tab,
    route: ShellRoute,
    schedule: TabState,
    today: TabState,
    manage: TabState,
    mine: TabState,
}

impl TabSessionState {
    /// 冷启动 (:610-615): start_view == "today" 时今日首位且进今日。
    pub fn new(start_view: &str) -> Self {
        let today_first = today_first_from_start_view(start_view);
        Self {
            today_first,
            selected: home_tab(today_first),
            route: ShellRoute::Main,
            schedule: TabState::default(),
            today: TabState::default(),
            manage: TabState::default(),
            mine: TabState::default(),
        }
    }

    pub fn today_first(&self) -> bool {
        self.today_first
    }

    pub fn order(&self) -> [Tab; 4] {
        ordered_tabs(self.today_first)
    }

    pub fn home(&self) -> Tab {
        home_tab(self.today_first)
    }

    pub fn selected(&self) -> Tab {
        self.selected
    }

    pub fn select(&mut self, tab: Tab) {
        self.selected = tab;
    }

    pub fn route(&self) -> ShellRoute {
        self.route
    }

    pub fn open_subpage(&mut self) {
        self.route = ShellRoute::Subpage;
    }

    pub fn pop_subpage(&mut self) {
        self.route = ShellRoute::Main;
    }

    fn state(&self, tab: Tab) -> &TabState {
        match tab {
            Tab::Schedule => &self.schedule,
            Tab::Today => &self.today,
            Tab::Manage => &self.manage,
            Tab::Mine => &self.mine,
        }
    }

    fn state_mut(&mut self, tab: Tab) -> &mut TabState {
        match tab {
            Tab::Schedule => &mut self.schedule,
            Tab::Today => &mut self.today,
            Tab::Manage => &mut self.manage,
            Tab::Mine => &mut self.mine,
        }
    }

    pub fn scroll(&self, tab: Tab) -> f32 {
        self.state(tab).scroll
    }

    pub fn set_scroll(&mut self, tab: Tab, scroll: f32) {
        self.state_mut(tab).scroll = scroll;
    }

    pub fn draft(&self, tab: Tab) -> &str {
        &self.state(tab).draft
    }

    pub fn set_draft(&mut self, tab: Tab, draft: impl Into<String>) {
        self.state_mut(tab).draft = draft.into();
    }
}
