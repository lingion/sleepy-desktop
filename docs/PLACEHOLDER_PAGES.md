# 占位页面核对与处理

桌面核对起点为 `origin/int/wave23` 的 `76f1ccac45f3fe8df87743408f9e2abe4fa4d5be`。
安卓真源固定为 `b356e2349f2faa35fb760a9d76a66e573ba207dc`，即 v1.1.0。
安卓目录及文件全部通过 `gh api 'repos/lingion/sleepy/contents/<路径>?ref=<提交>' -H 'Accept: application/vnd.github.raw'` 读取，没有使用本机安卓仓库。
下文安卓文件均相对 `app/src/main/java/com/lingion/sleepy/`；资源相对 `app/src/main/res/`。

## 五个页面的入口、内容和存储

### G01：CreatePeriodTable

- 桌面原路由没有生产入口。`main.rs` 只有枚举、分派和标题，`route_seam/create_period_table.rs:9` 原来只画待实现。正常的“我的、作息表、新建”走 `route_seam/mine_period_tables.rs:25` 的 `create_period_table_and_edit`，直接进入已完成的 `PeriodEdit`，用户不会点到占位行。
- 安卓入口是 `ui/screen/mine/PeriodTablesScreen.kt:210-221` 的新建按钮，经 `ui/nav/SleepyNavigator.kt:80-83` 进入 `SleepyRoute.CreatePeriodTable(requestId)`。`ui/nav/SleepyNavHost.kt:517-555` 创建草稿并复用 `PeriodTableEditScreen`。
- 安卓 `ui/screen/mine/PeriodTableEditScreen.kt:92-168` 读取作息表、初始化名称及节次草稿并处理返回；`:209-328` 画名称和节次编辑、保存入口；`:368-385` 更新作息表内容后返回。保存写 `PeriodTableEntity` 的名称、节次、时间及智能配置；未保存返回丢弃新表。
- 桌面等价实现已经存在：`main.rs` 的 `create_period_table_and_edit`、`handle_period_edit_back`，以及 `route_seam/period_edit.rs`、`render/period_edit.rs`。本批已让列表新建动作进入 `CreatePeriodTable`，在入栈时归一到这套 `PeriodEdit`；兼容绘制分派也委托同一编辑器。
- `ui/screen/schedule/ScheduleViewModel.kt:173-185` 从 `period_table_new` 读取新表名。桌面创建入口已按偏好语言解析同一资源键，不再把纯草稿模型的中文默认值直接写入数据库；五语值逐字沿用安卓资源。重复的新建请求保留当前未保存草稿，对应 `SleepyNavigator.kt:80-83` 的重复路由守卫。

### C09e：CustomThemeEditor

- 桌面原路由没有生产入口，只有分派与占位文字。“我的、外观”进入 `route_seam/mine_appearance.rs`，当前只画分组及深浅主题选项，没有安卓的新建或编辑自定义主题入口。
- 安卓不是同名导航目的地，而是外观页内的全屏覆盖层。`ui/screen/mine/AppearanceScreen.kt:220-249` 的新建格或自定义主题编辑按钮设置 `showEditor`；`:380-408` 显示 `CustomThemeEditorScreen`。
- `ui/screen/mine/CustomThemeEditorScreen.kt:84-113` 初始化内存草稿，`:150-269` 画名称、种子配色、随机配色和各颜色角色，`:280-312` 提供保存与删除。返回不保存草稿；删除需确认。
- 保存由 `AppearanceScreen.kt:385-405` 调 `CustomThemeStore.save` 并写 `AppPrefs.themeKey`，保存即应用；删除当前主题则回到默认。
- 桌面 `theme/custom.rs:807-840` 已有存储，`:1087-1200` 已有草稿、保存及颜色操作纯逻辑。这些没有组成可用编辑界面，不能视为完整等价实现。本批保留占位，剩余为编辑器界面、外观页入口及存储、应用、返回的接线。

### C09h：HeaderSettings

