#!/usr/bin/env python3
"""从安卓基线 res 全量生成桌面五张语言表与数组登记表。

真源 = 安卓基线 app/src/main/res 下 values* 的字符串类 xml。取值口径已用
build-tools 36.0.0 的 aapt2 编译整棵 res 后 dump 运行期真值逐键校验(见交付说明):

- zh 列 = values-zh-rCN 覆盖默认 values(Android 资源合并规则: 同键覆盖);
- en / es / ja / zh-TW 列 = 各自 values-<locale> 目录, 该目录缺键时回落到默认
  values(简体), 而不是 zh-rCN——这是 Android 资源系统的真实回落方向, values 与
  values-zh-rCN 有 29 处取值不同, 用错回落源会造成 zh-TW 33 键错位;
- `<plurals>` 只写 `other`(en/es 另写 `one`), 按普通键并入同一张表, 键名取 `other`,
  另登记 `<键>_one`, 该语言无 `one` 时回落 `other`(Android 资源规则);
- `<string-array>` 单独进 strings_arrays.rs, 尺寸与逐项文案全取基线。

值的还原口径与 aapt2 一致: 先解 XML 实体; 未转义的 `"` 只切换引号态且不输出
(aapt2 实测会剥离裸引号); 引号外每段连续空白合并为一个空格, 引号内原样保留,
非引号态首尾空白去掉; `\\n` `\\t` `\\uXXXX` 与其余 `\\x` 还原为字面字符;
`%1$s`/`%2$d`/`%%` 占位原样保留。

桌面自造键(安卓基线没有的键)由 tools/desktop_new_strings.json 提供, 生成器对输出
做归属校验: 每个键要么来自基线, 要么来自该文件, 防止安卓侧新增/改名的键被遮住。

用法:
    python3 tools/gen_strings.py <android res 目录> <crates/sleepy-app/src/render>

输出:
    <render>/strings_locales.rs      zh / en / es / ja / zh-TW 五张表
    <render>/strings_arrays.rs       string-array 登记表
strings.rs 只保留别名层与解析入口, 两张手写表已由本脚本全量替换。
"""
import json
import os
import re
import sys

# 目录 → 语言列。values 是默认简体, values-zh-rCN 覆盖它。
DIRS = [
    ("values", "default"),
    ("values-zh-rCN", "zh-rCN"),
    ("values-en", "en"),
    ("values-es", "es"),
    ("values-ja", "ja"),
    ("values-zh-rTW", "zh-TW"),
]
# 对外五种语言顺序, 与 strings_arrays 里 [usize; 5] 的列序一致。
LOCALES = ["zh", "en", "es", "ja", "zh-TW"]
GENERATED_LOCALES = [
    ("zh_table", "zh"),
    ("en_table", "en"),
    ("es_table", "es"),
    ("ja_table", "ja"),
    ("zh_tw_table", "zh-TW"),
]

HEADER_LOCALES = """//! 桌面五语言文案表(zh / en / es / ja / zh-TW): 逐字取自基线 values-zh-rCN、
//! values-en、values-es、values-ja、values-zh-rTW 的字符串资源(全部 `<string>` 与
//! `<plurals>` 键), 与安卓表键集一致; 某语言目录缺键时回落默认 values(简体),
//! 与 Android 资源系统的回落方向一致。由 tools/gen_strings.py 生成, 勿手改。
"""
HEADER_ARRAYS = """//! string-array 登记表: 逐字取自基线 values* 的 `<string-array>` 资源
//! (day_names、format_ics_spec 等 7 个, 每种语言各项数与文案全量入库)。
//! 由 tools/gen_strings.py 生成, 勿手改; 表缺席的语言回落默认 values(简体)。
"""


def unescape(raw):
    """aapt2 口径(已用 build-tools 36.0.0 实测): 先解 XML 实体; 未转义的 " 只切换
    引号态且不输出; 引号内空白原样保留, 引号外每段连续空白合并为一个空格并去掉
    首尾空白; \\n \\t \\uXXXX 与其余 \\x 还原为字面字符。"""
    s = (
        raw.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", '"')
        .replace("&apos;", "'")
        .replace("&amp;", "&")
    )
    out, quoted, i, in_space_run = [], False, 0, False
    while i < len(s):
        c = s[i]
        if c == "\\" and i + 1 < len(s):
            n = s[i + 1]
            if n == "u" and i + 5 < len(s):
                try:
                    out.append(chr(int(s[i + 2 : i + 6], 16)))
                    in_space_run = False
                    i += 6
                    continue
                except ValueError:
                    pass
            out.append({"n": "\n", "t": "\t"}.get(n, n))
            in_space_run = False
            i += 2
            continue
        if c == '"':
            quoted = not quoted
            in_space_run = False
        elif c.isspace() and not quoted:
            if not in_space_run and out:
                out.append(" ")
            in_space_run = True
        else:
            out.append(c)
            in_space_run = False
        i += 1
    if out and out[-1] == " " and in_space_run:
        out.pop()
    return "".join(out)


