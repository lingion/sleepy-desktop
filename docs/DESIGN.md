# Sleepy Desktop 设计文档

基线: Android v1.1.0,commit b356e2349(冻结参照树 ~/sleepy-worktrees/android-v110-reference)。
本文档所有安卓行号均指该基线 blob。侦察原料: /tmp/sleepy-desktop-recon/ 五份报告(ui-adaptive / glass-render / data-layer / jw-protocols / rust-stack)。

## 用户原话与裁决记录

1. 「给sleepy 安卓1:1原样移植到桌面端 根据窗口大小自动决定是手机还是平板视图 用rust写 支持Windows/Linux全平台」
2. 技术路线裁决:「哪一种性能最高 可以Windows/Linux通用 体积最小 就选哪一种 不考虑工作量 而且web也还有很多毛病」→ 纯 Rust 原生 GUI(egui/eframe + wgpu),排除 Tauri/web 复用。
3. 基线裁决: v1.1.0。
4. 落点裁决: 新仓 sleepy-desktop(本地 ~/sleepy-desktop,远端私有仓已建未推送)。
5. 范围裁决: 全功能 1:1。
6. 小组件裁决: 复刻成桌面悬浮小窗,几何/滚动/紧凑窗契约 1:1,管理页/样式库/编辑页全保留。
7. 验收裁决: 契约移植 + 金像双轨(安卓纯逻辑契约测试逐条移植成 Rust 红绿测试,UI 建桌面金像截图基线加数学单测)。

主代理按「1:1 等于复刻生产行为」定的默认(用户可否决):
- 生产未启用的着色器候选分支(DockToneResponse/brightRim/darkLowTone)不移植,台账记 dormant。
- 安卓现状缺陷原样保留并记台账(备份 DTO 缺 jwSchoolSourceVerified 列、countAfterPartition 未实现 partition 计数),不擅自修复。
- 撤回快照范围与安卓一致(不含 course_colors/prefs/日历记录)。
- WebDAV 密码桌面端存系统密钥环(Windows 凭据管理器 / Linux Secret Service,keyring crate),语义对位安卓 Keystore。
- collector(Go)与目录生成器(Python)是维护者工具,原样复用不移植。

## 目标

Windows/Linux 原生桌面应用,与 Android v1.1.0 全功能 1:1:全部屏幕与子页、手机/平板自适应、经典与液态玻璃双主题、数据与格式互通(.sleepy / .sleepybackup / WakeUp / ICS / 旧格式)、教务导入(185 协议常量域)、提醒通知、备份与 WebDAV、悬浮小窗。单二进制,release 体积目标 15MB 内(含 CJK 字体子集),空闲零重绘。

## 技术栈(版本实测锁定,rsproxy 稀疏索引 2026-12-12)

| 组件 | 版本 | 用途 |
|---|---|---|
| egui / eframe / egui-wgpu | 0.38.0 | UI 框架与窗口壳 |
| wgpu | 30.x(eframe 钉 ^30,禁用 31) | GPU 渲染与自定义玻璃管线 |
| rusqlite | 0.44.0 bundled | 数据库(自带 SQLite C 源,三平台无系统依赖) |
| serde / serde_json | 1.0.230 | 序列化 |
| uuid | 1.x(from_md5_bytes) | groupId v3 UUID 复刻 |
| tokio | 1.54.2 | 异步(教务 HTTP/提醒调度) |
| reqwest | 0.13.5 rustls(优先 ring provider,aws-lc-rs 备选) | HTTP |
| fancy-regex | 最新 | lookbehind(JwScriptSource 契约) |
| scraper | 0.29.0 | HTML 解析(选择器逐个对 Jsoup 核) |
| indexmap | 2.x | TYPE_PRIORITY 插入序(禁 HashMap) |
| wry | 0.58.2 | 教务 WebView 登录弹窗(WebView2/WebKit2GTK 4.1/WKWebView) |
| notify-rust | 4.19.0 | 系统通知 |
| tray-icon | 0.28.0 | 托盘 |
| auto-launch | 0.6.1 | 自启 |
| rfd | 0.18.0 | 原生文件对话框 |
| zip | 9.9.0 | .sleepybackup |
| image | 0.25.10 | 金像截图与图标 |
| keyring | 3.x | WebDAV 密码 |
| 字体 | Noto Sans SC 子集内嵌(OFL) + JetBrains Mono 子集 | CJK 与等宽;M3 15 档字阶 1:1(Theme.kt:241) |

