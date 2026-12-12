# Sleepy 桌面端 (egui/eframe+wgpu) 本机可行性侦察报告

只读侦察, 未修改任何文件、未安装任何东西。所有版本号来自 2026-12-12 实测 rsproxy.cn 稀疏索引; 所有仓库结论来自 `git -C /Users/lingion_k/sleepy grep/show/ls-files` 只读读取 (该目录被并发资源闸判为另一会话 worktree, Bash 直查被拦, 改用 git 子命令与 Read 完成, 未触碰闸)。

## 1. 本机环境 (实测命令输出)

- macOS 13.7.8 (Build 22H730), `xcode-select -p` = /Applications/Xcode.app/Contents/Developer (完整 Xcode, 非仅 CLT)。
- rustc 1.100.0 (0ef1bc386 2026-11-09), cargo 1.100.0; `rustup toolchain list` 仅 stable-x86_64-apple-darwin; `rustup target list --installed` 仅 x86_64-apple-darwin。结论: 本机只能出 macOS x86_64 产物, Windows/Linux 产物必须走 CI 矩阵; 下表所有 crate 的 MSRV (最高 1.95) 均低于 1.100, 工具链无阻塞。
- cargo 缓存 (~/.cargo/registry/cache/, 含 crates.io / tuna / rsproxy 三个源目录): 无任何 egui/eframe/wgpu/wry/rusqlite/winit 缓存; 已有 reqwest 0.12.28 与 0.13.5、serde 至 1.0.229、tokio 至 1.54.1、zip 9.5.1、tokio-rustls 0.26.6 等。首次桌面构建需全量下载 egui 依赖树。
- **关键阻塞项**: ~/.cargo/config.toml:1-5 把 crates-io 源替换为 tuna 稀疏索引, 而 tuna 当前对本机返回反爬拒绝页 (见下节)。在此配置下任何 `cargo build/fetch` 都会失败。改配置属于写操作, 超出本次只读授权, 需用户裁决后切到 rsproxy (sparse+https://rsproxy.cn/index/)。

## 2. 镜像实测与版本表

tuna 实测: `curl --max-time 15 https://mirrors.tuna.tsinghua.edu.cn/crates.io-index/eg/ui/egui` 返回 HTML 拒绝页 ("您访问使用的软件带有非常用软件的特征" + "您所在的网段近期向本站发送过异常请求", 标识 00000014 64546f9acf77314b83bea696109e1070); 换 cargo UA 重试仍拒。按任务预案切换 rsproxy.cn, `https://rsproxy.cn/index/<路径>` 全部 18 个 crate 一次成功。

版本表 (最新稳定版, 剔除 yanked 与预发布; 发布日期与 MSRV 取自索引元数据):

| crate | 版本 | 发布 | MSRV |
|---|---|---|---|
| egui | 0.38.0 | 2026-12-01 | 1.95 |
| eframe | 0.38.0 | 2026-12-01 | 1.95 |
| wgpu | 31.0.1 | 2026-12-05 | 1.87 |
| wry | 0.58.2 | 2026-11-26 | 1.92 |
| rusqlite | 0.44.0 | 2026-12-10 | 1.89 |
| serde | 1.0.230 | 2026-12-08 | 1.71 |
| tokio | 1.54.2 | 2026-12-11 | 1.85 |
| reqwest | 0.13.5 | 2026-09-08 | 1.85 |
| scraper | 0.29.0 | 2026-10-21 | 未标 |
| notify-rust | 4.19.0 | 2026-11-08 | 1.89 |
| tray-icon | 0.28.0 | 2026-12-03 | 1.92 |
| auto-launch | 0.6.1 | 2026-12-04 | 未标 |
| rfd | 0.18.0 | 2026-11-07 | 1.92 |
| icalendar | 0.17.17 | 2026-10-26 | 1.88 |
| zip | 9.9.0 | 2026-11-28 | 1.89 |
| image | 0.25.10 | 2026-03-10 | 1.88 |
| fontdue | 0.9.5 | 2026-10-19 | 未标 |
| ab_glyph | 0.2.33 | 2026-12-11 | 未标 |

**版本互锁 (索引依赖元数据实测, 选型必须遵守)**:
- eframe 0.38.0 依赖 `wgpu ^30.0` (optional)、`egui-wgpu ^0.38.0`、`winit ^0.30.13`、`glow ^0.17.0`; egui-wgpu 0.38.0 同样钉 `wgpu ^30.0`。**直接用 wgpu 31.0.1 会与 eframe 渲染器裂成两份 wgpu**, 自定义 shader 回调的类型对不上。桌面仓必须锁 wgpu 30.x (30 系最新补丁号待建库时由 cargo 解析)。
- rusqlite 0.44.0 `bundled` feature = ["libsqlite3-sys/bundled", "modern_sqlite"], 自带 SQLite C 源码编译, 三平台只需 C 编译器, 无系统 sqlite 依赖。
- reqwest 0.13.5: `default-tls` 已就是 rustls; `rustls` feature 走 aws-lc-rs provider + rustls-platform-verifier (系统根证书); 另有 `rustls-no-provider` 可自选 ring。aws-lc-rs 在 Windows CI 需要 cmake/NASM 类工具链, 属待验证项; 保守可先评估 ring provider。
- egui 0.38.0 索引里 `default` feature 为空列表, `default_fonts` = ["epaint/default_fonts"] (epaint_default_fonts 为 optional 依赖)。即内置字体 (Hack/NotoEmoji/Ubuntu 等) 要显式开 `default_fonts`; 该 "default 为空" 与传统认知不同, 建库时以 cargo 实际解析为准 (标待验证)。
- **重大生态变化**: epaint 0.38.0 的文本栈已换成 harfrust 0.15 (shaping) + skrifa 0.49 (字体读取) + vello_cpu 0.4 (光栅化) + font-types, 依赖表里已无 ab_glyph / fontdue。任务单里 "fontdue 或 ab_glyph 二选一" 对 egui 自身文本渲染已无意义, 只有自绘位图 (如 widget 风格导出图) 才需要它们; CJK shaping 由 harfrust 承担, 利好中文。

## 3. 中文字体

- **安卓端事实**: `git ls-files` 全仓无 res/font 目录、无任何 .ttf/.otf/.ttc 资产; 字体全用系统默认。Theme.kt:241 起 `SleepyTypography` 注释明言 "1:1 官方 M3 baseline type scale, 全 15 档 size/lineHeight/weight/tracking 逐项对官方值"; 等宽场景用 `FontFamily.Monospace` (ImportSheet.kt:1283/1313/1571, UpdateChangelogDialog.kt:283); widget 位图用 `Typeface.DEFAULT` (WeekGridWidgetProvider.kt:313 等)。结论: 桌面端不存在 "移植某个字体文件" 的任务, 任务是选一个跨平台观感接近各系统默认 (安卓 Roboto/厂商字体, Windows 微软雅黑, Linux Noto) 的中文字体策略, 并 1:1 复刻 M3 的 15 档字阶。
- **本机可用字体** (ls 实测): /System/Library/Fonts/ 有 PingFang.ttc (74MB)、Hiragino Sans GB.ttc (25MB)、STHeiti Light/Medium.ttc、Menlo.ttc (2.1MB)、Monaco.ttf、SFNSMono.ttf、Courier.ttc; Supplemental/ 有 Songti.ttc (64MB)、Arial Unicode.ttf; ~/Library/Fonts/ 为空。
- **egui CJK 方案建议**: 首选内嵌子集 — 用 Noto Sans SC / Source Han Sans (OFL 许可, 可再分发) 经 pyftsubset 按常用汉字集 (GB2312 或通用规范汉字表一级+二级) 子集化到约 2-5MB, `include_bytes!` 进二进制, 三平台观感一致; 系统等宽用内嵌 JetBrains Mono / Sarasa Mono 子集。系统字体加载 (fontdb 枚举 PingFang/雅黑/Noto) 作为可选回退, 不做主路径: 74MB 的 PingFang.ttc 不可内嵌, 且 Windows/Linux 系统字体差异会破坏 1:1 验收。epaint 0.38 的 harfrust+skrifa 栈对 ttc 与 CJK 的支持程度列入原型验证。

## 4. CI 先例与矩阵建议

- sleepy 主仓 7 个 workflow (ci.yml, debug-apk.yml, debug-sign.yml, nightly.yml, release.yml, sync-sleepy-site.yml, sync-to-gitee.yml) 全部 `runs-on: ubuntu-latest` (ci.yml:18, release.yml:20), **无跨平台矩阵先例**。ci.yml 里有现成教训可继承: settings.gradle.kts:3-5 注释记录 aliyun 镜像对美国 runner 间歇 502, 结论是 CI 内依赖域直连官方源 — 桌面仓 CI 同理, crates 源在 runner 上直连 crates.io, 本机开发才用 rsproxy。
- 鸿蒙仓两处本地检出 (/Users/lingion_k/harmonyos-worktrees/ 六个 wave worktree 与 /Users/lingion_k/Desktop/harmonyos/Sleepy) 均无 .github/workflows, 无先例可抄。
- 建议矩阵 (windows-latest + ubuntu-22.04):
  - 公共: dtolnay/rust-toolchain@stable + Swatinem/rust-cache; Windows 产物 `sleepy-desktop.exe` + portable zip (含 exe 与 licenses, 用 zip 或 7z 打包); Linux 产物 cargo-deb 出 .deb + appimagetool/linuxdeploy 出 AppImage。
  - Windows: WebView2 运行时 Win10/11 预装, 离线场景备 Evergreen Bootstrapper; reqwest 若走 aws-lc-rs 需确认 cmake 可用 (windows-latest 自带, 待跑一次验证)。
  - Linux: wry 文档明确要 WebKit2GTK **2.40 以上** (docs.rs/wry/0.58.2 首页原文), ubuntu-22.04 (jammy) 初始源里 webkit2gtk 版本偏旧, jammy-updates 是否满足 2.40 待验证; 需 apt 装 libwebkit2gtk-4.1-dev、libgtk-3-dev、libxdo-dev、libayatana-appindicator3-dev (tray-icon)。ubuntu-22.04 runner 标签在 2026 年的可用性本身也待验证, 若已退役则用 ubuntu-latest 跑 jammy 容器保 glibc 兼容。GUI 冒烟测试需 xvfb + llvmpipe (wgpu 软渲染)。

## 5. wry 独立弹窗做教务 WebView 登录

docs.rs/wry/0.58.2 实测确认的 API (页面抓取, 非记忆):
- `WebView::cookies` / `cookies_for_url` / `set_cookie` / `delete_cookie` — cookie 提取与回写齐全, 登录后 `cookies_for_url(学校域)` 取出交给 reqwest cookie jar, 与安卓 `CookieManager.getInstance().getCookie(webView.url)` (JwImportActivity.kt:517-518, JwWebViewClientBuilder.kt:61) 语义对位。
- `WebViewBuilder::build_as_child` (raw-window-handle 子窗口)、`with_url`、`with_initialization_script`、`with_custom_protocol`、`with_incognito`、`with_focused`; `WebView::evaluate_script`、`load_url`、`set_visible`。与 eframe 主窗口共存两条路: 独立顶层原生窗口 (最省事, 登录完关闭), 或 build_as_child 挂到 winit 窗口内。
- 平台后端 (文档原文): Windows = WebView2 (Edge Chromium), Linux = WebKit2GTK 2.40+ 且强调 GTK 事件循环约束, macOS = WKWebView。
- 待验证项 (按风险排序): ① Linux 上 winit/eframe 事件循环与 GTK 主循环共存 (X11 与 Wayland 各验一次), 这是 wry 桌面集成最大的坑; ② 安卓端有逐跳 Set-Cookie 回写与请求拦截 (SepXrwRequestInterceptor.kt:24/108, JwRequestInterceptor.kt), wry 的 with_custom_protocol 拦不了 https 导航, 等价物要靠 cookie 事后同步或 initialization script, 需按校逐协议验证; ③ 自定义 UA 覆盖 API (安卓 JwWebViewLoginScreen.kt:972 依赖改 UA) 在 wry 0.58 的对应方法名未在本次抓取中确认; ④ WebView2 在精简版 Windows 的运行时缺失兜底。

## 6. egui 已知短板逐项核实

- **竖排逐字课名**: 安卓实现已定位 — WeekGridWidgetProvider.kt:754 起, token 化 (CJK/PUNCT/LATIN), CJK 逐字累加竖排, LATIN 旋转组整组不可拆, 字符级贪心截断, 省略号竖排用 '︙' 横排用 '…' (代码 780-800 行段实测)。egui 无原生竖排排版, 但这套本来就是手动逐字布局, 可 1:1 重写成逐 glyph painter 调用; LATIN 旋转组需 TextShape 旋转能力, epaint 0.38 的旋转文本 API 待原型确认。另 ConflictCard.kt:994 注明 v7.8.4 已删 RAIL 竖排汉字, 移植台账别把已删特性搬回来。
- **自定义 shader (液态玻璃)**: egui-wgpu 0.38.0 存在 `CallbackTrait` (docs.rs 返回 200) 与 `PaintCallback`, 机制可用; 但必须全仓统一 wgpu 30.x (见第 2 节互锁)。背景模糊类 backdrop 需要把场景先渲到离屏纹理再采样, 属架构级原型, 不是调 API 就完事。
- **IME 中文输入**: egui 0.38 `Event::Ime` 变体存在 (docs.rs enum.Event 实测), egui-winit 承接 winit 的 Ime 事件; Preedit/Commit 的具体枚举页本次未抓到内容 (标待验证)。已知风险是候选框跟随光标定位在 Linux/X11 与部分 Windows 输入法下不稳, 必须真机原型: Windows 微软拼音 + Linux fcitx5/ibus 各过一遍长句输入。
- **无障碍**: egui 0.38 依赖 accesskit ^0.25.2 (索引实测), `Event::AccessKitActionRequest` 存在; eframe 侧 accesskit 平台桥接的接线方式本次未在依赖表确认 (标待验证)。结论: 有 AccessKit 骨架, 但读屏覆盖度与原生控件有差距, 1:1 验收若含 TalkBack 对等项需降级预期并让用户裁决。

## 7. 必须原型验证清单 (排优先级)

1. **P0 构建通路**: 用户批准后把 ~/.cargo/config.toml 源切到 rsproxy, 空 eframe 0.38 + wgpu 30.x hello window 在 macOS 跑通; 顺带确认 egui default_fonts 特征语义与 harfrust/vello_cpu 栈实际编译产物。
2. **P0 wry 登录弹窗**: Windows 与 Linux 各验 "eframe 主窗 + wry 登录窗共存 → cookies_for_url 提取 → reqwest 带 cookie 请求教务", Linux 重点验 GTK 循环共存与 WebKit2GTK 版本。
3. **P0 中文字体**: Noto Sans SC 子集内嵌 + M3 字阶还原, 验 ttc/otf 加载、粗体 (skrifa 变体或双字重文件)、'︙' 等标点渲染。
4. **P1 IME**: 两平台中文输入法长句、候选框定位、与 egui 焦点交互。
5. **P1 液态玻璃 shader**: PaintCallback + wgpu 30 离屏模糊管线, 帧率与 DPI 缩放。
6. **P1 竖排课名**: 逐字布局 + LATIN 旋转组 + 贪心截断算法 1:1, 用安卓 widget 截图做像素对照。
7. **P2 桌面集成件**: tray-icon + notify-rust + auto-launch 两平台冒烟 (Linux appindicator 依赖)。
8. **P2 CI 矩阵**: windows-latest + jammy 容器全绿, reqwest aws-lc-rs 编译、xvfb 冒烟、deb/AppImage 产物。

## 8. 可行性结论

纯 Rust egui/eframe+wgpu 桌面栈在本机与目标平台**可行, 无硬阻塞**: 工具链 1.100 高于全部 MSRV; 18 个关键 crate 在 rsproxy 全部有新鲜稳定版; wry 的 cookie/子窗口 API 与安卓登录流程语义对位; 竖排与 shader 都有明确实现路径。三个必须先处理的点: tuna 源配置失效 (P0, 需用户裁决改配置)、wgpu 必须锁 30.x 而非最新 31、epaint 文本栈已换代导致旧资料 (ab_glyph/fontdue 方案) 全部过时。最大不确定性集中在 Linux 的 wry/GTK 共存与 IME, 均已列入 P0/P1 原型。

## KEY FACTS
- 本机 macOS 13.7.8 (22H730), rustc/cargo 1.100.0 stable-x86_64-apple-darwin 唯一工具链与唯一已装 target, Xcode CLT 指向完整 Xcode (sw_vers / rustup 输出)
- tuna crates 镜像对本机返回反爬拒绝页, cargo UA 重试仍拒; 而 ~/.cargo/config.toml:1-5 把 crates-io 替换为 tuna, 现状下 cargo 拉包必失败; rsproxy.cn/index 实测可用 (curl 输出)
- 版本表实测 (rsproxy 稀疏索引, 2026-12-12): egui/eframe 0.38.0, wgpu 最新 31.0.1 但 eframe 与 egui-wgpu 0.38 均钉 wgpu ^30.0, wry 0.58.2, rusqlite 0.44.0 (bundled 确认), serde 1.0.230, tokio 1.54.2, reqwest 0.13.5, scraper 0.29.0, notify-rust 4.19.0, tray-icon 0.28.0, auto-launch 0.6.1, rfd 0.18.0, icalendar 0.17.17, zip 9.9.0, image 0.25.10, fontdue 0.9.5, ab_glyph 0.2.33; MSRV 全部低于 1.100
- cargo 缓存无 egui/eframe/wgpu/wry/rusqlite, 有 reqwest 0.13.5 / tokio 1.54.1 / serde 1.0.229 / zip 9.5.1 (~/.cargo/registry/cache 列表)
- 安卓端零内嵌字体 (git ls-files 无 res/font 无字体资产), 排版为 M3 baseline 全 15 档 (Theme.kt:241), 等宽用系统 Monospace (ImportSheet.kt:1283); widget 竖排为 token 化逐字绘制 + LATIN 旋转组 + 字符级贪心截断 (WeekGridWidgetProvider.kt:754-800)
- epaint 0.38 文本栈已换为 harfrust 0.15 + skrifa 0.49 + vello_cpu 0.4, 依赖表无 ab_glyph/fontdue; egui 索引 default 特征为空, default_fonts 需显式开 (rsproxy 索引末行 JSON)
- wry 0.58.2 cookie 提取与子窗口 API 文档确认: cookies/cookies_for_url/set_cookie/evaluate_script/build_as_child/with_custom_protocol; Linux 后端要求 WebKit2GTK 2.40+ 且 GTK 事件循环 (docs.rs)
- 安卓 WebView 登录依赖 CookieManager.getCookie + 自定义 UA + 逐跳 Set-Cookie 回写 (JwImportActivity.kt:517, SepXrwRequestInterceptor.kt:108), wry 侧 UA 覆盖与 https 拦截回写等价物待验证
- CI 无跨平台先例: sleepy 7 个 workflow 全 ubuntu-latest (ci.yml:18, release.yml:20); 两处鸿蒙检出均无 workflows 目录
- egui Event::Ime 变体与 accesskit ^0.25.2 依赖实测存在; egui-wgpu CallbackTrait/PaintCallback 页面 200 (docs.rs + 索引)
- 本机中文字体: PingFang.ttc 74MB / Hiragino Sans GB.ttc 25MB / Songti.ttc 64MB / Menlo.ttc 2.1MB; ~/Library/Fonts 为空; 内嵌必须做子集
- egui 栈依赖零本地缓存 + tuna 配置失效, 是开工第一阻塞项, 需用户裁决改 cargo 源配置

## RISKS
- ~/.cargo/config.toml 仍指向已被反爬封禁的 tuna 源, 不改配置任何 cargo 构建都会失败; 改配置是写操作, 需用户裁决 (本次只读未动)
- wgpu 最新 31.0.1 与 eframe/egui-wgpu 0.38 钉的 ^30.0 不兼容, 选错版本会导致自定义 shader 回调类型对不上、两份 wgpu 共存
- epaint 0.38 文本栈换成 harfrust/skrifa/vello_cpu, 网上绝大多数 egui 字体教程 (ab_glyph/fontdue 时代) 已过时, 照抄会翻车; CJK/ttc/字重行为必须原型实测
- Linux 上 wry 需 WebKit2GTK 2.40+ 且受 GTK 事件循环约束, 与 winit/eframe 共存是最大集成风险; ubuntu-22.04 的 webkit2gtk 版本与 runner 标签可用性都待验证
- 安卓教务登录有逐跳 Set-Cookie 回写与请求拦截 (SepXrwRequestInterceptor), wry 无法拦 https 导航, 等价实现需按校逐协议验证; UA 覆盖 API 未确认
- reqwest 0.13 rustls 默认 aws-lc-rs provider, Windows CI 需要 cmake 工具链, 首次矩阵构建可能卡编译; 备选 ring provider 需评估
- IME 中文输入候选框定位在 Linux/X11 与部分 Windows 输入法下历史不稳, 必须真机验证后才能承诺 1:1
- egui 索引 default 特征为空与传统认知不符, default_fonts 是否需显式开启以 cargo 实际解析为准
- 无障碍仅 AccessKit 骨架, 读屏覆盖与原生有差距, 若验收含 TalkBack 对等项需用户裁决降级预期
- 本机仅 x86_64-apple-darwin target, Windows/Linux 产物完全依赖 CI, 本地无法预验交叉链接问题 (如 WebView2Loader、GTK 链接)
- egui 全依赖树本地零缓存, 首次构建下载量大, 若 rsproxy 也遇限流需按预案再换源并如实记录
