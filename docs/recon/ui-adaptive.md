# Sleepy 安卓 v1.1.0 屏幕清单与自适应布局侦察报告(只读)

基线核验:`git -C /Users/lingion_k/sleepy log --oneline -1 b356e2349` 输出 `b356e2349 release: Sleepy v1.1.0 (#534)`,HEAD detached 于该提交。侦察期间资源闸提示该仓由另一会话独占,批量多文件 grep 数次被拦,已改单文件查证;未修改任何文件。

## 1. 导航结构与屏幕总表

架构:单栈类型化路由,androidx Navigation3 `NavDisplay`(SleepyNavHost.kt:195-223),路由键为 `@Serializable sealed interface SleepyRoute : NavKey`(SleepyRoutes.kt:8-43),共 27 个键。四个底栏 tab 不是路由,是 Main 路由内部的会话态(MainActivity.kt:254-258),每次只组合当前 tab(`SinglePageTabContent`,MainActivity.kt:330-333),离场页状态由 `SaveableStateHolder` 按 tab 名保存(MainActivity.kt:335-375)。

底栏 tab(MainActivity.kt:233-241,中文名见 values-zh-rCN/strings.xml:33-36):
- Schedule 课表(CalendarMonth 图标,PageFlip 动效)
- Today 今日(Today 图标,Hop 动效)
- Manage 课表管理(Settings 图标,GearSpin 动效)
- Mine 我的(Person 图标,Jelly 动效)

tab 顺序规则:设置「默认课表视图=今日」时 Today 排首位且冷启动进 Today(SleepyNavHost.kt:609-615)。Mine tab 带更新红点(updateNoticeVisible,SleepyNavHost.kt:616)。

路由总表(ID / 承载组件 / 职责 / 宽屏行为)。所有非 Main 路由一律全屏覆盖整个双栏壳(NavDisplay 栈顶替换 Main),没有任何子页走右半窗格:

| 路由键(SleepyRoutes.kt 行) | 组件(文件) | 职责 | 宽屏行为 |
|---|---|---|---|
| Main (:9) | MainRoute(SleepyNavHost.kt:592) | 四 tab 壳 | 唯一分双栏的路由 |
| AddTable (:10) | AddTableScreen(imports/ImportSheet.kt:134) | 加表入口:新建/教务导入/文件导入 | 全屏 |
| AddCourseEntry (:11) | 同 AddTableScreen,addingCourses=true(SleepyNavHost.kt:258-274) | 向指定表加课的入口选择 | 全屏 |
| AddCourse (:12) | AddCourseScreen(edit/AddCourseScreen.kt) | 手动加课/编辑课程表单;编辑会话为纯内存态,进程恢复即弹掉(SleepyNavHost.kt:167-172,276-301) | 全屏 |
| AllTables (:13) | AllTablesScreen(mine/) | 全部课表列表、切表、从教务更新 | 全屏 |
| CreateTable (:14) | NewEditorDestination 包 EditTableScreen(SleepyNavHost.kt:321-357) | 新建课表编辑器,未保存退出弃临时表 | 全屏 |
| CreatePeriodTable (:15) | NewEditorDestination 包 PeriodTableEditScreen(:517) | 新建作息表编辑器 | 全屏 |
| CourseList (:16) | CourseListScreen(mine/) | 课程总列表 | 全屏 |
| EditTable (:17-21) | EditTableScreen(mine/) | 编辑课表元数据/节假日入口 | 全屏 |
| Appearance (:22) | AppearanceScreen(mine/) | 外观:风格/明暗/主题色/底栏形态;内嵌 CustomThemeEditorScreen(AppearanceScreen.kt:387,非独立路由) | 全屏 |
| PeriodHeaderSettings (:23) | PeriodHeaderSettingsScreen(mine/) | 节次表头显示设置 | 全屏 |
| ScheduleDisplay (:24) | ScheduleDisplayScreen(mine/) | 课表显示设置(冲突样式/时间模式等) | 全屏 |
| Backup (:25) | BackupScreen(mine/) | 备份恢复,含 WebDav 控件 | 全屏 |
| TableHoliday (:26) | HolidaySettingsScreen 按 tableId(:436) | 单表节假日/调休 | 全屏 |
| General (:27) | GeneralSettingsScreen(mine/) | 通用设置 | 全屏 |
| Holiday (:28) | HolidaySettingsScreen(:445) | 全局节假日 | 全屏 |
| Export (:29) | ExportScreen(mine/) | 导出 | 全屏 |
| TableReminder (:30) | TableReminderScreen(mine/) | 单表提醒 | 全屏 |
| Reminder (:31) | ReminderScreen(mine/) | 提醒总设置 | 全屏 |
| About (:32) | AboutScreen(mine/) | 关于/更新日志(UpdateChangelogDialog) | 全屏 |
| License (:34) | 兼容旧保存栈的遗留路由(:475) | 旧许可页占位 | 全屏 |
| WidgetManagement (:35) | WidgetManagementScreen(widget/)(:479) | 桌面小组件管理 | 全屏 |
| WidgetSettings (:36) | WidgetSettingsScreen(mine/)(:487) | 小组件全局设置 | 全屏 |
| WidgetGallery (:37) | WidgetGalleryScreen(widget/)(:495) | 小组件样式库 | 全屏 |
| WidgetEdit (:38) | WidgetEditScreen(widget/)(:501) | 单小组件编辑(别名/紧凑窗/滚动/宽网格分节) | 全屏 |
| PeriodTables (:39) | PeriodTablesScreen(mine/)(:509) | 作息表列表 | 全屏 |
| PeriodEdit (:40) | PeriodTableEditScreen(mine/)(:557-577) | 作息表编辑,unsavedNew 返回弃表 | 全屏 |

