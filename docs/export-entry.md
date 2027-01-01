# 导出入口与分享交付

安卓依据固定为 b356e2349f2faa35fb760a9d76a66e573ba207dc，仅通过 GitHub contents API 读取。

## 管理页入口

ManagementPage.kt 第 166 至 170 行的“备份与导出”卡片调用 onExportRequested。MainActivity.kt 第 355 行将它接到 navigator.openExport。桌面同一卡片现打开 Subpage::Export；返回只弹出该子页，管理标签与当前课表保持不变。原先误接的是备份恢复页。

回归测试位于 route_seam/export_entry_tests.rs，实际点击管理卡片和子页返回按钮，并检查没有改写课表数据。未在本机执行测试。

## ICS 的导出目标

ExportScreen.kt 第 430 行按 table.id 读取调休映射。桌面在点击 ICS 后按导出目标 id 从偏好读取，不再消费主页 pipeline 的缓存。测试让主页周一课调到周六，导出目标周一课调到周日，从管理卡片打开页面、选择目标并点击 ICS，检查课程和日期均来自目标，主页选择与缓存不变。

## 网页链接的两种入口

ExportScreen.kt 第 295 至 314 行的整页导出先取 hydratedTable，再传入目标绑定的 PeriodTableExport。桌面复用 core 的 encode_schedule_link，传入目标的有效时间和绑定作息表。回归测试从管理卡进入、选择另一张课表并生成真实链接，使用现有解码器检查 P 区块的 id、名称、节点与时间，以及兼容作息时间。

ShareScheduleSheet.kt 第 75 至 82 行的顶栏快捷入口没有传 periodTable。桌面保留这一差异；测试从顶栏分享图标进入，解码后检查没有 P 区块，并核对完整原始正文。

## 顶栏快捷分享的交付

ShareScheduleSheet.kt 第 69 至 140 行将网页链接、Sleepy 原生格式和分享文本交给 shareText。ExportScreen.kt 第 722 至 735 行用 ACTION_SEND 和 EXTRA_TEXT 分享纯文本，不生成原生格式文件。ShareScheduleSheet.kt 第 146 至 184 行的 WakeUp JSON 与 ICS 则交给 exportAndShare；ExportScreen.kt 第 637 至 670 行落盘后用 ACTION_SEND 和 EXTRA_STREAM 交付文件。

桌面快捷入口将前三项复制到系统剪贴板，并显示“已复制”或失败原因。egui 的剪贴板命令没有错误回执，当前 eframe 又没有启用 clipboard 后端，因此新增 arboard 的文本后端，按需连接并持有到应用退出。初始化失败允许再次点击重试；逻辑测试注入写入器，不访问系统剪贴板。

JSON 复用 CalendarSave 的保存窗口、路径校验和 create_new 写入，成功提示完整路径，失败保留请求供重试，取消不写文件。ICS 的事件数、空日历禁用与保存行为保持原有规则。真实顶栏入口测试覆盖三种文本的实际交付、成功与失败提示上屏、复制失败重试，以及 JSON 已有文件保护、取消和重新保存。系统剪贴板和文件窗口的实际平台效果留给线上或用户环境核对，未在本机运行测试。
