#!/usr/bin/env python3
"""desktop-2 金像对照脚本 (CI xvfb+llvmpipe 产 actual PNG 后执行)。

用法:
  python3 tests/golden/compare.py                    # 比对 tests/golden/{baselines,actual}
  python3 tests/golden/compare.py --baseline DIR --actual DIR --report FILE

容差真源 = tests/golden/tolerance_policy.json (逐条覆盖 glass-3 验收点,
控制器增补 1)。本脚本按区域规则比对:
  每条规则 = 相对区域矩形 (rel_rect, 0..1 归一化) + 像素容差 + 占比上限。
  像素差 > per_pixel_max_abs (8bit 通道绝对差) 计为超差像素;
  超差像素占比 > max_fraction 判失败。
异构渲染器系统性差异 (AGSL half 精度/AA 覆盖率) 按 DESIGN.md:146 记台账不判失败;
本脚本输出 diff 区域清单供 verify-2 安卓人工对照报告消费。
"""
from __future__ import annotations

import argparse
import fnmatch
import json
import sys
import zlib
from pathlib import Path


def border_growth_direction(border_rgb: list[int]) -> int:
    """台账 Ruling 509: 按 border.rgb 相对亮度定向增长判据。

    亮发丝 (亮度 >= 0.5, 含边界) → +1 正增长; 暗发丝 → -1 负增长。
    系数与 fallback.wgsl vibrancy kLuma 同源 (0.213/0.715/0.072),
    Rust 侧同一口径 = sleepy_app::render::sdf_direction。
    """
    r, g, b = (c / 255.0 for c in border_rgb[:3])
    luminance = 0.213 * r + 0.715 * g + 0.072 * b
    return 1 if luminance >= 0.5 else -1


def growth_projection(signed: list[int], direction: int) -> int:
    """朝 border 色的投影量: 亮发丝 max(signed), 暗发丝 -min(signed)。"""
    return max(signed) if direction > 0 else -min(signed)


def resolve_border_direction(directional: dict, target_id: str) -> int:
    """从 directional.border_rgb_by_theme 按目标 id 主题后缀取方向。

    未提供元数据时回落 +1 (正向为既有默认, 与旧判据行为一致)。
    """
    by_theme = directional.get("border_rgb_by_theme")
    if not by_theme:
        return 1
    stem = target_id.rsplit("/", 1)[-1].removesuffix(".png")
    border = by_theme.get(stem)
    if border is None:
        return 1
    return border_growth_direction(border)


# ---- 极简 PNG 读写 (stdlib only, 禁 Pillow 依赖漂移) ----

def _paeth(a: int, b: int, c: int) -> int:
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    return b if pb <= pc else c


def read_png_rgba(path: Path) -> tuple[int, int, list[bytearray]]:
    """仅支持本 harness 写出的 8bit RGBA/RGB 非交错 PNG。"""
    data = path.read_bytes()
    assert data[:8] == b"\x89PNG\r\n\x1a\n", f"{path}: not png"
    pos, idat, w, h, bit_depth, color_type = 8, bytearray(), 0, 0, 0, 0
    while pos < len(data):
        length = int.from_bytes(data[pos:pos + 4], "big")
        kind = data[pos + 4:pos + 8]
        body = data[pos + 8:pos + 8 + length]
        if kind == b"IHDR":
            w = int.from_bytes(body[0:4], "big")
            h = int.from_bytes(body[4:8], "big")
            bit_depth, color_type = body[8], body[9]
        elif kind == b"IDAT":
            idat += body
        pos += 12 + length
    assert bit_depth == 8 and color_type in (2, 6), f"{path}: need 8bit rgb/rgba"
    channels = 4 if color_type == 6 else 3
    raw = zlib.decompress(bytes(idat))
    stride = w * channels
    rows = []
    prev = bytearray(stride)
    for y in range(h):
        offset = y * (stride + 1)
        filter_type = raw[offset]
        line = bytearray(raw[offset + 1:offset + 1 + stride])
        for x in range(stride):
            left = line[x - channels] if x >= channels else 0
            up = prev[x]
            up_left = prev[x - channels] if x >= channels else 0
            if filter_type == 1:
                line[x] = (line[x] + left) & 0xFF
            elif filter_type == 2:
                line[x] = (line[x] + up) & 0xFF
            elif filter_type == 3:
                line[x] = (line[x] + (left + up) // 2) & 0xFF
            elif filter_type == 4:
                line[x] = (line[x] + _paeth(left, up, up_left)) & 0xFF
        rows.append(line)
        prev = line
    return w, h, rows


def write_png_rgba(path: Path, w: int, h: int, rows: list[bytearray], channels: int) -> None:
    def chunk(kind: bytes, body: bytes) -> bytes:
        return (len(body).to_bytes(4, "big") + kind + body
                + zlib.crc32(kind + body).to_bytes(4, "big"))

    ihdr = w.to_bytes(4, "big") + h.to_bytes(4, "big") + bytes([8, 6 if channels == 4 else 2, 0, 0, 0])
    raw = b"".join(b"\x00" + bytes(row) for row in rows)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr)
                     + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


