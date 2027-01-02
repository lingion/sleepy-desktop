<p align="center">
  <img src="docs/logo.png" width="120" alt="Sleepy 图标">
</p>

<h1 align="center">Sleepy · 轻课表 桌面版</h1>

<p align="center">
  A free and open-source class schedule for Windows, macOS and Linux. No ads, no account.<br>
  Windows、macOS 和 Linux 上的开源课表，没有广告，不用注册。
</p>

<p align="center">
  <a href="https://github.com/lingion/sleepy-desktop/releases"><img src="https://img.shields.io/github/v/release/lingion/sleepy-desktop?style=flat-square&label=version" alt="version"></a>
  <a href="https://github.com/lingion/sleepy-desktop/stargazers"><img src="https://img.shields.io/github/stars/lingion/sleepy-desktop?style=flat-square&logo=github" alt="stars"></a>
  <a href="https://github.com/lingion/sleepy-desktop/releases"><img src="https://img.shields.io/github/downloads/lingion/sleepy-desktop/total?style=flat-square" alt="downloads"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-4285F4?style=flat-square" alt="platform">
  <img src="https://img.shields.io/badge/lang-Rust-DEA584?style=flat-square&logo=rust&logoColor=white" alt="Rust">
  <img src="https://img.shields.io/badge/UI-egui%20%2B%20wgpu-6750A4?style=flat-square" alt="egui + wgpu">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0-blue?style=flat-square" alt="GPL-3.0"></a>
  <img src="https://img.shields.io/badge/QQ群-1063407652-12B7F5?style=flat-square&logo=tencentqq&logoColor=white" alt="QQ 群 1063407652">
</p>

<p align="center">
  <a href="README_EN.md">English</a> ·
  <a href="https://github.com/lingion/sleepy-desktop/releases/latest#assets">下载</a> ·
  <a href="https://github.com/lingion/sleepy">Android 版</a> ·
  <a href="https://github.com/lingion/sleepy-ios">iOS 版</a> ·
  <a href="https://sleepy.is-my.app">官网</a> ·
  <a href="https://sleepy.is-my.app/preview">在线体验</a> ·
  <a href="https://github.com/lingion/sleepy-desktop/issues">反馈</a>
</p>

