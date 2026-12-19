#!/usr/bin/env bash
# desktop-2 AppImage 打包 (CI jammy 容器执行; 本机 --dry-run 只验证布局)。
# 用法: build_appimage.sh <release-binary> <out-dir> [--dry-run]
# appimagetool 从官方 release 取 (CI 内下载, 禁本机镜像配置进 CI);
# AppDir 布局 = AppRun + usr/bin + desktop file + icon。
# portable: 不注册 MIME (与 deb postinst 的差异是设计语义, 非缺漏)。
set -euo pipefail

BIN="${1:?usage: build_appimage.sh <release-binary> <out-dir> [--dry-run]}"
OUT="${2:?usage: build_appimage.sh <release-binary> <out-dir> [--dry-run]}"
DRY="${3:-}"
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$HERE/../.." && pwd)"
APPDIR="$(mktemp -d)/Sleepy.AppDir"

mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/share/icons/hicolor/192x192/apps"
install -m 0755 "$HERE/AppRun" "$APPDIR/AppRun"
cp "$HERE/sleepy-desktop.desktop" "$APPDIR/sleepy-desktop.desktop"

if [ "$DRY" = "--dry-run" ]; then
    touch "$APPDIR/usr/bin/sleepy-desktop" "$APPDIR/sleepy-desktop.png"
    echo "[dry-run] AppDir layout:"
    (cd "$APPDIR" && find . -type f | sort)
    rm -rf "$(dirname "$APPDIR")"
    exit 0
fi

install -m 0755 "$BIN" "$APPDIR/usr/bin/sleepy-desktop"
# 图标 = 参照树 xxxhdpi ic_launcher.png 原样搬运 (192x192, sha256 已核)。
ICON="$HERE/icons/hicolor/192x192/apps/sleepy-desktop.png"
if [ ! -f "$ICON" ]; then
    echo "error: icon $ICON missing" >&2
    exit 1
fi
cp "$ICON" "$APPDIR/sleepy-desktop.png"
cp "$ICON" "$APPDIR/usr/share/icons/hicolor/192x192/apps/sleepy-desktop.png"
# 根目录 .DirIcon 供文件管理器缩略图。
cp "$ICON" "$APPDIR/.DirIcon"

if ! command -v appimagetool >/dev/null 2>&1; then
    echo "error: appimagetool not on PATH (CI 从官方 release 下载并校验)" >&2
    exit 1
fi
mkdir -p "$OUT"
ARCH=x86_64 appimagetool "$APPDIR" "$OUT/Sleepy-0.1.0-x86_64.AppImage"
rm -rf "$(dirname "$APPDIR")"
echo "built: $OUT/Sleepy-0.1.0-x86_64.AppImage"
