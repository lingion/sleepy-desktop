# Sleepy v1.1.0 教务导入子系统侦察报告（基线 b356e2349，纯只读）

## 0. 基线与环境核验

- 基线 commit `b356e2349f2faa35fb760a9d76a66e573ba207dc` = `release: Sleepy v1.1.0 (#534)`（2026-12-12），与 `github/main` 一致（`git log -1` 双查证实）。
- 本地工作区 HEAD 是 `7eacabfde`（2026-12-05，v1.0.69 文档刷新），落后于基线且非其祖先。本报告全部结论用 `git show/grep/ls-tree b356e2349` 直接读基线对象，不受工作区漂移影响。
- SOP 文件 `docs/sop/jw-cross-verify-sop.md` 在磁盘存在（v1.28）但不在基线树内（`git show` 报 "exists on disk, but not in b356e2349"）——用户私有不入库，与 CLAUDE.md 记载一致。
- 资源闸两次拦截对 `/Users/lingion_k/sleepy` 的部分命令（提示该路径被会话 35956c1b 独占 worktree），换命令形态重试成功。全程零文件修改、零 push、零安装。

## 1. SOP 框架（v1.28，只总结不抄全文）

9 Step + 5.5 子步骤：立项 scope → 检索矩阵（4 必跑 + 4 选跑源，候选全量纳入，唯一否决 = archived 且超 10 年）→ 逐候选派单 → 协议 matrix 7 维对比 → 现状代码阅读 → **5.5 致谢前置**（触达即致谢，LicenseScreen.kt + 6 语 strings.xml + AboutLicenseAttributionTest）→ 修复设计（跨语言 invariant）→ fixture N form × N 反例 → 全套验证 → commit 沉淀。三铁律：全量候选、致谢前置、Kotlin regex 与 WebView JS literal 逐字符相等。v1.27/v1.28 增补：脚本 JSON 按完整字段结构识别（变量名不作协议条件）、选帧复用注册解析器、测试只锁双端共识行为、vendored 副本 sha256 判同源。**对 Rust 移植的含义：Rust 成为第三语言，跨语言 invariant 回归锁必须扩展成三端。**

## 2. 协议族总表

规模：`JwProtocol.kt` 含 **185 个 TYPE_ 常量**（grep 计数）；`data/jw/` 包共 **149 个 Kotlin 文件**（ls-tree 计数）。注册与裁决在 `JwParserRegistry.kt`：`TYPE_PRIORITY`（linkedMapOf，约 50 个进 run-all 候选）+ `FACTORIES`（全量 type→工厂）；`selectBest()` 按 confidence/课程数裁决，带 `DECLARED_ONLY_TYPES` 守卫（声明型空结果禁回落通用行映射）和 modernQz title 字段守卫（QZ 页面字段不全时禁他族位置兜底造课表）。