> 这是 [Sleepy Android 版](https://github.com/lingion/sleepy)的桌面移植，用 Rust 重写，功能以 Android v1.1.0 为准。和手机版的差别见[与 Android 版的差别](#与-android-版的差别)。

---

## 截图一览

<table>
  <tr>
    <td align="center" valign="top"><img src="docs/screenshots/01-schedule-today.png" width="420" alt="宽窗口双栏：左侧课表，右侧今日"><br><sub>宽窗口：左侧课表，右侧今日</sub></td>
    <td align="center" valign="top"><img src="docs/screenshots/02-schedule-glass-dark.png" width="420" alt="液态玻璃深色"><br><sub>液态玻璃，深色</sub></td>
  </tr>
</table>

<table>
  <tr>
    <td align="center" valign="top"><img src="docs/screenshots/03-manage-glass.png" width="420" alt="课表管理"><br><sub>课表管理</sub></td>
    <td align="center" valign="top"><img src="docs/screenshots/04-schedule-narrow.png" width="180" alt="窄窗口课表"><br><sub>窄窗口：课表</sub></td>
    <td align="center" valign="top"><img src="docs/screenshots/05-today-narrow.png" width="180" alt="窄窗口今日"><br><sub>窄窗口：今日</sub></td>
  </tr>
</table>

<sub>截图由线上构建在 Linux 上渲染，使用演示数据。双栏图 1280×800，窄窗口图 412×915。</sub>

---

## 核心功能

- **三种视图**：周视图、网格视图和今日页，左右滑动切换周次，窗口够宽时双栏显示。
- **教务直连**：在应用内登录学校教务系统抓取课表。目录中有 357 个条目配置了导入方式，也可以输入教务网址尝试导入。
- **多种格式导入**：WakeUp 口令和文件、ICS、CSV、HTML、纯文本都能识别，先预览再写入。
- **AI 截图转换**：复制提示词，把课表照片或文件交给你选的 AI，粘贴回复即可导入。
- **桌面小窗**：5 类 15 个变体，可以置顶、让鼠标穿透、锁定位置。
- **课程提醒**：今日摘要、明日预告、课前提醒。程序开着时才会提醒。
- **冲突与撤回**：同一时间的课程都能看到，改错了可以逐步撤回。
- **外观**：深浅色、预设与自定义主题、Material Design 和液态玻璃两种界面风格。
- **数据在你手里**：课表存在本机，可整机备份，也可手动上传到自己的 WebDAV 服务器。

**目录**：[下载](#下载) · [概要](#概要) · [课表视图](#三视图) · [导入](#教务系统导入) · [课程编辑](#课程编辑) · [冲突与撤回](#冲突课程和撤回) · [桌面小窗](#桌面小窗5-类-15-变体) · [提醒](#课程提醒) · [节假日与调休](#节假日与调休) · [课表与作息表](#课表与作息表) · [外观](#主题与外观) · [导出](#导出) · [备份](#备份与换机) · [与 Android 版的差别](#与-android-版的差别) · [开发](#开发者指南)

## 下载

都在 [GitHub Releases](https://github.com/lingion/sleepy-desktop/releases/latest#assets)，校验值见同页的 `sha256sums.txt`。

| 系统 | 文件 | 安装方法 |
|---|---|---|
| Windows 10 / 11（x64） | `sleepy-desktop-<版本>-windows-x64-portable.zip` | 解压后运行 `sleepy-desktop.exe` |
| macOS 11 及以上（Apple 芯片和 Intel） | `Sleepy-<版本>-macos-universal.dmg` | 打开后把 Sleepy 拖进「应用程序」 |
| Ubuntu 22.04 及以上、Debian 系 | `sleepy-desktop_<版本>_amd64.deb` | `sudo apt install ./sleepy-desktop_<版本>_amd64.deb` |
| 其他 Linux（x86_64） | `Sleepy-<版本>-x86_64.AppImage` | 加上可执行权限后直接运行 |

**macOS 第一次打开**：安装包没有经过 Apple 公证，系统会拦一次。先打开一次 Sleepy，再到「系统设置 → 隐私与安全性」点「仍要打开」。

**Windows 第一次打开**：程序没有代码签名，SmartScreen 可能弹出提示，点「更多信息 → 仍要运行」。教务登录页需要 WebView2，Windows 11 自带。

**Linux**：教务登录页需要 WebKitGTK 4.1。deb 包会自动装上，用 AppImage 时要自己安装。

## 概要

| 项 | 值 |
|---|---|
| 系统 | Windows x64 · macOS 11+（arm64 / x86_64）· Linux x86_64 |
| 语言 | 简体中文 · 繁体中文 · English · 日本語 · Español |
| 数据目录 | Windows `%LOCALAPPDATA%`，macOS `~/Library/Application Support`，Linux `$XDG_DATA_HOME`（默认 `~/.local/share`） |
| 可打开的文件 | `.sleepy` · `.sleepybackup` · `.ics`，也可以用「打开方式」打开 `.json`、`.csv`、`.html`、`.txt` |

**什么时候联网**：教务导入访问学校站点（清华大学还会从 `schedule-data.netlify.app` 读取校历），WakeUp 口令导入访问 WakeUp 服务，刷新节假日访问 `unpkg.com`，检查更新访问 GitHub，连不上时改用项目镜像。WebDAV 备份只连接你填写的服务器。启动时默认检查更新，可以在「我的 → 关于」里关闭。

---

## 三视图

- 课程按起止周、单双周和指定周次自动筛选，左右滑动即可切换周次。
- 点课程卡片查看详情，点网格空白处可以在对应的星期和节次加课。
- 今日页会区分无课、学期未开始和学期已结束。

窗口够宽时左侧固定显示课表，右侧切换今日、课表管理和我的；窗口变窄就恢复单栏。

## 教务系统导入

在「课表管理」点「添加课表」。每种导入都要你确认后才写入。

<table>
  <tr>
    <td align="center" valign="top"><img src="docs/screenshots/06-import-entry.png" width="220" alt="导入入口"><br><sub>导入入口</sub></td>
    <td align="center" valign="top"><img src="docs/screenshots/07-school-search.png" width="220" alt="搜索学校"><br><sub>搜索学校</sub></td>
    <td align="center" valign="top"><img src="docs/screenshots/08-import-preview.png" width="220" alt="导入前预览冲突"><br><sub>导入前预览冲突</sub></td>
  </tr>
</table>

| 入口 | 流程 |
|---|---|
| **教务直连** | 选择学校或输入教务网址，在应用内网页登录，抓取课表 |
| **粘贴课表文本** | 粘贴任意支持的文本，自动识别格式 |
| **AI 截图转换** | 复制提示词交给 AI，再粘贴它的回复 |
| **从文件导入** | 选择 `.json`、`.ics`、`.csv`、`.html` 或 `.txt` 文件 |

「添加课表」会新建课表。「添加课程」可以勾选课程追加到当前课表，和现有课程冲突的会单独列出来。没识别的行也会列出，不会悄悄丢掉。

教务导入抓到课程后，退出时可以选「保留草稿」，下次从「导入草稿」继续。

### 学校支持情况

收录在目录里不等于能导入，以应用内显示的状态为准。桌面版和 Android 版共用一份学校目录，各校状态见[学校目录](https://github.com/lingion/sleepy/blob/main/docs/schools-list.md)。

目录里没有你的学校时，在搜索框输入教务网址，Sleepy 会尝试识别系统类型。仍然不行，可以[提交适配申请](https://github.com/lingion/sleepy/issues/new?template=school_adaptation.yml)。请不要在 issue 里贴账号、密码或验证码。

<details>
<summary><b>支持的教务系统类型</b></summary>

| 协议族 | 说明 |
|---|---|
| 金智 | JSON 接口直连与经典 EAMS 页面解析 |
| 强智 | 5 个主要变体，另有单节点与院校定制变体 |
| 正方 | 含新正方 |
| URP | 含新版 URP |
| 青果、超星 | 含新青果与超星综合教务 |
| 单校自建 | 每校一个解析器，如浙江大学、中国科学技术大学、北京大学 |

</details>

### AI 截图转换

手里只有课表照片、PDF 或 Excel 时可以这样导入：

1. 点「AI 截图转换」，复制提示词。
2. 把提示词和课表一起发给你选择的 AI，例如豆包、ChatGPT。发图片时要选能识图的 AI。
3. 把回复（第一行是 `#sleepy-v1`）粘贴到「粘贴课表文本」，核对预览后导入。

Sleepy 不会自动上传课表，也不调用任何 AI 服务。AI 可能认错，导入前请核对课程、周次和节次。

<details>
<summary><b>支持的文本格式</b></summary>

| 格式 | 识别特征 |
|---|---|
| **WakeUp 分享文本** | 以 `【来自WakeUp课程表】` 开头 |
| **WakeUp 分享口令** | 识别口令后从 WakeUp 服务获取课表 |
| **WakeUp JSON** | Sleepy 或 WakeUp 导出的 `.json` |
| **ICS 日历** | 标准 iCalendar |
| **CSV** | 带表头，逗号分隔 |
| **HTML 表格** | `<table>` 形式，识别表头后逐行解析 |
| **纯文本（sleepy-v1）** | 首行是 `#sleepy-v1`，一行一课，竖线分列，见[格式规范](https://github.com/lingion/sleepy/blob/main/docs/sleepy-v1.md) |

</details>

## 课程编辑

<p align="left">
  <img src="docs/screenshots/09-edit-occurrence.png" width="240" alt="只调整某一天的课">
</p>

- **多个时段**：每个时段单独设置教师、教室、备注、星期、节次、周次和单双周，周次可以一键应用到所有时段。
- **别名**：课程名太长时可以起别名。
- **只改一次**：可以只调整或删除某一天的课，其他周不受影响。
- **直接拖动**：在网格里长按课程可以拖动换时间、拉伸节次，拖到边缘会切换周次，确认后才保存。

## 冲突课程和撤回

同一时间有多门课时，网格视图不会静默丢掉任何一门。点被盖住的部分可以轮换显示。样式有侧边竖轨、叠层偏移和折角揭示三种，在「我的 → 课表设置」里切换。

添加或编辑课程遇到冲突时，会列出冲突的课程、星期和节次，由你选「返回修改」还是「仍然保存」。

顶栏可以多步撤回和重做，步数在通用设置里调整或关闭；历史只存在内存里，退出后清空。

## 桌面小窗（5 类 15 变体）

<table>
  <tr>
    <td align="center" valign="top"><img src="docs/screenshots/10-widget-gallery.png" width="240" alt="小窗样式库"><br><sub>小窗样式库</sub></td>
    <td align="center" valign="top"><img src="docs/screenshots/11-widget-behavior.png" width="320" alt="小窗行为设置"><br><sub>每个小窗单独设置</sub></td>
  </tr>
</table>

手机上的桌面小组件，在电脑上是悬浮在桌面的小窗口。

| 类别 | 变体 |
|---|---|
| 今日 | 标准、小号、宽版 |
| 两日 | 标准、小号、宽版 |
| 本周列表 | 标准、小号、宽版 |
| 周视图 | 标准、小号 |
| 周网格 | 标准、小号、竖向、横向 |

每个小窗可以绑定不同课表，也可以分别设置总在最前、点击穿透和锁定位置。

## 课程提醒

| 提醒 | 内容 |
|---|---|
| **今日摘要** | 当天有几次课 |
| **明日预告** | 第二天有几次课 |
| **课前提醒** | 每节课开始前提醒，提前多少分钟自己定 |
| **上课自动勿扰** | 上课时段不弹 Sleepy 自己的通知，不会改动系统的勿扰设置 |

可以只为指定的课表开提醒，也可以按节假日和调休分别设置。

> 提醒由 Sleepy 自己发出，程序关掉后就不会再提醒。

## 节假日与调休

- 按年份刷新中国法定节假日，也可以自己添加日期段。
- 可以为课表设置「某天上哪天的课」，支持跨周：指定的那天改上另一天的课，被调走课程的那天不再上课。
- 调休会影响提醒和 ICS 导出。

## 课表与作息表

可以同时管理多张课表，分别设置名称、开学日期、总周数和作息表。作息表独立保存，几张课表可以共用一份。

<p align="left">
  <img src="docs/screenshots/12-period-manual.png" width="220" alt="作息表手动模式">
</p>

作息表有两种填法：手动模式逐节设置起止时间；自动模式只填每节时长、总节数、首节时间和课间，全天时间自动排好。

## 主题与外观

- **主题**：淡紫、春绿、海蓝、蜜桃粉、石板灰五套预设。深浅色可以单独设置，也可以跟随系统。
- **自定义主题**：随机生成、从一个主色派生，或逐个指定颜色。
- **界面风格**：Material Design 或液态玻璃。
- **底栏**：贴底或悬浮，在通用设置里切换。

## 导出

| 方式 | 用途 |
|---|---|
| **Sleepy 原生格式** | 生成 `.sleepy` 文件，可以再编辑或导入，也能传给手机上的 Sleepy |
| **分享文本** | 粘贴到聊天工具，对方复制后可以导入 |
| **WakeUp 兼容 JSON** | 导入 WakeUp 课程表等应用 |
| **ICS 日历** | 导入 Apple、Google、Outlook 等日历，会带上调课安排 |
| **网页预览链接** | 生成加密链接，对方打开即可在 [Sleepy Web](https://sleepy.is-my.app/preview) 查看课表 |

作息表可以单独导出。

## 备份与换机

「我的 → 备份与恢复」把课表、作息表、偏好和小窗配置打包成一个 `.sleepybackup` 文件。恢复时可以合并到现有数据，也可以覆盖。

也可以填写自己的 WebDAV 服务器，手动上传备份或从服务器恢复。只接受 HTTPS 地址，不会在后台自动同步。

> 备份文件没有加密，能访问服务器目录的人可能读到内容，请只上传到可信的服务器。WebDAV 密码存在系统的凭据库里，不会进入备份文件。

## 与 Android 版的差别

| 项 | 桌面版 |
|---|---|
| 提醒 | 程序开着时才会提醒，没有托盘图标和开机自启 |
| 上课自动勿扰 | 只停 Sleepy 自己的通知 |
| 系统日历 | 不直接写入，改用 ICS 文件导入 |
| 小爱课程表 | 不支持 |
| 系统取色 | 不支持，该选项使用默认配色 |
| 找同城学校 | 手动选城市，不读取位置 |
| 应用内更新 | 只提示新版本，点击后在浏览器打开下载页 |
| 文件关联 | deb 包安装后自动生效；Windows 便携版需要导入压缩包里的 `file_assoc.reg`；macOS 暂不支持 |

---

## 开发者指南

### 构建

编译、测试和打包都由 [GitHub Actions](.github/workflows/ci.yml) 完成，提交 PR 后会自动产出三个系统的安装包，规则见[构建约定](docs/BUILD_POLICY.md)。

```bash
git clone https://github.com/lingion/sleepy-desktop.git
cd sleepy-desktop
cargo build --release -p sleepy-app
```

Linux 需要先装 GTK 3 和 WebKitGTK 4.1 的开发包，完整列表见 [CI 配置](.github/workflows/ci.yml)。

### 技术栈

| 类别 | 技术与版本 |
|---|---|
| 语言 | Rust（edition 2021） |
| 界面 | egui / eframe 0.38 |
| 渲染 | wgpu 30，液态玻璃使用 WGSL 着色器 |
| 教务登录页 | wry 0.58（系统自带的 WebView） |
| 数据存储 | SQLite（rusqlite 0.44） |
| 网络 | reqwest 0.13（rustls） |
| HTML 解析 | scraper 0.29 |
| 适配脚本 | boa_engine 0.22 |
| 密码保存 | keyring 3（系统凭据库） |
| 通知 | notify-rust 4 |

### 项目结构

| 路径 | 内容 |
|---|---|
| `crates/sleepy-core/` | 课表模型、数据库、导入导出、备份、撤回、冲突判断 |
| `crates/sleepy-jw/` | 教务协议与解析器 |
| `crates/sleepy-glass/` | 液态玻璃渲染 |
| `crates/sleepy-app/` | 界面、桌面小窗、提醒和各系统的适配 |
| `packaging/` | Windows、macOS 和 Linux 的打包脚本 |
| `tests/golden/` | 界面截图基线 |
| `docs/` | 构建约定和移植说明 |

## 社区

- 问题和建议：[GitHub Issues](https://github.com/lingion/sleepy-desktop/issues)
- QQ 群：1063407652

## 文档

- [Sleepy 官网](https://sleepy.is-my.app) · [使用指南](https://sleepy.is-my.app/guides/)
- [Android 版](https://github.com/lingion/sleepy) · [iOS 版](https://github.com/lingion/sleepy-ios)
- [Wiki](https://github.com/lingion/sleepy/wiki)

---

## 许可证

[GPL-3.0](LICENSE)。液态玻璃渲染移植自 Sleepy Android 版，上游来自 FLClash（GPL-3.0）。学校适配参考的开源项目和贡献者见[致谢名单](https://github.com/lingion/sleepy/blob/main/ACKNOWLEDGEMENTS.md)。

<p align="center"><sub>构建无壳，自由自在。</sub></p>