独立 Activity(栈外屏幕):JwImportActivity(教务导入壳,imports/)、JwWebViewLoginScreen + SchoolSelectScreen(校选择与 WebView 登录)、ImportReceiverActivity(外部分享接收)、DailyAgendaActivity(today/DailyAgendaActivity.kt:49-50,通知落点页:按日期聚合所有开提醒的表)。

弹窗/弹层级(非路由):CourseDetailSheet(今日/课表共用详情)、ShareScheduleSheet(四格式分享)、PeriodTableShareSheet、ScheduleConflictBottomSheet、ColorPickerDialog、CopyNameDialog、CalendarImportDialog、UpdateChangelogDialog、OccurrenceSaveDialogs、ImportSheet、CourseSelectionSheet、QuickAddCourse、GlassPopupMenu/GlassLanguageMenu(均在 ui/component 或对应 screen 目录)。

## 2. 手机/平板判定(不变量规则,非快照)

唯一判定点在 MainRoute(SleepyNavHost.kt:634-642):
- `sizeClass = calculateWindowSizeClass(activity)`;`isCompact = sizeClass == null || widthSizeClass == WindowWidthSizeClass.Compact`(:635-636)。断点常量在 M3 windowsizeclass 库内(Compact < 600dp 为库语义,仓内无自定义 600 字面量;全仓 grep WindowSizeClass 仅命中此文件)。
- `portrait = configuration.screenWidthDp < configuration.screenHeightDp`(:639-640),逐帧真实几何,刻意用宽<高而非 orientation 枚举(分屏/自由窗口下枚举不可靠,2026-10-27 平板竖屏误分栏报修的修复,:637-638 注释)。

规则(写成不变量):
1. 当且仅当「宽度类非 Compact 且 宽>=高」时,Main 走双栏;任何时刻窗口几何变化立即重判,平板竖屏永远单栏(:642)。
2. 双栏布局恒为:NavigationRail + 左 50% ScheduleScreen 永久固定(weight 1f,16dp 圆角 surfaceContainerLow 卡,:781-799)+ 12dp 背景色沟槽(:800-806)+ 右 50% Today/Manage/Mine 单页切换(:807-822);外层 padding 水平 16dp 垂直 12dp、间距 16dp(:778-779),safeDrawing insets 外层消费(:667-668)。
3. 右半 tab 派生规则:currentTab==Schedule 时右半显示 Today(effectiveRightTab,:652);Rail 上当前 tab 与 Schedule 合成跑道胶囊 CombinedRailItem(64x32dp,:1019),其余两个 PlainRailItem(:670-773)。
4. 非双栏时底栏形态由两个正交开关决定:设置 navDock(悬浮 Dock/贴底,默认贴底,feature-baseline.md:19)与 UiStyle(Classic/LiquidGlass);Glasmio 玻璃 Dock 额外要求 API>=31(GlasmioChromeBridge.kt:91-94)。四分支:非Compact横屏→Rail;Compact+dock+玻璃API31+→SleepyGlasmioDockHost;Compact+dock 其余→PillNavigationBar(dock=true);Compact+贴底→GlassAttachedNavigationBar(玻璃)或官方 NavigationBar(经典)(SleepyNavHost.kt:642,825-903,904-998)。
5. 所有子页路由全屏,与窗口类别无关(NavDisplay 栈结构决定,无右窗格路由)。
6. 返回不变量:非默认主页 tab 按返回先回默认主页;默认主页 2000ms 内双击退出(SleepyNavHost.kt:617-630)。