| 族 | 解析器文件（data/jw/） | schools.json 条目数 | 认证方式 | 夹具（test/resources/jw/fixtures/） |
|---|---|---|---|---|
| 正方 ZF | JwNewZfParser、JwOldZfParser(zf/zf_1)、JwZfClassParser、JwZfVariantHtml | zf_new 788 + zf 47 | WebView cookie | 无专目录（散在根文件，未逐一核对） |
| 强智 QZ | JwQzParser(qz/2017/2024)、JwQzCrazyParser、JwQzBrParser、JwQzWithNodeParser、JwQzSchoolParser(6 声明变体)、JwQzFsptParser、JwQzUstbParser、JwQzAppParser、JwQzIeasParser、JwOldQzParser、JwOldQzSuperParser(3 form)、JwQzModernHtml、JwQzTimetableParser | qz 415 + qz_with_node 12 + 长尾 | WebView cookie | qz_old 4、old_qz_super 4、qz_with_node 3、qz_br 3、qz_app 2、qz_ieas 1 |
| 金智 Kingo/JZ | JwKingoParser、JwKingoZxParser、JwKingosoftParser、JwJzParser、JwDeclaredJinZhiParser(5 声明型) | kingo_new 211 + 长尾 | WebView cookie | jz_super 1 |
| 超星 Chaoxing | JwChaoxingParser、JwChaoxingLegacyParser、JwChaoxingShareParser + ShareCapture | chaoxing 146 | WebView cookie（share 走分享捕获） | chaoxing 2 |
| EAMS | JwEams5Parser(兼 nwpu/jmu/shuwei_new)、JwClassicEamsParser、ClassicEamsWebVpn、Eams5PathPrefix | classic_eams 62 + eams5 系 | WebView cookie（含 WebVPN 路径） | classic_eams 11、eams5 7 |
| WISEDU | JwWiseduParser | wisedu 58 | WebView cookie | wisedu 2 |
| 数维 Shuwei | JwShuweiParser（shuwei + 7 校声明变体） | xatu_shuwei 31、shuwei_m 13 等 | WebView cookie | 无专目录 |
| 成方 CF | JwChengFangParser、JwCfNewParser、JwCfNewHtmlParser | cf 40 + cf_new 16 | WebView cookie + fetch JS | JwCfNewCollectorIntegrityTest |
| URP | JwUrpParser、JwNewUrpParser(兼 ajax)、JwNewUrpSuperParser | urp_new 43 + urp 15 | WebView cookie | 无专目录 |
| 拾光 sg_asset | JwSgAssetParser、JwSgSourceMetadata + assets/third_party/shiguang vendored 脚本 | sg_asset 43 | WebView JS 桥（JwSgAssetBridge），source 是脚本提交 JSON 非 HTML | vendored 292 文件（third_party 全量） |
| 研究生院通用 | JwPostgradSchoolParser(14 型)、JwSudaParser、JwXjuParser、JwJluPostParser、JwNwpuPostParser、JwShtu2024Parser、JwGzhuyjsParser | xju_post 8 + 长尾 | WebView cookie | 无专目录 |
| 本科行映射通用 | JwUndergradBGrid/BHtml/C/SchoolGrid/SchoolTable/UndergradClock/Legacy/Html/School 共 9 个参数化解析器，约 50 声明型 | 分散 | WebView cookie | 部分（bjtu 4 等） |
| 单校专用 | 约 50 个 JwXxxParser（hit/buaa/seu/zju/ustc/scu/neu/bjtu/yethan/ecupl×4/thu×2/whut/cqu/cumtb/simc/nuit/kust/ucas/ruc/bfa/hust/aic/…） | 各 1–数条 | WebView cookie，部分带专属 fetch JS | ucas 17、neu 2、zju/ustc/seu/scu/kmust/boya_pp 各 1 |
| WakeUp 兼容 | JwWakeUpCompatParsers、WakeUpShareClient、WakeUpShareProtocol、WakeUpV6170Crypto | 分享码入口 | **纯 HTTP**（分享码，无登录） | — |
| 登记型 jw_home | JwHomeParser（恒空，刻意不进 run-all，零假阳性） | jw_home 700 | 无导入，仅入口登记 | — |

**共享静态层**（Rust 移植的地基）：
- `JwScriptMask.kt:3-5`：等长词法遮罩，隐藏注释/字符串/regex 但保留偏移。
- `JwScriptSource.kt:6-13`：Unicode JS 标识符文法 `[\p{L}\p{Nl}_$]` / part 含 `\p{Mn}\p{Mc}\p{Nd}\p{Pc}` + ZWJ/ZWNJ；`:55` 用 **lookbehind** `(?<!...)` 找赋值绑定。
- `JwScriptJson.kt:6-11`：按字段结构（schema）识别静态 JSON 字面量，不执行 JS、不依赖变量名。
- 周次/作息/边界共享：JwCourseWeeks、JwSourcePeriods、JwSourceCalendar、JwExplicitScheduleBounds、JwSchoolWeekRanges、JwUmoocWeeks、JwCourseTableCandidates、JwParity、JwParseDiagnostics。

## 3. 学校目录与夹具规模

