#!/usr/bin/env bash
# 从磁盘映像里取出应用并真实启动一次: launch_check.sh <dmg> <截图输出目录>
# 只在 CI 的 macOS 机器上运行。进程 20 秒后仍在才算通过。
set -euo pipefail

DMG="${1:?usage: launch_check.sh <dmg> <outdir>}"
OUT="${2:?usage: launch_check.sh <dmg> <outdir>}"
[ "${CI:-}" = "true" ] || { echo "error: 只在 CI 运行" >&2; exit 1; }
mkdir -p "$OUT"
MNT="$(mktemp -d)"
hdiutil attach "$DMG" -nobrowse -readonly -mountpoint "$MNT"
rm -rf /Applications/Sleepy.app
ditto "$MNT/Sleepy.app" /Applications/Sleepy.app
hdiutil detach "$MNT"

BIN=/Applications/Sleepy.app/Contents/MacOS/sleepy-desktop
lipo -archs "$BIN" | tee "$OUT/archs.txt"
grep -q arm64 "$OUT/archs.txt"
grep -q x86_64 "$OUT/archs.txt"

open -n --stdout "$OUT/stdout.txt" --stderr "$OUT/stderr.txt" /Applications/Sleepy.app
sleep 20
screencapture -x "$OUT/macos-launch.png" || echo "NOTE: 截屏不可用"
if ! pgrep -f "$BIN" >/dev/null; then
    echo "FAIL: 启动 20 秒后进程已不在" >&2
    cat "$OUT/stdout.txt" "$OUT/stderr.txt" >&2 || true
    cat "$HOME"/Library/Logs/DiagnosticReports/sleepy-desktop* 2>/dev/null | head -c 6000 >&2 || true
    exit 1
fi
echo "PASS: 启动 20 秒后进程仍在"
pkill -f "$BIN" || true