## 3. 壳层组件清单

经典(Classic):
- PillNavigationBar(ui/component/PillNavigationBar.kt:128):自研药丸底栏,弹簧 thumb 滑动+图标/逐字符覆盖率上色(:114-125)。NavDockSpec 常量(:105-112):horizontalMargin 16dp、bottomFloat 12dp、capsuleHeight 64dp、itemSeat 56dp、itemGap 4dp、innerPad 8dp。
- 贴底:官方 Scaffold+NavigationBar+NavigationBarItem,indicator=secondaryContainer(SleepyNavHost.kt:965-980),图标动效 rememberOfficialNavIconMotion+observePressTracker(:908-909,973)。
- 滚动余量:LocalNavExtraBottomPadding(PillNavigationBar.kt:102)由壳实测 Dock 遮挡高度注入,首帧用 capsuleHeight+bottomFloat 估算(SleepyNavHost.kt:851-855)。
- 课表顶栏:ScheduleScreen.TopBar(schedule/ScheduleScreen.kt:691)+ScheduleToolbarLayout;undo/redo 32dp 半区体育场胶囊、窄屏 capsuleScale 收窄(feature-baseline.md:67);周导航绝对水平居中、空间不足先缩间距再缩控件(feature-baseline.md:187)。

Liquid Glass:
- SleepyGlasmioDockHost(GlasmioChromeBridge.kt:153-225):包装外部库 io.github.neoruaa.glasmio:glasmio-ui:0.1.4(app/build.gradle.kts:275)的 GlasmioNavigationBar,compactSize=62dp(:216),水平 16dp+bottomFloat 12dp(:207-208),SF Symbol 槽位映射回 Material 图标(:140-146,159-178)。
- GlassAttachedNavigationBar(贴底):整条 Sheet 玻璃背板,左右内缩 8dp、36dp 顶角、下沿直切;容器先按 80dp+系统导航区估高再回读实测(SleepyNavHost.kt:916-923;feature-baseline.md:19,57)。
- ProvideSleepyGlasmioTheme(:105-132):把 Glasmio 光学 CompositionLocals 对齐 app MaterialTheme,字号基线 XSmall 不双重缩放(:117-120)。
- SleepyGlasmioPageHost(:233-265):每个非 Main 路由的独立玻璃宿主,防同层循环采样闪退;内置 pinnedScrollBehavior(:242)。SleepyGlasmioTopBarHost(:272-292):课表顶栏独立背板。
- GlasmioScheduleIconButton:36dp 视觉盘×scale、20dp 图标(:303-310);披露按钮 48dp 原生 chevron(:323-331)。玻璃控件 36dp 视觉/48dp 点击分离(feature-baseline.md:186)。
- 子页脚手架 SleepySubpageScaffold(component/SleepySubpageScaffold.kt:34-58):pinned scroll behavior+nestedScroll,滚动触发 M3 色调抬升与 Glasmio 顶部渐隐;返回按钮 44/48dp 双主题。
- 教务导入顶栏 JwImportGlassChrome(imports/JwImportGlassChrome.kt:409-427):默认收起,单弹性弹簧驱动 expandProgress,展开簇从右上槽位右→左弹出,九控件可长按拖拽停靠(feature-baseline.md:15)。

