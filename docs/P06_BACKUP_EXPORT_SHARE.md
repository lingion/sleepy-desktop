# P06 备份、导出入口与文件分享

本分支从 origin/chore/wave25-widgets 的 d1fee6fb1841daaeda4bdd02b4c560cab5235d6e 创建，PR 的 base 是 feat/desktop-port。必须先合入 chore/wave25-widgets。

安卓基线固定为 b356e2349f2faa35fb760a9d76a66e573ba207dc。本文安卓路径均以 app/src/main/java/com/lingion/sleepy/ 为前缀。

## M-099 备份保存和打开

安卓 ui/screen/mine/BackupScreen.kt 第 152 至 192 行使用 CreateDocument 和 OpenDocument。第 157 至 159 行、第 181 行对取消静默返回；第 189 至 190 行只暂存恢复内容并打开合并或覆盖确认。第 195 至 209 行先收集备份，再使用第 202 行的文件名启动保存对话框。

桌面 desktop/file_picker.rs 提供 SaveFilePicker、BackupFilePicker 和 RfdFilePicker 的原生保存、打开实现。保存选择后才写同目录临时文件，写入和同步成功后才 rename；失败不删除或截断目标。路径输入框的旧调用方只能用 write_new_file 原子发布新文件，已有名称不能覆盖。

screens/mine/backup_host.rs 的 LocalBackupFiles 在后台线程执行对话框和文件读写，主线程通过 poll 和 apply_completion 消费结果。取消没有提示，读取成功只 stage_import_bytes，恢复仍需现有确认。选择器内容限制为 core 的 MAX_BACKUP_BYTES，并对读取过程中继续增长的文件设置上界。route_seam/mine_backup.rs 已把恢复卡接入该链。

回归测试位于 tests/screens_mine_backup_files.rs 和 route_seam/mine_backup_file_tests.rs。覆盖取消、只替换所选文件、发布失败、路径输入不能覆盖、恢复确认、忙状态释放、完成结果只消费一次、文件大小限制、五语种，以及真实恢复行点击。desktop/file_picker.rs 的 partial_write_failure_keeps_original_and_removes_temporary 注入写到一半的故障，锁住原文件和临时文件清理。

需要 P00 修改 main.rs 的接线如下。本包没有修改 main.rs。

1. 给 ShellApp::on_backup_export_click 增加 ctx: &egui::Context 参数；route_seam/mine_backup.rs 的创建卡调用相应改成 app.on_backup_export_click(ui.ctx())。保留现有的偏好同步和唯一一次 BackupChain::on_export_click。
2. 把成功分支改成 if let Some(bytes) = bytes，按现有 stamp 生成 file_name。构造 SaveFileRequest::backup(&file_name, &self.repo.prefs().get_language())，调用 LocalBackupFiles::in_context(ctx).lock().unwrap().start_export(ctx, request, bytes)。原 pending_export_filename 可以继续保留给状态消费。此处不重新导出第二份备份。
3. 在每帧公共 pump、子页分派之前调用 route_seam::mine_backup::pump_file_operations(self, ctx)。备份页已调用同一函数；公共接线补齐后，返回其他页面也能及时处理结果。公共提示消费继续使用 BackupChain 的资源文案。

保存接口与恢复入口已实现，创建备份的生产保存启动仍等待上述 main.rs 接线，不能将 M-099 报告为全部完成。桌面使用系统保存和打开对话框，对应安卓的文档提供器，这是平台差异。

## G06-06f 排查包保存与文件定位

安卓 ui/screen/imports/JwCaptureDump.kt 第 614 至 664 行保存 ZIP，第 667 至 676 行使用 ACTION_SEND 分享文件。ui/screen/imports/JwImportActivity.kt 第 407 至 411 行只在保存成功后启动分享；第 413 至 415 行显示失败。JwCaptureDump.kt 第 506 至 583 行提供 Cookie、JSON、表单和 URL 的部分脱敏。

桌面 desktop/file_picker.rs 提供 save_diagnostic_dump_with。首次保存通过同目录临时文件发布新文件，重名则启动原生保存对话框。成功之后才调用 FileRevealer；定位失败仍返回已保存文件的 path，并通过 reveal_error 单独反馈。reveal_failed_message 包含用户可以实际打开的完整路径。Windows 使用 explorer.exe 的选择文件参数，macOS 使用 open -R，其他桌面通过现有 open 后端打开所在文件夹。Linux 的降级行为只打开目录，不保证选中文件。这些都属于替代安卓系统分享面板的平台差异，未实际启动三端文件管理器验证。

desktop/file_picker/diagnostic_privacy.rs 的 diagnostic_entry_bytes 提供统一的 ZIP 内容脱敏边界。覆盖 Cookie 全文、认证头、Bearer、JSON 凭据键及 name/value 数组、URL 用户信息和编码查询参数、表单赋值、输入框值、script、textarea。畸形 JSON、非 UTF-8、过深嵌套和正则运行失败返回脱敏占位内容。普通课程文件不能调用此函数；原始 HTML 的脚本和输入值会被移除，是隐私要求下的内容差异。

