#!/usr/bin/env bash
# desktop-2 Linux deb 打包 (CI jammy 容器执行; 本机 --dry-run 只验证布局)。
# 用法: build_deb.sh <release-binary> <out-dir> [--dry-run]
# 布局: usr/bin/sleepy-desktop + usr/share/applications/*.desktop
#       + usr/share/mime/packages/sleepy.xml + usr/share/icons/.../sleepy-desktop.png
#       + DEBIAN/{control,postinst,postrm}
# 文件关联由 postinst 刷新 MIME/desktop 数据库写入 (安装器语义);
# AppImage/portable 不经 postinst = 跳过注册。
set -euo pipefail

BIN="${1:?usage: build_deb.sh <release-binary> <out-dir> [--dry-run]}"
OUT="${2:?usage: build_deb.sh <release-binary> <out-dir> [--dry-run]}"
DRY="${3:-}"
HERE="$(cd "$(dirname "$0")" && pwd)"
REPO="$(cd "$HERE/../.." && pwd)"
STAGE="$(mktemp -d)/sleepy-desktop-deb"

mkdir -p "$STAGE/DEBIAN" \
    "$STAGE/usr/bin" \
    "$STAGE/usr/share/applications" \
    "$STAGE/usr/share/mime/packages" \
    "$STAGE/usr/share/icons/hicolor/192x192/apps" \
    "$STAGE/usr/share/doc/sleepy-desktop"

cp "$HERE/deb/control" "$STAGE/DEBIAN/control"
install -m 0755 "$HERE/deb/postinst" "$STAGE/DEBIAN/postinst"
install -m 0755 "$HERE/deb/postrm" "$STAGE/DEBIAN/postrm"
cp "$HERE/sleepy-desktop.desktop" "$STAGE/usr/share/applications/sleepy-desktop.desktop"
cp "$HERE/mime/sleepy.xml" "$STAGE/usr/share/mime/packages/sleepy.xml"
cp "$REPO/LICENSE" "$STAGE/usr/share/doc/sleepy-desktop/copyright"

if [ "$DRY" = "--dry-run" ]; then
    # dry-run: 不要求二进制/图标存在, 用占位验证布局与 control 语法。
    touch "$STAGE/usr/bin/sleepy-desktop"
    echo "[dry-run] deb staging layout:"
    (cd "$STAGE" && find . -type f | sort)
    echo "[dry-run] control:"
    cat "$STAGE/DEBIAN/control"
    rm -rf "$(dirname "$STAGE")"
    exit 0
fi

install -m 0755 "$BIN" "$STAGE/usr/bin/sleepy-desktop"
# 图标 = 参照树 xxxhdpi ic_launcher.png 原样搬运 (192x192, sha256 已核)。
ICON="$HERE/icons/hicolor/192x192/apps/sleepy-desktop.png"
if [ ! -f "$ICON" ]; then
    echo "error: icon $ICON missing" >&2
    exit 1
fi
cp "$ICON" "$STAGE/usr/share/icons/hicolor/192x192/apps/sleepy-desktop.png"

mkdir -p "$OUT"
dpkg-deb --root-owner-group --build "$STAGE" "$OUT/sleepy-desktop_0.1.0_amd64.deb"
rm -rf "$(dirname "$STAGE")"
echo "built: $OUT/sleepy-desktop_0.1.0_amd64.deb"