关于任务文本中的「滚动联动阈值 64dp」:查无此常量。全仓 64.dp 仅两处——Dock 胶囊高(PillNavigationBar.kt:108)与 Rail 胶囊 64x32dp(SleepyNavHost.kt:1019);顶栏滚动联动实际是 M3 pinnedScrollBehavior(无自定义 dp 阈值)。此条标不确定,疑为任务文本误记,设计文档不得照抄。glasmio 库内部几何常量未展开(外部依赖,仓内只有桥接层)。

## 4. 转场机制

- 路由级:NavDisplay 三槽位 transitionSpec/popTransitionSpec/predictivePopTransitionSpec(SleepyNavHost.kt:220-222),三工厂同 pair(SleepyMaterialTransition.kt:34-67):入 sleepyContentEnter=scaleIn 0.97→1 fastSpatial、刻意无 fadeIn 防双影;出 sleepyContentExit=scaleOut→0.97 fastSpatial+fadeOut fastEffects;targetContentZIndex=1 目标页压层(SleepyMotion.kt:40,71-87)。预测返回进度由官方 SeekableTransitionState 插值,取消自动反向,无独立取消形态(SleepyMaterialTransition.kt:56-58)。缩放露边由主题底色底衬兜住(SleepyNavHost.kt:187-194)。
- tab/右窗格级:SinglePageTabContent 只组合目标页,8dp 位移入场(component/TabPage.kt:36;feature-baseline.md:37,55)。
- 弹窗族:scaleIn 0.8→1 fastSpatial+fadeIn fastEffects(SleepyMotion.kt:46-62);展开族 expandVertically fastSpatial(:102-107)。时长/曲线单一定义点在 SleepyMotion.kt,读 MaterialTheme.motionScheme。

## 5. feature-baseline.md 功能域清单(docs/sop/feature-baseline.md,共 1597 行,14 域)

按「### 子节数 / 表格合同条目行数 / 列表项数」计(python 逐行统计):
1 导航架构(:13)5/4/0;2 课表页(:61)11/10/63;3 今日页(:199)7/0/30;4 管理页(:250)8/135/25;5 我的·外观·设置·作息·节假日·导出(:497)11/22/0;6 课程模型与编辑(:628)5/8/10;7 小组件(:713)4/7/0;8 通知与提醒(:752)1/3/0;9 数据层(:775)1/1/0;10 国际化(:798)0/0/0(纯段落);11 测试工程证据(:806)4/6/0;12 发版前核对表(:864)7/0/0;13 历史事故与保护(:1084)0/0/0;14 功能演变历史(:1103)19/0/168。

注意:§1.2(:29)的路由清单列 24 项,代码实际 27 键(多 CreateTable、CreatePeriodTable,且 License 为兼容占位),移植台账应以 SleepyRoutes.kt 为真源。

## 6. 会话态与恢复契约(移植必须保留)

AppRoot 持有 currentTab/底栏形态/scheduleViewMode(MainActivity.kt:254-268);冷启动读启动默认页(网格/周视图/今日,出厂网格,feature-baseline.md:35);课程编辑会话不入库不保存,恢复即弹(SleepyNavHost.kt:164-172);深链(小组件/快捷方式)消费进 AddCourse 编辑(:174-181)。

