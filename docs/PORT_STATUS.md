# Sleepy Desktop 移植进度

## 项目与范围

2027 年 1 月 2 日，[PR #1](https://github.com/lingion/sleepy-desktop/pull/1) 合入 `main`，移植分支 `feat/desktop-port` 随后删除。之后的开发一律从最新 `main` 切短分支，PR 的目标分支是 `main`。下文出现的移植分支和各功能分支名都是当时的记录。

2026 年 12 月 26 日恢复开发。继续使用 [lingion/sleepy-desktop](https://github.com/lingion/sleepy-desktop) 的 `feat/desktop-port` 和 [PR #1](https://github.com/lingion/sleepy-desktop/pull/1)。本次调查时，远端分支为 `454af3d`，默认分支 `main` 为 `39c775f`。移植分支累计领先 841 笔提交。GitHub Issues 和 Releases 均为空，既有任务以 [设计](DESIGN.md)、[实施计划](superpowers/plans/2026-12-12-sleepy-desktop-port.md) 和 [功能台账](parity-ledger.json) 为准。

目标是按 Android v1.1.0（`b356e2349`）的功能与交互适配 Windows 和 Linux。现有 Rust 工作区已有以下实现，验收进度见下文。

| 模块 | 已有代码 |
| --- | --- |
| `sleepy-core` | SQLite 数据层、课表模型、导入导出与备份格式 |
| `sleepy-glass` | 液态玻璃渲染、轮廓几何与 Android 对照用例 |
| `sleepy-jw` | 教务解析器、学校目录与协议夹具 |
| `sleepy-app` | egui/eframe 与 wgpu 应用宿主、窗口尺寸自适应、页面、悬浮小窗、wry 登录窗及桌面集成 |

Windows CI 使用 `windows-latest`，安装包形态为便携 ZIP，教务登录窗依赖 WebView2。Linux CI 使用 Ubuntu 22.04 容器，验证 DEB、AppImage 与 WebKitGTK/GTK 共存。Linux GUI CI 使用 Xvfb 和 llvmpipe，桌面会话中的 Wayland、输入法、通知服务、托盘与自启动仍需专项验证。Xvfb 容器的通知观察项返回 `org.freedesktop.Notifications` 服务缺失。

## 线上验证

### 基线提交 `454af3d`

同一提交触发的 [PR CI 51818726673](https://github.com/lingion/sleepy-desktop/actions/runs/51818726673) 和 [push CI 51818721695](https://github.com/lingion/sleepy-desktop/actions/runs/51818721695) 均为 5 个作业通过、3 个失败。下表的细项来自 PR 运行日志和产物列表。

| 作业 | 实际结果 |
| --- | --- |
| `commit-lint` | 通过 |
| `build-release` | Linux 和 Windows 均通过编译与打包，上传 `linux-deb-appimage` 与 `windows-portable` |
| `gui-smoke` | Windows 6 个、Linux 8 个冒烟用例通过，另有 Linux GTK 共存入口独立通过 |
| `fmt-clippy-test` | 两端均在 Clippy 因 `unnecessary_box_pin` 失败，全工作区测试尚未执行到 |
| `golden` | 截图成功，[产物](https://github.com/lingion/sleepy-desktop/actions/runs/51818726673/artifacts/17861102697)含 136 张 PNG。基线目录只有占位文件，比较返回 `no_baselines`，实际比较 0 张 |

[早期 PR CI 50424601478](https://github.com/lingion/sleepy-desktop/actions/runs/50424601478) 到达了全量测试。Linux 失败项是玻璃轮廓精度，Windows 失败项是学校目录换行转换。已有提交 `4d51a6b` 和 `f0b34da` 分别处理了这两个问题，修复后仍需在同一轮双平台全量测试中复验。PR 正文中的全量测试数字缺少当前提交的线上结果支撑。

### 本次改动

| Git 提交 | 目的 | 验证状态 |
| --- | --- | --- |
| `94107c9` | 在截图工具的 WGPU 初始化作用域内固定适配器与设备请求 future，解决远程 Clippy 报出的堆分配问题 | Git 差异检查通过，等待推送后由现有 CI 验证 |

### 2026 年 12 月 26 日恢复记录

本节记录 `3974f7f` 之后的一轮 CI 恢复。此前 5 个作业通过、3 个失败的基线已经消除，除 `golden` 以外的全部作业在线上通过。

| Git 提交 | 目的 | 对应运行 | 作业结果 |
| --- | --- | --- | --- |
| `3974f7f` | 给正方形轮廓对照用例中索引 17、90、112、123 的坐标设置 16 ULP 预算，解决 Linux 与 Windows 浮点库在对称坐标归一化上的差异 | [push 51952888613](https://github.com/lingion/sleepy-desktop/actions/runs/51952888613) 与 [PR 51952894460](https://github.com/lingion/sleepy-desktop/actions/runs/51952894460) | 两端 `commit-lint`、`fmt-clippy-test`、`build-release`、`gui-smoke` 共 7 个作业全部通过，`golden` 失败 |
| `c492ec2` | 让 golden 作业输出桌面截图与安卓参照的并排对照包，便于目检 | 同上 | 未改变作业结论 |
| `e5e9267` | 把 3974f7f 删掉的实测说明写回容差调用处，标明根因、运行号与实测数值 | [push 51955712487](https://github.com/lingion/sleepy-desktop/actions/runs/51955712487) 与 [PR 51955718012](https://github.com/lingion/sleepy-desktop/actions/runs/51955718012) | 两端 7 个作业全部通过，`golden` 失败 |
| `ab85303` | 记录本次恢复的提交、运行号与逐作业结论 | [push 51957812595](https://github.com/lingion/sleepy-desktop/actions/runs/51957812595) 与 [PR 51957816016](https://github.com/lingion/sleepy-desktop/actions/runs/51957816016) | 两端 7 个作业全部通过，`golden` 失败 |

三批六个运行中 `fmt-clippy-test` 的 Linux 与 Windows 均执行到全工作区测试并通过，`build-release` 上传 `linux-deb-appimage` 与 `windows-portable`，`gui-smoke` 在 Xvfb 与 Windows 桌面均通过。此前排在玻璃轮廓用例之后的测试二进制在这一轮完整跑过，没有再出现新的失败项。

`golden` 的失败原因是基线目录为空，比较脚本返回 `no_baselines`、比较 0 张。这是待截图评审后入库基线的已知状态，本轮不处理。仍待解决：基线图片尚未入库，严格比较模式下的实际比对数仍为 0。

### 2026 年 12 月 26 日基线入库记录

项目负责人批准将 PR #2（`feat/golden-real-scene`）并入 `feat/desktop-port`，并把该 PR 对应 CI 运行拍出的 136 张截图入库为 golden 基线。

| Git 提交 | 目的 | 对应运行 | 作业结果 |
| --- | --- | --- | --- |
| `49cdc6f`（快进并入，原 PR #2 三个提交 `4ee7fc4`/`cc5e511`/`49cdc6f`） | 把课表顶栏绘制等场景改走应用真实绘制路径，消除之前 golden 截图走的是占位渲染路径的问题；并入前对应 [PR CI 51963211566](https://github.com/lingion/sleepy-desktop/actions/runs/51963211566) 的非 golden 作业全部通过 | [push 51967688706](https://github.com/lingion/sleepy-desktop/actions/runs/51967688706) 与 [PR 51967693407](https://github.com/lingion/sleepy-desktop/actions/runs/51967693407) | 未等待（基线仍为空，`golden` 预期失败，本轮不消费其结果） |
| `a1d5884` | 入库运行 51963211566（headSha `49cdc6f`）产出的 136 张截图为 golden 基线；复制前用 sha256 核对下载目录与该运行产物逐字节一致 | [push 51967990430](https://github.com/lingion/sleepy-desktop/actions/runs/51967990430) 与 [PR 51967995842](https://github.com/lingion/sleepy-desktop/actions/runs/51967995842) | 两端 8 个作业全部通过，`golden` 比较 `{"total": 136, "failed": 0, "missing": 0}` |

基线入库后两轮运行（push 与 pull_request）的 `golden` 作业均一次性通过，136 张截图全部在容差范围内，没有出现跨平台渲染抖动导致的失败，因此未对 `tests/golden/tolerance_policy.json` 做任何调整。

已知局限：这批基线截图是在 xvfb+llvmpipe 离屏软渲染下产出，玻璃主题没有真实光学效果；部分截图逐字节重复；应用尚缺表头日期与节次卡片等功能。因此本批基线锁定的是当前渲染现状本身，不代表与 Android 端的一致性，双端像素级对照仍待后续批次。`tolerance_policy.json` 顶层 `status` 仍为 `proposal_pending_controller_adjudication`（该字段针对容差数值本身是否已经控制器裁决，与本次基线 PNG 入库是两件事，故未改动）。

### 2026 年 12 月 27 日补缺件汇总记录

本轮把四个补缺件分支（PR #5 `feat/gap-attached-glass-nav`、PR #4 `feat/gap-today-header`、PR #6 `feat/gap-schedule-grid`、PR #7 `feat/gap-widget-period-header`）从 `d0b26d1` 起逐提交 cherry-pick 到汇总分支 `feat/gap-integration`，再快进到 `feat/desktop-port`。PR #3 `feat/gap-offscreen-glass` 与 PR #7 修的是同一个竖排极矮小窗夹具重复问题，本轮采用 PR #7 的做法（延伸节次跨度、不改尺寸表），PR #3 未采用。

| Git 提交 | 目的 | 对应运行 | 作业结果 |
| --- | --- | --- | --- |
| `a39b1c6`（原 PR #5 `64b3718`） | 给贴底玻璃导航条补光学背板，导航贴底场景与壳布局截图随之变化 | [汇总 PR CI 52007678548](https://github.com/lingion/sleepy-desktop/actions/runs/52007678548) 至 [52011996769](https://github.com/lingion/sleepy-desktop/actions/runs/52011996769) 系列 | 除 `golden` 比较外七个作业通过，`golden` 因基线未更新失败 |
| `27c842b`（原 PR #4 `be3cc8f`） | 单栏今日页头部补圆角卡片容器 | 同上 | 同上 |
| `5039ba2`、`e12a282`、`ed51577`、`5950779`、`2d2eb06`、`28da1d2`、`1ff843e`、`52f286d`、`e162a6f`、`2220870`、`63e9449`、`74cd092`（原 PR #6 `8c41fe7` 的 12 个提交） | 课表网格日头补日期与今天高亮、网格外框圆角、左侧节次卡、hideTime 缩字、节次卡三行布局，并修连带测试与夹具锚日上下文 | 同上 | 同上 |
| `e056332`、`d897240`、`5495954`（原 PR #7 `bb08f06`） | 小窗节次表头接上三行布局与居中对齐，竖排极矮卡夹具改为延伸节次跨度 | 同上 | 同上 |
| `72c1371` | 新增小窗节次头 `three_line` 与 `center` 截图场景，目标数 136 升到 140 | 同上 | 同上 |
| `2c00bf9` | 新增课表网格节次头 `three_line` 与 `hide_time` 截图场景，目标数 140 升到 144 | 同上 | 同上 |
| `97cdef1`、`78cb73c` | 补两处 `header_variant` 新字段遗漏的构造点与 rustfmt 折行；课表头变体场景 id 挪进 `shell/` 目录族以满足基线槽位契约 | 同上 | 同上 |
| `139218c` | 入库运行 [52009519916](https://github.com/lingion/sleepy-desktop/actions/runs/52009519916) `golden` 作业（headSha `78cb73c`）产出的截图为新基线：替换 62 张既有基线，新增 8 张变体场景基线，总数 144，无孤儿文件 | [PR CI 52011996769](https://github.com/lingion/sleepy-desktop/actions/runs/52011996769) 第 2 次尝试 | 八个作业全部通过，`golden` 比较 `{"total": 144, "failed": 0, "missing": 0}` |
| `feat/gap-integration` 快进到 `feat/desktop-port`（`139218c`） | 把汇总分支整体快进到移植分支，无合并提交 | [push CI 52020436355](https://github.com/lingion/sleepy-desktop/actions/runs/52020436355) | 八个作业全部通过，`golden` 比较 `{"total": 144, "failed": 0, "missing": 0}` |

冲突处理：PR #4 与 PR #6 都改 `crates/sleepy-app/src/render/pages.rs`，PR #6 与 PR #7 都改 `tests/golden/targets.rs`。`27c842b` 相对 PR #4 原提交 `be3cc8f` 的 `pages.rs` 补丁标识相同（`13c51a8…`），按同一补丁套用；课表网格的 `targets.rs` 改动落在场景夹具函数区，与 PR #7 的竖排小窗夹具改动不相邻，两边都保留。汇总后 `widgets_paint.rs` 与 PR #7 分支无差异，`pages.rs` 同时包含今日页头部圆角卡片与课表网格日头、节次卡与外框圆角。

基线核对：本次运行产物共 144 张，等于场景目标总数；相对旧基线发生比较失败的变化为 60 张（另有 2 张 `shell/single_pane/manage`、`mine` 的 `glass_light` 在容差内未列入失败列表，同样来自导航背板），全部落在导航贴底玻璃、今日页头部卡片、含课表网格的页面、竖排极矮小窗与新增场景范围内。新增 8 张变体场景与对应默认布局逐像素不同；课表单栏经典浅色日头行 7 列中只有今天一列使用 `primary_container` 高亮，其余 6 列为 `surface`。入库前逐张与该次运行产物做 sha256 核对，144 张全部逐字节一致，两轮运行之间没有渲染抖动。

仍未解决的事项：

- 课表网格外框裁剪四角仍为直角，egui 画笔裁剪矩形不支持圆角，属于渲染库限制。
- 14 组截图逐字节重复（双栏课表与今日 6 组、单栏课表与导航贴底 8 组），属场景定义使然，不是渲染缺陷。
- legacy 节次表头行高取 galley 渲染高度，等效于安卓 `Paint.FontMetrics` 的近似值。
- 基线截图仍由 xvfb 与 llvmpipe 离屏软渲染产出，玻璃主题没有真实光学效果。

## 恢复顺序

1. 在现有 PR 分支触发 CI，按提交 SHA 核对所有作业。先确认两端 Clippy 放行，再核对全工作区测试，尤其是此前的玻璃轮廓和学校目录失败项。以终态日志记录每轮结果。
2. 复用线上生成的 136 张截图，按场景和尺寸目检壳布局、导航与小窗，并用已有 Android 对照材料确认关键差异。评审通过的截图按原相对路径入库，使用现有严格比较模式验收，并核对比较数等于截图目标数。
3. 工作流全绿后，在远程环境继续验收从实际打包产物启动、导入导出、桌面文件关联、中文输入、Linux Wayland 和系统集成。教务长尾、Android 备份差异按现有台账追踪。

本轮本地只调查源码、Git 和 CI 日志并编辑文件。编译、全量测试、截图、打包和验证统一在线上 CI 进行。现有本地工作树、缓存和历史开发资料保留。

### 2026 年 12 月 27 日第一波汇总一(route-seam/strings/accordion-shell/pickers)记录

本轮把四个已完成的草稿 PR 按顺序 cherry-pick 到汇总分支 `feat/parity-wave1a-integration`(从 `9f32426` 切出), 统一补 golden 场景并重拍基线, 再快进并入 `feat/desktop-port`。

| Git 提交 | 目的 | 对应运行 | 作业结果 |
| --- | --- | --- | --- |
| `e1282fe`(PR #13 `f925578`, 单提交) | 把 `main.rs` 约 1500 行的 `paint_subpage` 全部子页分支体、`paint_mine_route` 十一个分支体、`paint_split`/`paint_single`/`paint_pane`、课表页一组函数、`paint_today`/`paint_manage`/`paint_mine` 原样搬迁到 `crates/sleepy-app/src/route_seam/` 各自独立文件, `main.rs` 侧每个方法只留一行转发；同批预埋 `enum Subpage` 十个新变体(SchoolSelect/Export/TableReminder/Holiday/CustomThemeEditor/PeriodEdit/HeaderSettings/WidgetSettings/TableHoliday/CreatePeriodTable)及占位分派/文案 | 汇总 PR [CI 52077692355](https://github.com/lingion/sleepy-desktop/actions/runs/52077692355)、[52077697387](https://github.com/lingion/sleepy-desktop/actions/runs/52077697387) | 复核：逐函数比对搬迁前后函数体, 统一 `self.`/`app.` 并去除空白折行差异后全部一致; 确认十个新 `Subpage` 变体当前无任何入口可达, 像素零变化 |
| `69b320d`、`9106fee`(PR #10 `2dd16ed`/`05e1a53`, 两提交) | 文案表全量对齐安卓基线 1263 键五语言; 修 zh-TW 语系祖先回落链及对应 coverage 测试编译错 | 同上 | 通过 |
| `7f9e44e`、`934dc50`(PR #9 `b507600`/`bb128fe`, 两提交) | 新增可展开分组卡容器与子页外壳样式组件; 修两处新文件文档注释触发的 clippy 列表缩进告警 | 同上 | 通过 |
| `8c1b170`、`1dba429`、`89090a3`(PR #11 `6b1f73d`/`9469487`/`0cde267`, 三提交) | 新增时间与日期选择器组件及对应 golden 场景 8 张; 日期选择器改用 egui 0.38 的 `scope_id` | 同上 | 通过 |
| `87b2d3f` | 复核 PR 9：对照安卓基线 `b356e2349` 逐值核对组件常量, 发现并修三处偏差——`CardStyle::LiquidGlass` 的展开箭头应为 `GlasmioPlainDisclosureButton`(48dp 内嵌 20dp 静态双符号, 不旋转)而非 `RotatingChevron`；`resolve_back_button_chrome` 的玻璃判据应只看 `LocalUiStyle==LiquidGlass`, 不要求 host；动效时长/弹簧参数判据注释口径修正。圆角、padding、头部高度、chevron 角度、tween/spring 数值、glasmio 22/17、返回键 44/48 触控靶等其余常量与安卓原文一致, 未改动。同时补 `paint_expandable_card`/`paint_subpage_shell` 两个组件级绘制入口 | 同上 | 通过 |
| `26f2992`、`df63787` | 新增可展开分组卡与子页外壳组件的 golden 截图场景(经典/玻璃、深/浅)；子页外壳返回键图标改回同文件导入以消未使用导入告警 | 同上 | 通过 |
| `4f79191` | 入库运行 [52077692355](https://github.com/lingion/sleepy-desktop/actions/runs/52077692355)(headSha 同提交)`golden` 作业产出的新增 16 张截图(组件 8 张 + 选择器 8 张)为基线, 入库前逐张 sha256 核对与该次运行产物一致; 既有 144 张零变化, 总数 144 升到 160 | [PR CI 52077692355](https://github.com/lingion/sleepy-desktop/actions/runs/52077692355) 与并入 `feat/desktop-port` 后的 [push CI 52077697387](https://github.com/lingion/sleepy-desktop/actions/runs/52077697387) | 两端八个作业全部通过, `golden` 比较 `{"total": 160, "failed": 0, "missing": 0}` |
| `feat/parity-wave1a-integration` 快进到 `feat/desktop-port`(`4f79191`, 经 PR [#15](https://github.com/lingion/sleepy-desktop/pull/15)) | 把汇总分支整体快进到移植分支, 无合并提交 | 同上 `52077697387` | 八个作业全部通过 |

冲突处理：按计划预期, 冲突只落在 `crates/sleepy-app/src/render/mod.rs` 的模块声明与 `tests/golden/targets.rs` 的场景清单, 均为两边新增项并列, 手工保留双方后无需取舍。

基线核对：新增 16 张截图逐一确认非空白、尺寸与既有同类场景一致, 且深浅主题、经典与玻璃风格之间存在实际像素差异, 不是同一张图重复入库。

仍未解决的事项：

- 新预埋的十个 `Subpage` 变体尚无入口可达, 对应子页界面本身仍待后续批次实现。
- 本批 golden 基线仍由 xvfb 与 llvmpipe 离屏软渲染产出, 玻璃主题没有真实光学效果, 与前几轮记录的局限一致。

### 2026 年 12 月 27 日第一波汇总二（Wave 1B）

[PR 18](https://github.com/lingion/sleepy-desktop/pull/18) 汇总了以下三批改动，移植分支 `feat/desktop-port` 从 `7e7d546` 快进到 `59eb17a`。

| 批次 | 汇总分支提交与改动 |
| --- | --- |
| 分段切换器（PR 12） | `63a01d8` 移植组件，`f096e4b` 增加经典和玻璃两种风格的深浅主题场景，`3e9f318` 修正弃用接口和借用错误，`d84b9b9` 处理 Clippy 告警，`d796702` 修正逐字符切色测试的夹具区间。 |
| 偏好容错（PR 14） | `f54067e` 删除旧偏好写入口 `set_dark`，`609537c` 让冲突置顶映射逐键容错，并按安卓规则转换最近使用的学校列表。 |
| 备份 UTF-8 容错（PR 16） | `37197c4` 在读取备份文本时用替换字符处理无效 UTF-8，原样返回后续解码错误。 |
| 截图验证 | `5572b0e` 按绘制分派分别核对分段切换器和卡片外壳场景，`59eb17a` 收录分段切换器的四张基线，基线总数从 160 张增至 164 张。 |

提交 `59eb17a` 的三次线上运行均通过全部八个作业，包括提交检查、截图对比，以及 Linux 和 Windows 各自的格式检查与测试、界面冒烟测试和发布构建。

| 触发来源 | GitHub Actions 运行 | 结果 |
| --- | --- | --- |
| 汇总 PR 18 | [52090338036](https://github.com/lingion/sleepy-desktop/actions/runs/52090338036) | 八项通过 |
| 移植分支推送 | [52092103299](https://github.com/lingion/sleepy-desktop/actions/runs/52092103299) | 八项通过 |
| 移植 PR 1 | [52092108828](https://github.com/lingion/sleepy-desktop/actions/runs/52092108828) | 八项通过 |

桌面端仍缺少 SemiBold 字重档，分段切换器的文字字重与安卓存在差异。偏好批次中的 M-149 和 M-150 尚未实现。

### 2026 年 12 月 27 日 B05 下拉选择器

[PR 17](https://github.com/lingion/sleepy-desktop/pull/17) 已合并，移植分支 `feat/desktop-port` 从 `029eb4c` 快进到 `f67871b`。

`d872c95` 新增通用下拉选择器，`4df0782` 登记截图场景，`729604a` 修正预乘颜色和展开布局断言，`00a509a` 按主题绘制收起态并保留展开样例。`4cfed5d` 同步移植记录，`f67871b` 收录八张下拉选择器基线，基线总数从 164 张增至 172 张。

八张图覆盖 Material 和玻璃下拉选择器各自在经典浅色、经典深色、玻璃浅色和玻璃深色主题下的场景。每张图的 SHA-256 均与[运行 52092569332](https://github.com/lingion/sleepy-desktop/actions/runs/52092569332) 的 golden-report 产物一致。

| 提交 f67871b 的验证来源 | GitHub Actions 运行 | 结果 |
| --- | --- | --- |
| 下拉选择器 PR 17 | [52097221992](https://github.com/lingion/sleepy-desktop/actions/runs/52097221992) | 八项通过 |
| 移植分支推送 | [52099646285](https://github.com/lingion/sleepy-desktop/actions/runs/52099646285) | 八项通过 |
| 移植 PR 1 | [52099652443](https://github.com/lingion/sleepy-desktop/actions/runs/52099652443) | 八项通过 |

### 2026 年 12 月 27 日第三波并入（B06/P2/P1/V04，汇总 PR 26）

[PR 26](https://github.com/lingion/sleepy-desktop/pull/26) 把以下四个草稿 PR 依次合并进汇总分支，移植分支 `feat/desktop-port` 快进到 `5d9884e`，基线总数不变，仍为 172 张。

| 批次 | 来源 PR | 合并提交 | 主要提交 |
| --- | --- | --- | --- |
| B06 扩展字号与按钮高度档 | PR 19 | `09088d4` | `b9570e5` 补齐四档扩展字号并在小组件复用，`aff682f` 统一常规按钮高度并补齐主操作高度，`59893ff` 恢复我的页面路由分派前的统一样式读取 |
| P2 教务解析器裁决与宽松 JSON | PR 22 | `0300965` | `74f2c99` 九个教务解析器复用宽松 JSON 解码，`a4bc331` 四个教务解析器按安卓构造器读取首个 JSON 值，`9d21a26` 对齐注册表两阶段候选裁决方向，`387ecbe` 周次位图按 UTF-16 单元定位 |
| P1 数据层稳健性 | PR 20 | `3ea39c8` | `5ccceb7` 拒绝非法智能作息起点并安全返回空节次，`fe3b529` 向启动调用方返回磁盘开库与迁移错误，`bc4e019` 事务开始成功后再增加嵌套深度，`9e0c9c7` 课程缺少类型时按每周上课处理，`66069c4` 课表与作息表缺省时间戳使用当前毫秒值 |
| V04 粘贴预览与导入消息 | PR 21 | `5d9884e` | `f509255` 粘贴后按编辑框当前文本启用预览，`e4b7d14` 新会话清空导入暂存并重建预览决策，`ac9df3c` 在窗口底部显示并替换导入和诊断消息，`5424684` 预览信息按键值纵排且只绘制一次 |

四批均先各自线上八项通过后再合并，汇总 PR 26 的线上运行 [52104187794](https://github.com/lingion/sleepy-desktop/actions/runs/52104187794) 八个作业全部通过（提交检查、`golden` 截图比较、Linux 与 Windows 各自的格式检查与测试、界面冒烟测试、发布构建）。本轮未新增或改动任何截图场景，基线总数维持 172 张不变。

保留差异（已知，未在本轮处理）：

- 字号档位中 `DayLabel` 的取值与安卓基线存在差异，尚待后续批次对齐。
- 56dp 主操作按钮高度目前只接入了常量定义与单元测试，尚未接入实际绘制路径，桌面端可见高度仍是旧值。

### 2026 年 12 月 27 日本轮并入（int/wave4：PR 25、PR 27）

本轮在新建的汇总分支 `int/wave4`（从 `origin/feat/desktop-port` 的 `5d9884e` 切出）上按顺序合并以下两个草稿 PR，均为普通合并提交（`--no-ff`），保留原提交，过程无冲突。

| 批次 | 来源 PR | 合并提交 | 该 PR 线上运行 | 结果 |
| --- | --- | --- | --- | --- |
| B07 玻璃材质令牌 | PR 25（`feat/parity-b07-glass-material`，HEAD `198e8b2`） | `35a8de2` | [52104306067](https://github.com/lingion/sleepy-desktop/actions/runs/52104306067) | 八项通过 |
| widget 编辑路由 | PR 27（`feat/parity-widget-edit-route`，HEAD `2593e11`） | `bd700f7` | [52103634388](https://github.com/lingion/sleepy-desktop/actions/runs/52103634388) | 八项通过 |

PR 23（`fix/parity-s1-schedule-empty`）在合并前核实其最新运行 `52106000379` 并未八项全绿（`fmt-clippy-test (ubuntu-latest, ubuntu:22.04)` 失败，另两项仍为 pending），按规则本轮未合并，留待其线上全绿后再并入。PR 24 按要求本轮不并入。

额外修复：PR 27 新登记的 `component/widget_edit` 深浅两个截图场景（`classic_light.png`、`classic_dark.png`，均 480×760）已在 `tests/golden/targets.rs`、`scenes.json` 正确登记并被 CI 的 `golden` 作业实际拍出（已从该 PR 运行 `52103634388` 的 `golden-report` 产物中确认存在，且 `golden_report.json` 的 `total` 仍为 172，证实这两张未进入比较），但当时仓库里缺少对应基线文件。原因见下文「截图基线核查」。本轮已把这两张截图作为新基线入库（提交 `41721be`），入库前逐张核对 SHA-256 与该次运行产物一致（`classic_light.png` = `80837ae9a4eb7d584a19780794acfef97ddb6e0ac03f5e1ea911fb8745ac1056`，`classic_dark.png` = `bb66b32a4850603a84e5bb8403a8227add839815a23fe9d95f8ff877877e2c6d`）。基线总数由此从 172 张升到 174 张。

截图基线核查（`tests/golden/compare.py`）：`compare.py` 的 `main()` 用 `baselines = sorted(args.baseline.rglob("*.png"))` 枚举已有基线文件，再逐一检查对应 `actual` 是否存在；它没有反向枚举 `actual` 目录或场景登记表来检查「有截图却没有基线」的情形。因此一个新场景只要已经在 `targets.rs`/`scenes.json` 里登记、CI 也确实把它拍进了 `actual/`，但基线目录下还没有对应文件时，这张截图根本不会进入比较循环——既不会出现在 `missing_actual`，也不会被判失败，报告的 `total` 与 `failures` 都不会提到它，等效于静默跳过并始终“通过”。这是比较脚本在“有截图无基线”情形下的一处真实漏洞，本轮按要求未改动脚本行为，只入库了缺失的基线文件堵住这一具体场景的漏洞。

### 2026 年 12 月 27 日本轮并入（int/wave5：PR 24、PR 28、PR 30、PR 23）

本轮在新建的汇总分支 `int/wave5`（从 `origin/feat/desktop-port` 的 `46dec88` 切出）上，先用 `gh pr checks` 逐一核实各草稿 PR 当前的线上结论，再按顺序合并全绿的四个，均为普通合并提交（`--no-ff`），保留原提交；合并过程均为自动合并，无冲突需要人工取舍。

| 批次 | 来源 PR | 合并提交 | 该 PR 线上运行 | 结果 |
| --- | --- | --- | --- | --- |
| 日历导出对齐安卓 | PR 24（`fix/parity-ics-export`，HEAD `8b59d53`） | `367fa2c` | [52111260299](https://github.com/lingion/sleepy-desktop/actions/runs/52111260299) | 八项通过 |
| 撤销重做与异常恢复 | PR 28（`fix/parity-v07-undo`，HEAD `ffbbe1b`） | `b97e1fa` | [52106595779](https://github.com/lingion/sleepy-desktop/actions/runs/52106595779) | 八项通过 |
| 数据库字段往返 | PR 30（`fix/parity-v05-db-roundtrip`，HEAD `a7e85eb`） | `993fa3d` | [52115595947](https://github.com/lingion/sleepy-desktop/actions/runs/52115595947) | 八项通过 |
| 无表自动建表与空态 | PR 23（`fix/parity-s1-schedule-empty`，HEAD `82e34e5`） | `438acc1` | [52117341385](https://github.com/lingion/sleepy-desktop/actions/runs/52117341385) | 八项通过 |

PR 31（`fix/parity-v09-locale`）本轮核实时运行 [52117845415](https://github.com/lingion/sleepy-desktop/actions/runs/52117845415) 的 `fmt-clippy-test (ubuntu-latest, ubuntu:22.04)` 与 `fmt-clippy-test (windows-latest)` 两项均为 `fail`，不满足八项全绿，按规则本轮未合并，留待其线上重新全绿后再并入。

日历导出结论（PR 24）：安卓导出器的基准行为是——不写提醒块（`VALARM`）、不写排除日期（`EXDATE`）；对带显式周集合的课程，按该集合覆盖的完整起止周（第一周开始到最后一周结束）输出单个事件区间，而不是逐周或逐次拆分事件、也不按课次个别生成提醒。桌面端原实现多写了 `EXDATE` 并把按周集合裁剪的区间拆得比安卓精细，PR 24 删除了多出的 `EXDATE`、改回按显式周集合的整段起止周导出，使桌面日历文件的事件数量和时间范围与安卓逐项一致。

基线总数本轮未变，仍为 174 张（本轮四个批次均未新增或改动截图场景）。

比较脚本漏洞修复：按既有「截图基线核查」记录的真实漏洞（`compare.py` 只正向枚举 `baselines` 目录，反向——`actual` 目录里有截图而基线目录没有对应文件的情形会被静默放过、不计入任何失败类别），本轮在 `main()` 里补充了对 `actual` 目录的反向枚举：凡是 `actual` 下存在、但在 `baselines` 下找不到同名文件的截图，单列为 `missing_baseline` 一类写入报告并计入退出码（非零），其余比较逻辑、区域规则与容差数值均未改动。提交 `e90fc2e`；`tests/golden/test_compare.py` 新增 `test_actual_without_baseline_fails_and_is_reported` 与 `test_actual_matches_baseline_set_exactly_still_passes` 两条用例锁定该行为，本机 `python3 -m unittest test_compare` 20 条全过；线上 `golden` 作业在基线齐全、无多余截图时行为不变，仍照常通过（以汇总 PR 和移植分支推送后的运行结果为准，见下）。

### 2026 年 12 月 27 日本轮并入（int/wave6：PR 33、PR 36）

本轮在新建的汇总分支 `int/wave6`（从 `origin/feat/desktop-port` 的 `b00d7f6` 切出）上，先用 `gh pr checks` 逐一核实各草稿 PR 当前的线上结论，再按顺序合并全绿的两个，均为普通合并提交（`--no-ff`），保留原提交；合并过程均为自动合并，无冲突需要人工取舍。

| 批次 | 来源 PR | 合并提交 | 该 PR 线上运行 | 结果 |
| --- | --- | --- | --- | --- |
| 周视图日期标签接线 | PR 33（`feat/parity-tokens-wire`，HEAD `f0d9712`） | `6b230a1` | [52132606787](https://github.com/lingion/sleepy-desktop/actions/runs/52132606787) | 八项通过 |
| 教务解析协议判型宿主写入 | PR 36（`fix/parity-jw-import-small`，HEAD `a3e0b43`） | `b34efd8` | [52134595230](https://github.com/lingion/sleepy-desktop/actions/runs/52134595230) | 八项通过 |

本轮未并入及原因：

- PR 34（`fix/parity-jw-parser-2`）：最初核实其早一次运行（HEAD `ce80341`）八项通过后尝试合并；补上其随后新推送的修复提交 `f970301` 并重新核实时，发现 PR 34 当前 HEAD 在其自身的线上运行 [52140652135](https://github.com/lingion/sleepy-desktop/actions/runs/52140652135) 里 `fmt-clippy-test (ubuntu-latest, ubuntu:22.04)` 与 `fmt-clippy-test (windows-latest)` 均失败（`crates/sleepy-jw/tests/gap_undergrad_legacy_bjtu.rs` 的 `undergrad_legacy_parses_bjtu_html_blocks` 用例 panic），不满足八项全绿，本轮已把先前合入的两个相关合并提交撤出 `int/wave6`，留待该 PR 自身线上重新全绿后再并入。
- PR 35（`fix/parity-widget-edit-items`）：其最新运行 [52133952165](https://github.com/lingion/sleepy-desktop/actions/runs/52133952165) 的 `gui-smoke (ubuntu-latest, ubuntu:22.04)` 作业自 2026-12-27 15:59:14 UTC 起进入 `smoke gtk coexist (linux xvfb, G12)` 步骤后长时间挂起（核实时已超过一小时，远超该步骤正常的几秒到几分钟耗时），其余七项均已通过，判断为运行异常而非排队等待，本轮未等到其全绿，未合并。该 PR 改了小组件编辑页，涉及的 `component/widget_edit` 两张截图基线替换计划留待其恢复全绿并合并后再处理。
- PR 31（`fix/parity-v09-locale`）：另有线程在改，本轮按要求不处理。

基线总数本轮未变，仍为 174 张（本轮两个批次均未新增或改动截图场景）。

### 2026 年 12 月 28 日本轮并入（int/wave7：PR 39、PR 35、PR 37、PR 31、PR 40）

本轮在新建的汇总分支 `int/wave7`（从 `origin/feat/desktop-port` 的 `9221512` 切出）上，先用 `gh pr checks` 逐一核实各草稿 PR 当前的线上结论（均为八项通过），再按顺序合并，均为普通合并提交（`--no-ff`），保留原提交；合并过程均为自动合并，无冲突需要人工取舍。

| 批次 | 来源 PR | 合并提交 | 该 PR 线上运行 | 结果 |
| --- | --- | --- | --- | --- |
| CI 冒烟超时兜底 | PR 39（`ci/gui-smoke-timeout`） | `045bfde` | [52143781448](https://github.com/lingion/sleepy-desktop/actions/runs/52143781448) | 八项通过 |
| 小组件编辑页分区序与默认值单测 | PR 35（`fix/parity-widget-edit-items`） | `c777d7a` | [52133952165](https://github.com/lingion/sleepy-desktop/actions/runs/52133952165) | 八项通过 |
| 教务排查包真正落盘 | PR 37（`fix/parity-diag-bundle`） | `0819912` | [52140089020](https://github.com/lingion/sleepy-desktop/actions/runs/52140089020) | 八项通过 |
| 通用页语言行接下拉选择器 | PR 31（`fix/parity-v09-locale`） | `ba2df84` | [52143602451](https://github.com/lingion/sleepy-desktop/actions/runs/52143602451) | 八项通过 |
| 冒烟子进程等待加超时根治挂死 | PR 40（`fix/smoke-subprocess-timeout`） | `4e13b14` | [52146302911](https://github.com/lingion/sleepy-desktop/actions/runs/52146302911) | 八项通过 |

本轮未并入及原因：

- PR 34（`fix/parity-jw-parser-2`）：另有线程在改，且包含临时诊断提交，本轮按要求不处理。

本轮五个来源 PR 的 golden 作业均已各自通过，说明没有画面变化，基线总数本轮未变，仍为 174 张。

### 2026 年 12 月 28 日本轮并入（int/wave9：PR 44、PR 47、PR 50、PR 51、PR 52、PR 53）

本轮在新建的汇总分支 `int/wave9`（从 `origin/feat/desktop-port` 的 `d0eafe8` 切出）上，先用 `gh pr checks` 逐一核实各草稿 PR 当前的线上结论（均为八项通过），再按顺序合并，均为普通合并提交（`--no-ff`），保留原提交；合并过程均为自动合并，无冲突需要人工取舍。

| 批次 | 来源 PR | 合并提交 | 该 PR 线上运行 | 结果 |
| --- | --- | --- | --- | --- |
| 教务直连选校页界面 | PR 44（`feat/parity-school-select-ui`） | `cd095dd` | [52156954715](https://github.com/lingion/sleepy-desktop/actions/runs/52156954715) | 八项通过 |
| JwFetchSession 常驻桥三事件分流与脚本汇总 | PR 47（`feat/jw-bridge-c`） | `3ecaea7` | [52157022278](https://github.com/lingion/sleepy-desktop/actions/runs/52157022278) | 八项通过 |
| 浮起态网格半透明遮罩绘制(G07-059) | PR 50（`feat/parity-float-scrim`） | `d7080de` | [52160885838](https://github.com/lingion/sleepy-desktop/actions/runs/52160885838) | 八项通过 |
| 节假日设置页年份翻页卡与数据源卡 | PR 51（`feat/parity-holiday-settings`） | `efd4284` | [52164196856](https://github.com/lingion/sleepy-desktop/actions/runs/52164196856) | 八项通过 |
| 时段卡与智慧作息首节起止接入 TimePickerField 24 小时表盘 | PR 52（`feat/parity-time-picker`） | `661dac9` | [52164656958](https://github.com/lingion/sleepy-desktop/actions/runs/52164656958) | 八项通过 |
| 关于页顶应用名版本块与更新/作者卡按钮(G10-001/004/007) | PR 53（`feat/parity-about-page`） | `1eba4bc` | [52164687860](https://github.com/lingion/sleepy-desktop/actions/runs/52164687860) | 八项通过 |

PR 50 随附在 `tests/golden/scenes.json` 新增一个场景 `float_lift_scrim`，但其 `enabled` 字段为 `false`（占位，尚未接线渲染循环），不产生新的截图，不计入基线张数。

本轮未并入及原因：无，六个草稿 PR 全部并入。

本轮六个来源 PR 的 golden 作业均已各自通过，说明没有画面变化，基线总数本轮未变，仍为 174 张。

### 2026 年 12 月 28 日本轮并入（int/wave8：PR 46、PR 45、PR 43、PR 41、PR 48）

本轮在新建的汇总分支 `int/wave8`（从 `origin/feat/desktop-port` 的 `c6029dc` 切出）上，先用 `gh pr checks` 逐一核实各草稿 PR 当前的线上结论（PR 48 核实时仍在跑，已用 `--watch` 等到结束），再按顺序合并全绿的五个，均为普通合并提交（`--no-ff`），保留原提交；合并过程均为自动合并，无冲突需要人工取舍。

| 批次 | 来源 PR | 合并提交 | 该 PR 线上运行 | 结果 |
| --- | --- | --- | --- | --- |
| 教务解析器裁决恢复（北交大旧版、eams5 宽松解码、华政脚本诊断标签等） | PR 46（`fix/parity-jw-parser-3`） | `420b513` | [52155873844](https://github.com/lingion/sleepy-desktop/actions/runs/52155873844) | 八项通过 |
| 苏州大学作息对齐 | PR 45（`fix/parity-suda-align`） | `1d55cca` | [52155568315](https://github.com/lingion/sleepy-desktop/actions/runs/52155568315) | 八项通过 |
| 教务登录桥接脚本 | PR 43（`feat/jw-bridge-a`） | `53db131` | [52154651258](https://github.com/lingion/sleepy-desktop/actions/runs/52154651258) | 八项通过 |
| 学校目录与拼音搜索 | PR 41（`feat/parity-school-catalog`） | `23b1beb` | [52148811369](https://github.com/lingion/sleepy-desktop/actions/runs/52148811369) | 八项通过 |
| 新疆大学单块回退裁剪修复 | PR 48（`fix/parity-xju-trim`） | `10ef673` | [52158233523](https://github.com/lingion/sleepy-desktop/actions/runs/52158233523) | 八项通过 |

PR 46 合入后核查：已用 `git grep` 在汇总分支上确认 `crates/sleepy-jw/src/parsers/undergrad_legacy.rs` 中的 `parse_bjtu_legacy`（北交大旧版解析）、`crates/sleepy-jw/src/parsers/eams5.rs` 中对 `c::lenient_json` 的调用（eams5 宽松解码）、`crates/sleepy-jw/src/ecupl/script.rs` 中的 `ecupl-script:*` 诊断标签（华政脚本诊断标签）均确实出现在汇总分支上，三项全部确认。

本轮未并入及原因：

- PR 44、PR 47：另有线程还在改，本轮按要求不处理。

本轮五个来源 PR 的 golden 作业均已各自通过，说明没有画面变化，基线总数本轮未变，仍为 174 张。

### 2026 年 12 月 28 日本轮并入（int/wave10：PR 57、PR 54、PR 56、PR 58）

本轮在新建的汇总分支 `int/wave10`（从 `origin/feat/desktop-port` 的 `853fe7e` 切出）上，先用 `gh pr checks` 逐一核实各草稿 PR 当前的线上结论，再按顺序合并全绿的四个，均为普通合并提交（`--no-ff`），保留原提交；合并过程均为自动合并，无冲突需要人工取舍（PR 58 合并时 `tests/golden/scenes.json` 有自动合并，无冲突标记）。

| 批次 | 来源 PR | 合并提交 | 该 PR 线上运行 | 结果 |
| --- | --- | --- | --- | --- |
| 教务直连登录壳宿主接线(批次3+4, 含并取代 PR 47) | PR 57（`feat/jw-bridge-d`） | `b54614b` | [52172186165](https://github.com/lingion/sleepy-desktop/actions/runs/52172186165) | 八项通过 |
| 日头与周视图取色排版收尾 | PR 54（`feat/parity-day-header`） | `27aefb0` | [52168018932](https://github.com/lingion/sleepy-desktop/actions/runs/52168018932) | 八项通过 |
| 外观页深浅切换接通持久化回调与课程色重算判定 | PR 56（`feat/parity-appearance-persist`） | `7e78e68` | [52171296826](https://github.com/lingion/sleepy-desktop/actions/runs/52171296826) | 八项通过 |
| 导出页顶部目标卡与课表七项集合落地 | PR 58（`feat/parity-export-target`） | `4568032` | [52173346774](https://github.com/lingion/sleepy-desktop/actions/runs/52173346774) | 八项通过 |

PR 54 合入后核查：其提交 `c2e02cf` 把日头无日期分支（`crates/sleepy-app/src/render/pages.rs` 中 `show_schedule_page_dated` 的单行 `else` 分支）星期字号从 12 改为 14，但经核查，所有 golden 场景都经 `schedule_fixture_env()` 构造页面环境，该函数读 `AppPrefs::is_show_date()` 出厂值 `true`，且无任何截图场景把 `show_date` 改为 `false` 或把 `start_date` 置空；`has_date = show_date && !start_date.is_empty()` 因此在全部截图场景中恒为 `true`，画面恒走两行（有日期）分支。结论：c2e02cf 改动的单行（无日期）分支完全没有被任何截图场景覆盖，该 PR 的 golden 作业通过不代表这处改动被验证过，只是因为没有场景触达这段代码。

本轮未并入及原因：

- PR 59（`feat/parity-widget-weeklist`）：核实时用 `--watch` 等到结束，其 `fmt-clippy-test (ubuntu-latest, ubuntu:22.04)` 与 `golden` 两项均失败，不满足八项全绿，本轮不并入，留待该 PR 自身线上重新全绿后再并入。

本轮四个来源 PR 的 golden 作业均已各自通过，说明没有画面变化，基线总数本轮未变，仍为 174 张。

### 2026 年 12 月 28 日本轮并入（int/wave11：PR 60、PR 62、PR 59）

本轮在新建的汇总分支 `int/wave11`（从 `origin/feat/desktop-port` 的 `aab4006` 切出）上，先用 `gh pr checks` 逐一核实各草稿 PR 当前的线上结论，再按顺序合并，均为普通合并提交（`--no-ff`），保留原提交；合并过程均为自动合并，无冲突需要人工取舍。

| 批次 | 来源 PR | 合并提交 | 该 PR 线上运行 | 结果 |
| --- | --- | --- | --- | --- |
| 作息表编辑页绘制层与动作出口(G10-068/G10-069) | PR 60（`feat/parity-periods-editor`） | `4a86cd5` | 核实时八项通过 | 八项通过 |
| 节假日设置页调休说明卡与课表切换下拉(G10-060) | PR 62（`feat/parity-holiday-rest`） | `a752137` | 核实时八项通过 | 八项通过 |
| WeekList 小组件改画 7 列卡面与课程色胶囊(M-063) | PR 59（`feat/parity-widget-weeklist`） | `2a57f2b` | 核实时七项通过、`golden` 判红(预期) | 七项通过，`golden` 预期判红 |

PR 59 核实时的七项（build-release ×2、commit-lint、fmt-clippy-test ×2、gui-smoke ×2）全部通过，仅 `golden` 因小组件改画而判红，属预期；汇总分支的运行 [52181498615](https://github.com/lingion/sleepy-desktop/actions/runs/52181498615) 中，`golden` 作业报告的 `failures` 恰好是以下 12 张，与预期完全一致，`missing_actual`、`missing_baseline` 均为空，未发现任何多出的场景：

- `widget/week_list/small/classic_light.png`、`widget/week_list/small/classic_dark.png`、`widget/week_list/small/glass_light.png`、`widget/week_list/small/glass_dark.png`
- `widget/week_list/standard/classic_light.png`、`widget/week_list/standard/classic_dark.png`、`widget/week_list/standard/glass_light.png`、`widget/week_list/standard/glass_dark.png`
- `widget/week_list/wide/classic_light.png`、`widget/week_list/wide/classic_dark.png`、`widget/week_list/wide/glass_light.png`、`widget/week_list/wide/glass_dark.png`

已用该次运行 `golden-report` 产物里的 `actual/` 对应 12 张图逐一替换本地同名基线文件（提交号见下），其余基线未改动，基线总数不变，仍为 174 张（本轮无新增场景，只替换既有 12 张）。替换后基线文件的 SHA-256：

| 文件 | SHA-256 |
| --- | --- |
| `widget/week_list/small/classic_dark.png` | `25dae6fa938b0d995029723368d859f4abc63fc459d5814a84b74577260534c3` |
| `widget/week_list/small/classic_light.png` | `0027fbbaa896940b04db0436c4ce3b708f85a2ea9d9176b1e30d44d41b943083` |
| `widget/week_list/small/glass_dark.png` | `cc6c39a77d25c8b8cd16c22c332e06edeb9fad8275579bea9795b42f0ffbc7fb` |
| `widget/week_list/small/glass_light.png` | `07c600586d31ddae922fe041c2e0d26a9d43240b254bec1e2d5742f6e28c7eae` |
| `widget/week_list/standard/classic_dark.png` | `ab3f78733c246576f3c0f33fc7a0fd19d193e16ee47668cae6ef44a6fb31cffa` |
| `widget/week_list/standard/classic_light.png` | `eab95434546a5d4799e07a2eb40a71c5eb2cc0390e13b5fbad08dea1eb2cb5dc` |
| `widget/week_list/standard/glass_dark.png` | `b51048ed0aef83af522d76929900290c2905a9321cf6c95ba5fe0560929824aa` |
| `widget/week_list/standard/glass_light.png` | `80ca3a739fe6468d51ae6c411ff7a0f0d5d0ada0713222480ce0a696aee4230f` |
| `widget/week_list/wide/classic_dark.png` | `e21dc0f9b6310b30eaf654dc6f2192b577c2d84b2ff387c1af673e602949b16b` |
| `widget/week_list/wide/classic_light.png` | `9bdf52ce687ba4c39e85451d8b472b70ecc7f7abcab59280d7bbba78b73dbb0f` |
| `widget/week_list/wide/glass_dark.png` | `1ccae3bf24bc55ed49305eb1234f762859e4dbf31c467a229e8e311589a8c6a5` |
| `widget/week_list/wide/glass_light.png` | `dd3899c389bf4ddb3cbdf341dad3563107494296319a48c4329aa09fa4937941` |

本轮未并入及原因：无，三个草稿 PR 全部并入。

第六轮（int/wave6）记录已在文档中存在，核查后未发现缺失，无需补记。

### 2026 年 12 月 28 日本轮并入（int/wave12：PR 65、PR 68、PR 67、PR 63、PR 66）

本轮在已有的汇总分支 `int/wave12` 上继续（未重建、未另开草稿 PR，复用草稿 PR 70），先用 `gh pr checks` 逐一核实各草稿 PR 当前的线上结论，再按顺序合并，均为普通合并提交（`--no-ff`），保留原提交；全部为自动合并，无冲突需要人工取舍。

| 批次 | 来源 PR | 合并提交 | 该 PR 线上运行 | 结果 |
| --- | --- | --- | --- | --- |
| 选校页接通登录窗口打开请求, 按安卓准入判定弹提示 | PR 65（`feat/jw-open-wire`） | `8c36bcf` | [52183123162](https://github.com/lingion/sleepy-desktop/actions/runs/52183123162) | 成功 |
| 教务直连登录解析结果接入导入预览与落库尾段(断点 E) | PR 68（`feat/jw-ingest`） | `84e0925` | [52192866825](https://github.com/lingion/sleepy-desktop/actions/runs/52192866825) | 成功 |
| 新增节假日网络拉取层与缓存层 | PR 67（`feat/holiday-net-cache`） | `eaa78b0` | [52193311069](https://github.com/lingion/sleepy-desktop/actions/runs/52193311069) | 成功 |
| 接入设置子页六路由与周视图整页截图场景 | PR 63（`test/golden-coverage`） | `951a24a` | [52191652992](https://github.com/lingion/sleepy-desktop/actions/runs/52191652992) | `golden` 因新增场景缺基线判红(预期)，其余七项成功 |
| 开关未选中轨道色改用 surfaceVariant, 反馈卡与 QQ 群卡拆出独立按钮(G10-003/005/006) | PR 66（`feat/parity-batch7`） | `bd77704` | [52195077654](https://github.com/lingion/sleepy-desktop/actions/runs/52195077654) | 八项通过 |

PR 63 为 `test/golden-coverage`，新增了设置子页六路由（settings_general/settings_appearance/settings_reminder/settings_widget/settings_about/settings_backup，各 classic_light/custom_light/glass_dark 共 18 张）与 `shell/week_page`（normal/narrow 各 classic_light/classic_dark/glass_light/glass_dark 共 8 张）合计 26 张新场景定义，这些场景在并入时尚无基线图，故该 PR 自身与汇总分支在并入后的 golden 作业都判红，属预期，不是实现问题。

合入上述五个 PR 后，汇总分支在草稿 PR 70 上的运行 [52203592496](https://github.com/lingion/sleepy-desktop/actions/runs/52203592496) 中，`golden` 作业报告：`total` 200、`failures` 为空、`missing_actual` 为空、`missing_baseline` 恰为上述 26 张，与预期完全一致，未发现任何既有 174 张基线被 PR 66 或其余四个 PR 改动。已用该次运行 `golden-report` 产物里的 `actual/` 对应 26 张新场景图逐一加入 `tests/golden/baselines`（提交 `22c22b9`），`git status` 核实本次改动仅为新增文件，既有 174 张未被触碰；入库后本地基线总数由 174 张增至 200 张。

本轮未并入：无，五个草稿 PR 全部并入。

### 2026 年 12 月 28 日本轮并入（int/wave13：PR 71、PR 73、PR 76、PR 69、PR 72、PR 75）

本轮续做此前因供应方故障中断的任务：接手时工作树与同名远端分支、草稿 PR 均不存在，故按原计划新建工作树 `int-wave13`、新建分支 `int/wave13`，从 `origin/feat/desktop-port`（`e336a91`）切出，未复用任何旧产物。先用 `gh pr checks` 逐一核实六个来源分支的线上结论，再按顺序合并，均为普通合并提交（`--no-ff`），自动合并无冲突。

| 批次 | 来源 PR | 合并提交 | 该 PR 线上运行结论 |
| --- | --- | --- | --- |
| 教务直连登录结局反馈与二次确认、预填三项 | PR 71（`feat/jw-outcomes`） | `594d749` | 八项全绿 |
| 节假日组合取数管线对位 getYearEntries/getYearData/refreshYearEntries/preload | PR 73（`feat/holiday-fetch-pipeline`） | `3d1ad1a` | 八项全绿 |
| 导入确认页课表名/作息/校历三项按原始抓取现算预填 | PR 76（`feat/jw-prefill`） | `e6c610e` | 八项全绿 |
| WeekList 今日日期注入与 Small<150 紧凑窗、今天列标题色 | PR 69（`feat/parity-widget-weeklist-rest`） | `b60a9a1` | golden 外七项全绿，golden 判红为预期画面变化 |
| WeekView 补 Small<150 紧凑窗(M-064) | PR 72（`feat/parity-widget-weekview-compact`） | `016d904` | golden 外七项全绿，golden 判红为预期画面变化 |
| 周视图小组件分隔线读 widget_separator 偏好 | PR 75（`feat/parity-widget-wg10`） | `4dfe8a1` | golden 外七项全绿，golden 判红为预期画面变化 |

本轮未并入：PR 74，fmt-clippy-test 两端均未通过，未并入。

PR 75（`feat/parity-widget-wg10`）与 PR 76（`feat/jw-prefill`）的线程此前中断未交回报，并入前逐条读了其提交与改动：

- PR 75 共四个提交：`a9a37b7` 为 WeekList 补今日日期注入与 Small<150 紧凑窗（M-063 遗留），`c709c9d` 补周列表今天列标题 `on_primary_container` 的测试期望，`dd48a2a` 为 WeekView 补 Small<150 紧凑窗（M-064），`ecf5f58` 让周视图小组件分隔线读 `widget_separator` 偏好。改动集中在 `crates/sleepy-app/src/render/widgets_paint.rs`、`crates/sleepy-app/src/host/float_runtime.rs` 与对应 golden 契约测试，未发现比安卓多做的行为；与安卓仍不一致之处：周视图小组件在小于 150 像素宽度下的紧凑布局断点只覆盖了 M-063/M-064 两条台账点名的场景，未覆盖 WeekGrid 小组件同等宽度下是否需要同样断点，此点台账未点名，本轮未处理。
- PR 76 共三个提交：`3f10226` 为教务直连登录失败结局反馈与仍要尝试二次确认（断点 F），`1fafdd7` 给 `catalogNotice` 按钮点击测试补量尺寸垫场帧，`dc42ea0` 为导入确认页课表名/作息/校历三项按原始抓取现算预填。改动涉及 `jw_login` 模块、`main.rs`、`render/import.rs`、`render/jw_catalog_notice.rs`、`route_seam/school_select.rs`、`screens/import/preview_chain.rs`，未发现比安卓多做的行为；与安卓仍不一致之处：预填三项目前只在导入确认页首次渲染时现算一次，未对位安卓在用户手动刷新课表后是否重新现算预填值，此点本轮未处理，留待后续台账条目点名再核实。

并入上述六个 PR 后推送并开出指向 `feat/desktop-port` 的草稿 PR 77，`golden` 作业在运行 [52210114946](https://github.com/lingion/sleepy-desktop/actions/runs/52210114946) 中报告：`total` 200、`failures` 恰为 `widget/week_list` 下 small/standard/wide 三档 × classic/glass 两主题 × light/dark 两模式共 12 张（`small/classic_dark.png`、`small/classic_light.png`、`small/glass_dark.png`、`small/glass_light.png`、`standard/classic_dark.png`、`standard/classic_light.png`、`standard/glass_dark.png`、`standard/glass_light.png`、`wide/classic_dark.png`、`wide/classic_light.png`、`wide/glass_dark.png`、`wide/glass_light.png`），`missing_actual`、`missing_baseline` 均为空。核对改动的 `tests/golden/targets.rs` 差异，本轮只给既有的周列表画面函数多传了一个 `today` 参数用于注入调用方日期，未新增任何场景定义；因此变化只落在既有的 `widget/week_list` 12 张基线上（今天列高亮由调用方注入日期所致），widget 目录之外与 `widget/week_view`、`widget/week_grid` 等其余既有基线均为 pass，与预期完全一致。已用该次运行 `golden-report` 产物里的 `actual/` 对应 12 张图逐一替换本地同名基线文件（提交 `8a667b0`），其余基线未改动，基线总数不变，仍为 200 张（本轮无新增场景，只替换既有 12 张）。

### 2026 年 12 月 28 日本轮并入（int/wave14：PR 74、PR 78、PR 80、PR 79）

接手时先核实第十三轮记录：`docs/PORT_STATUS.md` 中「2026 年 12 月 28 日本轮并入（int/wave13：PR 71、PR 73、PR 76、PR 69、PR 72、PR 75）」一节记录完整，已写明并入的六个 PR、合并提交哈希、基线总数由 174 张升到 200 张（经 int/wave12 入库的 26 张设置子页/周视图新场景）、以及本轮替换的 `widget/week_list` 既有 12 张基线；经 `git log` 核对汇总分支 HEAD 为 `d406250`，与记录一致，无需补写。

本轮在新建的汇总分支 `int/wave14`（从 `origin/feat/desktop-port` 的 `d406250` 切出）上，先用 `gh pr checks` 逐一核实四个草稿 PR 当前的线上结论，再按顺序合并，均为普通合并提交（`--no-ff`），保留原提交；全部为自动合并，无冲突需要人工取舍。

| 批次 | 来源 PR | 合并提交 | 该 PR 线上运行 | 结果 |
| --- | --- | --- | --- | --- |
| 节假日提醒改写适配器 | PR 74（`feat/holiday-reminder-adapter`） | `992bc93` | [52211017370](https://github.com/lingion/sleepy-desktop/actions/runs/52211017370) | 八项通过 |
| 节假日设置页接线 | PR 78（`feat/holiday-settings-wire`） | `354682c` | [52211142044](https://github.com/lingion/sleepy-desktop/actions/runs/52211142044) | 八项通过 |
| 教务抓取路由 | PR 80（`feat/jw-capture-router`） | `367ab50` | [52214094719](https://github.com/lingion/sleepy-desktop/actions/runs/52214094719) | 八项通过 |
| 日头无日期分支截图场景 | PR 79（`test/golden-nodate`） | `1d16673` | [52212251371](https://github.com/lingion/sleepy-desktop/actions/runs/52212251371) | golden 外七项通过，golden 判红为预期（新增 8 张场景缺基线） |

本轮未并入及原因：无，四个草稿 PR 全部并入。

PR 79（`test/golden-nodate`）在 `tests/golden/scenes.json`、`tests/golden/targets.rs` 新增 `shell/schedule_header/no_date` 场景，单栏/双栏（`single_pane`/`dual_pane`）各四主题（`classic_light`/`classic_dark`/`glass_light`/`glass_dark`）共 8 张，这些场景在并入时尚无基线图，故该 PR 自身与汇总分支并入后 golden 作业均判红，属预期，不是实现问题。

合入上述四个 PR 后推送并开出指向 `feat/desktop-port` 的草稿 PR 81，`golden` 作业在运行 [52217954060](https://github.com/lingion/sleepy-desktop/actions/runs/52217954060) 中报告：`total` 208、`failures` 为空、`missing_actual` 为空、`missing_baseline` 恰为上述 8 张（`shell/schedule_header/no_date/dual_pane/classic_dark.png`、`shell/schedule_header/no_date/dual_pane/classic_light.png`、`shell/schedule_header/no_date/dual_pane/glass_dark.png`、`shell/schedule_header/no_date/dual_pane/glass_light.png`、`shell/schedule_header/no_date/single_pane/classic_dark.png`、`shell/schedule_header/no_date/single_pane/classic_light.png`、`shell/schedule_header/no_date/single_pane/glass_dark.png`、`shell/schedule_header/no_date/single_pane/glass_light.png`），与预期数目和范围完全一致，既有 200 张基线未发现任何一张变化。已用该次运行 `golden-report` 产物里的 `actual/` 对应 8 张新场景图加入 `tests/golden/baselines`（提交 `38568da`），`git status` 核实本次改动仅为新增文件，既有 200 张未被触碰；入库后本地基线总数由 200 张增至 208 张。

### 2026 年 12 月 28 日本轮并入（int/wave15：PR 83、PR 84、PR 85、PR 86）

本轮在新建的汇总分支 `int/wave15`（从 `origin/feat/desktop-port` 的 `5fa5371` 切出）上，先用 `gh pr checks` 逐一核实四个草稿 PR 当前的线上结论（PR 86 核对时还有两项 `fmt-clippy-test` 在跑，等其跑完确认八项全绿后再并入），再按顺序合并，均为普通合并提交（`--no-ff`），保留原提交；全部为自动合并，无冲突需要人工取舍。

| 批次 | 来源 PR | 合并提交 | 该 PR 线上运行（核对时点） | 结果 |
| --- | --- | --- | --- | --- |
| 教务玻璃抓取条核心绘制 | PR 83（`feat/jw-glassbar-core`） | `3489bf2` | [52219217962](https://github.com/lingion/sleepy-desktop/actions/runs/52219217962) | 八项通过 |
| 教务抓取路由接线 | PR 84（`feat/jw-router-wire`） | `a3d4ff2` | [52220086840](https://github.com/lingion/sleepy-desktop/actions/runs/52220086840) | 八项通过 |
| 提醒运行时课前数据源 | PR 85（`feat/reminder-runtime-12`） | `2483698` | [52221127204](https://github.com/lingion/sleepy-desktop/actions/runs/52221127204) | 八项通过 |
| 教务玻璃抓取条弹簧状态机（HEAD `254302d`） | PR 86（`feat/jw-glassbar-statemachine`） | `213526c` | [52224235868](https://github.com/lingion/sleepy-desktop/actions/runs/52224235868) | 八项通过 |

本轮未并入及原因：无，四个草稿 PR 全部并入。

这四个 PR 均不含绘制内容变化（PR 83/86 新增的玻璃抓取条/状态机组件当前均无渲染入口可达，PR 84 只接线 `dispatch_capture` 判定路由，PR 85 只新增课前数据源实现），预期现有 208 张基线零变化；并入后推送并开出指向 `feat/desktop-port` 的草稿 PR，golden 作业核对结果与预期一致，208 张基线逐一比对均为 `failures` 为空、`missing_actual` 为空、`missing_baseline` 为空，没有任何一张变化，故不涉及基线入库、总数仍为 208 张。

教务导入链路现状更正：核对 `crates/sleepy-app/src/jw_login/host_wiring.rs` 与 `render/strings_locales.rs` 等渲染侧代码，确认 `request_capture`（经 `jw_capture_dispatch::dispatch_capture` 判定路由）目前只在 `host_wiring.rs` 自身的单元测试里被调用（`cap-1` 两处），渲染侧「导入此页」按钮只有文案常量，没有任何生产代码路径真正触发 `request_capture`。也就是说，教务抓取触发入口尚无生产调用点，目前桌面端没有任何学校能通过这条链路真正完成一次教务课表导入。此前台账或本文档中若有写成「教务直连登录链路已接通/可用」一类表述，均应以此为准改读为：解析器、路由判定、状态机、登录窗口等各段台账点名条目已逐条对齐安卓并通过验收，但各段之间尚未被一个生产调用点串联起来，端到端导入能力目前不存在。本轮未新增该调用点接线，因台账未点名此项，留待后续批次点名后再处理。

### 2026 年 12 月 28 日本轮并入（int/wave16：PR 82、PR 87、PR 88）

本轮在新建的汇总分支 `int/wave16`（从 `origin/feat/desktop-port` 的 `321d0f6` 切出）上，先用 `gh pr checks` 逐一核实三个草稿 PR 当前的线上结论（均为八项全绿），再按顺序合并，均为普通合并提交（`--no-ff`），保留原提交；三个 PR 合并时 Git 均自动完成，未产生冲突标记，无需人工逐处取舍。

| 批次 | 来源 PR | 合并提交 | 该 PR 线上运行 | 结果 |
| --- | --- | --- | --- | --- |
| 节假日设置调休卡补充 | PR 82（`feat/holiday-settings-e`） | `a78b952` | https://github.com/lingion/sleepy-desktop/actions/runs/52225847839 | 八项通过 |
| 提醒运行时课前免打扰与闹钟端口 | PR 87（`feat/reminder-runtime-34`） | `03c7bad` | https://github.com/lingion/sleepy-desktop/actions/runs/52226645979 | 八项通过 |
| 教务抓取路由接入三套脚本模板 | PR 88（`feat/jw-scripts-a`） | `17b9d18` | https://github.com/lingion/sleepy-desktop/actions/runs/52226331611 | 八项通过 |

本轮未并入及原因：无，三个草稿 PR 全部并入。

教务脚本/提醒现状补充说明（本轮核实，未处理，留待后续批次点名）：

- 教务脚本第一批（超星综合、经典正方、金智 jwapp 三套脚本模板）目前只证明了脚本模板本身的抓取与解析单元测试通过，尚未证明能从脚本执行一路走到课程数据落库，即脚本产出与导入预览/落库尾段之间尚无端到端贯通的证据，本轮未新增打通该链路的调用点。
- 节假日/课前提醒一旦发出，提醒记录本身尚未存盘（无持久化落地），应用重启或进程结束后已发提醒的状态会丢失，可能导致重复提醒，本轮未处理此项。
- 本轮新增的课前免打扰判定与闹钟端口（`alarm_port.rs`、`dnd_runtime.rs`）仍是独立实现，尚未接入主程序的提醒调度主循环，即生产代码路径里还没有任何地方真正调用这两个新模块来抑制或改写一次实际提醒，本轮未新增该接线。

### 2026 年 12 月 28 日本轮并入（int/wave17：PR 91、PR 92、PR 97、PR 93）

本轮在新建的汇总分支 `int/wave17`（从 `origin/feat/desktop-port` 的 `92b14ea` 切出，即第十六轮已并入 PR 82/87/88 之后）上，先用 `gh pr checks` 逐一核实各草稿 PR 当前的线上结论，再按顺序合并，均为普通合并提交（`--no-ff`），保留原提交。

| 批次 | 来源 PR | 合并提交 | 该 PR 线上运行（核对时点） | 结果 |
| --- | --- | --- | --- | --- |
| 节假日设置日期管理页 | PR 91（`feat/holiday-settings-f`） | `1fb5061` | https://github.com/lingion/sleepy-desktop/actions/runs/52237549825 | 八项通过 |
| 教务抓取新协议分支 cf_new | PR 92（`feat/jw-cf-new`） | `d0da17c` | 核对时与 `feat/desktop-port` 存在冲突（`jw_capture_dispatch.rs`） | 本轮合并时 Git 在 `int/wave17` 上自动完成，未产生冲突标记，判定顺序未改动既有协议分支，`cf_new` 分支按安卓源码对应取值追加 |
| 教务导入按钮与抓取条绘制接线 | PR 97（`feat/jw-import-button-merged`） | `0dc9891` | 核对时七项通过，`golden` 因新增登录子页场景缺基线预期失败 | 七项通过，golden 预期失败已按下方基线入库处理 |
| 教务脚本抓取补证（超星） | PR 93（`feat/jw-scripts-a-proof`） | `54fab62` | https://github.com/lingion/sleepy-desktop/actions/runs/52237549825（核对时两项在跑，等到结束后）八项通过 | 八项通过 |

本轮未并入及原因：PR 98、PR 99 按任务范围不进本轮，未检查。

四个 PR 合入后推送并开出指向 `feat/desktop-port` 的草稿 PR 101，`golden` 作业在运行 [52240385113](https://github.com/lingion/sleepy-desktop/actions/runs/52240385113) 中报告：`total` 216、`failed` 0、`missing` 0、`missing_baseline` 8，8 张缺基线场景为 `component/jw_import_capture_bar_idle` 与 `component/jw_import_capture_bar_capturing` 各自的 `classic_dark`/`classic_light`/`glass_dark`/`glass_light` 四种外观，与 PR 97 新增场景范围完全一致，既有 208 张基线逐一核对均无变化。已用该次运行 `golden-report` 产物里的 `actual/` 对应 8 张新场景图加入 `tests/golden/baselines`（提交 `5b777b9`），`git status` 核实改动仅为新增文件，既有 208 张未被触碰；入库后本地基线总数由 208 张增至 216 张。

教务导入链路现状补充说明（本轮核实，未处理，留待后续批次）：本轮并入的教务导入按钮与抓取条绘制接线（PR 97）、cf_new 新协议分支（PR 92）、超星脚本抓取补证（PR 93）均只证明了对应单元测试与渲染场景层面的行为，没有使用任何真实学校账号验证过一次端到端的教务课表导入；也就是说，教务直连登录与导入链路在真实账号场景下尚未验证，当前只是各段分别通过测试与 CI 验收，不代表已对任意学校可用。


### 2026 年 12 月 28 日本轮并入（int/wave18：PR 99、PR 104、PR 105、PR 108、PR 106）

本轮在新建的汇总分支 `int/wave18`（从 `origin/feat/desktop-port` 的 `9c7e47b` 切出，即第十七轮已并入 PR 91/92/97/93 之后）上，先用 `gh pr checks` 逐一核实各草稿 PR 当前的线上结论，再按顺序合并，均为普通合并提交（`--no-ff`），保留原提交。

| 批次 | 来源 PR | 合并提交 | 该 PR 线上运行（核对时点） | 结果 |
| --- | --- | --- | --- | --- |
| 节假日设置页接入维护组绘制 | PR 99（`feat/holiday-settings-g`） | `9604a95` | （`gh pr view` 报 CONFLICTING，但本地与汇总分支合并时 Git 自动完成，未产生冲突标记） | 按批次 F/G 均保留的原则合并，`route_seam/mine_holiday.rs` 与 `screens/mine/settings/mod.rs` 均由 Git 自动合并，两批功能均保留 |
| 教务抓取经典正方协议补证 | PR 104（`feat/jw-classic-eams-proof`） | `d6d3ce1` | 核对时八项通过 | 八项通过，自动合并 `jw_login/host_wiring.rs` 无冲突 |
| 教务抓取树维新版协议合并 | PR 105（`feat/jw-shuwei-new-merged`） | `7833448` | 核对时八项通过 | 八项通过，自动合并，PR 102 已由本 PR 取代未并入 |
| 教务登录页底栏版式修复 | PR 108（`fix/jw-capture-bar-layout`） | `98a6151` | 核对时八项通过 | 八项通过，自动合并 |
| 节假日设置页接入编辑与新增弹窗 | PR 106（`feat/holiday-settings-h`） | `133170d` | 核对时八项通过 | 八项通过，自动合并，与 PR 99 同样涉及 `route_seam/mine_holiday.rs`、`screens/mine/settings/mod.rs`，均由 Git 自动完成合并 |

本轮未并入及原因：
- PR 100（`fix/jw-login-retry`）：并入时点核对 `gh pr checks`，`fmt-clippy-test (windows-latest)` 仍为 `pending`，未满足八项全过条件，留给下一轮。
- PR 107（`feat/jw-wisedu-seu`）：并入时点核对 `gh pr checks`，`fmt-clippy-test (ubuntu-latest, ubuntu:22.04)` 为 `fail`、`fmt-clippy-test (windows-latest)` 为 `pending`，未满足八项全过条件，留给下一轮。
- PR 102：已由 PR 105（`feat/jw-shuwei-new-merged`）取代，未并入。

PR 99 与 PR 106 均改动节假日设置相关组件：`route_seam/mine_holiday.rs`（批次 F 遗留的路由，G/H 各自追加状态流转分支）与 `screens/mine/settings/mod.rs`（模块导出列表）。两处合并时 Git 均未产生冲突标记，自动完成；人工核对两份 diff 后确认 G 新增的维护组绘制分支与 H 新增的编辑/新增弹窗分支互不覆盖对方新增的代码行，均保留在最终文件中。

本轮合入后推送并开出指向 `feat/desktop-port` 的草稿 PR，golden 结果与基线变化、CI 运行编号见下。PR 108 预期让 `jw_import_capture_bar` 相关场景画面按版式修复发生变化，其余既有场景预期零变化。

教务导入链路现状：截至本轮，仍未使用任何真实学校账号验证过一次端到端的教务课表导入；节假日设置页维护组（PR 99）与编辑/新增弹窗（PR 106）尚无法互相跳转衔接的正式入口（批次 I 尚未并入），此项按实际情况照实记录，未做。

### 2026 年 12 月 28 日本轮并入（int/wave19：PR 110、PR 115、PR 107、PR 111、PR 114）

本轮在新建的汇总分支 `int/wave19`（从 `origin/feat/desktop-port` 的 `78ed06e` 切出）上，先用 `gh pr checks` 核实各草稿 PR 当前的线上结论，再按顺序合并，均为普通合并提交（`--no-ff`），保留原提交。

| 批次 | 来源 PR | 该 PR 线上运行核对结论 | 合并结果 |
| --- | --- | --- | --- |
| 提醒运行时批次5门控聚合与通知出口调度 | PR 110（`feat/reminder-runtime-5`） | 八项全过 | 自动合并，无冲突 |
| 提醒运行时批次6新增tick驱动器 | PR 115（`feat/reminder-runtime-6`） | 八项全过；PR body 明确本批范围（未改 main.rs、未做持久化、未接主程序，留后续批次） | 自动合并，无冲突（本分支已含 PR 110） |
| 教务抓取脚本第二批 E（wisedu 补证明 + seu 脚本变体） | PR 107（`feat/jw-wisedu-seu`） | 八项全过 | 自动合并，无冲突 |
| 教务玻璃工具条新增零动画端点静态绘制 | PR 111（`feat/jw-glassbar-5`） | `golden` 失败，但核对运行日志确认仅为 `missing_baseline: 8`（新增 `jw_glass_toolbar_collapsed`/`jw_glass_toolbar_expanded` 共 8 张缺基线），其余 7 项全过，符合"仅因新增场景缺基线"例外 | 自动合并，无冲突 |
| 接通 sg_asset 单候选抓取路由与资源内嵌读取 | PR 114（`feat/jw-sg-asset`） | 八项全过；PR body 明确本批范围（多候选选择弹窗、文档已用标记、本地持久化均留后续批次，不在本批） | 自动合并，无冲突 |

本轮未并入及原因：
- PR 100（`fix/jw-login-retry`）：与汇总分支在 `crates/sleepy-app/src/jw_login/host_wiring.rs` 冲突。尝试合并后核对双方差异，发现 `fix/jw-login-retry` 并非只新增独立函数，而是对 `LoginHost` 结构体本身做了较大改动（新增 `now`/`frame_host`/`frame_generation`/`frame_declared_type`/`locale` 等字段、改写构造函数与多处既有方法的语义，涉及帧抓取 T7 状态机与重试语义的整段订正），与本轮已并入的 `jw-wisedu-seu`/`jw-sg-asset` 对同一文件的改动交织在一起，不是简单的"各自新增测试函数"可安全拼接的冲突。为避免在不跑本机编译/测试的前提下，凭文本拼接产出语义错误但语法可能通过的合并结果，本轮未并入 PR 100，整体留给下一轮专门处理（需要逐段核对 `LoginHost` 新字段与既有方法的交互，而不是机械保留双方代码）。
- PR 113（`fix/jw-capture-behavior`）：`golden` 核对运行日志为 `total: 216, failed: 4`（非仅缺基线的真实失败），未满足"仅因新增场景缺基线"的例外条件，按任务条件本轮不并入；其依赖的 PR 100 同样未并入。
- PR 112（`fix/gtk-exit-hang`）：PR 标题明确"未修复"，不满足"PR 已写明做完"的条件，不并入。

本轮待续：golden 基线张数（216 → 224，PR 111 新增 8 张缺基线场景）尚未用本 PR 的线上 `golden` 产物补入 `tests/golden/baselines`，需等本 PR 推送后的 CI 运行结束、下载产物确认画面后再入库。补充任务（PR 113 的 `jw_import_capture_bar_capturing` 四张图读不清问题）因 PR 113 本轮未并入，一并留待下一轮处理 PR 100/113 时一起做。

教务导入链路现状：截至本轮，仍未使用任何真实学校账号验证过一次端到端的教务课表导入；课程提醒运行时（批次5/6）仍未接入主程序（留待后续批次）；教务玻璃抓取条（批次5）仍未接入登录页实际绘制调用点；节假日设置页维护组与编辑/新增弹窗尚无正式跳转入口。

### 2026 年 12 月 28 日本轮并入（int/wave20：PR 112、PR 116、PR 119、PR 122、PR 120、PR 121）

本轮在新建的汇总分支 `int/wave20`（从 `origin/feat/desktop-port` 的 `9a75895` 切出）上，先用 `gh pr view` 核实各草稿 PR 当前的头提交哈希与任务书点名的哈希一致（全部一致），再按顺序合并，均为普通合并提交（`--no-ff`），保留原提交。六个 PR 合并时 Git 均自动完成，未产生冲突标记，无需人工逐处取舍。

| 批次 | 来源 PR | 合并提交 | 说明 |
| --- | --- | --- | --- |
| Linux GTK 共存退出挂起诊断 | PR 112（`fix/gtk-exit-hang`，`199d78c`） | （见下方提交列表） | 标题已写明"未修复"，仅新增诊断输出；按任务书要求仍并入，便于下次挂起时抓取线程栈 |
| 教务抓取第三批 F（buaa、eams5 两种变体） | PR 116（`feat/jw-buaa-eams5`，`9103fae`） | （见下方提交列表） | 自动合并，`jw_login/host_wiring.rs` 无冲突标记 |
| 教务抓取树维新版五校协议脚本 | PR 119（`feat/jw-treewise-5`，`9a105e0`，已含 PR 116） | （见下方提交列表） | 自动合并，无冲突 |
| 教务抓取脚本第五批 H（cqu/fdu/fstvc/gdbh，依赖 PR 119） | PR 122（`feat/jw-scripts-h`，`6008011`） | （见下方提交列表） | 自动合并，无冲突 |
| 提醒运行时批次7账本持久化与免打扰静音展示 | PR 120（`feat/reminder-runtime-7`，`89e96d7`） | （见下方提交列表） | 自动合并，无冲突 |
| 教务玻璃抓取条改正为 Glasmio 液态玻璃按钮分支 | PR 121（`feat/jw-glassbar-6`，`3b1b788`） | （见下方提交列表） | 自动合并，无冲突 |

本轮未并入：PR 117、PR 113、PR 100 按任务范围不在本轮，未检查。

补基线：教务玻璃抓取条（`jw_glass_capture_bar`）新增 `glass_light`/`glass_dark` 两种外观场景，已用运行 [52287281820](https://github.com/lingion/sleepy-desktop/actions/runs/52287281820) 产物中的 `actual/component/jw_glass_capture_bar/glass_light.png` 与 `glass_dark.png` 放入 `tests/golden/baselines/component/jw_glass_capture_bar/`（目录写法照 `jw_glass_toolbar_collapsed`）。入库后基线总数由 224 张增至 226 张，与契约测试 `golden_targets_contract.rs` 中 `total == 226` 的断言一致，其余既有基线未改动。

本轮待续、仍欠事项（照实记录，均未处理）：
- 教务直连登录与导入链路仍未用任何真实学校账号验证过一次端到端课表导入。
- 课程提醒运行时（批次7账本持久化）仍未接入主程序的提醒调度主循环，不会真正发出提醒。
- 教务玻璃抓取条（Glasmio 分支）仍未接入登录页实际绘制调用点。
- 节假日设置页维护组与编辑/新增弹窗两条路由尚无正式跳转入口。
- 教务脚本弹窗在 PR 117，本轮未并入。
- 图标边缘未做抗锯齿处理，另有独立分支在处理，本轮未涉及。
- Linux GTK 共存退出挂起（PR 112）只新增了诊断输出，根因尚未定位，仍待下次复现时用新增诊断抓取线程栈分析。

### 2026 年 12 月 28 日本轮并入（int/wave21：PR 126、PR 125、PR 130、PR 131）

本轮在新建的汇总分支 `int/wave21`（从 `origin/feat/desktop-port` 的 `0cbbf0e` 切出）上，先核实各草稿 PR 头提交哈希与任务书点名的哈希一致（全部一致），再按顺序合并，均为普通合并提交（`--no-ff`），保留原提交。四个 PR 合并时 Git 均自动完成，未产生冲突标记。

| 批次 | 来源 PR | 合并提交哈希 | 说明 |
| --- | --- | --- | --- |
| 节假日路由补充 | PR 126（`feat/holiday-routes`，`701cda1`） | （见提交列表） | 自动合并，无冲突 |
| 教务玻璃工具条批七 | PR 125（`feat/jw-glassbar-7`，`e3ad77a`） | （见提交列表） | 自动合并，无冲突 |
| 教务抓取新青果脚本 zf_new | PR 130（`feat/jw-zf-new-script`，`25615bd`） | （见提交列表） | 自动合并，`jw_capture_dispatch.rs` 无冲突标记 |
| 教务抓取学校通用 API 脚本（sues/ccibe/cppu/jlu_post） | PR 131（`feat/jw-school-api-script`，`6291c2c`） | （见提交列表） | 自动合并，与 PR 130 同改 `jw_capture_dispatch.rs`，Git 自动完成拼接 |

本轮未并入：PR 129（课程提醒主程序接线）、PR 117（脚本弹窗）按任务范围不在本轮，未检查。

`jw_capture_dispatch.rs` 核对：PR 130 新增 `CaptureRoute::ZfNew` 分支（`script_template_for_route` 表项）、PR 131 新增 `CaptureRoute::SchoolApi` 分支（`sues_capture::script_for` 固定脚本 + `school_api_capture::script_for` 的 `ccibe`/`cppu`/`jlu_post` 三校共用模板），两处改动互不重叠，自动合并后两条分支均完整保留；`protocols_without_desktop_script_fall_back_to_frame` 测试名单（`sustech`/`ustc`/`nuit`/`kust`/`yethan`/`whut`/`boya_pp`/`qz_app`/`bjtu`）核对后确认不含本轮新增脚本覆盖的类型（`zf_new`/`sues`/`ccibe`/`cppu`/`jlu_post`），无需改动。

基线核对：截图场景总数（`golden_targets()` 生成）、基线 PNG 文件数与契约测试 `golden_targets_contract.rs` 中 `total == 226` 的断言三者均为 226（`tests/golden/baselines` 下另有 7 个 `.gitkeep` 占位文件，不计入基线图数量），三者一致，本轮未动基线。四个来源 PR 均未改动 golden 相关文件，不涉及画面变化。

本轮待续、仍欠事项（照实记录，均未处理）：
- 教务直连登录与导入链路仍未用任何真实学校账号验证过一次端到端课表导入。
- 教务玻璃抓取条（批五/批六/批七累计）仍未接入登录页实际绘制调用点，动作簇（`action_cluster`）仍是五控件整体占位矩形，未拆分到具体控件几何。
- 课程提醒主程序接线在 PR 129，本轮未并入，`main.rs` 中仍无任何对提醒运行时/免打扰/闹钟端口模块的调用。
- 教务脚本弹窗在 PR 117，本轮未并入。
- 节假日子页（维护组、编辑/新增弹窗）自己的入口按钮仍未接线，`holiday_page.rs`/`mine_holiday.rs` 模块头注记明确入口按钮接线留待后续批次。

### 2027 年 1 月 1 日本轮汇总（第二十四轮，int/wave24：PR 168）

本轮汇总对应 [PR 168](https://github.com/lingion/sleepy-desktop/pull/168)。按 `git log origin/feat/desktop-port..HEAD` 及各提交正文核对，以移植分支 `23c9fb98` 至补录前的 `f0abb46` 为记录范围，包含此前尚未写入本文的汇总批次。以下来源 PR 已通过对应合并提交并入：

| 批次 | 来源 PR | 合并提交 | 已并入内容 |
| --- | --- | --- | --- |
| 节假日测试取数 | PR 139 | `06969446` | 测试构建改用空执行器，隔离线上节假日取数造成的候选列表抖动 |
| 提醒运行时接线 | PR 129 | `08e225e6` | 提醒宿主接入主程序初始化与每帧轮询，补齐变更检测、合并节流和节假日缓存同步 |
| 主偏好持久化 | PR 127 | `0e69c2ab` | 主偏好在帧末及退出时落盘，补充真实文件路径与写失败场景 |
| 教务脚本弹窗与抓取重试 | PR 117 | `cfa020cd` | 提示、输入、单选弹窗接入登录流程；补多候选适配选择、同页再次导入重载，以及抓取失败和空课程时保留登录窗原地重试 |
| 教务尾批脚本 | PR 132 | `6998479d` | 接入 sustech、shsmu、ygu、zju_post、ustc、nuit、kust、yethan、whut、boya_pp、qz_app、bjtu 抓取脚本 |
| 日期选择弹窗 | PR 136 | `de0ec9bf` | 申报头部实际占用空间，统一月网格行定位，修正标题、导航行和日期网格重叠 |
| 图标抗锯齿 | PR 124 | `685e54be` | 手工图标网格为轮廓与孔洞补羽化边缘，按物理像素折算宽度 |
| GTK 冒烟测试退出 | PR 137 | `e044dbe1` | 子进程在成功标记及断言后刷新输出并退出，避开测试收尾挂起；保留失败的非零退出码 |
| 界面语言 | PR 142 | `233b4021` | 切换应用语言后重新按当前语言解析界面文案 |
| 输入框与弹窗滚动 | PR 128 | `2cc763fa` | 输入框统一为 M3 填充式组件，修正滚动域首帧裁高、矮窗口按钮出屏及关于页说明文字被开关覆盖 |
| 时间选择弹窗 | PR 138 | `3bbd2abe` | 补时分色块、内外圈和居中布局；区分分钟点击吸附与逐分钟拖动，补小时选择后自动切换及点外取消 |
| shsmu 日期绑定与教务更新 | PR 135 | `9683fff8` | 新建课表确认第一周日期，更新时沿用目标课表日期；保留更新目标与来源，确认后原地更新原表，写入失败保留弹窗供重试 |
| 教务导入确认 | PR 140 | `3ded36fa` | 确认页补总周数字段与校验，写入来源标记和组合作息；不可用的组合作息给出跳过提示，移除无数据来源的草稿箱列表 |
| 提醒设置页 | PR 134 | `e977e96a` | 日期规则、每日提醒、课前提醒、免打扰和权限卡接入设置与预览；时间行复用居中弹窗，预览文案随应用语言生成 |
| 课表会话状态 | PR 147 | `579f30b9` | 切换视图或课表时收起浮卡与快加选区，按周次、课程、调休变化重算详情和显示周，保存课程后回到首页标签 |
| 课表顶栏 | PR 153 | `ba9fbd87` | 周次文案改用资源，按实测文字宽度分配空间，并补撤销、重做胶囊的进退场动画及交互门控 |
| 通用设置撤销 | PR 144 | `dfd15a55` | 撤回卡片的三段切换接入偏好与撤回管理器，高刷新开关接通偏好初值及写入 |
| 关于页外部操作 | PR 149 | `1d98020e` | 外链、作者卡、反馈及群入口接系统操作与提示，获取更新接真实检查状态机及更新弹窗，补足尾部按钮点击区 |
| 作息表管理与节次编辑 | PR 148 | `2b69c250` | 接通新建、编辑、节次编辑、保存预览、复制命名、分享与删除事务，并保留手改导出目录 |
| 编辑课表页 | PR 152 | `ddde1ed8` | 采用卡片及待执行提示条，开始日期可点选，补错误态、课表缺失占位及删除后回首页 |
| 导入条目行 | PR 146 | `936fc7e5` | 接通 AI 提示词复制、从现有课表加课及后台文件选择，文件选择结束后请求重绘 |
| 教务登录网页 | PR 143 | `a140266a` | 网页随窗口区域与显隐变化，Linux 宿主推进事件循环；接通登录工具条、网址编辑、入口和 UA 切换、刷新、返回及宿主清理，玻璃工具条支持展开折叠 |
| 课表冲突叠层 | PR 151 | `546d6f25` | 冲突课程按真实时间及层序绘制，补折角、切层、点击和长按命中及选课弹窗，固定弹窗在遮罩之上 |
| 汇总复查 | PR 159 | `9ca47bfb` | 区分经典与玻璃作息表行点击，补节次折叠头；修正折角裁形及无冲突自定时间课程的分钟定位 |
| 业务逻辑 | PR 164 | `348d814b` | 议程保留时间秒位与精度，导入事务内按顺序查重命名，修正实际时间课程的边缘节次标记、教室自然序及空课诊断 |
| 底部面板外壳 | PR 158 | `33e71c67` | 课程详情、冲突及分享面板复用带遮罩和把手的外壳，支持拖把手关闭与超高正文滚动 |
| 截图比对脚本 | PR 160 | `184c3542` | 显式使用 UTF-8 和正斜杠目标路径，diff 输出使用独立目录，避免自定义基线目录时覆盖基线 |
| 经典与玻璃弹窗外壳 | PR 156 | `330887ab` | 教务交互、学期起始日和节假日编辑弹窗复用外壳，接入玻璃材质、遮罩取消及正文限高滚动 |
| 导入页外观 | PR 154 | `10d6e59e` | 补入口行、粘贴区、支持格式说明和详情弹窗；选课页改为整屏，预览补正文卡片、诊断按钮及按窗口计算的滚动高度 |
| 选校页外观与网址直连 | PR 155 | `278c9d28` | 补字母索引、分组标题、学校行、最近学校卡及自定义教务入口；按网址匹配目录并可直接登录，列表独立滚动 |
| 课程编辑页 | PR 150 | `34f5b913` | 补周次与节次双头滑杆、时段卡、颜色区和按钮组，进入时滚到目标时段；备注改多行，保存失败以弹窗提示 |
| 占位页面接线 | PR 163 | `e80e9939` | 课表提醒选择接入真实仓库持久化与失败重试，作息表创建路由复用现有编辑器并保留草稿幂等逻辑 |
| 写死文案资源化 | PR 161 | `c637ad43` | 外观、显示、课程详情、我的、备份、今日、议程、提醒、调休、小组件、通知及导出等文案改为按当前语言解析资源 |
| 浮动课卡 | PR 162 | `4f5d7b34` | 补跨周单次删除与恢复、静止压边预览和翻周，以及浮卡宿主页网格的真实模糊与无 wgpu 时的降级遮罩 |

提交检查：合并提交 `c43e9f0a` 并入 `04359887`，移除贡献者提交邮箱限制，允许外部贡献者保留自己的提交身份；协作者尾注和自动关闭关键词检查继续保留，维护者邮箱要求仅适用于维护者自己的提交。

截图采集与防空白：`4291f37c` 按纹理编号顺序合并预热帧与正式帧的增量；`7b718311` 将两种关于页更新弹窗纳入预热并等待淡入结束，同时保留冲突选课场景首帧创建字体图集的增量。`7ac00e4e` 在比对前检查全部 actual PNG 的全部像素和通道，整图只有单一颜色即判失败，报告文件名与颜色值；已有同色基线、缺基线或显式标定均不豁免，未改变比对容差，并补充对应脚本自测。

基线累计：原有 226 张，`f0abb46` 原样更新 29 张、增加 54 张，共入库 83 张，数量增至 280 张。关于页可用更新、检查失败弹窗与三课冲突选课弹窗各自的 `classic_light`、`custom_light`、`glass_dark` 共 9 张当时留空，本次从运行 53115578098 的 `actual/` 原样补齐，不重新编码；九组源文件与目标文件逐个 SHA-256 核对为 9/9 一致。两次整理累计更新 29 张、增加 63 张，基线总数为 289 张。

线上截图比对记录：已核实运行 [53115578098](https://github.com/lingion/sleepy-desktop/actions/runs/53115578098)（采集头 `f0abb46`）共 289 张，280 张通过、9 张当时缺基线；本次已补齐这 9 张。

本轮待续、仍欠事项（照实记录）：

- 下一批在 PR 177 及其后续分支，本轮未并入。
