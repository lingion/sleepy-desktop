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

## 验证状态

没有在本机编译或运行测试，没有生成或更新基线图。测试执行和三端原生对话框实机核对留给线上检查。verify 只记录实际执行的格式和源码检查。
