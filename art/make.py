#!/usr/bin/env python3
"""Writes icon-a.svg, icon-b.svg, banner.svg and sheet.html. Then: node art/render.js

panels/*.txt are draw lists recorded from the mod's own drawing code (map::paint and
the HUD), in GUI pixels: f x y w h argb / q 4*(x y) argb / t x y scale argb text.
Text becomes outlines: Outfit Bold and JetBrains Mono Bold, both SIL OFL 1.1.
Needs fontTools. Font files are found through OUTFIT and MONO.
"""
import math, os
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen

HERE = os.path.dirname(os.path.abspath(__file__))
OUTFIT = os.environ.get("OUTFIT", "Outfit-Bold.ttf")
MONO = os.environ.get("MONO", "/usr/share/fonts/truetype/jetbrains-mono/JetBrainsMono-Bold.ttf")

# The four colours: the menu's dark, its accent, and the two halves of the White arrow.
DARK, BLUE, WHITE, PALE = "#161618", "#3296DC", "#FFFFFF", "#8EC5E8"


class Font:
    def __init__(self, path):
        f = TTFont(path)
        self.glyphs, self.cmap = f.getGlyphSet(), f.getBestCmap()
        self.em = f["head"].unitsPerEm

    def text(self, text, x, y, size, fill, track=0.0, step=None):
        """Outlines with the baseline at y. Returns (svg, width)."""
        k, at, out = size / self.em, 0.0, []
        for ch in text:
            if ch == "\u2718":  # not in the font: a cross of our own
                out.append(f'<path transform="translate({x + at:.2f} {y:.2f}) scale({size / 1000:.5f})" d="M60-600 180-720 300-500 420-720 540-600 410-365 540-130 420-10 300-230 180-10 60-130 190-365Z"/>')
                at += step or size * 0.6
                continue
            if ord(ch) not in self.cmap:
                if ch == " ":
                    at += step or size * 0.25
                    continue
                raise SystemExit(f"no glyph for {ch!r}")
            name = self.cmap[ord(ch)]
            pen = SVGPathPen(self.glyphs)
            self.glyphs[name].draw(pen)
            out.append(f'<path transform="translate({x + at:.2f} {y:.2f}) scale({k:.5f} {-k:.5f})" d="{pen.getCommands()}"/>')
            at += step or self.glyphs[name].width * k + track
        return f'<g fill="{fill}">{"".join(out)}</g>', at


def svg(w, h, body):
    return f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">{body}</svg>\n'


def arrow(cx, cy, k, yaw=225, edge=0.6):
    """The mod's White map arrow (src/map/arrow.rs), k pixels to one of its units."""
    s, c = math.sin(math.radians(yaw)), math.cos(math.radians(yaw))
    # (sideways, ahead), shifted so the shape sits on its visual middle.
    tip, left, notch, right = [(u, v - 0.1) for u, v in [(0, 2.6), (-1.9, -1.9), (0, -0.8), (1.9, -1.9)]]

    def pts(shape):
        return " ".join(f"{cx + (u * c - v * s) * k:.1f},{cy + (u * s + v * c) * k:.1f}" for u, v in shape)

    return (
        f'<polygon points="{pts([tip, left, notch, right])}" fill="{DARK}" stroke="{DARK}" stroke-width="{2 * edge * k:.1f}" stroke-linejoin="round"/>'
        f'<polygon points="{pts([tip, left, notch])}" fill="{WHITE}"/>'
        f'<polygon points="{pts([tip, notch, right])}" fill="{PALE}"/>'
    )


def rect(x, y, w, h, fill, r=0):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{fill}"/>'


def eye_a():
    """A white eye; the iris is a small dungeon map with the arrow as its pupil."""
    lid = "M10 256 C104 112 178 82 256 82 S408 112 502 256 C408 400 334 430 256 430 S104 400 10 256Z"
    # Eight rooms round a dark middle cell, which holds the arrow.
    size, gap = 76, 22
    at = [256 - size * 1.5 - gap + i * (size + gap) for i in range(3)]
    def room(c, r, wide=1, tall=1):
        return rect(at[c], at[r], wide * size + (wide - 1) * gap, tall * size + (tall - 1) * gap, BLUE, 8)

    def door(c, r, down=False):  # to the room on the right, or below
        if down:
            return rect(at[c] + 26, at[r] + size - 1, 24, gap + 2, BLUE)
        return rect(at[c] + size - 1, at[r] + 26, gap + 2, 24, BLUE)

    # One long and one tall room, as a dungeon has; the rest are single.
    rooms = [room(0, 0, wide=2), room(2, 0), room(0, 1), room(2, 1, tall=2), room(0, 2), room(1, 2),
             door(1, 0), door(0, 2), door(1, 2), door(0, 0, True), door(2, 0, True)]
    return (
        f'<path d="{lid}" fill="{WHITE}"/><clipPath id="lid"><path d="{lid}"/></clipPath>'
        f'<g clip-path="url(#lid)"><circle cx="256" cy="256" r="166" fill="{DARK}"/>'
        f'<clipPath id="iris"><circle cx="256" cy="256" r="153"/></clipPath><g clip-path="url(#iris)">{"".join(rooms)}</g></g>'
        + arrow(256, 256, 28, edge=0.65)
    )