def single_color_png(path: Path) -> list[int] | None:
    """返回整张纯色 PNG 的通道值；任一像素的任一通道不同就返回 None。"""
    width, _height, rows = read_png_rgba(path)
    channels = len(rows[0]) // width
    color = rows[0][:channels]
    expected_row = color * width
    return list(color) if all(row == expected_row for row in rows) else None


# ---- 区域容差比对 ----

def rel_rect_pixels(rect, w: int, h: int) -> tuple[int, int, int, int]:
    x0, y0, x1, y1 = rect
    return (int(x0 * w), int(y0 * h),
            min(w, int(x1 * w + 0.999999)), min(h, int(y1 * h + 0.999999)))


def compare_pair(baseline: Path, actual: Path, policy: dict, target_id: str,
                 diff_dir: Path | None = None) -> dict:
    bw, bh, brows = read_png_rgba(baseline)
    aw, ah, arows = read_png_rgba(actual)
    if (bw, bh) != (aw, ah):
        return {"id": target_id, "status": "size_mismatch",
                "baseline": [bw, bh], "actual": [aw, ah]}, None, 0, 0
    w, h = bw, bh
    bch = len(brows[0]) // w
    ach = len(arows[0]) // w
    default = policy["default"]
    regions = [(rel_rect_pixels(rule["rel_rect"], w, h), rule)
               for rule in policy.get("regions", [])
               if fnmatch.fnmatch(target_id, rule.get("target_glob", "**/*.png"))]
    # I5: 全命中记账 — 像素落入的每条区域规则都独立记账, 禁首命中即退出
    # (首命中会让同域后置规则成为死条款)。区域外像素记 default。
    counts = [0] * (len(regions) + 1)
    areas = [max(1, (x1 - x0) * (y1 - y0)) for (x0, y0, x1, y1), _ in regions]
    # I6: 方向性统计 — 每区域带符号通道和 (signed_mean_shift) 与
    # 朝 border 色投影的增长像素数 (coverage_growth, Ruling 509:
    # 亮发丝正增长 / 暗发丝负增长, 方向按 border.rgb 亮度定向)。
    growth_directions = [
        resolve_border_direction(rule.get("directional") or {}, target_id)
        if (rule.get("directional") or {}).get("type") == "coverage_growth" else 1
        for _rect, rule in regions
    ]
    signed_sums = [[0, 0, 0] for _ in regions]
    growth_counts = [0] * len(regions)
    shift_sums = [0, 0, 0]
    diff_rows = [bytearray(w * 4) for _ in range(h)]
    for y in range(h):
        for x in range(w):
            bi, ai = x * bch, x * ach
            signed = [arows[y][ai + c] - brows[y][bi + c] for c in range(3)]
            delta = max(abs(d) for d in signed)
            max_signed = max(signed)
            for c in range(3):
                shift_sums[c] += signed[c]
            matched = [idx for idx, ((x0, y0, x1, y1), _rule) in enumerate(regions)
                       if x0 <= x < x1 and y0 <= y < y1]
            di = x * 4
            over = False
            if matched:
                for idx in matched:
                    rule = regions[idx][1]
                    if delta > rule["per_pixel_max_abs"]:
                        counts[idx] += 1
                        over = True
                    for c in range(3):
                        signed_sums[idx][c] += signed[c]
                    directional = rule.get("directional")
                    if (directional and directional["type"] == "coverage_growth"
                            and growth_projection(signed, growth_directions[idx])
                            >= directional["min_growth_delta"]):
                        growth_counts[idx] += 1
            elif delta > default["per_pixel_max_abs"]:
                counts[-1] += 1
                over = True
            if over:
                diff_rows[y][di:di + 4] = bytes([255, 0, 0, 255])
            else:
                diff_rows[y][di:di + 4] = bytes([brows[y][bi], brows[y][bi + 1], brows[y][bi + 2], 64])
    failures = []
    total = w * h
    if counts[-1] / total > default["max_fraction"]:
        failures.append({"region": "default", "fraction": counts[-1] / total,
                         "limit": default["max_fraction"]})
    for idx, (_rect, rule) in enumerate(regions):
        area = areas[idx]
        if counts[idx] / area > rule["max_fraction"]:
            failures.append({"region": rule["name"], "fraction": counts[idx] / area,
                             "limit": rule["max_fraction"]})
        directional = rule.get("directional")
        if not directional:
            continue
        if directional["type"] == "signed_mean_shift":
            # tint 偏向 = 带内系统性有符号偏移; 量化噪声零均值不触发。
            means = [s / area for s in signed_sums[idx]]
            if max(abs(m) for m in means) > directional["max_signed_mean_abs"]:
                failures.append({"region": rule["name"], "check": "signed_mean_shift",
                                 "signed_mean": means,
                                 "limit": directional["max_signed_mean_abs"]})
        elif directional["type"] == "coverage_growth":
            # sdf 尾部回摆 = actual 长出基线没有的覆盖率 (正向差)。
            fraction = growth_counts[idx] / area
            if fraction > directional["max_fraction"]:
                failures.append({"region": rule["name"], "check": "coverage_growth",
                                 "fraction": fraction,
                                 "limit": directional["max_fraction"]})
    mean_shift = [abs(s) / total for s in shift_sums]
    for check in policy.get("global_checks", []):
        if check["type"] == "mean_channel_shift" and max(mean_shift) > check["max_mean_abs_shift"]:
            failures.append({"region": check["name"], "mean_channel_shift": mean_shift,
                             "limit": check["max_mean_abs_shift"]})
    diff_png = str(Path(diff_dir) / target_id) if failures and diff_dir is not None else None
    return {"id": target_id, "status": "fail" if failures else "pass", "failures": failures,
            "diff_png": diff_png}, diff_rows, w, h


