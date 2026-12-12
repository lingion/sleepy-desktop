# 金像轨 (desktop-2 骨架批)

验收双轨的金像轨落点 (docs/DESIGN.md:143-146)。本批交付 harness 骨架 +
目标表 + 对照脚本 + 容差提案; 渲染入口未收口 (glass_host 生产端/widgets
渲染接线在飞), 截屏用例只落文件不执行。

## 文件

| 文件 | 职责 |
|---|---|
| targets.rs | 截屏目标表 (双栏/单栏/五形态小窗 × 经典/玻璃 × 明/暗 = 28 目标), 固定种子/尺寸/主题 |
| harness.rs | 截图 harness 骨架, cargo test -p sleepy-app --test golden_harness; 截屏用例 #[ignore] CI only |
| compare.py | actual vs baselines 区域容差比对, 产 golden_report.json + diff PNG |
| test_compare.py | compare.py 纯函数自测 (本机可跑, 零渲染) |
| tolerance_policy.json | 容差提案 (状态 proposal, 控制器裁决前不定死), 逐条覆盖 glass-3 验收点 |
| baselines/ | 基线 PNG 目录结构; PNG 由渲染批收口后 CI 首跑标定入库 |

## 执行纪律

- 本机 (Hackintosh GuC 固件缺陷) 禁跑任何 GUI/GPU/软件渲染路径,
  连 llvmpipe 也不行; 本机验证 = cargo check + cargo test 结构用例 +
  python3 test_compare.py。
- CI: xvfb-run + llvmpipe (LIBGL_ALWAYS_SOFTWARE=1, wgpu 用 GL 后端软渲染),
  cargo test -p sleepy-app --test harness -- --ignored 截屏到 actual/,
  再 python3 compare.py 比对。
- 截屏 DPI 钉 1.0: 物理 px = 逻辑 dp, 消除 runner DPI 漂移。
- RT 必须 gamma 格式 (Rgba8Unorm/Bgra8Unorm) 且 mip_level_count=1
  (glass-3 报告坑位 3 硬约束); sRGB target 禁与本 RT 直接混接。

## 渲染入口接缝 (TODO 记档, 本批不实现渲染逻辑)

capture_via_unwired_entry (targets.rs) 显式 Err。收口归属:
- shell 主壳帧: shell-3/host wiring 消费面;
- widget 五形态帧: widgets 渲染批 (RemoteViews→egui 直绘);
- 玻璃档帧: glass-3 GlassHostState capture_renderer 消费批。
收口后替换该调用点为真实离屏渲染函数, 基线 PNG 首跑标定经控制器复核入库。

## 容差提案状态

tolerance_policy.json 顶层 status=proposal_pending_controller_adjudication。
glass-3 移交验收点逐条对应规则见文件内 acceptance_point 字段;
数值未经实跑标定, CI 首跑后按实测收敛, 改动须控制器裁决。
安卓对照图与人工对照报告归 verify-2 (参照树 b356e2349 截图/布局 XML 推导)。
