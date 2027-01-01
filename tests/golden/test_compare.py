#!/usr/bin/env python3
"""compare.py 自测 (stdlib unittest，由线上 CI 执行)。

锁的不变量:
- PNG 编解码往返逐字节一致;
- 区域规则命中放宽、区域外仍按 default 判失败;
- target_glob 不匹配的规则不参与;
- gamma 系统性色偏被 global_checks 抓住 (即使像素占比达标)。
- 整张纯色的 actual 始终判红，包括无基线与显式标定。
"""
import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compare


def solid_rows(w, h, rgba):
    return [bytearray(bytes(rgba) * w) for _ in range(h)]


def nonuniform_rows(w, h, rgba):
    rows = solid_rows(w, h, rgba)
    rows[-1][-len(rgba)] ^= 1
    return rows


class CompareTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.policy = {
            "default": {"per_pixel_max_abs": 6, "max_fraction": 0.0},
            "regions": [
                {"name": "top_band", "target_glob": "widget/**/glass_*.png",
                 "rel_rect": [0.0, 0.0, 1.0, 0.5],
                 "per_pixel_max_abs": 20, "max_fraction": 0.5},
            ],
            "global_checks": [
                {"name": "gamma", "type": "mean_channel_shift", "max_mean_abs_shift": 2.0},
            ],
        }

    def tearDown(self):
        self.tmp.cleanup()

    def pair(self, target_id, base_rgba, actual_rgba, w=8, h=8):
        b = self.root / "baselines" / target_id
        a = self.root / "actual" / target_id
        compare.write_png_rgba(b, w, h, solid_rows(w, h, base_rgba), 4)
        compare.write_png_rgba(a, w, h, solid_rows(w, h, actual_rgba), 4)
        return compare.compare_pair(b, a, self.policy, target_id)

    def test_png_roundtrip(self):
        path = self.root / "rt.png"
        rows = solid_rows(4, 3, (10, 20, 30, 255))
        compare.write_png_rgba(path, 4, 3, rows, 4)
        w, h, decoded = compare.read_png_rgba(path)
        self.assertEqual((w, h), (4, 3))
        self.assertEqual(decoded, rows)

    def test_identical_passes(self):
        outcome, _, _, _ = self.pair("widget/today/glass_light.png",
                                     (100, 100, 100, 255), (100, 100, 100, 255))
        self.assertEqual(outcome["status"], "pass")

    def test_region_rule_relaxes_top_band(self):
        # 顶半带差 15: default 6 会失败, 区域 20 放行且占比 0<0.5。
        w, h = 8, 8
        b = self.root / "baselines/widget/today/glass_light.png"
        a = self.root / "actual/widget/today/glass_light.png"
        base_rows = solid_rows(w, h, (100, 100, 100, 255))
        actual_rows = solid_rows(w, h, (100, 100, 100, 255))
        for y in range(h // 2):
            actual_rows[y] = bytearray(bytes((115, 100, 100, 255)) * w)
        compare.write_png_rgba(b, w, h, base_rows, 4)
        compare.write_png_rgba(a, w, h, actual_rows, 4)
        # 均值偏移 15*0.5=7.5 会触 gamma 检查 → 关掉 global_checks 单测区域逻辑。
        policy = dict(self.policy, global_checks=[])
        outcome, _, _, _ = compare.compare_pair(b, a, policy, "widget/today/glass_light.png")
        self.assertEqual(outcome["status"], "pass")

    def test_outside_region_uses_default(self):
        w, h = 8, 8
        b = self.root / "baselines/widget/today/glass_light.png"
        a = self.root / "actual/widget/today/glass_light.png"
        base_rows = solid_rows(w, h, (100, 100, 100, 255))
        actual_rows = solid_rows(w, h, (100, 100, 100, 255))
        actual_rows[h - 1] = bytearray(bytes((115, 100, 100, 255)) * w)
        compare.write_png_rgba(b, w, h, base_rows, 4)
        compare.write_png_rgba(a, w, h, actual_rows, 4)
        policy = dict(self.policy, global_checks=[])
        outcome, _, _, _ = compare.compare_pair(b, a, policy, "widget/today/glass_light.png")
        self.assertEqual(outcome["status"], "fail")
        self.assertEqual(outcome["failures"][0]["region"], "default")

    def test_glob_mismatch_rule_not_applied(self):
        # classic 目标不匹配 glass_* glob: 顶半带差 15 应落 default 失败。
        policy = dict(self.policy, global_checks=[])
        w, h = 8, 8
        b = self.root / "baselines/widget/today/classic_light.png"
        a = self.root / "actual/widget/today/classic_light.png"
        base_rows = solid_rows(w, h, (100, 100, 100, 255))
        actual_rows = solid_rows(w, h, (100, 100, 100, 255))
        for y in range(h // 2):
            actual_rows[y] = bytearray(bytes((115, 100, 100, 255)) * w)
        compare.write_png_rgba(b, w, h, base_rows, 4)
        compare.write_png_rgba(a, w, h, actual_rows, 4)
        outcome, _, _, _ = compare.compare_pair(b, a, policy, "widget/today/classic_light.png")
        self.assertEqual(outcome["status"], "fail")

    def test_gamma_shift_caught_by_global_check(self):
        # 全图 +3: 像素容差 6 内全过, 但均值偏移 3>2 判 gamma 失败。
        outcome, _, _, _ = self.pair("shell/dual_pane/glass_light.png",
                                     (100, 100, 100, 255), (103, 103, 103, 255))
        self.assertEqual(outcome["status"], "fail")
        self.assertEqual(outcome["failures"][0]["region"], "gamma")

    def test_size_mismatch_is_failure(self):
        b = self.root / "baselines/x.png"
        a = self.root / "actual/x.png"
        compare.write_png_rgba(b, 4, 4, solid_rows(4, 4, (0, 0, 0, 255)), 4)
        compare.write_png_rgba(a, 5, 4, solid_rows(5, 4, (0, 0, 0, 255)), 4)
        outcome, diff, _, _ = compare.compare_pair(b, a, self.policy, "x.png")
        self.assertEqual(outcome["status"], "size_mismatch")
        self.assertIsNone(diff)

    # ===== 修复轮 1 I5: 重叠区域全命中记账, AA 规则可被执行到 =====

    def test_overlapping_rules_are_all_enforced(self):
        # 同矩形两条规则: 宽 20 / 严 5。差 10 时宽规则放行,
        # 严规则必须仍然记账判失败 (首命中即退出会吞掉严规则 = I5 根因)。
        policy = {
            "default": {"per_pixel_max_abs": 6, "max_fraction": 0.0},
            "regions": [
                {"name": "lenient", "target_glob": "widget/**/glass_*.png",
                 "rel_rect": [0.0, 0.0, 1.0, 0.5],
                 "per_pixel_max_abs": 20, "max_fraction": 1.0},
                {"name": "strict", "target_glob": "widget/**/glass_*.png",
                 "rel_rect": [0.0, 0.0, 1.0, 0.5],
                 "per_pixel_max_abs": 5, "max_fraction": 0.0},
            ],
            "global_checks": [],
        }
        w, h = 8, 8
        b = self.root / "baselines/widget/today/glass_light.png"
        a = self.root / "actual/widget/today/glass_light.png"
        base_rows = solid_rows(w, h, (100, 100, 100, 255))
        actual_rows = solid_rows(w, h, (100, 100, 100, 255))
        actual_rows[0] = bytearray(bytes((110, 100, 100, 255)) * w)
        compare.write_png_rgba(b, w, h, base_rows, 4)
        compare.write_png_rgba(a, w, h, actual_rows, 4)
        outcome, _, _, _ = compare.compare_pair(b, a, policy, "widget/today/glass_light.png")
        self.assertEqual(outcome["status"], "fail")
        self.assertIn("strict", [f["region"] for f in outcome["failures"]])
        self.assertNotIn("lenient", [f["region"] for f in outcome["failures"]])

    def test_real_policy_aa_rule_is_executable(self):
        # 真源 tolerance_policy.json: 构造只命中 AA 规则的像素差。
        # AA 带内差 12: AA 上限 16 放行; 若发丝矩形仍覆盖同区 (上限 10)
        # 或 AA 规则死条款, 该差要么被发丝误杀要么落 default 误杀。
        policy = json.loads((Path(__file__).parent / "tolerance_policy.json").read_text(encoding="utf-8"))
        policy = dict(policy, global_checks=[])
        aa = next(r for r in policy["regions"]
                  if r["name"] == "glass3_aa_slope_1dp_calibration")
        hair = next(r for r in policy["regions"]
                    if r["name"] == "glass3_hairline_outer_half_band")
        self.assertNotEqual(aa["rel_rect"], hair["rel_rect"],
                            "发丝与 AA 矩形必须区分, 否则首命中语义下 AA 是死条款")
        w, h = 100, 100
        b = self.root / "baselines/widget/today/glass_light.png"
        a = self.root / "actual/widget/today/glass_light.png"
        base_rows = solid_rows(w, h, (100, 100, 100, 255))
        actual_rows = solid_rows(w, h, (100, 100, 100, 255))
        x0, y0, x1, y1 = compare.rel_rect_pixels(aa["rel_rect"], w, h)
        # 只在 AA 矩形内造差 12 (≤ AA 16, > 发丝 10, > default 6),
        # 占比控制在 AA max_fraction 内。
        band_rows = max(1, y1 - y0)
        n_pixels = max(1, int(w * band_rows * aa["max_fraction"] * 0.5))
        placed = 0
        for y in range(y0, y1):
            for x in range(x0, x1):
                if placed >= n_pixels:
                    break
                actual_rows[y][x * 4] = 112
                placed += 1
        compare.write_png_rgba(b, w, h, base_rows, 4)
        compare.write_png_rgba(a, w, h, actual_rows, 4)
        outcome, _, _, _ = compare.compare_pair(b, a, policy, "widget/today/glass_light.png")
        self.assertEqual(outcome["status"], "pass",
                         f"AA 规则应放行本差异: {outcome['failures']}")
        # 判别力对照: 同样的差放进发丝带 (上限 10) 必须失败。
        # 发丝占比上限 0.02, 造超过该占比的超差像素 (带符号均值仍低于
        # 方向性阈值, 保证失败归因是像素上限而非 tint 偏向)。
        hx0, hy0, hx1, hy1 = compare.rel_rect_pixels(hair["rel_rect"], w, h)
        actual_rows2 = solid_rows(w, h, (100, 100, 100, 255))
        hair_area = max(1, (hx1 - hx0) * (hy1 - hy0))
        n_over = int(hair_area * hair["max_fraction"]) + 8
        placed2 = 0
        for y in range(hy0, hy1):
            for x in range(hx0, hx1):
                if placed2 >= n_over:
                    break
                actual_rows2[y][x * 4] = 112
                placed2 += 1
        compare.write_png_rgba(a, w, h, actual_rows2, 4)
        outcome2, _, _, _ = compare.compare_pair(b, a, policy, "widget/today/glass_light.png")
        self.assertEqual(outcome2["status"], "fail")
        self.assertIn("glass3_hairline_outer_half_band",
                      [f["region"] for f in outcome2["failures"]])

    # ===== 修复轮 1 I6: 方向性判据可执行 (tint 偏向 / sdf 尾部增长) =====

    def test_tint_bias_directional_check_fails_systematic_shift(self):
        # 发丝带内每像素 R+4 (< 像素上限 10, 占比上限内), 但带符号均值
        # +4 > 1.0: 系统性偏向 tint 方向, 不看占比直接失败。
        policy = {
            "default": {"per_pixel_max_abs": 6, "max_fraction": 1.0},
            "regions": [
                {"name": "hairline", "target_glob": "widget/**/glass_*.png",
                 "rel_rect": [0.0, 0.0, 1.0, 0.5],
                 "per_pixel_max_abs": 10, "max_fraction": 1.0,
                 "directional": {"type": "signed_mean_shift",
                                 "max_signed_mean_abs": 1.0}},
            ],
            "global_checks": [],
        }
        w, h = 8, 8
        b = self.root / "baselines/widget/today/glass_light.png"
        a = self.root / "actual/widget/today/glass_light.png"
        base_rows = solid_rows(w, h, (100, 100, 100, 255))
        actual_rows = solid_rows(w, h, (100, 100, 100, 255))
        for y in range(h // 2):
            actual_rows[y] = bytearray(bytes((104, 100, 100, 255)) * w)
        compare.write_png_rgba(b, w, h, base_rows, 4)
        compare.write_png_rgba(a, w, h, actual_rows, 4)
        outcome, _, _, _ = compare.compare_pair(b, a, policy, "widget/today/glass_light.png")
        self.assertEqual(outcome["status"], "fail")
        self.assertIn("hairline", [f["region"] for f in outcome["failures"]])

    def test_zero_mean_noise_passes_directional_check(self):
        # 交替 +4/-4: 带符号均值 0, 量化噪声不触发 tint 偏向。
        policy = {
            "default": {"per_pixel_max_abs": 6, "max_fraction": 1.0},
            "regions": [
                {"name": "hairline", "target_glob": "widget/**/glass_*.png",
                 "rel_rect": [0.0, 0.0, 1.0, 0.5],
                 "per_pixel_max_abs": 10, "max_fraction": 1.0,
                 "directional": {"type": "signed_mean_shift",
                                 "max_signed_mean_abs": 1.0}},
            ],
            "global_checks": [],
        }
        w, h = 8, 8
        b = self.root / "baselines/widget/today/glass_light.png"
        a = self.root / "actual/widget/today/glass_light.png"
        base_rows = solid_rows(w, h, (100, 100, 100, 255))
        actual_rows = solid_rows(w, h, (100, 100, 100, 255))
        for y in range(h // 2):
            row = bytearray()
            for x in range(w):
                v = 104 if x % 2 == 0 else 96
                row += bytes((v, 100, 100, 255))
            actual_rows[y] = row
        compare.write_png_rgba(b, w, h, base_rows, 4)
        compare.write_png_rgba(a, w, h, actual_rows, 4)
        outcome, _, _, _ = compare.compare_pair(b, a, policy, "widget/today/glass_light.png")
        self.assertEqual(outcome["status"], "pass")

    def test_sdf_tail_growth_directional_fails_even_below_pixel_limit(self):
        # 尾带 actual 比 baseline 亮 +4 (< 像素上限 8): 正向长出覆盖率
        # ≥ min_growth_delta 3 → 失败; 反向 -4 (收缩) 不触发增长判据。
        policy = {
            "default": {"per_pixel_max_abs": 6, "max_fraction": 1.0},
            "regions": [
                {"name": "sdf_tail", "target_glob": "widget/**/glass_*.png",
                 "rel_rect": [0.0, 0.5, 1.0, 1.0],
                 "per_pixel_max_abs": 8, "max_fraction": 0.0,
                 "directional": {"type": "coverage_growth",
                                 "min_growth_delta": 3, "max_fraction": 0.0}},
            ],
            "global_checks": [],
        }
        w, h = 8, 8
        b = self.root / "baselines/widget/today/glass_light.png"
        a = self.root / "actual/widget/today/glass_light.png"
        base_rows = solid_rows(w, h, (100, 100, 100, 255))
        compare.write_png_rgba(b, w, h, base_rows, 4)
        grow_rows = solid_rows(w, h, (100, 100, 100, 255))
        grow_rows[h - 1] = bytearray(bytes((104, 100, 100, 255)) * w)
        compare.write_png_rgba(a, w, h, grow_rows, 4)
        outcome, _, _, _ = compare.compare_pair(b, a, policy, "widget/today/glass_light.png")
        self.assertEqual(outcome["status"], "fail")
        self.assertIn("sdf_tail", [f["region"] for f in outcome["failures"]])
        shrink_rows = solid_rows(w, h, (100, 100, 100, 255))
        shrink_rows[h - 1] = bytearray(bytes((96, 100, 100, 255)) * w)
        compare.write_png_rgba(a, w, h, shrink_rows, 4)
        outcome2, _, _, _ = compare.compare_pair(b, a, policy, "widget/today/glass_light.png")
        self.assertEqual(outcome2["status"], "pass")

    def test_sdf_tail_growth_directed_by_border_luminance(self):
        # 台账 Ruling 509: 浅色主题 dock 发丝是黑色 (border.rgb [0,0,0]),
        # 旧正向亮度增长判据在该场景漏检。带 border_rgb_by_theme 后
        # 「长出覆盖率」= 朝 border 色偏移: 暗发丝取 -min(signed), 亮发丝取 max(signed)。
        border = {"glass_dark": [255, 255, 255], "glass_light": [0, 0, 0]}

        def policy_with(border_by_theme):
            return {
                "default": {"per_pixel_max_abs": 6, "max_fraction": 1.0},
                "regions": [
                    {"name": "sdf_tail", "target_glob": "widget/**/glass_*.png",
                     "rel_rect": [0.0, 0.5, 1.0, 1.0],
                     "per_pixel_max_abs": 8, "max_fraction": 0.0,
                     "directional": {"type": "coverage_growth",
                                     "min_growth_delta": 3, "max_fraction": 0.0,
                                     "border_rgb_by_theme": border_by_theme}},
                ],
                "global_checks": [],
            }

        w, h = 8, 8

        def run(target_id, tail_rgb):
            b = self.root / "baselines" / target_id
            a = self.root / "actual" / target_id
            compare.write_png_rgba(b, w, h, solid_rows(w, h, (100, 100, 100, 255)), 4)
            rows = solid_rows(w, h, (100, 100, 100, 255))
            rows[h - 1] = bytearray(bytes(tail_rgb) * w)
            compare.write_png_rgba(a, w, h, rows, 4)
            outcome, _, _, _ = compare.compare_pair(
                b, a, policy_with(border), target_id)
            return outcome

        # 浅色主题 (暗发丝): 尾带变暗 4 → 长出覆盖率 → 失败。
        dark_growth = run("widget/today/glass_light.png", (96, 100, 100, 255))
        self.assertEqual(dark_growth["status"], "fail")
        self.assertIn("sdf_tail", [f["region"] for f in dark_growth["failures"]])
        # 浅色主题: 尾带变亮 4 = 远离 border 色, 不算长出覆盖率。
        self.assertEqual(
            run("widget/today/glass_light.png", (104, 100, 100, 255))["status"], "pass")
        # 深色主题 (亮发丝): 尾带变亮 4 → 长出覆盖率 → 失败。
        bright_growth = run("widget/today/glass_dark.png", (104, 100, 100, 255))
        self.assertEqual(bright_growth["status"], "fail")
        self.assertIn("sdf_tail", [f["region"] for f in bright_growth["failures"]])
        # 深色主题: 变暗 4 = 远离 border 色。
        self.assertEqual(
            run("widget/today/glass_dark.png", (96, 100, 100, 255))["status"], "pass")

    def test_real_policy_declares_executable_directional_checks(self):
        # 真源提案: 发丝带与 sdf 尾带必须带可执行方向性字段, 禁死条款。
        policy = json.loads((Path(__file__).parent / "tolerance_policy.json").read_text(encoding="utf-8"))
        by_name = {r["name"]: r for r in policy["regions"]}
        hair = by_name["glass3_hairline_outer_half_band"]
        self.assertEqual(hair["directional"]["type"], "signed_mean_shift")
        tail = by_name["glass3_sdf_tail_truncation_05_075"]
        self.assertEqual(tail["directional"]["type"], "coverage_growth")
        # 义务6 (Ruling 509): 方向判据必须带 border.rgb 元数据,
        # 浅色黑发丝 [0,0,0] → 负增长方向, 深色白发丝 [255,255,255] → 正增长。
        border = tail["directional"]["border_rgb_by_theme"]
        self.assertEqual(border["glass_light"], [0, 0, 0])
        self.assertEqual(border["glass_dark"], [255, 255, 255])
        self.assertEqual(compare.resolve_border_direction(
            tail["directional"], "widget/today/glass_light.png"), -1)
        self.assertEqual(compare.resolve_border_direction(
            tail["directional"], "widget/today/glass_dark.png"), 1)

    def test_policy_file_is_valid_json_and_covers_glass3_points(self):
        policy = json.loads((Path(__file__).parent / "tolerance_policy.json").read_text(encoding="utf-8"))
        names = {r["name"] for r in policy["regions"]} | {
            c["name"] for c in policy["global_checks"]}
        for point in [
            "glass3_hairline_outer_half_band",
            "glass3_aa_slope_1dp_calibration",
            "glass3_sdf_tail_truncation_05_075",
            "glass3_corner_radius_u8_quantization",
            "glass3_rt_gamma_and_mip1",
        ]:
            self.assertIn(point, names)

    # ===== verify-2 修复批 A 单元3: 零基线守卫 (D2) =====
    # 根因: main() 只遍历 baselines/**/*.png, 基线目录为空时 total 0 → exit 0,
    # 撤 continue-on-error 后金像门在标定前恒绿 (已在 /tmp 实测复现)。
    # 锁: 零基线判红; 显式 --calibrate 放行并逐条打印标定清单。

    def run_main(self, extra_args=()):
        argv = ["compare.py",
                "--baseline", str(self.root / "baselines"),
                "--actual", str(self.root / "actual"),
                "--policy", str(self.root / "policy.json"),
                "--report", str(self.root / "report.json"),
                *extra_args]
        self.root.joinpath("policy.json").write_text(json.dumps(self.policy), encoding="utf-8")
        old = sys.argv
        sys.argv = argv
        try:
            return compare.main()
        finally:
            sys.argv = old

    def test_single_color_png_reports_rgb_rgba_black_and_backgrounds(self):
        for color in [(0, 0, 0), (0, 0, 0, 255), (254, 247, 255, 255),
                      (20, 18, 24, 255), (243, 235, 255, 255), (0, 0, 0, 0)]:
            with self.subTest(color=color):
                path = self.root / "solid.png"
                compare.write_png_rgba(path, 3, 2, solid_rows(3, 2, color), len(color))
                self.assertEqual(compare.single_color_png(path), list(color))

    def test_single_color_png_requires_every_channel_of_every_pixel_to_match(self):
        for channels in (3, 4):
            for offset in range(channels):
                with self.subTest(channels=channels, changed_channel=offset):
                    rows = solid_rows(3, 2, (100, 100, 100, 255)[:channels])
                    rows[-1][-channels + offset] ^= 1
                    path = self.root / "one_pixel_differs.png"
                    compare.write_png_rgba(path, 3, 2, rows, channels)
                    self.assertIsNone(compare.single_color_png(path))

    def test_single_color_matching_baseline_still_fails_and_prints_filename(self):
        target_id = "component/about_update_dialog_available/classic_light.png"
        for directory in ("baselines", "actual"):
            compare.write_png_rgba(self.root / directory / target_id, 4, 4,
                                   solid_rows(4, 4, (254, 247, 255, 255)), 4)
        stdout = io.StringIO()
        with contextlib.redirect_stdout(stdout):
            code = self.run_main()
        self.assertEqual(code, 1, "与错误纯色基线完全一致也必须判红")
        self.assertIn(target_id, stdout.getvalue())
        report = json.loads(self.root.joinpath("report.json").read_text(encoding="utf-8"))
        self.assertEqual(report["single_color"], [target_id])
        self.assertEqual(report["failures"], [target_id])
        self.assertEqual(report["results"], [{
            "id": target_id, "status": "single_color",
            "color": [254, 247, 255, 255],
        }])

    def test_single_color_without_baseline_keeps_both_failure_reasons(self):
        for directory in ("baselines", "actual"):
            compare.write_png_rgba(self.root / directory / "known.png", 4, 4,
                                   nonuniform_rows(4, 4, (100, 100, 100, 255)), 4)
        target_id = "shell/conflict_layers/picker_three_open/single_pane/glass_dark.png"
        compare.write_png_rgba(self.root / "actual" / target_id, 4, 4,
                               solid_rows(4, 4, (0, 0, 0, 255)), 4)
        for args in ([], ["--calibrate"]):
            with self.subTest(args=args):
                self.assertEqual(self.run_main(args), 1)
                report = json.loads(self.root.joinpath("report.json").read_text(encoding="utf-8"))
                self.assertEqual(report["single_color"], [target_id])
                self.assertEqual(report["failures"], [target_id])
                self.assertEqual(report["missing_baseline"], [target_id])
                self.assertIn({
                    "id": target_id, "status": "single_color",
                    "color": [0, 0, 0, 255], "missing_baseline": True,
                }, report["results"])

    def test_single_color_zero_baselines_fails_including_calibration(self):
        target_id = "component/about_update_dialog_failed/glass_dark.png"
        compare.write_png_rgba(self.root / "actual" / target_id, 4, 4,
                               solid_rows(4, 4, (20, 18, 24, 255)), 4)
        for args in ([], ["--calibrate"]):
            with self.subTest(args=args):
                stdout = io.StringIO()
                with contextlib.redirect_stdout(stdout):
                    code = self.run_main(args)
                self.assertEqual(code, 1, "标定不豁免纯色实际图片")
                self.assertIn(target_id, stdout.getvalue())
                report = json.loads(self.root.joinpath("report.json").read_text(encoding="utf-8"))
                self.assertEqual(report["single_color"], [target_id])
                self.assertEqual(report["failures"], [target_id])

    def test_zero_baselines_fails_without_calibrate_flag(self):
        code = self.run_main()
        self.assertEqual(code, 1, "零基线必须判红, 禁空目录恒绿")
        report = json.loads(self.root.joinpath("report.json").read_text(encoding="utf-8"))
        self.assertEqual(report["status"], "no_baselines")
        self.assertEqual(report["total"], 0)

    def test_zero_baselines_calibrate_flag_allows_and_prints_inventory(self):
        actual = self.root / "actual" / "widget" / "today" / "glass_light.png"
        compare.write_png_rgba(actual, 2, 2, nonuniform_rows(2, 2, (1, 2, 3, 255)), 4)
        code = self.run_main(["--calibrate"])
        self.assertEqual(code, 0, "显式标定首跑放行")
        report = json.loads(self.root.joinpath("report.json").read_text(encoding="utf-8"))
        self.assertEqual(report["status"], "calibration")
        self.assertEqual(report["calibration_targets"], ["widget/today/glass_light.png"])
        self.assertEqual(report["total"], 1)

    def test_calibrate_with_baselines_still_compares(self):
        # 标定模式不豁免已有基线的比对: 有基线且超差仍判红。
        b = self.root / "baselines" / "x.png"
        a = self.root / "actual" / "x.png"
        compare.write_png_rgba(b, 4, 4, nonuniform_rows(4, 4, (100, 100, 100, 255)), 4)
        compare.write_png_rgba(a, 4, 4, nonuniform_rows(4, 4, (200, 100, 100, 255)), 4)
        code = self.run_main(["--calibrate"])
        self.assertEqual(code, 1)
        report = json.loads(self.root.joinpath("report.json").read_text(encoding="utf-8"))
        self.assertEqual(report["status"], "calibration")
        self.assertEqual(report["failures"], ["x.png"])

    # ===== 本轮修复: actual 有截图但 baseline 无对应文件时必须判红 =====
    # 根因: 旧实现只正向遍历 baselines/**/*.png, actual 目录里多出来的
    # 截图完全不进报告、不影响退出码, CI 拍出基线目录没有的截图时静默通过。
    # 锁: 反向枚举 actual 目录, 命中的多余截图单列 missing_baseline 并判红。

    def test_actual_without_baseline_fails_and_is_reported(self):
        b = self.root / "baselines" / "x.png"
        a_known = self.root / "actual" / "x.png"
        a_extra = self.root / "actual" / "widget" / "today" / "new_scene.png"
        compare.write_png_rgba(b, 4, 4, nonuniform_rows(4, 4, (100, 100, 100, 255)), 4)
        compare.write_png_rgba(a_known, 4, 4, nonuniform_rows(4, 4, (100, 100, 100, 255)), 4)
        compare.write_png_rgba(a_extra, 4, 4, nonuniform_rows(4, 4, (0, 0, 0, 255)), 4)
        code = self.run_main()
        self.assertEqual(code, 1, "actual 多出基线没有的截图必须判红")
        report = json.loads(self.root.joinpath("report.json").read_text(encoding="utf-8"))
        self.assertEqual(report["missing_baseline"], ["widget/today/new_scene.png"])
        self.assertIn(
            {"id": "widget/today/new_scene.png", "status": "missing_baseline"},
            report["results"])
        # 已有基线且一致的那张不受影响, 不出现在任何失败类别里。
        self.assertNotIn("x.png", report["failures"])
        self.assertNotIn("x.png", report["missing_baseline"])

    def test_actual_matches_baseline_set_exactly_still_passes(self):
        b = self.root / "baselines" / "x.png"
        a = self.root / "actual" / "x.png"
        compare.write_png_rgba(b, 4, 4, nonuniform_rows(4, 4, (100, 100, 100, 255)), 4)
        compare.write_png_rgba(a, 4, 4, nonuniform_rows(4, 4, (100, 100, 100, 255)), 4)
        code = self.run_main()
        self.assertEqual(code, 0, "基线齐全且一致时不应因本轮改动而误判")
        report = json.loads(self.root.joinpath("report.json").read_text(encoding="utf-8"))
        self.assertEqual(report["missing_baseline"], [])

    def test_failure_diff_does_not_overwrite_baseline_with_custom_dirs(self):
        b = self.root / "golden_base" / "x.png"
        a = self.root / "actual" / "x.png"
        diff = self.root / "diff"
        compare.write_png_rgba(b, 4, 4, nonuniform_rows(4, 4, (100, 100, 100, 255)), 4)
        compare.write_png_rgba(a, 4, 4, nonuniform_rows(4, 4, (200, 100, 100, 255)), 4)
        baseline_before = b.read_bytes()
        old = sys.argv
        sys.argv = ["compare.py",
                    "--baseline", str(self.root / "golden_base"),
                    "--actual", str(self.root / "actual"),
                    "--policy", str(self.root / "policy.json"),
                    "--report", str(self.root / "report.json"),
                    "--diff", str(diff)]
        self.root.joinpath("policy.json").write_text(json.dumps(self.policy), encoding="utf-8")
        try:
            code = compare.main()
        finally:
            sys.argv = old
        self.assertEqual(code, 1)
        self.assertEqual(b.read_bytes(), baseline_before, "diff 不得覆盖基线图")
        self.assertTrue((diff / "x.png").is_file())


if __name__ == "__main__":
    unittest.main()
