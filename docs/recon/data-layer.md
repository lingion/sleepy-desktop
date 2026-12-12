# Sleepy v1.1.0 数据层侦察报告（供 Rust/egui 重写）

## 0. 基线核验
- `github/main` = `b356e2349f2f…` "release: Sleepy v1.1.0 (#534)"（git log 输出）。本地工作区 HEAD = `7eacabfde`（v1.0.69 docs），落后基线 12 commit。`git diff --stat HEAD b356e2349 -- …/data` 仅 4 个 jw 文件有差（ClassicEamsWebVpn/Eams5PathPrefix/JwImportViewModel/JwParseDiagnostics），**本报告引用的实体/迁移/解析器/仓库/备份文件在两版本间字节一致**，行号可直接对基线使用。
- docs/ 目录被另一会话资源闸独占，文档内容一律经 `git show b356e2349:docs/…` 读取，未触碰对方工作区。全程只读，未改文件未 push 未安装。

## 1. Room 实体总表（DB=sleepy.db，version=19，AppDatabase.kt:21,38）

### courses（CourseEntity.kt:13-129）
索引: tableId / day / (startWeek,endWeek)；FK tableId→time_tables.id ON DELETE CASCADE。
| 列 | 类型 | 默认/语义 |
|---|---|---|
| id | Long PK auto | |
| groupId | String | 课程组身份，同课多节次共享；编辑/删组按此 |
| tableId | Long FK | |
| courseName/teacher/room/note | String | 后三者默认 "" |
| alias | String default '' | 组级属性；仅展示场景用，身份场景恒原名（:47-52） |
| day | Int | 1-7，周一=1 |
| startNode | Int | 1-based；边缘槽位可为 0/-1/N+1 |
| step | Int | **跨度（持续节数），非终点** |
| startWeek/endWeek | Int | |
| type | Int=0 | 0每周/1单/2双/3显式周集；解析器缺类型默认 3 非 0（:70-74） |
| color | String | ARGB "#FF6750A4"；语义随 colorMode（:76-84） |
| colorMode | Int default 0 | 0 GROUP/1 AUTO(渲染时 golden angle 137.508°)/2 CUSTOM |
| ownTime | Bool=false | 与 isIrregularTime **永远同值**（§5 同步契约 :96-98） |
| isIrregularNode/isIrregularTime | Bool default 0 | 边缘槽位卡 / 卡级时间覆盖（issue#23） |
| startTime/endTime | String "" | "HH:mm"，仅 ownTime 时用 |
| credit | Float 0 / level Int 0 | WakeUp 兼容遗留 |
| fixedDate | String? default NULL | ISO 日期单次课，**绕过调休**（:122-123） |
| selectedWeeks | String default '' | type=3 显式周集，逗号分隔升序；空=沿用区间；encode 去重升序滤 w>0（:195-204） |

`inWeek`（:139-149）: 先钳 [startWeek,endWeek]，type=3 且 explicitWeeks 非空以集合为准，非法 type 防御性返回 true。`normalizeNode`（:178-185）: isIrregularNode 直接返回（禁按时间重映射）；ownTime 课经 timeToNode 反算等效 startNode/step。

### time_tables（TimeTableEntity.kt:13-79）
id PK auto / name / startDate "yyyy-MM-dd" / maxWeek=20 / nodesPerDay=12 / timeJson=DEFAULT_TIME_JSON / color="#FF6750A4" / isDefault=false / smartConfigJson=""（空=手动模式）/ createdAt / **periodTableId Long?**（单向指向 period_tables，一作息表可被多课表引用 :48-52）/ preBindSnapshotJson=""（{t,n,s} 三元组快照，首绑写入一次，换绑不刷新，解绑恢复 :55-61,101-127）/ reminderEnabled=1 / reminderOverride Bool? NULL / importSourceJson="" / jwSchoolSourceJson="" / jwSchoolSourceVerified=0。
`hydratedWith(periodTable,date)`（:89-94）: 绑定存在→nodesPerDay/timeJson(经 effectiveTimeJson(date))/smartConfigJson 全部以作息表为准，兼容列保留仅作回退。

