# Sleepy v0.1.0

The first desktop release of Sleepy, for Windows, macOS and Linux. It brings the Android app's schedule to your computer, rewritten in Rust and matched against Android v1.1.0.

## What's New

### Schedule views

- Week, grid and today views. Wide windows put the schedule on the left and today, management or settings on the right.
- Courses follow week ranges, odd or even weeks, and specific weeks.
- Press and hold a course in the grid to move it or stretch its periods. Drag to the edge to change weeks. It asks before saving.

### Import

- Sign in to your school's system inside the app and read the schedule. 357 directory entries have an import method configured.
- Import WakeUp codes and files, ICS, CSV, HTML and plain text. You see a preview, including conflicts and lines that could not be read, before anything is saved.
- Copy a prompt for an AI of your choice, then paste the reply to import a schedule from a photo.

### Courses, conflicts and undo

- Give each time slot its own teacher, room, periods and weeks. Change or delete a single class without touching other weeks.
- Overlapping courses stay visible in one of three styles: side rail, offset stack or folded corner.
- Undo and redo from the top bar.

### Desktop widgets

- 15 floating widgets in 5 families: today, two days, week list, week view and week grid.
- Each one can follow a different schedule, stay on top, let clicks pass through or be locked in place.

### Reminders and holidays

- Today's summary, tomorrow's preview and alerts before class.
- Refresh China's public holidays by year, add your own dates, and make one day follow another day's classes.

### Appearance

- Five preset themes and custom themes, light and dark, in Material Design or liquid glass.
- Simplified Chinese, Traditional Chinese, English, Japanese and Spanish.

### Export and backup

- Export to the Sleepy format, share text, WakeUp-compatible JSON, ICS, or an encrypted web preview link.
- Back up everything to one file, or to your own WebDAV server over HTTPS.

## Known Limitations

- Reminders only work while Sleepy is running. There is no tray icon or start at login.
- The macOS app is not notarized. Open it once, then go to System Settings → Privacy & Security and click Open Anyway.
- The Windows program is not code-signed. If SmartScreen appears, click More info → Run anyway. School sign-in pages need WebView2, which Windows 11 includes.
- School sign-in pages on Linux need WebKitGTK 4.1. The deb package installs it; with the AppImage you install it yourself.
- Sleepy does not write to the system calendar. Import the ICS file instead. XiaoAi schedules are not supported.
- Opening files by double-click works after installing the deb package. The Windows zip includes `file_assoc.reg` for this; macOS does not support it yet.

## Verification

- Desktop 0.1.0. Check the four packages against `sha256sums.txt`.
- Contributors this release include @Cold577 (screenshot comparison on Windows, PR #160).

# Sleepy v0.1.0

Sleepy 桌面版的第一个版本，支持 Windows、macOS 和 Linux。它把 Android 版的课表搬到电脑上，用 Rust 重写，功能以 Android v1.1.0 为准。

## 新增功能

### 课表视图

- 周视图、网格视图和今日页。窗口够宽时左侧是课表，右侧切换今日、课表管理和我的。
- 课程按起止周、单双周和指定周次筛选。
- 在网格里长按课程可以拖动换时间、拉伸节次，拖到边缘会切换周次，确认后才保存。

### 导入

- 在应用内登录学校教务系统抓取课表，目录中有 357 个条目配置了导入方式。
- 支持 WakeUp 口令和文件、ICS、CSV、HTML 和纯文本。写入前可以预览，冲突的课程和没识别的行都会列出来。
- 复制提示词交给你选的 AI，再粘贴回复，就能从课表照片导入。

### 课程、冲突与撤回

- 每个时段单独设置教师、教室、节次和周次。可以只调整或删除某一天的课，其他周不受影响。
- 同一时间的课程都看得到，有侧边竖轨、叠层偏移和折角揭示三种样式。
- 顶栏可以撤回和重做。

### 桌面小窗

- 5 类 15 个悬浮小窗：今日、两日、本周列表、周视图和周网格。
- 每个小窗可以绑定不同课表，也可以置顶、让鼠标穿透或锁定位置。

### 提醒与节假日

- 今日摘要、明日预告和课前提醒。
- 按年份刷新中国法定节假日，也可以自己加日期，还能设置某天上哪天的课。

### 外观

- 五套预设主题和自定义主题，深浅色，Material Design 和液态玻璃两种风格。
- 简体中文、繁体中文、English、日本語和 Español。

### 导出与备份

- 导出为 Sleepy 原生格式、分享文本、WakeUp 兼容 JSON、ICS，或生成加密的网页预览链接。
- 全部数据可以备份成一个文件，也可以通过 HTTPS 上传到自己的 WebDAV 服务器。

## 已知限制

- 提醒只在 Sleepy 开着时才会响，没有托盘图标和开机自启。
- macOS 版没有经过 Apple 公证。先打开一次，再到「系统设置 → 隐私与安全性」点「仍要打开」。
- Windows 版没有代码签名。SmartScreen 弹出时点「更多信息 → 仍要运行」。教务登录页需要 WebView2，Windows 11 自带。
- Linux 的教务登录页需要 WebKitGTK 4.1。deb 包会自动装上，用 AppImage 时要自己安装。
- 不直接写入系统日历，请改用 ICS 文件导入。不支持小爱课程表。
- 装了 deb 包后可以双击打开课表文件。Windows 压缩包里附有 `file_assoc.reg` 用来关联；macOS 暂不支持。

## 验证

- 桌面版 0.1.0。四个安装包的校验值见 `sha256sums.txt`。
- 本版贡献者包括 @Cold577（修好 Windows 上的截图对比，PR #160）。