def main() -> int:
    ap = argparse.ArgumentParser()
    root = Path(__file__).resolve().parent
    ap.add_argument("--baseline", type=Path, default=root / "baselines")
    ap.add_argument("--actual", type=Path, default=root / "actual")
    ap.add_argument("--diff", type=Path, default=root / "diff",
                    help="比对失败时 diff PNG 的输出目录, 与基线目录分离")
    ap.add_argument("--policy", type=Path, default=root / "tolerance_policy.json")
    ap.add_argument("--report", type=Path, default=root / "golden_report.json")
    ap.add_argument("--calibrate", action="store_true",
                    help="基线标定首跑: 零基线时打印待标定清单; 纯色图仍判红，已有基线照常比对")
    args = ap.parse_args()
    policy = json.loads(args.policy.read_text(encoding="utf-8"))
    results, failures, missing, missing_baseline = [], [], [], []
    baselines = sorted(args.baseline.rglob("*.png"))
    actuals = sorted(args.actual.rglob("*.png")) if args.actual.is_dir() else []
    # 在零基线与标定的早退之前检查全部 actual。纯色图即使已有同色基线，
    # 或尚无对应基线，也必须单独判红；不使用亮度阈值、容差或场景豁免。
    single_colors = {}
    for actual_png in actuals:
        color = single_color_png(actual_png)
        if color is not None:
            target_id = actual_png.relative_to(args.actual).as_posix()
            single_colors[target_id] = {
                "id": target_id, "status": "single_color", "color": color,
            }
    single_color_ids = list(single_colors)
    # verify-2 D2 零基线守卫: 基线目录为空时旧实现 total 0 → exit 0,
    # 撤 continue-on-error 后金像门在标定前恒绿。零基线一律判红,
    # 只有显式 --calibrate (控制器标定首跑) 放行并打印标定清单。
    if not baselines:
        inventory = [p.relative_to(args.actual).as_posix() for p in actuals]
        if args.calibrate:
            report = {"status": "calibration", "total": len(inventory),
                      "calibration_targets": inventory,
                      "failures": single_color_ids, "missing_actual": [],
                      "single_color": single_color_ids,
                      "results": list(single_colors.values())}
            args.report.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
            print(json.dumps({"status": "calibration",
                              "calibration_targets": inventory,
                              "single_color": single_color_ids}, ensure_ascii=False))
            return 1 if single_color_ids else 0
        report = {"status": "no_baselines", "total": 0,
                  "failures": single_color_ids, "missing_actual": [],
                  "single_color": single_color_ids,
                  "results": list(single_colors.values())}
        args.report.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
        print(json.dumps({"status": "no_baselines", "total": 0,
                          "single_color": single_color_ids,
                          "hint": "基线为空判红; 标定首跑用 --calibrate 显式放行"},
                         ensure_ascii=False))
        return 1
    for baseline in baselines:
        target_id = baseline.relative_to(args.baseline).as_posix()
        actual = args.actual / target_id
        if not actual.is_file():
            missing.append(target_id)
            results.append({"id": target_id, "status": "missing_actual"})
            continue
        if target_id in single_colors:
            failures.append(target_id)
            results.append(single_colors[target_id])
            continue
        outcome, diff_rows, w, h = compare_pair(baseline, actual, policy, target_id,
                                                diff_dir=args.diff)
        if outcome["status"] != "pass":
            failures.append(target_id)
            if diff_rows is not None and outcome["diff_png"] is not None:
                write_png_rgba(Path(outcome["diff_png"]), w, h, diff_rows, 4)
        results.append(outcome)
    # 反向枚举 actual 目录: CI 拍出截图但基线目录没有对应文件时,
    # 旧实现只正向遍历 baselines, 这类截图完全不出现在报告里, 静默通过。
    # 这里单列 missing_baseline 一类并计入失败, 使比较退出码非零。
    baseline_ids = {p.relative_to(args.baseline).as_posix() for p in baselines}
    for actual_png in actuals:
        target_id = actual_png.relative_to(args.actual).as_posix()
        if target_id not in baseline_ids:
            missing_baseline.append(target_id)
            if target_id in single_colors:
                failures.append(target_id)
                results.append(dict(single_colors[target_id], missing_baseline=True))
            else:
                results.append({"id": target_id, "status": "missing_baseline"})
    report = {"status": "calibration" if args.calibrate else "compare",
              "total": len(results), "failures": failures,
              "missing_actual": missing, "missing_baseline": missing_baseline,
              "single_color": single_color_ids,
              "results": results}
    args.report.write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({"total": len(results), "failed": len(failures),
                      "missing": len(missing),
                      "single_color": single_color_ids,
                      "missing_baseline": len(missing_baseline)}, ensure_ascii=False))
    return 1 if failures or missing or missing_baseline else 0


if __name__ == "__main__":
    sys.exit(main())