- 桌面原路由没有生产入口，只有分派与占位文字。`screens/mine/settings/display.rs` 的 `SCREEN_CARD_ORDER` 虽有 `appearance_period_header`，`route_seam/mine_schedule_display.rs:19-26` 只消费共同、周和网格行，没有画该导航入口。
- 安卓由课表设置进入。`ui/nav/SleepyNavHost.kt:427-431` 传 `onOpenPeriodHeaderSettings`，`:419-421` 显示 `PeriodHeaderSettingsScreen`。
- `ui/screen/mine/PeriodHeaderSettingsScreen.kt:58-66` 从 `AppPrefs` 读取六项设置，`:84-190` 画五种编号预览、两行或三行布局、显示第几节、隐藏时间、悬挂偏移和时间对齐。两行、三行的选项可见性不同。
- 选择和开关立即写对应 `AppPrefs`；悬挂滑块松手时写入。返回只退出页面。
- 桌面已有表头绘制和偏好字段，但没有上述设置页。本批保留占位，剩余为入口、预览与控件、条件可见性、六项偏好接线和五语验证。

### C07g：TableReminder

- 桌面原独立路由没有生产入口，直接分派只会显示待实现。“我的、提醒”已有 `settings_table_reminder_scope` 行，但 `render/settings.rs` 只返回行键，`route_seam/mine_reminder.rs` 没有消费它，所以点击后没有变化。
- 安卓保留独立路由 `ui/nav/SleepyNavHost.kt:457-459`。`:463` 虽传入 `onOpenTableReminder`，`ReminderScreen.kt:249` 的参数实际上未用于导航；`:635` 在总开关和权限提示后直接画 `TableReminderCard`，这是日常入口。
- `ui/screen/mine/TableReminderScreen.kt:153-165` 的折叠卡默认收起，总开关关闭时仍保留原槽位；`:170-265` 共用课表行内容。经典样式先说明再课表行，玻璃分组样式先课表行再页脚说明；无课表时显示空态。
- 列表来自 `data/repository/ScheduleRepository.kt:113-119` 的有效提醒范围。`ReminderTableScope.kt:6-19` 在未手选时跟随当前表，手选后按 `reminderOverride` 判定。
- `ScheduleRepository.kt:310-325` 在一个事务内捕获撤回快照、首次手选时冻结所有有效开关，再改目标表。`data/dao/TimeTableDao.kt:24-25` 只更新 `reminderEnabled` 和 `reminderOverride`。保存失败给出 `table_reminder_save_failed`，失败后允许重试；返回不撤回已完成的开关操作。
- 桌面原有 `screens/mine/settings/table_reminder.rs` 的待写状态机及视图模型、`desktop/reminder.rs:196-221` 的范围计算和 SQLite 列，但没有可用的界面与仓库写入入口。本批已复用它们补齐内嵌卡与独立页面。

### H01：WidgetSettings

- 桌面原 `Subpage::WidgetSettings` 没有生产入口，分派只画待实现。但“我的、小组件”走 `MineRoute::Widget`，实际调用 `route_seam/mine_widget.rs` 和 `render/settings.rs` 的 `show_widget_page`，能看到管理入口及外观、分隔线、竖排标点等控件。
- 安卓“我的、小组件”进入 `ui/nav/SleepyNavHost.kt:487-493` 的 `WidgetSettingsScreen`。`ui/screen/mine/WidgetSettingsScreen.kt:70-94` 读取偏好并准备刷新；`:153-223` 画管理入口、默认展开的全局外观卡、共享课表显示导航和高级选项；`:228-249` 仅在已有实例时显示刷新按钮。
- 三个外观开关立即写 `AppPrefs` 并刷新组件；共享显示行进入课表设置，管理行进入组件管理，刷新完成有反馈；返回不撤回修改。
- 桌面已有部分等价界面，适合让旧路由复用 `MineRoute::Widget`。不过当前 `mine_widget.rs:21-33` 传入固定的空实例判据，只处理管理导航，三项开关使用 `ShellApp` 内存字段且构造时均为 false。持久化、共享显示导航和实例相关刷新仍待完成。本批达到两页上限后保留此占位，不把该部分界面标成完整对齐。

