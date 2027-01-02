//! app-closeout 义务 1: WebDAV 对话框文案键存在 + 逐字值锁。
//! 真源: 基线 values-zh-rCN strings.xml:417-459 / values-en strings.xml:385-427
//! (冻结 b356e2349)。纯增量追加键, 既有键/别名/顺序零改动。

use sleepy_app::render::strings::{resolve_string, resolve_string_locale};

/// (键, zh-rCN 逐字, values-en 逐字)。
const WEBDAV_DIALOG_KEYS: &[(&str, &str, &str)] = &[
    ("webdav_section_title", "WebDAV 备份", "WebDAV backup"),
    ("webdav_section_sub", "可选：备份到你自己的 WebDAV 服务器", "Optional: back up to your own WebDAV server"),
    ("webdav_configured_sub", "服务器：%1$s", "Server: %1$s"),
    ("webdav_upload", "上传当前完整备份", "Upload a full backup"),
    ("webdav_upload_confirm_title", "上传完整备份？", "Upload a full backup?"),
    ("webdav_upload_confirm_target", "备份会发送到：%1$s/%2$s", "The backup will be sent to: %1$s/%2$s"),
    ("webdav_confirm_upload", "确认上传", "Confirm upload"),
    ("webdav_restore", "从服务器选择备份恢复", "Choose a server backup to restore"),
    ("webdav_working", "正在处理", "Working"),
    ("webdav_config_title", "设置 WebDAV 服务器", "Set up WebDAV"),
    ("webdav_server_url", "HTTPS WebDAV 地址", "HTTPS WebDAV address"),
    ("webdav_directory", "备份目录", "Backup directory"),
    ("webdav_directory_hint", "相对于上面的 WebDAV 地址，可使用多级目录", "Relative to the WebDAV address above; nested directories are allowed"),
    ("webdav_username", "用户名（可选）", "Username (optional)"),
    ("webdav_password", "密码（可选）", "Password (optional)"),
    ("webdav_password_keep_hint", "留空会保留已保存的密码；如需清除，请先移除配置", "Leave blank to keep the saved password. Remove the configuration first to clear it."),
    ("webdav_password_optional_hint", "无需认证的服务器可留空", "Leave blank if the server does not require authentication"),
    ("webdav_password_show", "显示密码", "Show password"),
    ("webdav_password_hide", "隐藏密码", "Hide password"),
    ("webdav_privacy_notice", "仅在你点按上传时通过 HTTPS 传输。备份文件本身未加密，服务器管理员可能读取内容。密码在本机使用 Android Keystore 加密保存，不会加入备份包。", "Data is sent over HTTPS only when you tap upload. The backup file is not encrypted, so the server administrator may read it. The password is encrypted on this device with Android Keystore and is not included in backups."),
    ("webdav_directory_create_notice", "测试连接时，Sleepy 可能会在此账户下创建填写的备份目录。", "Testing the connection may create the directory you entered on this account."),
    ("webdav_password_reentry_notice", "之前保存的密码无法解密，请重新输入后测试连接。", "The saved password could not be decrypted. Enter it again, then test the connection."),
    ("webdav_test_and_save", "测试连接并保存", "Test connection and save"),
    ("webdav_testing", "正在测试", "Testing"),
    ("webdav_config_saved", "WebDAV 配置已验证并保存", "WebDAV connection verified and settings saved"),
    ("webdav_upload_done", "已上传：%1$s", "Uploaded: %1$s"),
    ("webdav_remote_title", "选择远端备份", "Choose a remote backup"),
    ("webdav_remote_empty", "服务器目录中没有找到 .sleepybackup 文件", "No .sleepybackup files were found in this server directory"),
    ("webdav_remote_file_detail", "修改时间：%1$s · 大小：%2$s", "Modified: %1$s · Size: %2$s"),
    ("webdav_date_unknown", "未知", "Unknown"),
    ("webdav_forget_configuration", "移除此设备上的配置", "Remove configuration from this device"),
    ("webdav_forget_title", "移除 WebDAV 配置？", "Remove WebDAV configuration?"),
    ("webdav_forget_warning", "这会从此设备移除服务器地址和已保存的密码。服务器上的备份不会删除。", "This removes the server address and saved password from this device. Backups already on the server will remain there."),
    ("webdav_config_forgotten", "已移除此设备上的 WebDAV 配置", "WebDAV configuration removed from this device"),
    ("webdav_error_configuration", "请检查服务器地址、备份目录和用户名。", "Check the server address, backup directory, and username."),
    ("webdav_error_https", "服务器地址必须使用 HTTPS。", "The server address must use HTTPS."),
    ("webdav_error_authentication", "服务器拒绝了用户名或密码，请检查后重试。", "The server rejected the username or password. Check them and try again."),
    ("webdav_error_forbidden", "服务器拒绝访问此目录，请检查账户权限。", "The server denied access to this directory. Check the account permissions."),
    ("webdav_error_http_status", "服务器返回错误（HTTP %1$d）。", "The server returned an error (HTTP %1$d)."),
    ("webdav_error_too_large", "备份文件超过 100 MB 限制。", "The backup exceeds the 100 MB limit."),
    ("webdav_error_response", "服务器返回的 WebDAV 数据无法识别。", "The server returned an unrecognized WebDAV response."),
    ("webdav_error_network", "无法连接服务器，请检查网络和 HTTPS 证书。", "Could not connect. Check the network and HTTPS certificate."),
    ("webdav_error_generic", "WebDAV 操作失败，请检查配置后重试。", "WebDAV failed. Check the settings and try again."),
];

#[test]
fn android_webdav_dialog_keys_resolve_zh_verbatim() {
    for (key, zh, _) in WEBDAV_DIALOG_KEYS {
        assert_eq!(zh, &resolve_string(key), "zh 逐字 {key}");
    }
}

#[test]
fn android_webdav_dialog_keys_resolve_en_verbatim() {
    for (key, _, en) in WEBDAV_DIALOG_KEYS {
        assert_eq!(en, &resolve_string_locale(key, "en"), "en 逐字 {key}");
    }
}

#[test]
fn android_webdav_card_alias_still_resolves_section_title() {
    // 既有别名 backup_webdav_card → webdav_section_title 零改动。
    assert_eq!("WebDAV 备份", resolve_string("backup_webdav_card"));
}