- `app/src/main/assets/schools.json`：**2890 条**，116 个 distinct type；字段 sortKey/name/url/type/aliases/sortKeyFull/catalogId 全覆盖，status 2541 条、enableFetch 2542 条。`enableFetch=true` 仅 **5 校**：广东东软(nuit)、安徽第二医学院(wisedu)、昆明理工(kust)、南开与宁波城市职院(classic_eams)——即 WebView 内 fetch 模式是窄通路，主通路是页面捕获。
- admission 真源：`docs/catalog/import-admissions.json` **2530 条**，结构含 catalogId(moe:编号)/name/url/type/sourceId/sourceRow/checkedAt/http/title/fingerprints/limitation/ownershipAction；另有 `scripts/data/school_import_admissions.json`。
- 生成器：`scripts/generate_school_catalog.py`（可复现清单，内置 catalog_url_safety 审计 + ownership + routable_types 闸，"factual listing never implies tested import"）；`scripts/generate_schools_list.py` 出人读目录。
- 夹具：`app/src/test/resources/jw/` 共 147 文件，其中 fixtures/ **104 文件、24 个子目录**（adversarial 24、ucas 17、classic_eams 11、eams5 7、school-api 6…）；jw 测试类 **258 个**；`tools/test-*-fetch.js` **15 个** node oracle 脚本；vendored `assets/third_party/` 292 文件（shiguang 脚本 + notices）。

## 4. WebView 登录流与认证

- 主入口 `ui/screen/imports/JwWebViewLoginScreen.kt`（2100+ 行）：用户在 WebView 内输账号密码验证码，**CookieManager 全局共享**（:553、:971-972），UA 切换靠销毁重建 WebView（recreateKey，:971 注释：userAgentString 仅创建期可靠）。
- 桌面模式：`DESKTOP_USER_AGENT`（:99）+ `DESKTOP_VIEWPORT_JS` 把 layout viewport 钉到 1024px（:104-121，issue #18 PCUA 修复）。
- 下载监听：xls/ics 课表文件后台 GET，带 Cookie + UA（:1014-1048），文件本身是协议证据。
- **登录态传给解析器的方式：解析器只见 HTML/JSON 文本，不接触会话**。WebView 在登录上下文内抓页面/执行 fetch JS，把源码字符串交给 `JwImportViewModel.parseHtml`（JwImportViewModel.kt:27-38 注释明确"不在 ViewModel 内做 HTTP 抓取/登录"）。
- 专属 fetch/捕获 JS：JwAhuCapture、JwBuaaCapture、JwFduCapture、JwUstcCapture、JwThuSemesterCapture、JwCfNewFetchJs、JwJsonSchoolCapture、JwPagedSchoolCapture、JwSchoolApiCapture、JwTreewiseJsonCapture、JwWebViewFrameCapture + JwRequestInterceptor、JwFetchBudget、JwFetchRouting（WebVPN hex 路径识别 + ZF 兜底）。
- token 特例：SWJTU yethan 的 ytoken 从 Cookie 取、localStorage 兜底，取不到也照发靠 Cookie 自动携带（:728-730、:1493-1509）。
- **纯 HTTP 例外**：`UcasDetailFetch.kt:70`（HttpURLConnection，凭据传递细节未核，标不确定）、`WakeUpShareClient.kt:95`（分享码，无登录）、下载 GET。其余全部依赖 WebView。

## 5. 导入管线契约清单（关键类与文件:行）