## 已实现的提醒页面不变量

```text
提醒
  总开关卡片
  权限提示（仅符合原有条件时）
  需要提醒的课表（默认收起，可点开）
    经典：说明，课表名与开关，失败反馈
    玻璃：课表名与开关，页脚说明，失败反馈
  其余原有提醒卡片
```

- 内嵌卡保留安卓顺序和位置，不导航到另一个页面；历史独立路由复用相同内容。
- 总开关关闭时，各表开关仍可编辑；仅对应表有未确认写入时禁用该行。
- 经典、无玻璃宿主的液态玻璃、带宿主的玻璃分组共用现有样式判据、折叠卡和 Material 开关。
- 课表名按用户数据原样画，不作为资源键解析；固定文案使用 `resolve_string`。
- 首次手选冻结整个可见选择；保存只更新提醒两列；失败事务回滚；成功后重新读库，再解除待写状态。
- 独立页返回按钮和 Escape 都回到上一级；重进提醒页默认收起；已经保存的开关不因返回改变。
- 中文、英文、西班牙语、日文、繁体中文共七个资源键已静态逐字比对，共 35 项一致。来源为各语言的 `strings.xml` 和 `settings_reminders.xml`；简体中文叠加 `values-zh-rCN`，缺项按安卓默认资源回落。既有文案表无需修改，测试夹具保留真实资源值。

## 作息表创建的复用不变量

```text
我的、作息表
  新建按钮
    CreatePeriodTable 入栈请求
      只创建一份带本地化名称的草稿
      进入既有 PeriodEdit
        名称卡，节次编辑卡，保存按钮
        保存预览确认后写库并返回列表
        返回或 Escape 丢弃未保存且未绑定的草稿
```

- 两个入口共用草稿创建、编辑、弹窗和返回逻辑，不维护第二个表单。
- 经典与玻璃样式继续由既有编辑器绘制；标题、名称标签、节次及保存文案继续使用 `resolve_string`。
- 重复的新建请求不新增数据库行、不覆盖正在编辑的名称、不增加返回栈层数。
- 已保存的表再次编辑后返回仍保留；未保存新表返回按既有 `only_if_unbound` 守卫清理。

## 验证与剩余范围

- 已新增无头界面测试：折叠卡在总开关关闭时展开、整行和开关点击、经典与两种玻璃状态、五语关键文字、失败反馈与重试、待写行禁止二次写入、空态顺序、返回按钮及 Escape。
- 已新增 SQLite 契约：首次手选冻结、元数据不变、全部关闭后切表保持、无变化或表不存在时不发刷新、失败事务回滚、数据库重开后设置保留。
- 已新增固定安卓资源的 35 项五语文案契约。
- 已新增作息表路由界面测试：五语与两种样式的真实新建按钮、默认名写库、共享编辑器关键文字、重复请求保留草稿、返回按钮丢弃、保存预览点击与回读、Escape 对已保存及未保存表的处理。
- 本地只做源码核对、资源比对、`cargo fmt` 与 `git diff --check`。没有运行本地编译、测试或 clippy；新增测试与 `-D warnings` 的结果均待线上检查。
- 本批处理 C07g 和 G01 两页，分别独立提交；C09e、C09h、H01 的剩余内容见对应条目。没有删除不可达路由。
- 并行任务列出的 `screens/widgets/ui.rs`、`screens/mine/settings/holiday_edit_dialog.rs`、`render/import.rs`、`render/period_edit.rs` 均未修改。已查看 `hardcoded-zh-1` 的 status 与 diff，避开其当前改动的 `screens/manage/tables.rs`、`tests/screens_hardcoded_zh_locales.rs`，以及其分支既有改动的外观逻辑、今日详情和两份测试文件。
