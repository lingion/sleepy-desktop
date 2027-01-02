#!/usr/bin/env bash
# desktop-2 GUI 冒烟入口 (CI only; 本机 Hackintosh 禁跑任何渲染路径)。
# 窗口创建→首帧→退出码 0 = cargo test smoke -- --ignored 的
# smoke_window_first_frame_exit_zero; 观察项记日志不判失败。
# Linux: xvfb + llvmpipe 软件渲染 (wgpu GL 后端); Windows: 直接跑。
set -euo pipefail

cd "$(dirname "$0")/../.."

case "$(uname -s)" in
    Linux)
        export LIBGL_ALWAYS_SOFTWARE=1
        export GALLIUM_DRIVER=llvmpipe
        export WGPU_BACKEND=gl
        export WEBKIT_DISABLE_COMPOSITING_MODE=1
        export WEBKIT_DISABLE_DMABUF_RENDERER=1
        xvfb-run -a -s "-screen 0 1280x800x24" \
            dbus-run-session -- \
            cargo test -p sleepy-app --test smoke -- --ignored --nocapture --test-threads=1
        ;;
    MINGW*|MSYS*|CYGWIN*)
        cargo test -p sleepy-app --test smoke -- --ignored --nocapture --test-threads=1
        ;;
    Darwin)
        echo "error: 本机 macOS (Hackintosh) 禁跑 GUI/GPU/软件渲染 harness; 冒烟只在 CI 执行" >&2
        exit 2
        ;;
    *)
        echo "error: unsupported platform $(uname -s)" >&2
        exit 2
        ;;
esac
