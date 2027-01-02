# desktop-2 打包与文件关联

产物: Windows portable zip、Linux deb、Linux AppImage。
release profile 现值与增量提案见 desktop-2 报告; 本目录不改根 Cargo.toml。

## 文件关联

路由真源 = `crates/sleepy-app/src/desktop/file_assoc.rs`:
`.sleepy` → 原生课表预览; `.sleepybackup` → 迁移包预览; `.ics` →
ScheduleParser 日历文本预览。未知扩展名/空白内容静默回主窗,
对位安卓 ImportReceiverActivity。

| 平台 | 注册面 | 写入时机 | portable 行为 |
|---|---|---|---|
| Windows | `windows/file_assoc.reg` | 安装器把 `{EXE_PATH}` 替换为 exe 全路径后导入 HKCU | portable zip 跳过注册, 仅附 reg 片段 |
| Linux deb | `linux/sleepy-desktop.desktop` + `linux/mime/sleepy.xml` | dpkg 安装后 `deb/postinst` 刷 MIME/desktop 数据库 | 不适用 |
| Linux AppImage | AppDir 内 desktop file | 不刷系统数据库 | 跳过注册, 经「打开方式」仍可路由 |

## 构建

CI `build-release` job 调用:

```bash
# Windows (pwsh)
./packaging/windows/build_zip.ps1 -Exe target/release/sleepy-app.exe -OutDir dist

# Linux jammy 容器
bash packaging/linux/build_deb.sh target/release/sleepy-app dist
bash packaging/linux/build_appimage.sh target/release/sleepy-app dist
```

本机 dry-run (不安装、不要求 release 二进制存在):

```bash
bash packaging/linux/build_deb.sh /nonexistent /tmp/deb-out --dry-run
bash packaging/linux/build_appimage.sh /nonexistent /tmp/appimage-out --dry-run
# 有 pwsh 时:
pwsh -File packaging/windows/build_zip.ps1 -Exe /nonexistent -OutDir /tmp/zip-out -DryRun
```

deb 布局含 `usr/bin/sleepy-desktop`、desktop file、MIME XML、图标、
LICENSE、DEBIAN 控制文件。AppImage 布局含 AppRun、单二进制、desktop
file、图标。Windows zip 含重命名后的 `sleepy-desktop.exe`、LICENSE、
README、reg 片段。

图标 = 冻结参照树 b356e2349 的 `mipmap-xxxhdpi/ic_launcher.png`
原样搬运到 `linux/icons/hicolor/192x192/apps/sleepy-desktop.png`,
sha256 `bef4afec09879a67057b2e79a3513598ba005b1dba97a21672f2bba141526009`,
由 packaging_contract 锁定。

## macOS

产物: `Sleepy-<版本>-macos-universal.dmg`, 内含 `Sleepy.app` 与 Applications 快捷方式。
同一个映像同时适用 Apple 芯片 (arm64) 与 Intel 芯片 (x86_64): CI 分别编译两个目标后用 `lipo` 合并。
最低系统 macOS 11。
签名为临时签名 (ad-hoc), 没有做开发者签名与公证。用户首次打开时系统会拦截,
需到「系统设置 → 隐私与安全性」中点「仍要打开」。

CI `build-release` 的 macOS 分支调用:

```bash
bash packaging/macos/build_dmg.sh target/universal/sleepy-app dist
bash packaging/macos/launch_check.sh dist/Sleepy-*-macos-universal.dmg launch-check
```

`launch_check.sh` 只在 CI 的 macOS 机器上运行 (要求 `CI=true`): 从映像装入
/Applications 后启动, 20 秒后进程仍在才判通过, 并截屏留档。

## 运行时依赖与体积取舍

deb 声明 `libgtk-3-0 / libwebkit2gtk-4.1-0 / libayatana-appindicator3-1`。
AppImage 配方同样依赖系统 GTK/WebKit2GTK, 不捆绑 WebKit 运行库;
这是「体积最小」定令下的显式取舍, 目标系统缺 WebKit2GTK 4.1 时
教务 WebView 登录窗不可用, 主壳仍按降级路径运行。是否改捆绑归控制器。

## GUI 冒烟

`smoke/smoke.sh`: Linux xvfb+llvmpipe / Windows 直接执行; macOS 显式
拒绝启动 (本机 Hackintosh 固件缺陷)。`smoke/smoke_gtk_coexist.sh` 是
wry GTK 共存 P0 入口; gtk dev-dependency 批准前以退出码 3 记 blocked,
用例接缝见 `crates/sleepy-app/tests/smoke.rs`。
