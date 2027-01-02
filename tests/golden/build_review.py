#!/usr/bin/env python3
"""Bundle representative desktop renders and Android reference screenshots."""

import argparse
from html import escape
from pathlib import Path
from shutil import copyfile


SCENES = (
    ("课表 · 单栏", "shell/single_pane/schedule", "02-schedule-grid.png"),
    ("今日 · 单栏", "shell/single_pane/today", "03-today.png"),
    ("课表管理 · 单栏", "shell/single_pane/manage", "09-manage.png"),
    ("我的 · 单栏", "shell/single_pane/mine", "04-mine.png"),
    ("课表 · 双栏", "shell/dual_pane/schedule", "33-tablet.png"),
    ("今日课程小窗", "widget/today/standard", "widget-today.png"),
    ("最近两天小窗", "widget/two_day/standard", "widget-twoday.png"),
    ("本周列表小窗", "widget/week_list/standard", "widget-weeklist.png"),
    ("本周周视图小窗", "widget/week_view/standard", "widget-weekview.png"),
    ("本周网格小窗", "widget/week_grid/standard", "widget-weekgrid.png"),
)

DESKTOP_THEMES = (
    ("经典浅色", "classic_light"),
    ("经典深色", "classic_dark"),
    ("玻璃浅色", "glass_light"),
    ("玻璃深色", "glass_dark"),
)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("desktop", type=Path)
    parser.add_argument("android", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("desktop_sha")
    parser.add_argument("android_sha")
    args = parser.parse_args()

    sections = []
    for title, desktop_dir, android_name in SCENES:
        desktop_shots = [
            (f"桌面 {theme}", "desktop", args.desktop, f"{desktop_dir}/{filename}.png")
            for theme, filename in DESKTOP_THEMES
        ]
        shots = [("Android v1.1.0", "android", args.android, android_name), *desktop_shots]
        figures = []
        for label, platform, source, name in shots:
            relative = Path(platform) / name
            destination = args.output / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            copyfile(source / name, destination)
            url = escape(relative.as_posix())
            caption = escape(label)
            figures.append(
                f'<figure><a href="{url}"><img src="{url}" alt="{caption}" loading="lazy"></a>'
                f"<figcaption>{caption}</figcaption></figure>"
            )
        sections.append(f'<section><h2>{escape(title)}</h2><div>{"".join(figures)}</div></section>')

    (args.output / "index.html").write_text(
        '<!doctype html><html lang="zh-CN"><meta charset="utf-8">'
        '<meta name="viewport" content="width=device-width, initial-scale=1">'
        '<title>Sleepy 桌面截图对照</title><style>'
        'body{font:16px system-ui;margin:24px;color:#202124;background:#f6f7f9}'
        'section>div{display:grid;grid-template-columns:repeat(auto-fit,minmax(210px,1fr));gap:12px}'
        'figure{margin:0;padding:12px;background:white;border-radius:8px}'
        'img{display:block;width:100%;height:310px;object-fit:contain}'
        'figcaption{margin-top:8px;text-align:center}code{overflow-wrap:anywhere}'
        '</style><h1>Sleepy 桌面截图对照</h1>'
        f'<p>桌面 CI <code>{escape(args.desktop_sha)}</code><br>'
        f'Android v1.1.0 <code>{escape(args.android_sha)}</code></p>'
        '<p>两端使用各自的演示数据和分辨率。点击缩略图查看原图，用于核对布局与交互状态。</p>'
        + ''.join(sections) + '</html>',
        encoding="utf-8",
    )
    print(f"Screenshot review: {len(SCENES)} scenes, {len(SCENES) * (1 + len(DESKTOP_THEMES))} PNGs")


if __name__ == "__main__":
    main()