tests/desktop_diagnostic_files.rs 覆盖保存后定位、重复名称、取消、只替换所选文件、定位失败保留文件、保存失败不启动文件管理器、五语种，以及各文本入口中的密码、Cookie、令牌哨兵值。当前测试验证统一边界函数，并不证明现有生产构建器已经消费它。

需要 P00 和诊断文件所有者完成以下接线。本包没有修改 main.rs 或 screens/import/diag_dump.rs。

1. 在 diag_dump::ZipStream::put_entry 计算 CRC 和压缩之前执行 let safe = sleepy_app::desktop::file_picker::diagnostic_entry_bytes(name, data)，后续 CRC、压缩和长度都使用 safe。该函数在 sleepy-app 库内部调用时把前缀改为 crate。所有文本和下载条目都必须经过这一处。另需检查 write_frames 的动态文件名及 INDEX、collect-log 中的路径，避免 URL 凭据被转写进条目名称；本包内容函数不修改 ZIP 名称。
2. 在 ShellApp::run_diag_assembly 原 save_dump_to 调用位置，完成统一脱敏后，把 base、zip_name、bytes、locale、RfdFilePicker 和 SystemFileRevealer 交给 save_diagnostic_dump_with。文件对话框和文件管理器调用应随保存作业放到后台线程，结果回公共 pump。
3. FileSelection::Selected(receipt) 使用 desktop_export_saved_to 展示 receipt.path。receipt.reveal_error 存在时追加 reveal_failed_message(&receipt.path, &locale)。FileSelection::Cancelled 静默结束；io 错误才转为导出失败。不要把定位失败改报为文件保存失败。

当前生产入口仍调用原 save_dump_to，且 build_zip 的 netlog、console、HTML 等路径尚未接统一边界。G06-06f 的文件服务和回归已交付，生产文件定位、覆盖保护及完整 ZIP 无凭据保证仍等待上述接线，不能报告为全部完成。

## G10-050 管理页导出入口

安卓 MainActivity.kt 第 349 至 355 行把管理页 onExportRequested 接到 navigator.openExport。ui/screen/mine/ExportScreen.kt 第 108 至 132 行将导出选择保留为页面本地状态，第 173 至 177 行只在课表和作息表都不存在时显示空态。第 637 至 667 行的 exportAndShare 在保存成功后才使用 ACTION_SEND 交付文件。

当前 wave25 基线已经修正路由：route_seam/manage_page.rs 第 32 行打开 Subpage::Export，main.rs 第 5403 行分派到 route_seam::export::paint。已有 manage_export_card_opens_export_and_back_returns_to_manage_without_writes 检查从管理卡片进入并返回管理标签。没有重复修改该路由，也没有给我的页增加入口。

新增 route_seam/export_entry_tests.rs 中的 manage_export_empty_state_remains_reachable_without_a_schedule_or_period_table 和 manage_export_period_only_target_keeps_both_export_formats_reachable，分别从真实管理卡片进入空页和仅作息表场景，并验证后者两种导出格式和全局选择不变。

检查导出写入时发现共用 write_export_file 使用 File::create，能够在没有替换确认时截断已有用户文件。现改为调用 desktop/file_picker.rs 的 write_new_file，同目录临时文件完成后才以不覆盖方式发布。重名保留现有内容和待保存请求，显示五语种资源提示，用户可以换名重试；该共用函数也被作息表编辑页分享面板消费。manage_export_preserves_existing_file_then_saves_to_a_new_name 从真实管理入口验证重名保护和重新保存。没有改作息表编辑页和共享渲染文件。

G10-050 的管理路由在当前基线已存在，本包补强回归和写入保护。课程导出仍沿用已有保存路径界面；它不会覆盖已存在文件。原生保存接口可确认替换，但当前课程路径界面没有调用它。桌面文件保存替代安卓分享面板，属于平台差异。

## 要求与实现核对

| 要求 | 本包行为 | 剩余事项 |
| --- | --- | --- |
| 保存及打开备份选择器 | 原生保存和打开接口、异步完成状态、恢复卡入口 | 创建备份和跨页结果的 main.rs 接线 |
| 已有文件保护 | 选择器确认后临时文件替换；普通路径只允许创建新文件 | 旧诊断生产入口改用新文件服务 |
| 排查包不带密码、Cookie、令牌 | 统一文本边界及各来源哨兵回归 | ZIP 构建器消费、动态条目名检查和最终整包验证 |
| 取消不是失败 | 备份及排查包接口都返回 Cancelled，不生成错误提示 | main.rs 必须保留这一结果类别 |
| 文案走资源键 | 所有本包新增文案覆盖简体、繁体、英语、西语、日语 | 原生系统控件文案由操作系统提供 |
| 独立提交和回归 | 三个条目分别提交，包含各自回归和交付记录 | 编译及回归执行留给线上检查 |

本次改变文件操作行为，没有改页面布局。原生对话框和文件管理器不能用现有离屏金像替代实机核对，因此没有新增截图场景，没有改基线图；现有管理页与恢复行行为由交互回归覆盖。

## 验证状态

没有在本机编译或运行测试，没有生成或更新基线图。测试执行和三端原生对话框实机核对留给线上检查。verify 只记录实际执行的格式和源码检查。