镜像纪律: 本机 crates 走项目级 .cargo/config.toml 指 rsproxy.cn(tuna 对本机反爬拒绝,实测;不改用户全局配置);CI runner 直连 crates.io(sleepy 主仓 ci.yml 镜像 502 教训)。npm 不涉及。git 走 gh.qdp.qzz.io。

## 能力地图(模块 id 固定,依赖单向)

| id | 职责 | 依赖 |
|---|---|---|
| core | 数据模型/SQLite/迁移链 3→19/设置存储/撤回/原生与旧格式/ICS/备份/WebDAV/分享链接 | — |
| glass | 超椭圆/弹簧物理/WGSL 光学链/backdrop 管线/降级阶梯 | — |
| jw | 共享静态层/149 解析器/目录/草稿/导入管线/WebView 登录壳 | core |
| ui-shell | 窗口/自适应布局/导航/主题/字阶/转场 | core, glass |
| screens | 27 路由 + 4 tab 全部屏幕与弹层 | ui-shell, core, jw |
| widgets | 悬浮小窗五形态/管理/样式库/编辑 | screens, core |
| desktop | 托盘/通知/自启/文件关联/单实例/打包 CI | screens, widgets |

构建顺序: core → glass → ui-shell → screens(与 jw 并行,jw 批 0 纯逻辑可先行) → widgets → desktop。

Cargo workspace: crates/sleepy-core, crates/sleepy-glass, crates/sleepy-jw, crates/sleepy-app(ui-shell+screens+widgets+desktop 合一,内部模块分层)。

## 自适应布局不变量(译自 SleepyNavHost.kt:634-642,规则非快照)

1. 当且仅当「窗口逻辑宽度 >= 600dp 且 宽 >= 高」时,主壳走双栏;任何时刻窗口几何变化立即重判;竖屏永远单栏。dp 换算: 桌面逻辑像素即 dp(egui pixels_per_point 处理 DPI)。
2. 双栏恒为: 左 NavigationRail + 左半课表(永久固定,16dp 圆角 surfaceContainerLow 卡)+ 12dp 背景色沟槽 + 右半今日/管理/我的单页切换;外层 padding 水平 16 垂直 12,间距 16。
3. 右半 tab 派生: 当前 tab 为课表时右半显示今日;Rail 上课表与当前 tab 合成 64x32dp 跑道胶囊,其余两个普通项。
4. 单栏时底栏形态由 navDock(悬浮/贴底,默认贴底)与 UiStyle(Classic/LiquidGlass)正交决定: 非 Compact 横屏走 Rail;Compact+dock+玻璃走玻璃 Dock;Compact+dock 经典走 PillNavigationBar;贴底走 GlassAttachedNavigationBar(玻璃)或官方 NavigationBar 等价物(经典)。桌面端无 API 级别门槛,玻璃可用性由 wgpu 管线初始化成败决定,失败走降级阶梯。
5. 所有子页路由全屏覆盖双栏壳,与窗口类别无关。
6. tab 顺序: 设置「默认课表视图=今日」时今日排首位且冷启动进今日;我的 tab 带更新红点。
7. 返回不变量: 非默认主页 tab 按返回(Esc/鼠标侧键)先回默认主页;默认主页 2000ms 内双击退出。
8. 滚动余量: 悬浮 Dock 实测遮挡高度注入内容底部 padding,首帧用 capsuleHeight+bottomFloat 估算。

ASCII(双栏平板态):

```text
+------------------------------------------------------------------+
| Rail | 左半: 课表(恒固定)          |沟| 右半: 今日/管理/我的     |
| [课] |  顶栏: 周导航 撤回重做 更多  |12|  顶栏随右半 tab          |
| [今] |  周网格/周视图 16dp 圆角卡   |dp|  单页内容                |
| [管] |                             |  |                          |
| [我] |  底部 padding=12            |  |                          |
+------------------------------------------------------------------+
  外层 padding: 水平 16 垂直 12, 两半间距 16
```

ASCII(单栏手机态,悬浮玻璃 Dock):

