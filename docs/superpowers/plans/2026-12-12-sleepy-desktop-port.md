# Sleepy Desktop 移植实施计划(批次级)

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development (recommended) — or, when the partner chose inline execution or no subagent tool exists, its "Fallback: no subagents" section — to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Android v1.1.0 全功能 1:1 移植到纯 Rust 桌面端(Windows/Linux),手机/平板按窗口几何自适应。

**Architecture:** Cargo workspace 四 crate(core/glass/jw/app),egui 0.38 + wgpu 30 自定义玻璃管线,rusqlite bundled 数据层,wry 教务登录弹窗。详见 docs/DESIGN.md(能力地图/不变量/坑位清单)。

**Tech Stack:** 见 DESIGN.md 版本表(全部 rsproxy 实测锁定)。

**Spec:** docs/DESIGN.md;侦察原料 /tmp/sleepy-desktop-recon/*.md(会话级,关键结论已内联 DESIGN)。

## Global Constraints

- 基线唯一真源: b356e2349(v1.1.0 tag),冻结参照树 ~/sleepy-worktrees/android-v110-reference;行号引用一律对基线 blob。
- wgpu 锁 30.x;egui/eframe/egui-wgpu 锁 0.38.0;TYPE_PRIORITY 用 IndexMap。
- 契约测试先行,红绿验证;parity 台账 docs/parity-ledger.json 逐项记。
- commit 邮箱 lingion@hrbeu.edu.cn,无 Co-Authored-By,无 Fixes/Closes/Resolves;verify 行只写真实执行。
- push/开 PR/发版必须用户明确批准;本地 commit 不需批准。
- 教务任务先读 jw-cross-verify-sop;致谢前置;跨语言 invariant 三端(Kotlin/JS/Rust)。
- 每批完成定义: 契约测试全绿 + cargo check/build 绿 + 台账更新 + commit。

## Review Focus

1. 旧安卓库/旧格式导入: v1-9 无 schema 的旧库、六类旧格式缺字段与显式非法值的区分(迁移链与三态处置契约)。
2. 窗口几何突变: 双栏↔单栏切换瞬间的状态保留(tab 会话态、滚动位置、草稿)。
3. 教务空结果与守卫: DECLARED_ONLY 空结果禁回落通用行映射;QZ title 不全禁他族兜底。
4. 玻璃管线失败降级: wgpu 初始化失败/shader 编译失败逐级降,不黑屏不崩溃。
5. 中文输入与竖排: IME 长句、候选框定位;Latin 旋转组不拆、极矮卡兜底。

## 批次清单(依赖序,批内任务在各批开工时细化为 TDD 步骤)

### Phase 0: 通路原型
- [ ] P0-1 构建通路: workspace 四 crate + rsproxy 项目级配置 + eframe hello window(macOS 实跑截图)
- [ ] P0-2 CJK 字体: Noto Sans SC 子集(pyftsubset)+ 内嵌 + M3 15 档字阶 + '︙' 标点渲染验证
- [ ] P0-3 wry 登录窗原型: eframe 主窗共存 + cookies_for_url 提取(macOS 先验,Linux CI 验 GTK)

### Phase 1: core 数据层
- [ ] core-1 六实体 schema v19 + 迁移链 3→19 逐条 SQL + 契约测试(对安卓 schemas JSON 10..19)
- [ ] core-2 设置存储 sleepy_prefs.json 类型信封 + 93 键 + 动态键 + 备份互通测试
- [ ] core-3 原生格式 sleepy-v1: magic/行型/转义/周次文法/色 token/v3 UUID/crc32 原文字节 + 安卓 SleepyNativeFormatTest 等逐条移植
- [ ] core-4 旧格式分派链 + WakeUp JSON/分享 + ICS 轮转(room 不进键/UNTIL 对齐/NEU 块模型)+ ownTime 六格式
- [ ] core-5 作息模型: 水合/快照/夏令冬令 combo fail-closed/调休 last-wins/remap 几何
- [ ] core-6 撤回双栈 + 备份 .sleepybackup 模块 + WebDAV(HTTPS-only/禁重定向/白名单/keyring)
- [ ] core-7 分享链接编解码(raw DEFLATE+AES-GCM+硬编码密钥派生)与 Web 端互通测试

### Phase 2: glass 渲染
- [ ] glass-1 超椭圆查表 + 弹簧物理常数 + dp 几何契约(A 级直译,数学单测)
- [ ] glass-2 WGSL 光学链(agsl 1233 行全译)+ 材质工厂常量表 + 降级阶梯
- [ ] glass-3 wgpu backdrop 离屏管线 + haze 双图谱 + Dock 字形透镜(C 级,帧率/DPI 验证)
- [ ] glass-4 竖排文字: token 化/统一字号/截断/极矮卡/Latin 旋转 mesh + 金像对照

### Phase 3: ui-shell + screens(与 jw 并行)
- [ ] shell-1 自适应壳: 双栏/单栏不变量 + Rail/Dock 四分支 + tab 会话态 + 转场 + 返回契约(契约测试锁顺序与几何)
- [ ] shell-2 主题: Classic M3 色板/字阶/形状 + LiquidGlass 切换 + 自定义主题编辑
- [ ] screens-1 课表页: 周网格/周视图/顶栏/缩放/冲突样式/拖拽浮卡(dragDim/磁吸)
- [ ] screens-2 今日页 + 课程详情弹层 + 分享 Sheet
- [ ] screens-3 管理页 + 全部课表/课程列表/课表编辑/作息表列表与编辑
- [ ] screens-4 我的页 + 设置全家族(外观/通用/显示/提醒/节假日/备份/关于/许可)
- [ ] screens-5 导入入口家族: AddTable/粘贴/文件/AI 提示词/预览/冲突闸/草稿箱 UI

### Phase 4: jw 教务(批 0 可与 Phase 1 并行)
- [ ] jw-0 共享静态层三件套 + 周次/作息/边界 + schools.json 加载 + 草稿 Codec(104 夹具红绿)
- [ ] jw-1 导入管线: CourseImportPolicy/NewTableImport/来源快照与资格/守卫/IndexMap 序
- [ ] jw-2 WebView 登录壳: wry 窗口/cookie/UA 重建/viewport 钉宽/下载监听/多帧捕获
- [ ] jw-3 头部族: zf_new/qz 系/kingo_new/chaoxing/classic_eams/wisedu(258 测试类对应子集移植)
- [ ] jw-4 次级族: zf/urp/cf/shuwei/sg_asset(vendored 292 文件 sha256 复核)
- [ ] jw-5 长尾: 行映射 9 参数化/研究生院/约 50 单校/WakeUp 兼容(纯 HTTP 提前)

### Phase 5: widgets + desktop
- [ ] widgets-1 悬浮小窗五形态 + 尺寸档位/滚动归属/紧凑窗/别名契约
- [ ] widgets-2 管理页/样式库/编辑页(创建悬浮小窗语义)
- [ ] desktop-1 托盘/通知调度(课前/明日/每日/免打扰)/自启/单实例/窗口记忆
- [ ] desktop-2 文件关联 + 打包(portable zip/deb/AppImage)+ CI 矩阵(windows-latest+jammy 容器,xvfb 冒烟)

### Phase 6: 验收
- [ ] verify-1 parity 台账全项收口(done/skip/dormant/needs_user 四态,无 pending 残留)
- [ ] verify-2 金像基线全量截图 + 安卓对照报告(用户原话 vs 实现行为逐条 diff)
- [ ] verify-3 三平台 CI 全绿 + 交付报告(等用户批准后才 push/开 PR)

## Risks and Mitigations

| 风险 | 影响 | 缓解 |
|---|---|---|
| Linux wry/GTK 循环共存 | 教务登录不可用 | P0-3 先验;失败则独立进程登录窗+IPC cookie |
| egui 0.38 文本栈换代(harfrust/skrifa) | 字体/竖排资料过时 | P0-2 实测,不照旧教程 |
| AGSL→WGSL 精度差 | 发丝线/超椭圆边缘像素差 | 金像双轨,系统性差异记台账不判失败 |
| 149 解析器选择器 Jsoup vs scraper 差异 | 静默丢课 | 104 夹具+258 测试类逐批红绿,三端 invariant |
| 工作量超单会话 | 烂尾 | 并行 subagents 按批铺满,台账断点续做 |

## Open Questions

无(七项裁决已全部收口,见 DESIGN.md 用户原话记录)。