#!/usr/bin/env python3
"""compare.py 纯函数自测 (stdlib unittest, 本机可跑, 零渲染)。

锁的不变量:
- PNG 编解码往返逐字节一致;
- 区域规则命中放宽、区域外仍按 default 判失败;
- target_glob 不匹配的规则不参与;
- gamma 系统性色偏被 global_checks 抓住 (即使像素占比达标)。
"""
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import compare


def solid_rows(w, h, rgba):
    return [bytearray(bytes(rgba) * w) for _ in range(h)]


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

    def test_policy_file_is_valid_json_and_covers_glass3_points(self):
        policy = json.loads((Path(__file__).parent / "tolerance_policy.json").read_text())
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


if __name__ == "__main__":
    unittest.main()
