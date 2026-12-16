#!/usr/bin/env python3
"""Generate the Sources icon set from its editable vector shapes.

Run with Python 3 and Inkscape on PATH. Existing filenames remain the
interface used by LG's input classes. Portal TV keeps its product logo.
"""
from pathlib import Path
import subprocess
import tempfile

OUT = Path(__file__).resolve().parents[1] / "app/public/icons/inputs"
SIZE = 256
INK = "#8b929e"


def path(d):
    return f'<path d="{d}"/>'


def box(x, y, w, h, radius=1.5):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{radius}"/>'


def circle(x, y, radius, solid=False):
    fill = ' fill="currentColor" stroke="none"' if solid else ""
    return f'<circle cx="{x}" cy="{y}" r="{radius}"{fill}/>'


def dots(xs, y):
    return "".join(circle(x, y, .85, True) for x in xs)


def display(with_stand=True):
    return box(3, 5, 18, 13) + (path("M9 21H15") if with_stand else "")


def hdmi(y=8):
    return path(f"M5 {y}H19Q21 {y} 21 {y+2}V{y+5}L18 {y+8}H6L3 {y+5}V{y+2}Q3 {y} 5 {y}Z M7 {y+3.8}H17")


def plug(label):
    return box(11, 5, 6, 7, 1.3) + path("M17 8.5H21 M11 8.5H7A4 4 0 0 0 7 16.5H10") + label


DISC = circle(12, 12, 8.75) + circle(12, 12, 2.35) + path("M15.3 7.6L16.4 6.5")
PLAYER = box(3, 7, 18, 10) + path("M6 18.5V20 M18 18.5V20 M6 12H13") + dots([16, 18.5], 12)
ICONS = {
    "hdmigeneric": hdmi(),
    "HDMI_sub": hdmi(3.5) + path("M12 12V16 M5 16H19 M5 16V19 M12 16V19 M19 16V19") + dots([5, 12, 19], 21),
    "antenna": box(11, 5, 6, 7) + path("M17 7H21 M17 10H21 M11 8.5H7A4 4 0 0 0 7 16.5H14"),
    "av": plug(path("M13.5 16L17 19.5 M17 16L13.5 19.5") + dots([19.6], 18)),
    "component": plug(dots([12.5, 15.2, 17.9, 20.6], 17.5)),
    "bluray": box(3, 7, 18, 10) + circle(8, 12, 2.8) + path("M13.5 11H18 M13.5 13.5H17"),
    "camera": path("M5 7.5H8L9.5 5H14.5L16 7.5H19A2 2 0 0 1 21 9.5V18A2 2 0 0 1 19 20H5A2 2 0 0 1 3 18V9.5A2 2 0 0 1 5 7.5Z") + circle(12, 13.5, 3.65),
    "dlna": box(4.5, 5, 15, 12) + path("M3 20H21 M10.3 8.5L14.5 11L10.3 13.5Z"),
    "dvd": DISC,
    "gameconsole": path("M8.5 7H15.5Q18.7 7 19.6 10.2L21 15.1Q21.6 18.3 19 18.3Q17.7 18.3 15.4 15.5H8.6Q6.3 18.3 5 18.3Q2.4 18.3 3 15.1L4.4 10.2Q5.3 7 8.5 7Z M6.7 11.8H10.3 M8.5 10V13.6") + dots([15.7, 18], 11.7),
    "hometheater": box(6, 2.75, 12, 18.5) + circle(12, 7.5, 1.6) + circle(12, 15.25, 3.2),
    "inputhub": "".join(circle(12, y, 1.22, True) for y in (5.5, 12, 18.5)),
    "mediaServer": path("M6 13.5H5a3.5 3.5 0 0 1-.2-7A5.4 5.4 0 0 1 15 6a4.1 4.1 0 0 1 5.5 4.3") + box(7, 12, 14, 7) + path("M10 15.5H15") + dots([18], 15.5),
    "mobile": box(6.5, 2.5, 11, 19) + path("M7 6H17 M7 17.8H17"),
    "pc": box(4, 5, 16, 12) + path("M2.75 20H21.25"),
    "satellite": path("M3.5 10H20.5A8.5 8.5 0 0 1 3.5 10Z M12 10V5 M12 5L7 10 M12 5L17 10 M10 21H14") + circle(12, 4, .95, True),
    "scart": path("M5 7H19Q21 7 21 9V13L17 17H5Q3 17 3 15V9Q3 7 5 7Z") + dots([7, 10.3, 13.7, 17], 10) + dots([7, 10.3, 13.7, 17], 14),
    "screenshare": path("M13 17H5Q3 17 3 15V7Q3 5 5 5H19Q21 5 21 7V8 M7 20H12") + box(15, 10.5, 6, 10),
    "settopbox": PLAYER,
    "streamingbox": PLAYER,
    "sound": path("M3 9H7L12.5 5V19L7 15H3Z M16 8Q20 12 16 16 M18.2 5.5Q24 12 18.2 18.5"),
    "tv": display(),
    "usb-port": path("M3.5 12H19 M7 12L11 7H15 M9 12L13 17H16 M18 10L20.3 12L18 14") + circle(3.5, 12, 1.3, True) + circle(15.7, 7, 1.2, True) + box(16, 16, 2, 2, .3),
    "usb": box(8.5, 6.5, 12.5, 11) + path("M8.5 8.6H3V15.4H8.5 M5.6 10V10.8 M5.6 13.2V14"),
    "vcr": box(3, 6, 18, 12) + box(6, 9, 12, 6, 3) + dots([9, 15], 12),
}
for n in range(1, 5):
    ICONS[f"HDMI_{n}"] = hdmi(6) + dots([12 + (i - (n-1)/2)*3 for i in range(n)], 18)


def svg(mark):
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="-3 -3 30 30" '
        f'width="{SIZE}" height="{SIZE}" color="{INK}" fill="none" stroke="currentColor" '
        f'stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">{mark}</svg>'
    )


def generate(output):
    with tempfile.TemporaryDirectory() as folder:
        tmp = Path(folder)
        names = []
        for name, mark in sorted(ICONS.items()):
            f = tmp / f"{name}.svg"
            f.write_text(svg(mark), encoding="utf-8")
            names.append(str(f))
        subprocess.run(
            ["inkscape", "--export-type=png", "--export-background-opacity=0", *names],
            check=True,
        )
        for name in ICONS:
            (output / f"{name}.png").write_bytes((tmp / f"{name}.png").read_bytes())


if __name__ == "__main__":
    generate(OUT)