## KEY FACTS
- 基线确认: git log b356e2349 = 'release: Sleepy v1.1.0 (#534)', HEAD detached 于该提交
- 路由真源 SleepyRoutes.kt:8-43 共 27 个类型化 NavKey; feature-baseline.md:29 的 24 项清单滞后于代码
- 底栏 4 tab: 课表/今日/课表管理/我的 (MainActivity.kt:233-241, values-zh-rCN/strings.xml:33-36); tab 是 Main 路由内会话态而非路由, 每次只组合当前 tab (MainActivity.kt:330-333)
- 双栏判定唯一分支 SleepyNavHost.kt:642: !isCompact && !portrait; isCompact 用官方 WindowWidthSizeClass.Compact(:635-636, 断点 600dp 为 M3 库语义), portrait 用逐帧 screenWidthDp<screenHeightDp(:639-640), 平板竖屏永远单栏
- 双栏恒定结构: Rail + 左 50% ScheduleScreen 固定 + 12dp 沟槽 + 右 50% Today/Manage/Mine (SleepyNavHost.kt:774-823); Schedule 选中时右半派生为 Today(:652); 所有子页路由全屏覆盖, 无右窗格路由
- 壳四分支: 宽横屏 Rail; Compact+dock+LiquidGlass+API31+ 走 Glasmio Dock(GlasmioChromeBridge.kt:91-94,216 compactSize 62dp); Compact+dock 其余走 PillNavigationBar(NavDockSpec: 16/12/64/56/4/8 dp, PillNavigationBar.kt:105-112); 贴底走 GlassAttachedNavigationBar(80dp+insets 估高回读, SleepyNavHost.kt:916-923)或官方 NavigationBar(:965-980)
- 任务文本所称『滚动联动阈值 64dp』查无: 全仓 64.dp 仅 Dock 胶囊高(PillNavigationBar.kt:108)与 Rail 胶囊 64x32dp(SleepyNavHost.kt:1019); 顶栏滚动联动实为 M3 pinnedScrollBehavior(SleepySubpageScaffold.kt:50, GlasmioChromeBridge.kt:242)
- 转场: push/pop/预测返回三路同 pair — scaleIn 0.97→1 fastSpatial 无 fadeIn + scaleOut→0.97+fadeOut fastEffects, zIndex=1 (SleepyMotion.kt:40,71-87; SleepyMaterialTransition.kt:34-67); tab 切换 8dp 位移只组合目标页(TabPage.kt:36)
- 玻璃 Dock 依赖外部库 io.github.neoruaa.glasmio:glasmio-ui:0.1.4 (app/build.gradle.kts:275), 仓内只有桥接层; 教务导入为独立 JwImportActivity + WebView 子系统(imports/ 约 38 文件)
- feature-baseline.md 14 功能域(1597 行), 管理页合同条目最重(135 行表格), 课表页次之(10 合同+63 列表项+11 子节)
- 返回契约: 非默认主页 tab 返回先回默认主页, 默认主页 2000ms 双击退出(SleepyNavHost.kt:617-630); 课程编辑会话纯内存, 进程恢复即弹掉(:167-172)
- 侦察期间资源闸多次拦截跨文件批量 grep(sleepy 仓被会话 35956c1b 独占), 已改单文件查证完成全部目标项

## RISKS
- 用户核心不满未消解: 工作流跳过『有歧义必问』直接跑侦察, 移植设计决策(窗口形态/主题范围/安卓子系统替代/返回语义/数据互通/手势映射/新仓落点)已列成 7 问等用户逐条裁决, 答前禁止写设计文档或开工
- 『滚动联动阈值 64dp』在代码中查无此物, 疑为任务文本误记; 若设计文档照抄会引入不存在的行为契约, 需用户确认原始意图
- 玻璃壳无现成 Rust 等价物: GlasmioNavigationBar 的背景采样/透镜/弹簧形变在外部闭源依赖里, egui+wgpu 需自写 shader 复刻, 且库内部几何常量本次未展开, 1:1 视觉验收缺参照真源
- 安卓专属子系统规模大: WebView 教务导入(约 38 文件, 含各校 capture/interceptor)、AppWidget、通知 DailyAgendaActivity、分享 Intent 接收, 桌面端等价形态未裁决前无法估移植台账工作量
- WindowSizeClass 600dp 断点是 M3 库语义, 桌面需定义 dp→逻辑像素映射与 DPI 缩放策略; 『宽>=高』逐帧判定在桌面自由缩放窗口下的抖动/滞回行为需设计
- Navigation3 预测性返回/SeekableTransitionState、SaveableStateHolder、motionScheme(fastSpatial/fastEffects) 在 egui 无对应物, 转场与状态恢复契约需手工重建并逐条红绿验证
- feature-baseline.md 自身滞后(路由清单 24 vs 代码 27; §1.1 承认玻璃栏高『不能记录全机型已实测』), 移植台账须以代码为真源、基线文档为辅
- 本机资源闸显示 sleepy 仓由另一会话独占, 后续若要在该仓做任何写操作需用户先裁决 res-claim; 新仓 sleepy-desktop 落点未定
- M3 expressive 动效(图标部件动效 PageFlip/Hop/GearSpin/Jelly、逐字符上色、弹簧 thumb)是像素级契约, egui 默认动画体系差距大, 1:1 复刻工作量集中在壳层而非业务页
