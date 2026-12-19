#!/usr/bin/env bash
# desktop-2 wry Linux GTK 共存冒烟 (jw-2 遗留 P0, brief 交付 5)。
# CI only (xvfb + llvmpipe); 本机禁跑。
#
# 依赖状态: gtk = "0.19" (Linux dev-dep) 控制器已批准接线 (d60895f),
# wry 0.58 build_gtk 需 gtk 直依赖 (gtk::init + gtk::Window +
# main_iteration_do 泵循环)。本脚本依赖闸为已批准态。
# 共存用例已实现 (修复批 B2 G12): crates/sleepy-app/tests/smoke.rs
# smoke_gtk_coexist (#[ignore] CI only, Linux cfg); 本脚本执行:
#   cargo test -p sleepy-app --test smoke smoke_gtk_coexist -- --ignored
#
# 共存冒烟设计 (验收判据):
# 1. gtk::init 成功 (WebKit2GTK 4.1 运行时在位);
# 2. eframe 主窗创建并渲染首帧 (winit 事件循环存活);
# 3. 主窗存活期创建独立 gtk::Window + WebViewBuilder::build_gtk,
#    加载 about:blank, evaluate_script 写 document.title 后回读一致;
# 4. 每帧 gtk::main_iteration_do(false) 泵 GTK 循环, 两循环互不饿死
#    (主窗持续重绘, webview JS 可执行);
# 5. 关 webview 窗后主窗仍正常渲染一帧再退出, 退出码 0。
# 观察项 (增补 2): wry 进度/console/SSL 错误回调无对位 (jw-2 声明缺口),
# 记日志不判失败。
set -euo pipefail

cd "$(dirname "$0")/../.."

if [ "$(uname -s)" != "Linux" ]; then
    echo "error: GTK 共存冒烟只在 Linux CI 执行" >&2
    exit 2
fi

export LIBGL_ALWAYS_SOFTWARE=1
export GALLIUM_DRIVER=llvmpipe
export WGPU_BACKEND=gl
export WEBKIT_DISABLE_COMPOSITING_MODE=1
export WEBKIT_DISABLE_DMABUF_RENDERER=1

# 已批准态闸: 依赖在位则通过; 缺席 = 依赖被回退 (非待批准), 显式报错。
if ! grep -q '^gtk' crates/sleepy-app/Cargo.toml; then
    echo "[error] gtk dev-dependency 已批准 (d60895f) 但 Cargo.toml 缺席, 依赖被回退" >&2
    exit 3
fi

xvfb-run -a -s "-screen 0 1280x800x24" \
    dbus-run-session -- \
    cargo test -p sleepy-app --test smoke smoke_gtk_coexist -- --ignored --nocapture --test-threads=1
