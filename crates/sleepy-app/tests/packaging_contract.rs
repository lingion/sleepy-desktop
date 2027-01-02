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

/// 零新增依赖的纯 Rust SHA-256(FIPS 180-4), 替代原先 shell 出 shasum/sha256sum
/// 的实现。2026-12-18 windows-latest CI 实测: 外部哈希工具在该 runner 上存在但
/// 子进程返回空 stdout 且原代码未检查 exit status, 导致误判为空哈希失败
/// (icon_asset_matches_reference_sha256), 根因是依赖了未经验证的、随 runner
/// 镜像变化的外部工具行为。改为进程内计算, 消除对 PATH 上任何外部二进制的依赖,
/// 三平台(Windows/Linux/macOS)行为完全确定。
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().enumerate().take(16) {
            *word = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for (i, ki) in K.iter().enumerate() {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(*ki)
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[test]
fn icon_asset_matches_reference_sha256() {
    // 图标 = 参照树 b356e2349 xxxhdpi ic_launcher.png 原样搬运。
    let bytes = std::fs::read(
        repo_root().join("packaging/linux/icons/hicolor/192x192/apps/sleepy-desktop.png"),
    )
    .expect("icon asset");
    assert!(!bytes.is_empty());
    let hex = sha256_hex(&bytes);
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

#[test]
fn macos_bundle_layout_is_complete() {
    let plist = read("packaging/macos/Info.plist");
    let script = read("packaging/macos/build_dmg.sh");
    let ci = read(".github/workflows/ci.yml");
    assert!(plist.contains("com.lingion.sleepy.desktop"));
    assert!(plist.contains("@VERSION@"));
    assert!(plist.contains("<string>11.0</string>"));
    let exe_key = plist
        .find("<key>CFBundleExecutable</key>")
        .expect("CFBundleExecutable key");
    let exe = plist[exe_key..]
        .split("<string>")
        .nth(1)
        .and_then(|rest| rest.split("</string>").next())
        .expect("CFBundleExecutable value");
    assert!(
        script.contains(&format!("MacOS/{exe}")),
        "build_dmg.sh must install MacOS/{exe}"
    );
    assert!(script.contains("codesign"));
    assert!(script.contains("-macos-universal.dmg"));
    assert!(ci.contains("packaging/macos/build_dmg.sh"));
    assert!(ci.contains("packaging/macos/launch_check.sh"));
}