### period_tables（PeriodTableEntity.kt:22-46）
id PK auto / name / nodesPerDay=12 / timeJson / smartConfigJson / **comboScheduleJson=""**（夏令冬令组合）/ createdAt / updatedAt；索引 createdAt。`effectiveTimeJson(date)`（:48-55）经 EffectivePeriodResolver，损坏存量回退单一作息并 Log.w。

### import_drafts（ImportDraftEntity.kt:14-23）
id String PK（导入流显式给 id，幂等重试）/ sourceType="" / sourceUrl="" / payloadJson（对 DB 层不透明，契约演进免迁移）/ createdAt / updatedAt。

### calendar_import_records（CalendarImportRecordEntity.kt:10-29）
id PK auto / tableId / courseId / eventDate String / calendarId / eventId / batchId / fingerprint / alarmRequested Bool / createdAt。**唯一索引 (tableId,courseId,eventDate,calendarId)** + tableId、batchId 普通索引。只记 Sleepy 自建日历事件防重复同步。

### course_colors（CourseColorEntity.kt:17-26）
复合 PK (tableKey,groupId)，hue Float。tableKey 恒 "__global__"（保留每表配色维度）。hue 绑 groupId 跨导入/改名稳定（认亲继承）；写路径仅 ViewModel/导入层，CLASSIC 档不读。

### 迁移链（Migrations.kt:185-230）
3→4 colorMode；4→5 isIrregular 双列+ownTime=1 回填；5→6 alias；6→7 import_drafts；7→8 period_tables 建表+**每旧课表生成同 id 作息表并绑定**（不意外共享 :67-102）；8→9 preBindSnapshotJson；9→10 calendar_import_records；10→11 reminderEnabled；11→12 course_colors（不回填）；12→13 fixedDate；13→14 reminderOverride；14→15 importSourceJson；15→16 jwSchoolSourceJson；16→17 jwSchoolSourceVerified；17→18 comboScheduleJson；18→19 selectedWeeks。
另有 onOpen 修复回调：maxWeek<1 时按课程 endWeek 最大值修复（AppDatabase.kt:45-55）。严禁 fallbackToDestructiveMigration（:66-67）。导出 schema JSON 现存 10..19（`git ls-tree app/schemas`），**v1-9 无导出 schema，Rust 端读旧库只能靠迁移 SQL 反推**。