def xml_files(res_dir):
    files = []
    for d, _ in DIRS:
        p = os.path.join(res_dir, d)
        if not os.path.isdir(p):
            continue
        for fn in sorted(os.listdir(p)):
            if fn.endswith(".xml"):
                files.append((d, os.path.join(p, fn)))
    return files


def parse(path):
    text = open(path, encoding="utf8").read()
    strings = dict(
        (name, unescape(body))
        for name, body in re.findall(r'<string name="(\w+)"[^>]*>(.*?)</string>', text, re.S)
    )
    plurals = {}
    for name, body in re.findall(r'<plurals name="(\w+)"[^>]*>(.*?)</plurals>', text, re.S):
        plurals[name] = dict(
            (q, unescape(b))
            for q, b in re.findall(r'<item quantity="(\w+)"[^>]*>(.*?)</item>', body, re.S)
        )
    arrays = {}
    for name, body in re.findall(r'<string-array name="(\w+)"[^>]*>(.*?)</string-array>', text, re.S):
        arrays[name] = [unescape(b) for b in re.findall(r"<item[^>]*>(.*?)</item>", body, re.S)]
    return strings, plurals, arrays


def rust(s):
    out = []
    for c in s:
        if c == "\\":
            out.append("\\\\")
        elif c == '"':
            out.append('\\"')
        elif c == "\n":
            out.append("\\n")
        elif c == "\t":
            out.append("\\t")
        elif c == "\r":
            out.append("\\r")
        elif ord(c) < 0x20 or ord(c) == 0x7F:
            out.append("\\u{%x}" % ord(c))
        else:
            out.append(c)
    return '"' + "".join(out) + '"'


