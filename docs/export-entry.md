# 导出入口与分享交付

安卓依据固定为 b356e2349f2faa35fb760a9d76a66e573ba207dc，仅通过 GitHub contents API 读取。

## 管理页入口

ManagementPage.kt 第 166 至 170 行的“备份与导出”卡片调用 onExportRequested。MainActivity.kt 第 355 行将它接到 navigator.openExport。桌面同一卡片现打开 Subpage::Export；返回只弹出该子页，管理标签与当前课表保持不变。原先误接的是备份恢复页。

回归测试位于 route_seam/export_entry_tests.rs，实际点击管理卡片和子页返回按钮，并检查没有改写课表数据。未在本机执行测试。

## ICS 的导出目标

ExportScreen.kt 第 430 行按 table.id 读取调休映射。桌面在点击 ICS 后按导出目标 id 从偏好读取，不再消费主页 pipeline 的缓存。测试让主页周一课调到周六，导出目标周一课调到周日，从管理卡片打开页面、选择目标并点击 ICS，检查课程和日期均来自目标，主页选择与缓存不变。