## 2. sleepy-v1 原生格式（.sleepy）
规范文档 `sleepy-v1-终稿规范.md` 在 SleepyNativeFormat.kt:9 被引用但**不在仓内**（git ls-tree 全树无命中，用户私有不入库）；契约以代码+测试为真源。
- **magic**（SleepyNativeFormat.kt:23-43）: `^[>\s]{0,4}[#＃]{1,2}\s*sleepy[\s\-_－]*v(\d+)` 大小写不敏感，须在前 32 个非空行内；v>1 硬拒并提示升级（ScheduleParser.kt:122-123），v1 走原生解析（:124-125）。
- **行型**: `T表名|startDate|maxWeek|nodesPerDay|n=计数[|source=JSON][|jw=JSON]`（未知扩展键静默忽略=v2 契约，Parser:76）；`N节号|HH:mm|HH:mm`；`Nd`=12 节冻结预设展开；`P名|id|节数`+`Pd`/`Pn`（issue#40 作息区块，恢复共享关系的键=sourceId）；`C` 课程行；`z|chk=crc32:xxxxxxxx`；`#`注释忽略；二次 magic/T 头→dropped+warning 不硬拒（Parser:113-136）。
- **C 行恒 10 列**: 名|day|节次span(S-E)|周次spec|教师|教室|色token|备注|时间span(HH:mm-HH:mm,可空)|组token；**可选 11 列 alias、12 列 fixedDate**（Parser:399-528, Exporter:229-250）。名称是行存在性唯一充分条件；GBK 乱码 U+FFFD 响亮丢弃（:421-422）。
- **三态处置**: 空=默认不上报；形状合法越界=钳制+整行入 dropped；形状非法=丢行+dropped（Parser:13-16,315-320）。钳制界: maxWeek 1..60 默认 20、nodesPerDay 1..30、周 1..300、day 1..7。默认周次空=WeekSpec(1,16,3)（:448）。nodesPerDay=max(声明,课程到达)（:239-247）。
- **转义 8 字符** `\ | " \n \t < { (`；unescape 仅 \n\t 特译其余 \x→x，尾部孤立 \ 字面（Format:48-87）。切列反斜杠感知；半角列数<10 时全角｜重切且仅恰 10/11 列采纳（Parser:409-415）。
- **周次文法**（Format:191-243）: 裸单数字=只上该周(type3)、区间无后缀=每周、后缀 单/奇/o/odd→1 双/偶/e/even→2 定/散→3；显式周集 "3,5,7-9定"；导出规范形 type0 恒带横线、type3 恒带后缀，连续段压缩。
- **色 token**: 空/0=默认色；1..9=冻结调色板（Format:93-97）；#RRGGBB 补 FF；#AARRGGBB 原样；自动色哨兵 #FF6750A4 导出为空（:102-124）。
- **groupId 权威**（Parser:544-564）: 非空 token 按分区分组，空 token 按归一名（trim+空白折叠+lowercase）；`UUID.nameUUIDFromBytes((tableName+"|"+key).bytes)` = **MD5 型 v3 UUID，Rust 须用 uuid::Builder::from_md5_bytes 复刻**；`groupIdsAuthoritative=true` 落库绕过再分配（ScheduleRepository.kt:720-725 insertCoursesKeepingGroups）。导出契约二: 同名异组强制数字 token（Exporter:207-227）。
- **crc32**: 8 位小写 hex，范围=magic 行(含)至 z 行(不含)的**导出原文字节**（非归一文本），不符仅警告（Parser:207-228, Exporter:26）。n= 计数不符仅警告；导出端 partition 未实现按课程数计（Exporter:258-261）。
- **文件/分享形态**: file=body+z 行；share=【来自Sleepy】+`<<<SLEEPY-BEGIN/END>>>` 包裹无 chk；raw body 供网页链接（Exporter:14-57）。纯作息导出: 0 C 行+P 区块→T9 路径只建作息表；JSON 形态用 WakeUp 字段名 startTime/endTime（Exporter:149-167）。
- **网页分享链接**（SleepyShareLinkCodec.kt:15-50）: raw body→raw DEFLATE(RFC1951 nowrap)→AES-128-GCM(12B IV,128bit tag,AAD="sleepy-share-v1"，密钥=SHA-256("sleepy-web-share-v1-key")[0..15] **硬编码**)→[0x01||IV||ct+tag]→Base64URL 无 padding→`https://sleepy.is-my.app/preview/#share=`。压缩上限 65536B/解压 524288B。