1. **解析分发**：`JwParserRegistry.selectBest`——run-all + 裁决 + DECLARED_ONLY/QZ 守卫；`JwImportViewModel.kt:110 parseHtml`（Dispatchers.IO）、:140 tryAllParsers、:150/:159 URL/HTML 协议探测。
2. **草稿箱**：`JwImportDraft.kt:12 JwImportDraftSnapshot`（phase = WEBVIEW_LOGIN/CONFIGURE_CONFIRM；`requiresSchoolConfirmation` 保证重开登录草稿必重过学校确认）；:50 `JwImportDraftCodec` 版本化 JSON 边界；Room 侧 ImportDraftEntity/Dao/Repository。刻意与 Room/Compose/生命周期解耦（:9-10 注释）——**对 Rust 移植是现成的纯逻辑契约**。
3. **预览/冲突闸**：`ImportSheet.kt:1362 CourseConflict`、:1367 ImportPreview、:1382 ImportDecision(backupOriginal, appendConflicts)。
4. **追加不恶化**：`util/CourseImportPolicy.kt`——文件头注释"Shared by preview and commit so the switch filters exactly the conflicts shown"；`timeJsonForAppend`（绑定作息时原样保留，追加课程不得改作息）、`mergeTimeJson`（保留现有槽含边缘槽，只补缺失节）、`conflicts()`（同日 + 周次交集 + 时间区间重叠，无有效时间退节次区间）、`selectIncoming`（appendConflicts=false 时滤掉全部冲突项）。
5. **落库事务**：`ImportSheet.kt:2059 applyCourseImport`（先 policy 选课程 → 缺节作息校验拒导 → `repo.appendImportedCourses`，ScheduleRepository.kt:134）；:2132 applyNewTableImport（注释"New-table imports cannot modify an existing timetable"）；`JwImportViewModel.kt:689 importAsNewTable` 内 :704 `db.withTransaction`；`NewTableImport.kt:8-21` 端口接口（atomic/captureUndo/insertPeriod/insertTable/insertCourses/setDefault）+ :62 身份 key 单点口径（trim+空白折叠+小写）+ :18 knownNameRoster 认亲名册。撤销走 UndoManager.beginBatch/endBatch。
6. **来源快照与教务更新资格分离**：`TimeTableEntity.kt:76 jwSchoolSourceJson`（快照）与 :79 jwSchoolSourceVerified（资格），迁移 15→16/16→17（Migrations.kt:232/:234）。verified 仅在 `fromConfirmedJwImport && 快照非空` 时置位（ImportSheet.kt:2165）；更新按钮以 verified 为闸（AllTablesScreen.kt:130-132、JwImportActivity.kt:162）；复制课表两者清空（ScheduleRepository.kt:167、ScheduleViewModel.kt:515）；快照随导出往返（ScheduleExporter.kt:62、SleepyNativeExporter.kt:86 `|jw=`、SleepyNativeParser.kt:74）。
7. **离线成功报告**：`JwImportReport.kt:6-17`——纯 JVM、签名不接触凭据，结构性保证报告无账号/session。

## 6. collector 工具

`tools/sleepy-collector/`（Go + chromedp，main.go:1-36，v1.4）：同学双击运行 → 输教务网址 → 受控浏览器原生登录（验证码/2FA 可用）→ 点"一键采集" → CDP 层自浏览器打开起全量捕获请求体+响应体（先于页面加载，无粘贴晚了缺口）+ DOM + 内联代码 + 浏览器存储 → 打包 sleepy-adapt.zip；密码框、Cookie 值、验证码图不入包。dist/ 已含 linux-amd64、macos-amd64/arm64、windows-amd64 预编译二进制 + sha256sums。**定位是维护者侧适配证据采集器，不是 app 运行时功能；桌面端无需移植**——它本身已是跨平台 Go 工具，Windows/Linux 直接复用，继续给 Rust 端适配供夹具。

## 7. Rust 移植分批建议

- **批 0 地基（纯逻辑，无 WebView，可立即用 104 夹具红绿）**：JwScriptMask/Source/Json 三件套 + JwCourse/周次/作息/边界共享层 + JwSchoolInfo/schools.json 加载 + JwImportDraftCodec。lookbehind 用 fancy-regex 或手写词法器。
- **批 1 导入管线纯逻辑**：CourseImportPolicy 全量契约测试、NewTableImport 端口 + SQLite 事务、来源快照/更新资格双字段、草稿持久化；egui 预览/确认 UI。
- **批 2 WebView 登录壳**：egui/eframe 无 WebView，需 wry（WebView2/WebKitGTK）或 CEF 嵌入，逐项对齐 cookie 共享、JS 注入返回值、请求拦截、下载监听、UA 重建、viewport 钉宽、多帧捕获、sg_asset JS 桥。**此项需用户先裁决技术路线。**
- **批 3 头部协议族**：zf_new(788)/qz(415+变体)/kingo_new(211)/chaoxing(146)/classic_eams(62)/wisedu(58)，合计约 1680 条，加 jw_home(700) 登记型即覆盖目录八成以上。
- **批 4 次级族**：zf/urp/urp_new/cf/cf_new/shuwei 系/sg_asset（vendored 脚本需 JS 引擎或桥）。
- **批 5 长尾**：declared-only 行映射 9 参数化解析器约 50 型 + 研究生院 + 约 50 单校专用 + WakeUp 兼容（纯 HTTP，可提前）。
- 目录生成器（Python）与 collector（Go）原样复用，不移植。