```text
+----------------------+
| 顶栏(随 tab)         |
| 内容(底部余量=Dock    |
|  实测遮挡高)          |
|  ╭────────────────╮  |
|  │ 课 今 管 我     │  |  ← 胶囊高 62, 左右边距 21,
|  ╰────────────────╯  |    底部悬浮 12
+----------------------+
```

## 数据层映射(core)

- SQLite 库名 sleepy.db,schema 与安卓 v19 逐列一致(六实体见 data-layer.md §1),迁移链 3→19 逐条译 SQL,禁破坏性兜底;v1-9 旧库按 Migrations.kt SQL 反推。桌面新建库直接 v19。
- 设置存储: 安卓 SharedPreferences sleepy_prefs 93 键 + 动态键(holiday_transfer_<id> 等)。桌面落同目录 sleepy_prefs.json(类型信封 BOOL/INT/LONG/FLOAT/STRING/STRING_SET 与备份 prefs 模块一致),键名逐字保留,保证 .sleepybackup preferences 模块互通;Android 专有键原样保留不消费。
- 16 条坑位清单(data-layer.md §7)全部进契约测试: v3 UUID(MD5(tableName|key))、crc32 对原文字节、step 恒跨度、ownTime 与 isIrregularTime 单字段派生、type=3 三义、水合不回写、调休 last-wins+升序+双向互斥、combo fail-closed 自写扫描器、迁移 7→8 每表生成同 id 作息表、快照范围一致、备份 DTO 缺列现状保留、WebDAV HTTPS-only+禁重定向+文件名白名单、分享链接硬编码密钥派生+AAD、ICS room 不进聚合键+UNTIL 对齐+NEU 块模型、导入分派顺序、以安卓测试为验收锚。
- 撤回: 进程内双栈,写方法内拍快照(27 处对位),默认深度 5,不落盘。

## 玻璃渲染(glass)

三层架构(C 级自定义 wgpu 管线):
1. backdrop 捕获: 玻璃下方内容先画进离屏 RT(egui-wgpu PaintCallback/CallbackTrait,wgpu 30.x)。
2. 光学 pass: liquid_glass.agsl 1233 行整体译 WGSL(SDF inset/normal、折射、色散 3 采样、Vogel 16/32/64 盘、rim/shine/tint/glow、解析描边),常量逐字保留(kFrostReach=2.07846096908 等,glass-render.md §1)。材质工厂全表(regular/pill/menu/alert/sheet/tinted/lens/lensContent/sliderLens)译成 Rust 常量表。
3. haze 双图谱: 高斯预模糊第二槽位,padding=ceil(max(短边×0.5,剩余blur×3)),SRC_OVER 合槽;Dock 字形独立 lensContent RT。

A 级直译: 超椭圆查表(LiquidGlassSuperellipse.kt 常数逐搬)、全部弹簧/jelly 物理、dp 几何契约、滞回(223.5/255 与 153.5/255)、dragDim=0.38。
降级阶梯对位: 满血 WGSL → 高斯 blur+vibrancy(sat1.5)+tint+0.5dp 描边 → 仅 tint+描边(Dock 半透明色块 α.72/.88+1dp 边框)。管线初始化失败逐级降,不黑屏。
竖排文字: token 化(CJK 逐字/Latin>=2 整组旋转 90 度不拆/标点 Vertical Forms 映射)、统一字号全表最小 ideal、真实可用高不夹下限、极矮卡首字缩放,全部直译;Latin 旋转用字形 mesh 自建变换;度量模型以同字体+harfrust 实测对齐,金像对照。
许可: 玻璃栈是 FLClash GPL-3.0 衍生,整仓 GPL-3.0(已继承 LICENSE);kyant-backdrop 许可移植前必读;Glasmio Apache-2.0 部分按 tag 对版后分层标注。

## 教务(jw)

