#!/usr/bin/env python3
from pathlib import Path
import re

def tokens(css, selector):
    block = re.search(rf"{re.escape(selector)}\s*\{{([^}}]+)}}", css).group(1)
    return dict(re.findall(r"--([a-z-]+):\s*([^;]+);", block))

def color(palette, name):
    value = palette[name]
    reference = re.fullmatch(r"var\(--([a-z-]+)\)", value)
    return color(palette, reference.group(1)) if reference else value

def luminance(hex_color):
    rgb = (int(hex_color[i:i+2], 16) / 255 for i in (1, 3, 5))
    linear = (v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4 for v in rgb)
    return sum(weight * v for weight, v in zip((0.2126, 0.7152, 0.0722), linear))

def ratio(a, b):
    lower, upper = sorted((luminance(a), luminance(b)))
    return (upper + 0.05) / (lower + 0.05)

css = (Path(__file__).resolve().parents[1] / "src/obsidian.css").read_text()
light = tokens(css, ":root")
dark = light | tokens(css, ":root[data-theme='dark']")
expected = {
    "light": {
        "background": "#fafafa", "sidebar": "#f4f4f5", "card": "#ffffff",
        "border": "#d4d4d8", "foreground": "#18181b", "muted-foreground": "#52525b",
        "primary": "#27272a", "selected": "#e4e4e7",
    },
    "dark": {
        "background": "#09090b", "sidebar": "#111113", "card": "#18181b",
        "border": "#27272a", "foreground": "#fafafa", "muted-foreground": "#a1a1aa",
        "primary": "#d4d4d8", "selected": "#27272a",
    },
}
for mode, palette in (("light", light), ("dark", dark)):
    for name, desired in expected[mode].items():
        assert color(palette, name) == desired, (mode, name)
    for selected_state in ("accent", "tab-active-background"):
        assert color(palette, selected_state) == expected[mode]["selected"]

surfaces = ("background", "sidebar", "toolbar", "card", "featured", "selected")
for mode, palette in (("light", light), ("dark", dark)):
    print(mode.title())
    for token, threshold in (("foreground", 4.5), ("muted-foreground", 4.5), ("accent-foreground", 4.5), ("ring", 3)):
        worst, minimum = min(
            (
                (surface, ratio(color(palette, token), color(palette, surface)))
                for surface in surfaces
            ),
            key=lambda pair: pair[1],
        )
        assert minimum >= threshold, (token, worst, minimum)
        print(f"  {token}: {minimum:.2f}:1 against {worst}")
    for fill in ("primary", "primary-hover"):
        contrast = ratio(color(palette, "primary-foreground"), color(palette, fill))
        assert contrast >= 4.5
        print(f"  Button label against {fill}: {contrast:.2f}:1")
    indicator = ratio(color(palette, "primary"), color(palette, "selected"))
    assert indicator >= 3
    print(f"  Selection marker against selected fill: {indicator:.2f}:1")