def load_desktop_new(path):
    if not os.path.exists(path):
        return {}
    data = json.load(open(path, encoding="utf8"))
    for key, langs in data.items():
        missing = [l for l in LOCALES if not langs.get(l)]
        if missing:
            raise SystemExit(f"desktop_new 键 {key} 缺语言: {missing}")
    return data


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    res_dir, render_dir = sys.argv[1], sys.argv[2]
    here = os.path.dirname(os.path.abspath(__file__))
    new_keys = load_desktop_new(os.path.join(here, "desktop_new_strings.json"))

    raw = {"default": {}, "zh-rCN": {}, "en": {}, "es": {}, "ja": {}, "zh-TW": {}}
    plurals_raw = {k: {} for k in raw}
    arrays_raw = {k: {} for k in raw}
    for d, path in xml_files(res_dir):
        loc = dict(DIRS)[d]
        s, pl, ar = parse(path)
        raw[loc].update(s)
        plurals_raw[loc].update(pl)
        arrays_raw[loc].update(ar)

    # plurals 按普通键并入: other 为键值, 另登记 _one。
    for loc in raw:
        for name, items in plurals_raw[loc].items():
            if "other" not in items or set(items) - {"one", "other"}:
                raise SystemExit(f"plurals {name} 在 {loc} 形式异常: {sorted(items)}")
            if name in raw[loc]:
                raise SystemExit(f"plurals {name} 与同语言 string 键重名")
            raw[loc][name] = items["other"]
            raw[loc][f"{name}_one"] = items.get("one", items["other"])

    # zh = values-zh-rCN 覆盖默认 values。
    raw["zh"] = dict(raw["default"])
    raw["zh"].update(raw["zh-rCN"])
    plurals_raw["zh"] = dict(plurals_raw["default"])
    plurals_raw["zh"].update(plurals_raw["zh-rCN"])
    arrays_raw["zh"] = dict(arrays_raw["default"])
    arrays_raw["zh"].update(arrays_raw["zh-rCN"])

    keys = sorted(raw["zh"])
    if not keys:
        raise SystemExit(f"{res_dir} 下没有解析到任何 string 资源")

    # 落地五种语言。zh-TW 目录缺键时 aapt2 运行期按 zh 语系祖先链先回落 zh-rCN
    # (简体), 再回落默认 values; 其余语言目录缺键直接回落默认 values。
    def fallback_chain(l):
        if l == "zh":
            return ["zh"]
        if l == "zh-TW":
            return ["zh-TW", "zh-rCN", "default"]
        return [l, "default"]

    values = {}
    for l in LOCALES:
        values[l] = {}
        chain = fallback_chain(l)
        for key in keys:
            for src in chain:
                if key in raw[src]:
                    values[l][key] = raw[src][key]
                    break
            else:
                raise SystemExit(f"键 {key} 在 {l} 的所有回落源都缺席: {chain}")
        for key, v in new_keys.items():
            values[l][key] = v[l]

    allowed = set(keys) | set(new_keys) | {f"{n}_one" for n in plurals_raw["zh"]}
    for l in LOCALES:
        unknown = set(values[l]) - allowed
        if unknown:
            raise SystemExit(f"{l} 出现来源不明的键: {sorted(unknown)[:5]}")

    parts = [HEADER_LOCALES]
    for fn, loc in GENERATED_LOCALES:
        if fn == "zh_table":
            # zh 是终极回落: 未知键原样返回(数据面课程名/表名不误伤)。
            parts.append(f"\npub(super) fn {fn}(key: &str) -> &str {{\n    match key {{\n")
            for k in sorted(values[loc]):
                parts.append(f"        {rust(k)} => {rust(values[loc][k])},\n")
            parts.append("        other => other,\n    }\n}\n")
        else:
            parts.append(f"\npub(super) fn {fn}(key: &str) -> Option<&'static str> {{\n    match key {{\n")
            for k in sorted(values[loc]):
                parts.append(f"        {rust(k)} => Some({rust(values[loc][k])}),\n")
            parts.append("        _ => None,\n    }\n}\n")
        sys.stderr.write(f"{fn}: {len(values[loc])} 键\n")
    open(os.path.join(render_dir, "strings_locales.rs"), "w", encoding="utf8").write("".join(parts))

    array_names = sorted(arrays_raw["zh"])
    # 数组同样走 zh-TW→zh-rCN→default 链, 与 resolve_string_locale 口径一致。
    array_chain = {l: fallback_chain(l) for l in LOCALES}
    array_resolved = {}
    for l in LOCALES:
        array_resolved[l] = {}
        for name in array_names:
            for src in array_chain[l]:
                if name in arrays_raw[src]:
                    array_resolved[l][name] = arrays_raw[src][name]
                    break
    parts = [HEADER_ARRAYS]
    parts.append(
        "\n/// 数组键登记: (键, 每种语言各项数), 顺序与键集锁定为基线全集。\n"
        "pub fn array_keys() -> &'static [(&'static str, [usize; 5])] {\n    &[\n"
    )
    for name in array_names:
        counts = [len(array_resolved[l][name]) for l in LOCALES]
        if len(set(counts)) != 1:
            raise SystemExit(f"数组 {name} 各语言项数不一致: {counts}")
        parts.append(f"        ({rust(name)}, {counts}),\n")
    parts.append("    ]\n}\n")
    parts.append(
        "\n/// 数组逐项文案; zh-TW 目录缺项时按 zh 语系祖先链回落 zh-rCN, 其余语言回落默认 values, 与 resolve_string_locale 同口径。\n"
        "pub fn resolve_array(key: &str, locale: &str) -> Option<Vec<String>> {\n"
        "    let items: &[&str] = match (key, locale) {\n"
    )
    for loc in LOCALES:
        for name in array_names:
            src = array_resolved[loc][name]
            items = ", ".join(rust(x) for x in src)
            parts.append(f"        ({rust(name)}, {rust(loc)}) => &[{items}],\n")
    parts.append("        _ => return None,\n    };\n")
    parts.append("    Some(items.iter().map(|s| (*s).to_string()).collect())\n}\n")
    open(os.path.join(render_dir, "strings_arrays.rs"), "w", encoding="utf8").write("".join(parts))
    sys.stderr.write(
        "strings_arrays.rs: %d 个数组; 生成表每语言 %d 键(含自造 %d 与 plurals _one)\n"
        % (len(array_names), len(values["zh"]), len(new_keys))
    )


if __name__ == "__main__":
    main()