## 3. 六类旧格式+ICS 兼容
分派链（ScheduleParser.kt:118-138，顺序即优先级）: sleepy-v1 magic → Excel frameset 明确报错(issue#6) → `courseDetailJson` WakeUp 分享文本(URL 编码 JSON, :248) → `{`+courses/tableInfo WakeUp JSON(:380) → BEGIN:VCALENDAR/VEVENT ICS(:497) → HTML 标签开头(:1286) → CSV 表头(:1059) → 纯文本(:899)。预处理: 全角归一(:199-216)+SLEEPY marker 提取（2-4 个任意括号容错 :182-197）+TIME-BEGIN/END 作息块自愈(:70-87)。**source/jw 来源元数据用原文列不做宽容归一**（Parser:104-110, SleepyNativeParser:60-75）。
- **ownTime 六格式恢复**（issue#55）: WakeUp JSON/分享带 startTime/endTime 则恢复（:396-425,448-476）；CSV/HTML 专列 "是/true/yes/1"（:1082-1133,1371-1416）；ICS DESCRIPTION 第 4 行 `\nHH:mm-HH:mm`（:539-544）；纯文本行尾时间列（:1001）；sleepy-v1 第 9 列。**节次列与时间列语义分离**: ownTime 行的私有时间不入公共作息收割（:1131-1134）。
- **maxWeek**: ParseResult.maxWeek=0 表示旧路径未声明（:1464-1465）；WakeUp JSON 读 tableInfo.maxWeek（:434）；sleepy-v1 由 T 行声明并钳制。
- **ICS 轮转**（:497-676）: 锚=最早 DTSTART 所在周一；weekOf=(days/7)+1；UNTIL 对齐回同星期几（:563-565）；INTERVAL=2 或全单周同奇偶间距 2→单/双周；聚合键 (name,day,node,step,teacher) **room 不进键**（每周换教室防误判假单双周 :582-586）；散周按 room-run 分段合并。NEU 特例 PRODID NEU_Wisedu2Wakeup→教学块模型整表重建（issue#28, :506-512,667-668）；非 NEU 逐事件收割节次边界，跨午/晚多节块只锚两端不均匀切（:683-708）。
- **ICS 导出**（ScheduleExporter.kt:113-196）: startDate 归一周一；单双周选首个实际发生周+INTERVAL=2；fixedDate 单事件无 RRULE；DESCRIPTION 写 "第X - Y节\n教室\n教师[\nHH:mm-HH:mm]" 无损闭环；transfers 非空时按 occurrences 逐日展开写 fixedDate 事件。WakeUp JSON 导出含 selectedWeeks/fixedDate/startTime/endTime/importSourceJson/jwSchoolSourceJson（:26-68）。
- **导入入口**: 粘贴文本/教务直连/AI 截图提示词+粘贴/文件 SAF/外部 ACTION_VIEW（ImportSheet.kt:414-517, ImportReceiverActivity.kt:17-24）；网页分享链接编解码在 ShareScheduleSheet/ExportScreen。草稿经 import_drafts 持久化幂等。

## 4. 节次表/作息模型
- **多课表绑同一节次表**: TimeTable.periodTableId 单向指针，改作息表=所有绑定课表立即按新作息解释节次，**课程 startNode/step 不重算**（2026-09-15 用户拍板，PeriodTableEntity.kt:16-18）；例外=边缘节次随标准上界顺延时原子迁移边缘引用（ScheduleRepository.kt:634-647）。绑定/换绑/解绑快照语义见 §1 time_tables。悬空引用回退兼容列（ScheduleRepository.kt:537-541）。删作息表前把完整作息落回各绑定课表（:665-677）。
- **夏令冬令**: period_tables.comboScheduleJson，EffectivePeriodResolver（:26-115）: base 必须 1..366 节连续编号完整；publicSchedules 数组**源顺序即优先级**，闭区间 [startDate,endDate]，空隙用 base；差异行恒 source 形状 number/startTime/endTime，base 可 native node/start/end 或 source 形状但**禁混用**；严格 HH:mm、禁重复键（自写扫描器 :124-147）、重叠/倒序拒绝；defaultClassDuration/BreakDuration 仅元数据不重建钟点。损坏存量回退 timeJson（PeriodTableEntity.kt:50-54）。
- **调休映射**: 存 SharedPreferences 键 `holiday_transfer_<tableId>`（AppPrefs.kt:1164），JSON [{sourceDate,targetDate,segmentId}]。**后选覆盖**: decodeTransfers 同 sourceDate 留最后一条（HolidayRange.kt:232-244）；写入 withTargetExclusivity 移除同 targetDate 或同 sourceDate 旧条目再 append，**按 sourceDate 升序**（:203-209）。取课: courseDateForDate 反查 target→source、被挪走的 source 返回 null；coursesForDate 内容跟 source 日、显示/闹钟跟目标日，fixedDate 课绕过（:150-171）。渲染 applyDaySwap 搬课+屏蔽目标日原课（issue#145, :188-201）。删表清键（ScheduleRepository.kt:500）。
- **课程时间几何**: remapCourseNodes（TimeTableUtils.kt:587-606）: 旧表取首节 start/末节 end 为绝对时间窗，新表**首节=第一个 end>课程起点，末节=最后一个 start<课程终点**，step=末-首+1≥1；孤儿课保持原节次不猜不丢。step 恒为跨度，终点=startNode+step-1，全仓一致。DEFAULT_TIME_JSON 12 节唯一权威（:53-66），与 ND_PRESET 逐值锁定。timeJson 兼容无 node 键旧格式按序号补（:80-94）；TimeSlotRow 带 edge before/after 边缘身份（:362-370）；SmartPeriodConfig（entity/SmartPeriodConfig.kt）: startTime+periodMinutes+totalPeriods+breaks/durations 模板+transition/periodAssignments 索引，validate 用 Long 防溢出、上限 23:59，derive 非法返回空。

## 5. 设置存储与撤回
- **SharedPreferences 非 DataStore**: 主文件 sleepy_prefs（AppPrefs.kt:25），93 个 KEY_ 常量+动态键。分组概览: 提醒(reminder_master/daily/tomorrow/today/before_class_*/class_dnd)、日历导入(calendar_import_*)、主题外观(theme_mode/theme_key/ui_style/nav_dock/dark_mode/language)、视图(display_mode 默认 time/grid_*/week_*/conflict_*/start_view/visible_days/period_header_*)、别名三开关(week/grid/widget_use_alias)、颜色(course_color_mode 0-2/seed_hue/-1 未初始化)、undo_depth(-1 无限/0 禁用/N 步默认 5)、节假日(holiday_overrides JSON/holiday_transfer_<id>/holiday_style/reminder_rules)、current_selected_table_id、recent_jw_schools、update_check 等（AppPrefs.kt:55-182）。自定义主题另存 custom_themes JSON 数组存种子色不存成品（CustomThemeStore.kt:14-25）。widget 四文件 widget_bindings/scroll/compact_window/today_nav（MigrationPrefsCodec.kt:92-97）。
- **撤回/重做**: UndoManager 进程内单例双栈（UndoManager.kt:43-56），**写方法内拍全库快照**（ScheduleRepository.captureForUndo :38-45，27 处调用），快照=periodTables+tables+courses+defaultTableId，**不含 course_colors/calendar_import_records/prefs**。批 beginBatch 首拍锚定本动作开始前（旧锚点作废修复）；新写清空 redo；restoring 抑制自捕获；深度 applyMaxDepth 即时裁剪；**不落盘进程死亡即失效**。恢复顺序 period→time→courses 防 FK 闪退（:55-68）。setDefault 切表不拍快照（导航非数据 :507-513）。写后 onDataChanged 刷 widget+重排提醒（:901-909）。

## 6. 备份/WebDAV
- **.sleepybackup**: 未加密 ZIP（MigrationPackageCodec.kt:14-31），manifest.json{format:"sleepy-migration",version:1,createdAt,modules}+modules/<name>.json。模块 database/preferences/widgets/persisted_state/credentials(枚举保留不进包)；DATABASE 依赖闭包自动带 PERSISTED_STATE（MigrationBackup.kt:48-63）。读包拒: 路径穿越/重复 entry/manifest 缺失/格式不符/版本更新（Codec:44-78）；**坏包在写任何本机数据前失败**（MigrationExecutor.kt:102-103）。database 模块=四表 DTO 快照（period/time/courses/import_drafts），OVERWRITE 保原 ID 按 FK 序全替+maxWeek<1 修复；MERGE 新自增 ID 重映射 FK、不动本机默认表与提醒选择（MigrationDatabaseCodec.kt:198-257）。prefs 模块带类型信封 BOOL/INT/LONG/FLOAT/STRING/STRING_SET，未知键保留，缺文件不动本机（MigrationPrefsCodec.kt:14-83）。
- **WebDAV**（WebDavClient.kt）: **仅 HTTPS**（:178）、URL 禁内嵌凭据/query/fragment、目录段禁 ./../控制字符（:179-193）；Basic UTF-8；PROPFIND depth 0/1+MKCOL 逐级建目录；PUT/GET；**禁跟随重定向**（:294-295）；备份上限 100MB、XML 2MB（:286-287）；文件名白名单 `[A-Za-z0-9._-]{1,180}\.sleepybackup`（:252-255）；超时 15/30/30/45s。凭据: sleepy_webdav prefs，密码 Android Keystore AES-256-GCM 加密（alias sleepy.webdav.password.v1），解密失败清密文要求重输（WebDavCredentialStore.kt:21-56）。**手动触发**: backup/migration/BackupScreen 无 WorkManager/AlarmManager 命中（git grep 空输出），无后台同步。

## 7. Rust 重写坑位清单
1. **v3 UUID**: groupId=MD5(tableName|key) 的 name-based UUID，serde 随机 UUID 不等价，往返分区契约破坏（SleepyNativeParser.kt:553）。
2. **crc32 对原文字节**: 宽容归一后的文本算 chk 必错；须保留 originalLines（Parser:216-218）。
3. **step=跨度非终点**、终点=startNode+step-1；remap 用 end>start 严格不等式（TimeTableUtils.kt:599-601），混用即整表错位。
4. **ownTime 与 isIrregularTime 永远同值**（CourseEntity.kt:96-98），Rust struct 建议单字段+派生，双字段独立写必漂移。
5. **type=3 语义三义**: 裸单数字/定散后缀/显式周集；解析缺省填 3 非 0；selectedWeeks 空串≠每周（CourseEntity.kt:70-74, Format:205-213）。
6. **绑定水合不回写**: hydratedWith 只读覆盖，兼容列不动；解绑必须走 preBindSnapshotJson 恢复，直接镜像覆盖=复刻 issue#40 数据破坏事故（TimeTableEntity.kt:55-61）。
7. **调休后选覆盖+升序+双向互斥**是存储契约不是 UI 细节；rusqlite 若改存表须保 last-wins 语义（HolidayRange.kt:203-244）。
8. **combo 校验 fail-closed**: 严格 HH:mm/禁混形状/禁重复键/源顺序优先级；用 serde_json 默认解析会吞重复键，需自写检测（EffectivePeriodResolver.kt:119-147）。
9. **迁移链 3→19 禁破坏性兜底**；v1-9 无导出 schema，读旧 Android 库需按 Migrations.kt SQL 反推；7→8 的每表生成同 id 作息表逻辑必须复刻否则旧库共享作息错乱。
10. **快照撤回不含 course_colors/prefs/日历记录**——1:1 复刻则保持一致；扩快照=行为变更需用户裁决。
11. **备份 DTO 缺列**: TimeTableRow 无 jwSchoolSourceVerified（MigrationDatabaseCodec.kt:52-69），备份往返丢该标志——是现状行为，重写时保持或修复需裁决。
12. **WebDAV 禁重定向+HTTPS-only+文件名白名单**是安全边界，reqwest 默认跟随重定向须显式关闭。
13. **分享链接密钥硬编码派生**（SHA-256 常量前 16B）+AAD+版本字节，与 Web 端 1:1 对称，任何字段顺序差异都解不开（SleepyShareLinkCodec.kt:15-50）。
14. **ICS room 不进聚合键**、UNTIL 对齐同星期几、NEU 块模型——三条都是实测事故修出来的契约（ScheduleParser.kt:582-586,563-565,506-512）。
15. **导入分派顺序不可换**: magic 最顶、frameset 报错先于 HTML、CSV 判据在纯文本前（ScheduleParser.kt:118-138）。
16. **规范文档不在仓内**: sleepy-v1-终稿规范.md 用户私有，契约真源=代码+SleepyNativeFormatTest 等测试；移植台账应以测试为验收锚。

## KEY FACTS
- Room DB 名 sleepy.db, 版本 19, 6 实体, 迁移链 3→19 连续, 严禁破坏性迁移 (AppDatabase.kt:21-68)
- courses 表 24 列: groupId/tableId(FK CASCADE)/day1-7/startNode/step(跨度)/type0-3/selectedWeeks逗号升序周集/ownTime与isIrregularTime同步契约/colorMode0-2/alias组级/fixedDate绕过调休 (CourseEntity.kt:13-129)
- time_tables.periodTableId 单向可空引用 period_tables, 一作息表可被多课表绑定; hydratedWith 水合真源, preBindSnapshotJson{t,n,s} 首绑快照解绑恢复 (TimeTableEntity.kt:48-127)
- sleepy-v1 行式格式: magic 窗口 32 非空行, v>1 硬拒; C 恒 10 列+可选 alias(11)+fixedDate(12); 8 字符转义; 9 色冻结调色板; Nd/Pd=12 节冻结预设; z|chk=crc32 校验原文字节 (SleepyNativeFormat.kt:23-97, SleepyNativeParser.kt:399-528)
- groupId 权威: UUID.nameUUIDFromBytes(tableName+"|"+token或归一名) v3 UUID, groupIdsAuthoritative=true 落库绕过认亲 (SleepyNativeParser.kt:544-564, ScheduleRepository.kt:720)
- 调休映射存 SharedPreferences 键 holiday_transfer_<tableId>, decode 后选覆盖+升序, withTargetExclusivity 双向互斥; coursesForDate 内容跟源日/显示跟目标日 (AppPrefs.kt:1164-1210, HolidayRange.kt:138-244)
- 夏令冬令=comboScheduleJson publicSchedules 数组序即优先级, 闭区间, 差异行 source 形状覆盖 base, 严格校验不用宽容修复 (EffectivePeriodResolver.kt:44-108)
- 课程几何: remapCourseNodes 首节=第一个 end>课程起点, 末节=最后一个 start<课程终点, step=末-首+1, 孤儿保持原值 (TimeTableUtils.kt:587-606)
- 撤回=写方法内全库快照 (27 处 captureForUndo), 进程内双栈默认深度 5 不落盘; 快照不含 course_colors 和 prefs (UndoManager.kt:43-56, ScheduleRepository.kt:38-45)
- .sleepybackup=未加密 ZIP, manifest format=sleepy-migration v1, database/preferences/widgets/persisted_state 模块, 坏包写库前拒绝, 手动触发无后台调度 (MigrationBackup.kt:10-24, MigrationExecutor.kt:93-103)
- WebDAV: HTTPS 强制/禁重定向/Basic UTF-8/100MB 上限/.sleepybackup 文件名白名单; 密码 Android Keystore AES-GCM 加密存 sleepy_webdav (WebDavClient.kt:175-300, WebDavCredentialStore.kt:21-118)
- 设置=SharedPreferences sleepy_prefs 93 个 KEY_ 常量+动态键, 无 DataStore; 备份 DTO 缺 jwSchoolSourceVerified 列 (MigrationPrefsCodec.kt:88-98, MigrationDatabaseCodec.kt:52-69)

## RISKS
- 规范文档 sleepy-v1-终稿规范.md 不在仓内(用户私有), 格式契约只能以代码+测试为真源; 需向用户索取规范原文或确认以测试锁契约
- 本地工作区 HEAD 落后基线 12 commit(仅 jw 域有差), 后续设计文档若引用 jw 文件行号须以 b356e2349 git show 为准, 不能拿工作区当基线
- Room v1-9 无导出 schema JSON, Rust 端若要直读旧 Android sleepy.db 需按迁移 SQL 反推早期 schema, 存在未验证盲区
- 备份 DTO 缺 jwSchoolSourceVerified 列(备份往返丢标志)与 countAfterPartition 未实现 partition 计数, 属现状缺陷: 1:1 复刻还是修复, 需用户裁决
- 撤回快照范围不含 course_colors/prefs/日历记录, 桌面端是否扩快照=行为变更, 需用户裁决
- WebDAV 密码依赖 Android Keystore, 桌面端无对应物; Windows DPAPI/Linux secret-service 选型需用户拍板, 且旧 .sleepybackup 的 preferences 模块含 Android 专有键, 桌面端导入语义需定义
- 调休映射/节假日覆盖存 SharedPreferences 而非 Room, rusqlite+serde 方案需决定桌面端落 DB 还是 JSON 文件, 影响 .sleepybackup preferences 模块互通
- 教务直连域(160+ 解析器/WebView 捕获)本次未侦察, 桌面端无 WebView, 该域移植方案是独立大问题, 不在本报告覆盖内
- docs 目录被并行会话资源闸独占, 本次经 git 对象读取规避; 后续会话若需直接读 docs 需等对方释放或用户裁决 res-claim release
