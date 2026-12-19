#!/usr/bin/env python3
"""再生成 mod.rs 的固定度量表(REGULAR_ADVANCES / BOLD_ADVANCES)。

完整命令(仓库根执行;pip 走 tuna 镜像,遵守本机网络规则):
    python3 -m venv /tmp/glass4-fontenv
    /tmp/glass4-fontenv/bin/pip install -i https://pypi.tuna.tsinghua.edu.cn/simple fonttools==4.60.2
    /tmp/glass4-fontenv/bin/python crates/sleepy-glass/tests/vertical_common/gen_metrics.py

产物: 重写同目录 mod.rs 的两张表(表外框架代码不变,按锚点切片替换)。
口径: fontTools 读 crates/sleepy-app/assets/fonts/NotoSansSC-{Regular,Bold}.otf
的 hmtx,advance / head.unitsPerEm(upem=1000),Python float 格式化 %.6f
后加 f32 后缀(Rust 侧字面量按 f32 舍入)。字符集 = ASCII 字母数字 +
基线 PUNCT_CHARS(:926-931)+ VERT_FORM_MAP 值域 + 省略号 + 契约测试
课程名用字;子集缺字不入表,TableMeasure 按 FALLBACK_ADVANCE=1.0 兜底。
"""
import json
import re
from pathlib import Path

from fontTools.ttLib import TTFont

HERE = Path(__file__).resolve().parent
FONTS = HERE.parents[2] / "sleepy-app" / "assets" / "fonts"

charset = set()
charset |= {chr(c) for c in range(ord("A"), ord("Z") + 1)}
charset |= {chr(c) for c in range(ord("a"), ord("z") + 1)}
charset |= {chr(c) for c in range(ord("0"), ord("9") + 1)}
charset |= set("()（）〔〕【】《》〈〉「」『』[]{}—–～~…·・、，。：；！？”“’‘\"'/／｜|")
charset |= set("︵︶︹︺︻︼︽︾︿﹀﹁﹂﹃﹄︷︸︱︙")
charset |= {"　", "あ"}  # 全角空格/假名:tokenize 契约 else→CJK 路径用字
for name in [
    "高等数学", "大学英语", "线性代数", "体育", "马克思主义基本原理",
    "数据结构与算法", "程序设计基础", "大学物理", "思政", "概率论",
    "高数A", "英语II", "C语言", "Java程序设计", "毛概", "近代史",
    "军事理论", "心理健康教育", "创新创业基础", "Python", "Web开发",
    "A", "一", "上", "下", "实验", "理论", "课", "教室", "一号楼",
]:
    charset |= set(name)


def table_rows(otf: Path) -> str:
    f = TTFont(otf)
    upem = f["head"].unitsPerEm
    cmap, hmtx = f.getBestCmap(), f["hmtx"]
    rows = []
    for ch in sorted(charset):
        g = cmap.get(ord(ch))
        if g is None:
            continue  # 子集缺字 → FALLBACK_ADVANCE 兜底
        o = ord(ch)
        lit = "'\\u{%x}'" % o if o > 0x7E or o < 0x20 or ch in ("'", "\\") else "'%s'" % ch
        rows.append("    (%s, %.6ff32)," % (lit, hmtx[g][0] / upem))
    return "\n".join(rows)


def main() -> None:
    mod = HERE / "mod.rs"
    src = mod.read_text()
    for const, otf in [
        ("REGULAR_ADVANCES", FONTS / "NotoSansSC-Regular.otf"),
        ("BOLD_ADVANCES", FONTS / "NotoSansSC-Bold.otf"),
    ]:
        pat = re.compile(
            r"(pub const %s: &\[\(char, f32\)\] = &\[\n).*?(\n\];)" % const, re.S
        )
        src, n = pat.subn(lambda m: m.group(1) + table_rows(otf) + m.group(2), src)
        assert n == 1, const
    mod.write_text(src)
    print("rewrote", mod)


if __name__ == "__main__":
    main()
