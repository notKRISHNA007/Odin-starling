"""Draws the lists shots.rs wrote as pictures. Usage: shots.py <lists> <page folder>

MONOCRAFT is the font file (Monocraft, SIL OFL 1.1), a stand-in for the game's own font.
"""
import os, sys
from PIL import Image, ImageDraw, ImageFont
out, dest = sys.argv[1], sys.argv[2]
W, H, K, SS = 427, 240, 4, 2
Q = K * SS
mono = ImageFont.truetype(os.environ['MONOCRAFT'], 9, index=0)
# Narrow glyphs of our own, rows 0..7 (advance = width + 1).
NARROW = {
 '\u2714': '....#/....#/...#./#..#./.##../.#...', '\u2716': '#...#/##.##/.###./.###./##.##/#...#',
 '\u2718': '#...#/.#.#./..#../.#.#./#...#', '\u2726': '..#../..#../.###./#####/.###./..#../..#..',
 '!': '#/#/#/#/#/./#', ',': './././././#/#/#', '.': '././././././#', ':': './#/#/././#/#', ';': './#/#/././#/#/#',
 '|': '#/#/#/#/#/#/#', 'i': '#/./#/#/#/#/#', "'": '#/#', '`': '#./.#', 'l': '#./#./#./#./#./#./.#',
 'I': '###/.#./.#./.#./.#./.#./###', '[': '###/#../#../#../#../#../###', ']': '###/..#/..#/..#/..#/..#/###',
 't': '.#./###/.#./.#./.#./.#./..#', '"': '#.#/#.#', '(': '..##/.#../#.../#.../#.../.#../..##',
 ')': '##../..#./...#/...#/...#/..#./##..', '*': './#..#/.##./#..#', '<': '...#/..#./.#../#.../.#../..#./...#',
 '>': '#.../.#../..#./...#/..#./.#../#...', 'f': '..##/.#../####/.#../.#../.#../.#..',
 'k': '#.../#.../#..#/#.#./##../#.#./#..#', '{': '..##/.#../.#../#.../.#../.#../..##', '}': '##../..#./..#./...#/..#./..#./##..',
}
ADV = {' ': 4}
for c in "!,.:;|i": ADV[c] = 2
for c in "'`l": ADV[c] = 3
for c in "I[]t": ADV[c] = 4
for c in '"()*<>fk{}': ADV[c] = 5
for c in '@~': ADV[c] = 7
cache = {}
def glyph(ch):
    """Set pixels of a glyph, x from its left edge, y from the text's top."""
    if ch in cache: return cache[ch]
    if ch == ' ': pts = []
    elif ch in NARROW:
        pts = [(x, y) for y, row in enumerate(NARROW[ch].split('/')) for x, c in enumerate(row) if c == '#']
    else:
        m = Image.new('1', (24, 20), 0)
        ImageDraw.Draw(m).text((8, 12), ch, font=mono, fill=1, anchor='ls')
        box = m.getbbox()
        most = ADV.get(ch, 6) - 1
        # baseline is under row 6
        pts = [(x - box[0], y - 12 + 7) for y in range(20) for x in range(24) if m.getpixel((x, y)) and x - box[0] < most] if box else []
    cache[ch] = pts
    return pts
def rgba(c): return ((c >> 16) & 255, (c >> 8) & 255, c & 255, c >> 24)
def text(img, x, y, s, col, t, shadow):
    d = ImageDraw.Draw(img)
    passes = [(s, tuple(v // 4 for v in col[:3]) + (col[3],))] if shadow else []
    for off, fill in passes + [(0, col)]:
        at = x
        for ch in t:
            for gx, gy in glyph(ch):
                x0, y0 = (at + off + gx * s) * Q, (y + off + gy * s) * Q
                d.rectangle((round(x0), round(y0), round(x0 + s * Q) - 1, round(y0 + s * Q) - 1), fill=fill)
            at += ADV.get(ch, 6) * s
for name in ['hud', 'dungeon', 'solve', 'more', 'terminal']:
    g = Image.new('RGB', (1, 2))
    g.putpixel((0, 0), (0x16, 0x16, 0x18)); g.putpixel((0, 1), (0x1c, 0x32, 0x46))
    img = g.resize((W * Q, H * Q), Image.BILINEAR).convert('RGBA')
    for line in open(f'{out}/{name}.txt', encoding='utf-8').read().split('\n'):
        p = line.split('\t')
        if p[:5] == ['f', '0', '0', '427', '232']: p[4] = '240'
        if p[0] == 't':
            c = rgba(int(p[4]))
            layer = img if c[3] == 255 else None
            text(img, float(p[1]), float(p[2]), float(p[3]), c, p[5], p[6] == '1')
            continue
        if p[0] not in ('f', 'q'): continue
        if p[0] == 'f':
            x, y, w, h = [float(v) * Q for v in p[1:5]]
            if w <= 0 or h <= 0: continue
            pts = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
            c = rgba(int(p[5]))
        else:
            v = [float(n) * Q for n in p[1:9]]
            pts = [(v[i], v[i + 1]) for i in (0, 2, 4, 6)]
            c = rgba(int(p[9]))
        x0, y0 = max(0, int(min(a for a, b in pts))), max(0, int(min(b for a, b in pts)))
        x1, y1 = min(W * Q, int(max(a for a, b in pts)) + 1), min(H * Q, int(max(b for a, b in pts)) + 1)
        if x1 <= x0 or y1 <= y0: continue
        layer = Image.new('RGBA', (x1 - x0, y1 - y0), (0, 0, 0, 0))
        d = ImageDraw.Draw(layer)
        if p[0] == 'f':
            d.rectangle((round(x) - x0, round(y) - y0, round(x + w) - x0 - 1, round(y + h) - y0 - 1), fill=c)
        else:
            d.polygon([(a - x0, b - y0) for a, b in pts], fill=c)
        img.alpha_composite(layer, (x0, y0))
    note = 'Preview, drawn by the mod outside the game'
    s = 0.75
    text(img, W - 3 - sum(ADV.get(c, 6) for c in note) * s, H - 7, s, (150, 150, 158, 255), note, False)
    img = img.convert('RGB').resize((W * K, H * K), Image.BOX)
    img.save(f'{dest}/{name}.png', optimize=True)
    print(name, img.size, os.path.getsize(f'{dest}/{name}.png'))
