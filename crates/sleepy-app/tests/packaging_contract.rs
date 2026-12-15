//! desktop-2 packaging 注册面对齐契约 (brief 交付 2/3)。
//! 安装器写入面 (Windows 注册表片段/Linux desktop file+MIME) 必须与
//! file_assoc.rs REGISTERED_EXTENSIONS 逐字一致; portable 模式跳过注册。
//! 纯文件文本检查, 本机可跑, 零平台调用。

use sleepy_app::desktop::file_assoc::REGISTERED_EXTENSIONS;

fn repo_root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo_root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// G13: .reg 文件必须 UTF-16LE+BOM (regedit 对含中文值的注册表脚本的要求),
/// 读取按该编码解码; 非 UTF-16 直接 panic (编码锁在独立用例)。
fn read_reg_utf16() -> String {
    let bytes = std::fs::read(repo_root().join("packaging/windows/file_assoc.reg"))
        .expect("file_assoc.reg");
    assert!(
        bytes.starts_with(&[0xFF, 0xFE]),
        "file_assoc.reg must start with UTF-16LE BOM (FF FE), got {:02X?}",
        &bytes[..bytes.len().min(4)]
    );
    let units: Vec<u16> = bytes[2..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    assert_eq!(bytes.len() % 2, 0, "UTF-16LE payload must be even-length");
    String::from_utf16(&units).expect("file_assoc.reg must be valid UTF-16LE")
}

#[test]
fn packaging_registration_matches_router_table() {
    let reg = read_reg_utf16();
    let desktop = read("packaging/linux/sleepy-desktop.desktop");
    let mime = read("packaging/linux/mime/sleepy.xml");
    for ext in REGISTERED_EXTENSIONS {
        assert!(
            reg.contains(&format!("[HKEY_CURRENT_USER\\Software\\Classes\\.{ext}]")),
            "windows reg missing .{ext}"
        );
        // .reg 文件格式引号转义为 \" — 文件里是 \"%1\" 而非 "%1"。
        assert!(
            reg.contains("\\\"%1\\\""),
            "open command must pass file path"
        );
    }
    // Linux: sleepy/sleepybackup 自定义 MIME + ics 复用 text/calendar。
    assert!(desktop.contains("application/x-sleepy;"));
    assert!(desktop.contains("application/x-sleepybackup;"));
    assert!(desktop.contains("text/calendar"));
    assert!(mime.contains("glob pattern=\"*.sleepy\""));
    assert!(mime.contains("glob pattern=\"*.sleepybackup\""));
    // Exec 必须带 %f 把文件路径传给进程 (file_assoc 消费 argv)。
    assert!(desktop.contains("Exec=sleepy-desktop %f"));
}

#[test]
fn portable_paths_skip_registration() {
    // zip 脚本不得写注册表; AppRun 不得刷 MIME 数据库。
    let zip = read("packaging/windows/build_zip.ps1");
    assert!(
        !zip.contains("reg import") && !zip.contains("New-ItemProperty"),
        "portable zip must not write registry"
    );
    let apprun = read("packaging/linux/AppRun");
    assert!(!apprun.contains("update-mime-database"));
    assert!(!apprun.contains("update-desktop-database"));
    // 注册只发生在 deb postinst (安装器语义)。
    let postinst = read("packaging/linux/deb/postinst");
    assert!(postinst.contains("update-mime-database"));
    assert!(postinst.contains("update-desktop-database"));
}

#[test]
fn deb_control_identity_and_deps() {
    let control = read("packaging/linux/deb/control");
    assert!(control.contains("Maintainer: lingion <lingion@hrbeu.edu.cn>"));
    assert!(
        control.contains("libwebkit2gtk-4.1-0"),
        "wry Linux runtime dep"
    );
    assert!(control.contains("libgtk-3-0"));
}

#[test]
fn icon_asset_matches_reference_sha256() {
    // 图标 = 参照树 b356e2349 xxxhdpi ic_launcher.png 原样搬运。
    let bytes = std::fs::read(
        repo_root().join("packaging/linux/icons/hicolor/192x192/apps/sleepy-desktop.png"),
    )
    .expect("icon asset");
    // sha256 用系统 shasum 计算 (零新增依赖; CI ubuntu/windows 均带
    // sha256sum/shasum 之一, 缺失时跳过并打印说明, 资产字节锁由 git 承担)。
    let icon = repo_root().join("packaging/linux/icons/hicolor/192x192/apps/sleepy-desktop.png");
    let output = std::process::Command::new("shasum")
        .args(["-a", "256"])
        .arg(&icon)
        .output()
        .or_else(|_| std::process::Command::new("sha256sum").arg(&icon).output());
    let Ok(output) = output else {
        println!("[skip] no shasum/sha256sum on PATH; byte lock relies on git");
        return;
    };
    let text = String::from_utf8_lossy(&output.stdout);
    let hex = text.split_whitespace().next().unwrap_or("");
    assert!(!bytes.is_empty());
    assert_eq!(
        hex, "bef4afec09879a67057b2e79a3513598ba005b1dba97a21672f2bba141526009",
        "icon must be byte-identical to reference tree asset"
    );
}

#[test]
fn windows_reg_is_utf16le_with_bom_and_chinese_values_intact() {
    // G13: regedit 只按 UTF-16LE 读含非 ASCII 值的 .reg; UTF-8 中文值会乱码。
    let reg = read_reg_utf16();
    assert!(reg.starts_with("Windows Registry Editor Version 5.00"));
    assert!(reg.contains("Sleepy 原生课表"));
    assert!(reg.contains("Sleepy 迁移备份包"));
    assert!(reg.contains("Sleepy 日历课表"));
}

#[test]
fn deb_control_depends_include_mime_and_desktop_utils() {
    // G13: postinst 的 update-mime-database/update-desktop-database 由这两包提供;
    // command -v 守卫只是降级, 缺依赖时关联注册静默失效, Depends 必须补齐。
    let control = read("packaging/linux/deb/control");
    let depends = control
        .lines()
        .find(|l| l.starts_with("Depends:"))
        .expect("Depends line");
    assert!(
        depends.contains("shared-mime-info"),
        "missing shared-mime-info: {depends}"
    );
    assert!(
        depends.contains("desktop-file-utils"),
        "missing desktop-file-utils: {depends}"
    );
}