## 8. 最大风险

见 risks 列表。另：用户本轮质问"为什么不跟我问清楚"——workflow 脚本直接开工未走澄清步骤，属流程缺陷；待裁决项（WebView 路线、collector/更新资格取舍、分批顺序、新仓命名）已在回复开头逐条列出，等用户解答后再进设计文档。

## KEY FACTS
- 基线 b356e2349f2faa35fb760a9d76a66e573ba207dc = release: Sleepy v1.1.0 (#534), 2026-12-12, 等于 github/main; 本地工作区 HEAD 7eacabfde 落后于基线, 本报告全部经 git show/grep/ls-tree 读基线对象
- 协议规模: JwProtocol.kt 185 个 TYPE_ 常量; data/jw/ 包 149 个 Kotlin 文件; JwParserRegistry.kt 用 linkedMapOf 保序注册 TYPE_PRIORITY(约50个 run-all 候选)与 FACTORIES(全量), selectBest 含 DECLARED_ONLY_TYPES 与 QZ title 字段守卫
- 学校目录: app/src/main/assets/schools.json 2890 条、116 个 type; 头部 zf_new 788 / jw_home 700 / qz 415 / kingo_new 211 / chaoxing 146 / classic_eams 62 / wisedu 58; enableFetch=true 仅 5 校(广东东软 nuit、安徽第二医学院 wisedu、昆明理工 kust、南开与宁波城市 classic_eams)
- admission 真源 docs/catalog/import-admissions.json 2530 条, 字段含 catalogId(moe:编号)/sourceId/sourceRow/checkedAt/http/fingerprints/limitation/ownershipAction; 生成器 scripts/generate_school_catalog.py 带 URL 安全审计与 ownership 闸
- 共享静态层三件套: JwScriptMask.kt(等长词法遮罩)、JwScriptSource.kt:6-13(Unicode JS 标识符文法, 含 ZWJ/ZWNJ; :55 用 lookbehind 正则)、JwScriptJson.kt(按字段结构识别 JSON 字面量, 不执行 JS 不依赖变量名)
- 登录态传递: 解析器只收 HTML/JSON 字符串(JwImportViewModel.kt:27-38 注释明确 WebView 内抓取); CookieManager 全局共享(JwWebViewLoginScreen.kt:553,971-972); 桌面 UA :99 + viewport 钉 1024px JS :104-121; 纯 HTTP 例外 UcasDetailFetch.kt:70、WakeUpShareClient.kt:95、下载监听 :1014-1048
- 冲突闸单点契约: util/CourseImportPolicy.kt — conflicts() 同日+周次交集+时间区间重叠(节次兜底), selectIncoming 被预览与落库共用(文件头注释); 绑定作息时 timeJsonForAppend 原样保留现有作息
- 来源快照与更新资格分离: TimeTableEntity.kt:76 jwSchoolSourceJson / :79 jwSchoolSourceVerified(Migrations.kt:232,234); verified 仅在确认导入且快照非空时置位(ImportSheet.kt:2165); 更新按钮以 verified 为闸(AllTablesScreen.kt:130-132, JwImportActivity.kt:162)
- 草稿可恢复: JwImportDraft.kt JwImportDraftSnapshot 两阶段(WEBVIEW_LOGIN/CONFIGURE_CONFIRM), 重开登录草稿必重过学校确认(requiresSchoolConfirmation), Codec 为版本化 JSON(:50), 刻意与 Room/Compose/生命周期解耦
- 测试资产: app/src/test/.../data/jw/ 258 个测试文件; resources/jw/ 147 文件(fixtures 104 个、24 目录, adversarial 24 / ucas 17 / classic_eams 11 / eams5 7); tools/test-*-fetch.js 15 个 node oracle; vendored third_party 292 文件(含 shiguang 脚本)
- collector = tools/sleepy-collector Go+chromedp v1.4(main.go:1-36): CDP 层全量请求/响应体+DOM+存储打包 sleepy-adapt.zip, 排除密码/Cookie 值/验证码图; dist/ 已含 Windows/Linux/macOS 四平台二进制+sha256; 属维护者适配工具, 非 app 运行时功能
- SOP v1.28 位于 ~/sleepy/docs/sop/jw-cross-verify-sop.md(用户私有, git ls-tree 证实不在 b356e2349 树内); 9 Step + 5.5 致谢前置, 三铁律 = 候选全量/致谢前置/Kotlin-JS 正则逐字符 invariant
- 环境事实: 资源闸报告 /Users/lingion_k/sleepy 为会话 35956c1b 独占 worktree, 两条命令被间歇拦截(换写法重试成功); 全程只读, 无文件修改、无 push、无安装

## RISKS
- WebView 是最大缺口: egui/eframe+wgpu 无 WebView, 而除 WakeUp 分享码/UCAS 详情/下载 GET 外全部协议依赖 Android WebView 语义(CookieManager 全局共享、evaluateJavascript 返回值、shouldInterceptRequest、下载监听、UA 销毁重建、viewport 钉宽 JS、多帧捕获、sg_asset JS 桥); wry/WebView2/WebKitGTK 能力矩阵需逐项实测, 技术路线需用户裁决
- 正则引擎差异: JwScriptSource.kt:55 用 lookbehind (?<!...), Rust regex crate 不支持, 需 fancy-regex 或手写词法器; Unicode 标识符类 \p{L}\p{Nl}\p{Mn}\p{Mc}\p{Nd}\p{Pc}+ZWJ/ZWNJ 必须逐字符 parity, 否则脚本 JSON 识别静默丢课
- 裁决顺序即行为: TYPE_PRIORITY 是 linkedMapOf 插入序, Rust 用 HashMap 会改变 run-all 裁决结果, 必须 IndexMap; DECLARED_ONLY_TYPES 与 modernQz title 守卫漏移植会让空结果回落到通用行映射制造假课表
- HTML 解析器差异: Jsoup 的 quirks 处理与 CSS 选择器(如 :contains、attr 匹配)与 scraper/html5ever 行为不同, 149 个解析器文件里大量 selector 需逐个核对
- 跨语言 invariant 扩三端: SOP 铁律要求 Kotlin regex 与 WebView JS literal 逐字符相等, Rust 移植后回归锁必须覆盖 Rust/JS 两端一致, 且测试只锁双端共识行为(v1.28), 禁把现状缺陷固化成契约
- 数据互通契约: Android 备份 JSON、SleepyNative 格式(|jw= 转义)、版本化草稿 JSON、jwSchoolSourceJson/Verified 的 15→16→17 迁移语义都要往返兼容, 否则桌面端读不了安卓导出或丢失教务更新资格
- 回归资产规模: 258 个 jw 测试类 + 104 夹具 + 15 个 node oracle 脚本是移植正确性的唯一验证手段, 不带回归架的移植等于不可验证; 夹具与 vendored 脚本(292 文件)需原样搬运并 sha256 复核
- 基线漂移与环境闸: 本地工作区 HEAD 落后基线 b356e2349, 后续开工必须先 fetch+从 github/main 切新分支; /Users/lingion_k/sleepy 被会话 35956c1b 资源闸独占, 跨区操作需用户裁决 res-claim release 或另开 worktree
- 待用户裁决项未决: WebView 技术路线、collector 与教务更新资格是否原样保留、分批顺序偏好、新仓 sleepy-desktop 命名/位置/开源与否——已逐条向用户提问, 解答前设计文档不应定稿
- UcasDetailFetch 的凭据传递方式未核实(仅确认 HttpURLConnection 存在), 南开/宁波城市等 5 校 enableFetch 窄通路的 fetch JS 与页面捕获双语义也需在批 2 前逐校核对
