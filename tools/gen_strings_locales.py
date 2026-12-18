#!/usr/bin/env python3
"""从 Android values-{es,ja,zh-rTW}/strings.xml 生成桌面多语言表。

只收桌面 zh_table 已有的键(别名层映射后的基线规范键), 文案按 aapt2 运行期口径
还原转义; `%1$s`/`%%` 占位保持原样, 与既有 en 表同口径。
用法: python3 gen_strings_locales.py <desktop strings.rs> <android res> <out.rs>
"""
import re
import sys

src_rs, res, out = sys.argv[1:4]
rs = open(src_rs, encoding="utf8").read()
zh = rs[rs.index("fn zh_table"):]
zh_keys = set()
for m in re.finditer(r'^\s*((?:"[a-z0-9_]+"\s*\|?\s*)+)=>', zh, re.M):
    zh_keys.update(re.findall(r'"([a-z0-9_]+)"', m.group(1)))


def unescape(raw):
    """aapt2 StringBuilder 口径: 先解 XML 实体; 未转义的 " 切换引号态且不输出;
    引号外空白合并为单个空格并去首尾; \\n \\t \\uXXXX 与其余 \\x 还原为字面字符。"""
    s = (raw.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", '"')
         .replace("&apos;", "'").replace("&amp;", "&"))
    out, quoted, i = [], False, 0
    while i < len(s):
        c = s[i]
        if c == "\\" and i + 1 < len(s):
            n = s[i + 1]
            if n == "u" and i + 5 < len(s) + 0:
                try:
                    out.append(chr(int(s[i + 2:i + 6], 16)))
                    i += 6
                    continue
                except ValueError:
                    pass
            out.append({"n": "\n", "t": "\t"}.get(n, n))
            i += 2
            continue
        if c == '"':
            quoted = not quoted
        elif c.isspace() and not quoted:
            if out and out[-1] != " ":
                out.append(" ")
        else:
            out.append(c)
        i += 1
    if not quoted and out and out[-1] == " ":
        out.pop()
    return "".join(out)


def rust(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


parts = [
    "//! 桌面多语言表(es / ja / zh-TW): 逐字取自基线 values-es、values-ja、\n"
    "//! values-zh-rTW 的 strings.xml, 只收桌面中文表已有的键。\n"
    "//! 由 tools/gen_strings_locales.py 生成, 勿手改; 表缺席的键由调用方回落中文。\n"
]
for fn, d in (("es_table", "values-es"), ("ja_table", "values-ja"), ("zh_tw_table", "values-zh-rTW")):
    xml = open(f"{res}/{d}/strings.xml", encoding="utf8").read()
    vals = {}
    for name, body in re.findall(r'<string name="(\w+)"[^>]*>(.*?)</string>', xml, re.S):
        if name in zh_keys:
            vals[name] = unescape(body)
    parts.append(f"\npub(super) fn {fn}(key: &str) -> Option<&'static str> {{\n    match key {{\n")
    for k in sorted(vals):
        parts.append(f"        {rust(k)} => Some({rust(vals[k])}),\n")
    parts.append("        _ => None,\n    }\n}\n")
    print(fn, len(vals), file=sys.stderr)
open(out, "w", encoding="utf8").write("".join(parts))
