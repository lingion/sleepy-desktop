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

## 验证状态

没有在本机编译或运行测试，没有生成或更新基线图。测试执行和三端原生对话框实机核对留给线上检查。verify 只记录实际执行的格式和源码检查。
