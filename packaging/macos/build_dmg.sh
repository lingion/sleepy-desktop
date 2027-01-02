#!/usr/bin/env bash
# 打 macOS 磁盘映像: build_dmg.sh <可执行文件> <输出目录>
# 产物: <输出目录>/Sleepy-<版本>-macos-universal.dmg, 内含 Sleepy.app 与 Applications 快捷方式。
# 只在 macOS 上运行 (sips / iconutil / codesign / hdiutil 均为系统自带)。
set -euo pipefail

BIN="${1:?usage: build_dmg.sh <binary> <outdir>}"
OUT="${2:?usage: build_dmg.sh <binary> <outdir>}"
HERE="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$HERE/../.." && pwd)"
VERSION="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$ROOT/Cargo.toml" | head -n 1)"
[ -n "$VERSION" ] || { echo "error: 读不到工程版本号" >&2; exit 1; }

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
STAGE="$WORK/stage"
APP="$STAGE/Sleepy.app"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$OUT"

install -m 755 "$BIN" "$APP/Contents/MacOS/sleepy-desktop"
sed "s/@VERSION@/$VERSION/g" "$HERE/Info.plist" > "$APP/Contents/Info.plist"
plutil -lint "$APP/Contents/Info.plist"
install -m 644 "$ROOT/LICENSE" "$APP/Contents/Resources/LICENSE.txt"

ICONSET="$WORK/Sleepy.iconset"
mkdir -p "$ICONSET"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$HERE/sleepy-1024.png" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
    double=$((size * 2))
    sips -z "$double" "$double" "$HERE/sleepy-1024.png" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/Sleepy.icns"

# 没有开发者证书时用临时签名: Apple 芯片要求可执行文件必须带签名才能运行。
codesign --force --deep --sign "${CODESIGN_IDENTITY:--}" "$APP"
codesign --verify --deep --strict "$APP"

ln -s /Applications "$STAGE/Applications"
DMG="$OUT/Sleepy-$VERSION-macos-universal.dmg"
rm -f "$DMG"
hdiutil create -volname "Sleepy" -srcfolder "$STAGE" -fs HFS+ -format UDZO "$DMG"
hdiutil verify "$DMG"
echo "$DMG"