- 批 0 共享静态层: JwScriptMask(等长遮罩)/JwScriptSource(Unicode 标识符文法+lookbehind,fancy-regex)/JwScriptJson(按字段结构识别)+周次/作息/边界共享层+schools.json(2890 条)加载+草稿 Codec。104 夹具红绿。
- 批 1 导入管线: CourseImportPolicy 全量契约、NewTableImport 端口+事务、来源快照与更新资格双字段、DECLARED_ONLY/QZ title 守卫、TYPE_PRIORITY 用 IndexMap 保序。
- 批 2 WebView 登录壳: wry 独立顶层窗口,cookies_for_url 提取交 reqwest cookie jar;UA 销毁重建、viewport 钉 1024px JS、下载监听、多帧捕获逐项对位;Linux GTK 循环共存是最大风险,P0 原型先验。
- 批 3 头部族: zf_new(788)/qz(415+变体)/kingo_new(211)/chaoxing(146)/classic_eams(62)/wisedu(58)。
- 批 4 次级族: zf/urp/cf/shuwei/sg_asset(vendored 292 文件原样搬运+sha256 复核)。
- 批 5 长尾: 9 参数化行映射约 50 声明型+研究生院+约 50 单校+WakeUp 兼容(纯 HTTP 可提前)。
- SOP 纪律: 任何教务适配先读 jw-cross-verify-sop(v1.28);跨语言 invariant 扩成 Kotlin/JS/Rust 三端;测试只锁双端共识行为;致谢前置。258 个安卓 jw 测试类是移植正确性验收锚,逐批移植。

## 悬浮小窗(widgets)

egui 多 viewport(eframe viewport API)实现无边框置顶小窗,五形态(今日/周网格/画廊等)对位安卓五类;几何契约(WidgetSizeCore 尺寸档位、画廊行缩放、滚动归属: 网格恒静止其余超出才滚)、紧凑窗、别名开关 1:1;管理页/样式库/编辑页全保留,「添加到桌面」语义改为「创建悬浮小窗」。位图渲染路径(安卓 RemoteViews)改为直接 egui 绘制,几何与字号预算契约不变。

## 桌面集成(desktop)

托盘(显示主窗/今日速览/退出)、通知(notify-rust,提醒调度对位安卓 AlarmManager 语义: 课前提醒/明日提醒/每日提醒/免打扰)、自启(auto-launch)、.sleepy/.sleepybackup 文件关联(Windows 注册表/Linux desktop 文件)、单实例、窗口几何记忆。打包: Windows portable zip+exe,Linux deb+AppImage;CI 矩阵 windows-latest+ubuntu(jammy 容器保 glibc),GUI 冒烟 xvfb+llvmpipe。

## 验收(双轨)

1. 契约轨: 安卓纯逻辑测试(数据/格式/教务/几何/布局)逐条移植成 Rust 测试,红绿验证(先对旧实现红,再对新实现绿);parity 台账 /docs/parity-ledger.json 逐项记状态(pending/in_progress/done/skip/dormant/needs_user),字段: id/domain/android_evidence(文件:行)/rust_target/test/ status/notes。
2. 金像轨: 桌面截图基线(固定种子数据+固定窗口尺寸+固定主题),数学单测锁几何;与安卓截图人工对照记录差异,异构渲染器系统性差异(AGSL half 精度/AA 覆盖率)记台账不判失败。
3. 每批完成定义: 该批契约测试全绿+cargo build 三平台 CI 绿+台账更新+commit(verify 行只写真实执行)。

## 边界

- Always: 契约测试先行;台账逐项记;基线行号对 b356e2349;维护者自己的 commit 使用邮箱 lingion@hrbeu.edu.cn，外部贡献者使用自己的身份;无 Co-Authored-By,无 Fixes/Closes/Resolves。
- Ask first: push/开 PR/发版/改用户全局配置/删除用户数据。
- Never: 破坏性迁移;凭印象写教务 regex;把安卓现状缺陷静默修复;跳过致谢前置。

## 风险与原型验证(P0 先行)

1. P0 构建通路: rsproxy 项目级配置+eframe 0.38+wgpu 30 hello window(macOS 本机)。
2. P0 wry 登录窗与 eframe 共存+cookie 提取(Linux GTK 循环,CI 验)。
3. P0 CJK 字体子集内嵌+M3 字阶+竖排标点。
4. P1 IME 中文输入(Windows 微软拼音/Linux fcitx5,CI+真机)。
5. P1 玻璃 backdrop 管线帧率与 DPI。
6. P1 竖排课名字形旋转与度量对齐。
7. P2 托盘/通知/自启冒烟;CI 矩阵 reqwest ring 编译。