def eye_b():
    """A dark eye on the accent colour; four rooms and their doors are the iris."""
    lid = "M14 256 C112 116 184 92 256 92 S400 116 498 256 C400 396 328 420 256 420 S112 396 14 256Z"
    size, gap = 96, 24
    a, b = 256 - size - gap / 2, 256 + gap / 2
    rooms = [rect(x, y, size, size, BLUE, 12) for x in (a, b) for y in (a, b)]
    door = 32
    for y in (a, b):
        rooms.append(rect(256 - gap / 2 - 1, y + (size - door) / 2, gap + 2, door, BLUE))
    for x in (a, b):
        rooms.append(rect(x + (size - door) / 2, 256 - gap / 2 - 1, door, gap + 2, BLUE))
    return f'<path d="{lid}" fill="{DARK}"/>' + "".join(rooms) + arrow(256, 256, 34, edge=0.65)


def panel(name, mono, x, y, s):
    """One recorded panel with its corner at (x, y), s pixels to a GUI pixel."""
    def paint(argb):
        v = int(argb)
        return f'fill="#{v & 0xFFFFFF:06X}" fill-opacity="{(v >> 24) / 255:.3f}"'

    out = []
    for line in open(os.path.join(HERE, "panels", name + ".txt"), encoding="utf-8").read().splitlines():
        p = line.split("\t")
        if p[0] == "f":
            fx, fy, fw, fh = (float(n) * s for n in p[1:5])
            # A hair of overlap hides seams between neighbouring fills.
            grow = 0.4 if int(p[5]) >> 24 == 255 else 0
            out.append(f'<rect x="{x + fx:.2f}" y="{y + fy:.2f}" width="{fw + grow:.2f}" height="{fh + grow:.2f}" {paint(p[5])}/>')
        elif p[0] == "q":
            n = [float(v) for v in p[1:9]]
            pts = " ".join(f"{x + n[i] * s:.2f},{y + n[i + 1] * s:.2f}" for i in range(0, 8, 2))
            out.append(f'<polygon points="{pts}" {paint(p[9])}/>')
        elif p[0] == "t":
            tx, ty, k = float(p[1]), float(p[2]), float(p[3])
            v = int(p[4])
            colour, size = f"#{v & 0xFFFFFF:06X}", 10 * k * s
            for dx, fill in ((k * s, "#101014"), (0, colour)):  # the text shadow, then the text
                g, _ = mono.text(p[5], x + tx * s + dx, y + (ty + 7.2 * k) * s + dx, size, fill, step=6 * k * s)
                out.append(g)
    return "".join(out)


def banner():
    title, mono = Font(OUTFIT), Font(MONO)
    w, h = 1600, 640
    out = [rect(0, 0, w, h, DARK)]
    out.append(f'<g transform="translate(42 118) scale(0.79)">{eye_a()}</g>')
    for i, word in enumerate(["Odin", "Port"]):
        g, _ = title.text(word, 482, 250 + i * 186, 220, WHITE if i == 0 else BLUE, track=-2)
        out.append(g)
    g, width = title.text("One eye on the dungeon", 488, 536, 56, WHITE)
    out.append(g)
    print(f"tagline ends at {488 + width:.0f}")
    # The map and the score boxes share a right edge and a width.
    wide = 117 * 3.4
    right = 1548
    out.append(rect(right - wide, 40, wide, wide, "#101014"))
    out.append(panel("map", mono, right - wide, 40, wide / 93))
    out.append(rect(right - wide, 40 + wide + 26, wide, 40 * 3.4, "#24242A"))
    out.append(panel("score", mono, right - wide, 40 + wide + 26, 3.4))
    return svg(w, h, "".join(out))


def write(name, text):
    with open(os.path.join(HERE, name), "w", encoding="utf-8") as f:
        f.write(text)


write("icon-a.svg", svg(512, 512, rect(0, 0, 512, 512, DARK) + eye_a()))
write("icon-b.svg", svg(512, 512, rect(0, 0, 512, 512, BLUE) + eye_b()))
write("banner.svg", banner())
