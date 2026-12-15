# 金像轨 (desktop-2 骨架批)

验收双轨的金像轨落点 (docs/DESIGN.md:143-146)。本批交付 harness +
目标表 + 对照脚本 + 容差提案; 渲染入口已收口 (targets.rs
compose_target_frame 纯 CPU 帧组装 + capture_target_to_png 离屏渲染),
截屏用例只在 CI xvfb+llvmpipe 执行, 本机禁跑渲染路径。

## 文件

| 文件 | 职责 |
|---|---|
| scenes.json | 场景真源 (主题六档/布局/小窗档位/P0 组展开规则; P1 组带 blocked_by 提案), targets.rs 编译期内嵌读取 |
| targets.rs | 场景读取器 + 帧组装 + 离屏渲染; 自 scenes.json 展开 P0 目标 (壳 48 + 导航 16 + 小窗 60 + 竖排 12 = 136) |
| harness.rs | 截图 harness, cargo test -p sleepy-app --test golden_harness; 截屏用例 #[ignore] CI only |
| compare.py | actual vs baselines 区域容差比对, 产 golden_report.json + diff PNG |
| test_compare.py | compare.py 纯函数自测 (本机可跑, 零渲染) |
| tolerance_policy.json | 容差提案 (状态 proposal, 控制器裁决前不定死), 逐条覆盖 glass-3 验收点 |
| baselines/ | 基线 PNG 目录结构; PNG 由渲染批收口后 CI 首跑标定入库 |

## 执行纪律

- 本机 (Hackintosh GuC 固件缺陷) 禁跑任何 GUI/GPU/软件渲染路径,
  连 llvmpipe 也不行; 本机验证 = cargo check + cargo test 结构用例 +
  python3 test_compare.py。
- CI: xvfb-run + llvmpipe (LIBGL_ALWAYS_SOFTWARE=1, wgpu 用 GL 后端软渲染),
  cargo test -p sleepy-app --test golden_harness -- --ignored 截屏到 actual/,
  再 python3 compare.py 比对。
- 截屏 DPI 钉 1.0: 物理 px = 逻辑 dp, 消除 runner DPI 漂移。
- RT 必须 gamma 格式 (Rgba8Unorm/Bgra8Unorm) 且 mip_level_count=1
  (glass-3 报告坑位 3 硬约束); sRGB target 禁与本 RT 直接混接。

## 渲染入口 (host-runtime 义务11 已收口)

- 帧组装: targets.rs compose_target_frame 纯 CPU (lib 绘制面直组,
  本机契约只验非空图元与 PNG 编码器)。
- 离屏渲染: capture_target_to_png (headless wgpu → gamma RT → readback
  → 手写 PNG), CI xvfb+llvmpipe 专用, harness #[ignore] 闸门。
- 基线 PNG 由 CI 首跑标定, 经控制器目检复核后入库; 标定前 compare.py
  以零基线守卫判红 (显式标定参数放行)。

## 容差提案状态

tolerance_policy.json 顶层 status=proposal_pending_controller_adjudication。
glass-3 移交验收点逐条对应规则见文件内 acceptance_point 字段;
数值未经实跑标定, CI 首跑后按实测收敛, 改动须控制器裁决。
安卓对照图与人工对照报告归 verify-2 (参照树 b356e2349 截图/布局 XML 推导)。
