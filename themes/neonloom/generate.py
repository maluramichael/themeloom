"""Neonloom: a neon synthwave restyle of Royale, drawn from scratch.

Reads the bitmaps of a Royale style extracted with `themeloom extract` (for
sizes, frame counts and transparent masks only) and paints new artwork for
the window chrome, taskbar, start button, start menu panes, push buttons and
progress bar. Everything else keeps Royale's art, hue-shifted by `compose`.

    themeloom extract Royale.msstyles /tmp/royale
    uv run --with 'pillow>=13' generate.py /tmp/royale /tmp/neonloom-bitmaps
    themeloom compose Royale.msstyles Neonloom.msstyles --hue 285 \\
        --bitmaps /tmp/neonloom-bitmaps --ini neonloom.ini \\
        --name Neonloom --scheme-name Neon
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

MAGENTA_KEY = (255, 0, 255)
RED_KEY = (255, 0, 0)

# Palette
VOID = (10, 4, 20)
NIGHT = (18, 7, 36)
DUSK = (34, 13, 66)
PLUM = (58, 22, 112)
VIOLET = (139, 92, 246)
NEON_VIOLET = (177, 77, 255)
PINK = (255, 43, 214)
HOT = (255, 43, 138)
CYAN = (41, 231, 255)
ASH = (42, 36, 56)
ASH_DARK = (26, 22, 34)
ASH_LINE = (90, 82, 112)
WHITE = (255, 255, 255)

SS = 8  # supersampling for anti-aliased 32-bit parts


def mix(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def vgrad(stops, h):
    """Colors for rows 0..h-1 from [(pos 0..1, color), ...]."""
    out = []
    for y in range(h):
        p = y / max(1, h - 1)
        for (p0, c0), (p1, c1) in zip(stops, stops[1:]):
            if p0 <= p <= p1:
                out.append(mix(c0, c1, (p - p0) / max(1e-6, p1 - p0)))
                break
        else:
            out.append(stops[-1][1])
    return out


class Src:
    def __init__(self, root: Path):
        self.root = root
        self.meta = json.loads((root / "bitmaps.json").read_text())

    def img(self, name):
        return Image.open(self.root / "bitmaps" / f"{name}.png").convert("RGBA")

    def frames(self, name, n):
        im = self.img(name)
        h = im.height // n
        return [im.crop((0, i * h, im.width, (i + 1) * h)) for i in range(n)]


def stack(frames):
    w = frames[0].width
    out = Image.new("RGBA", (w, sum(f.height for f in frames)))
    y = 0
    for f in frames:
        out.paste(f, (0, y))
        y += f.height
    return out


def key_mask(im, key):
    px = im.load()
    return [[px[x, y][:3] == key for x in range(im.width)] for y in range(im.height)]


def apply_key(im, mask, key):
    """24-bit parts: transparent pixels become the key color, all opaque."""
    out = im.convert("RGB").convert("RGBA")
    px = out.load()
    for y, row in enumerate(mask):
        for x, k in enumerate(row):
            if k:
                px[x, y] = key + (255,)
    return out


def flatten(im, bg_rows):
    """Composite an RGBA image over per-row background colors, opaque result."""
    base = Image.new("RGBA", im.size)
    d = ImageDraw.Draw(base)
    for y, c in enumerate(bg_rows):
        d.line([(0, y), (im.width, y)], fill=c + (255,))
    return Image.alpha_composite(base, im)


def edge_pixels(inside):
    """(x, y) of inside pixels that touch outside or the image border."""
    h, w = len(inside), len(inside[0])
    out = []
    for y in range(h):
        for x in range(w):
            if not inside[y][x]:
                continue
            for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                nx, ny = x + dx, y + dy
                if not (0 <= nx < w and 0 <= ny < h) or not inside[ny][nx]:
                    out.append((x, y))
                    break
    return out


# ---------------------------------------------------------------- captions

CAPTION_ACTIVE = [(0, (92, 34, 170)), (0.5, (44, 14, 90)), (0.82, (24, 8, 50)), (1, (60, 12, 80))]
CAPTION_INACTIVE = [(0, (52, 46, 70)), (0.5, ASH), (1, ASH_DARK)]


def caption_rows(active, h):
    return vgrad(CAPTION_ACTIVE if active else CAPTION_INACTIVE, h)


def caption_bg_plain(active, h):
    """Caption gradient with gloss and scanlines."""
    out = []
    for y, c in enumerate(caption_rows(active, h)):
        if y < h * 0.45:
            c = mix(c, WHITE, 0.10 * (1 - y / (h * 0.45)))
        if y % 2 == 1:
            c = mix(c, VOID, 0.07)
        out.append(c)
    return out


def caption_bg(active, h):
    """Caption rows exactly as drawn, including the neon horizon."""
    out = caption_bg_plain(active, h)
    line = PINK if active else ASH_LINE
    for y, a in HORIZON[active]:
        out[h + y] = mix(out[h + y], line, a)
    return out


# Horizon line near the caption's lower edge: (row from bottom, strength).
HORIZON = {True: ((-3, 0.95), (-4, 0.3), (-5, 0.12)), False: ((-3, 0.6),)}


def outline_color(active, x, w, lm, rm):
    """The neon outline sweeps pink (left) -> violet -> cyan (right). The
    sweep sits in the fixed corners; stretched middles stay violet."""
    if not active:
        return ASH_LINE
    if x < lm:
        return mix(PINK, NEON_VIOLET, x / max(1, lm))
    if x >= w - rm:
        return mix(NEON_VIOLET, CYAN, (x - (w - rm) + 1) / max(1, rm))
    return NEON_VIOLET


def caption(src, name, left_margin, right_margin, horizon=True):
    out = []
    for i, f in enumerate(src.frames(name, 2)):
        active = i == 0
        mask = key_mask(f, MAGENTA_KEY)
        inside = [[not k for k in row] for row in mask]
        w, h = f.size
        rows = caption_rows(active, h)
        im = Image.new("RGBA", (w, h))
        px = im.load()
        bg = caption_bg(active, h) if horizon else caption_bg_plain(active, h)
        for y in range(h):
            for x in range(w):
                px[x, y] = bg[y] + (255,)
        # one continuous outline along the silhouette (not along the bottom,
        # where the caption meets the side frames)
        edge = []
        for y in range(h):
            for x in range(w):
                if not inside[y][x]:
                    continue
                for dx, dy in ((1, 0), (-1, 0), (0, -1)):
                    nx, ny = x + dx, y + dy
                    if not (0 <= nx < w and 0 <= ny) or not inside[ny][nx]:
                        edge.append((x, y))
                        break
        edge_set = set(edge)
        for x, y in edge:
            px[x, y] = outline_color(active, x, w, left_margin, right_margin) + (255,)
        # soft inner glow next to the outline
        for x, y in edge:
            for dx, dy in ((1, 0), (-1, 0), (0, 1)):
                q = (x + dx, y + dy)
                if 0 <= q[0] < w and 0 <= q[1] < h and inside[q[1]][q[0]] and q not in edge_set:
                    c = outline_color(active, q[0], w, left_margin, right_margin)
                    px[q] = mix(px[q][:3], c, 0.28 if active else 0.15) + (255,)
        out.append(apply_key(im, mask, MAGENTA_KEY))
    return stack(out)


def side_frame(src, name, mirror):
    out = []
    for i, f in enumerate(src.frames(name, 2)):
        active = i == 0
        w, h = f.size
        edge = (CYAN if mirror else PINK) if active else ASH_LINE
        fill = NIGHT if active else ASH_DARK
        cols = [edge, mix(edge, fill, 0.72)] + [fill] * (w - 2)
        if mirror:
            cols = cols[::-1]
        im = Image.new("RGBA", (w, h))
        d = ImageDraw.Draw(im)
        for x, c in enumerate(cols):
            d.line([(x, 0), (x, h)], fill=c + (255,))
        out.append(im)
    return stack(out)


def bottom_frame(src, name, margin=5):
    out = []
    for i, f in enumerate(src.frames(name, 2)):
        active = i == 0
        w, h = f.size
        fill = NIGHT if active else ASH_DARK
        im = Image.new("RGBA", (w, h), fill + (255,))
        px = im.load()
        for x in range(w):
            c = outline_color(active, x, w, margin, margin)
            px[x, h - 1] = c + (255,)
            px[x, h - 2] = mix(c, fill, 0.72) + (255,)
        for y in range(h):
            l, r = (PINK, CYAN) if active else (ASH_LINE, ASH_LINE)
            px[0, y] = l + (255,)
            px[w - 1, y] = r + (255,)
            if y < h - 1:
                px[1, y] = mix(l, fill, 0.72) + (255,)
                px[w - 2, y] = mix(r, fill, 0.72) + (255,)
        out.append(im)
    return stack(out)


# --------------------------------------------------------- caption buttons

BTN_ACTIVE = {
    "normal": ((70, 30, 130), (32, 12, 62), NEON_VIOLET),
    "hot": ((100, 44, 180), (44, 18, 92), CYAN),
    "pressed": ((14, 6, 28), (36, 14, 70), PINK),
    "disabled": ((38, 28, 56), (30, 22, 44), (75, 63, 102)),
}
BTN_INACTIVE = {
    "normal": ((56, 50, 74), (32, 28, 42), (96, 88, 118)),
    "hot": BTN_ACTIVE["hot"],
    "pressed": BTN_ACTIVE["pressed"],
    "disabled": BTN_ACTIVE["disabled"],
}
CLOSE_ACTIVE = {
    "normal": ((150, 16, 88), (66, 6, 40), HOT),
    "hot": ((220, 30, 120), (110, 10, 64), (255, 150, 210)),
    "pressed": ((50, 6, 30), (90, 10, 52), PINK),
    "disabled": ((52, 30, 44), (38, 22, 32), (100, 70, 90)),
}
CLOSE_INACTIVE = {
    "normal": ((70, 40, 60), (40, 24, 34), (120, 84, 106)),
    "hot": CLOSE_ACTIVE["hot"],
    "pressed": CLOSE_ACTIVE["pressed"],
    "disabled": CLOSE_ACTIVE["disabled"],
}
STATES = ["normal", "hot", "pressed", "disabled"]


def rounded_button(w, h, top, bottom, border, radius, glow=None):
    """RGBA button face drawn at SS x and scaled down."""
    W, H = w * SS, h * SS
    face = Image.new("RGBA", (W, H))
    grad = Image.new("RGBA", (W, H))
    gd = ImageDraw.Draw(grad)
    for y, c in enumerate(vgrad([(0, top), (1, bottom)], H)):
        gd.line([(0, y), (W, y)], fill=c + (255,))
    mask = Image.new("L", (W, H))
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, W - 1, H - 1], radius * SS, fill=255)
    face.paste(grad, (0, 0), mask)
    # gloss
    gloss = Image.new("RGBA", (W, H))
    gl = ImageDraw.Draw(gloss)
    for y in range(H // 2):
        gl.line([(0, y), (W, y)], fill=(255, 255, 255, round(46 * (1 - y / (H / 2)))))
    face = Image.alpha_composite(face, Image.composite(gloss, Image.new("RGBA", (W, H)), mask))
    d = ImageDraw.Draw(face)
    if glow:
        g = Image.new("RGBA", (W, H))
        ImageDraw.Draw(g).rounded_rectangle([SS, SS, W - SS - 1, H - SS - 1], radius * SS, outline=glow + (140,), width=SS * 2)
        g = g.filter(ImageFilter.GaussianBlur(SS * 1.2))
        face = Image.alpha_composite(face, Image.composite(g, Image.new("RGBA", (W, H)), mask))
        d = ImageDraw.Draw(face)
    d.rounded_rectangle([0, 0, W - 1, H - 1], radius * SS, outline=border + (255,), width=SS)
    return face.resize((w, h), Image.LANCZOS)


def orb(w, h, state, close, active):
    """Round neon button: dark glass orb with a glowing ring."""
    W, H = w * SS, h * SS
    ring = (HOT if close else NEON_VIOLET) if active else ASH_LINE
    fill_top, fill_bot = ((70, 20, 60), (20, 4, 24)) if close else ((50, 20, 96), (14, 6, 30))
    if not active:
        fill_top, fill_bot = (54, 48, 70), (28, 24, 38)
    if state == "hot":
        ring = (255, 150, 220) if close else CYAN
        fill_top, fill_bot = ((230, 40, 150), (110, 10, 70)) if close else ((96, 40, 190), (36, 14, 80))
    elif state == "pressed":
        ring = PINK
        fill_top, fill_bot = (20, 6, 30), ((120, 10, 80) if close else (70, 20, 140))
    elif state == "disabled":
        ring = (75, 63, 102)
        fill_top, fill_bot = (36, 28, 50), (28, 22, 40)
    im = Image.new("RGBA", (W, H))
    pad = SS
    box = [pad, pad, W - pad - 1, H - pad - 1]
    mask = Image.new("L", (W, H))
    ImageDraw.Draw(mask).ellipse(box, fill=255)
    grad = Image.new("RGBA", (W, H))
    gd = ImageDraw.Draw(grad)
    for y, c in enumerate(vgrad([(0, fill_top), (1, fill_bot)], H)):
        gd.line([(0, y), (W, y)], fill=c + (255,))
    im.paste(grad, (0, 0), mask)
    # glass highlight
    hl = Image.new("L", (W, H))
    ImageDraw.Draw(hl).ellipse([W * 0.24, H * 0.12, W * 0.76, H * 0.48], fill=70 if state != "pressed" else 25)
    hl = hl.filter(ImageFilter.GaussianBlur(SS))
    im.paste(Image.new("RGBA", (W, H), WHITE + (255,)), (0, 0), Image.composite(hl, Image.new("L", (W, H)), mask))
    if state == "hot" and active or state == "hot":
        g = Image.new("L", (W, H))
        ImageDraw.Draw(g).ellipse(box, outline=255, width=SS * 3)
        g = g.filter(ImageFilter.GaussianBlur(SS * 1.5))
        im.paste(Image.new("RGBA", (W, H), ring + (255,)), (0, 0), g.point(lambda v: v * 0.8))
    ImageDraw.Draw(im).ellipse(box, outline=ring + (255,), width=round(SS * 1.4))
    return im.resize((w, h), Image.LANCZOS)


def caption_button(src, name, close, small=False):
    meta = src.meta[name]
    w, n = meta["width"], 8
    h = meta["height"] // n
    out = []
    y0 = 2 if small else 5
    for i in range(n):
        active = i < 4
        face = orb(w, h, STATES[i % 4], close, active)
        rows = caption_bg(active, 29 if not small else 19)[y0:y0 + h]
        rows += [rows[-1]] * (h - len(rows))
        out.append(flatten(face, rows))
    return stack(out)


# ------------------------------------------------------------------ glyphs

def glyph_shape(kind, S):
    """White glyph mask (L) of size S x S."""
    m = Image.new("L", (S, S))
    d = ImageDraw.Draw(m)
    t = max(SS, round(S * 0.12))
    a, b = round(S * 0.3), round(S * 0.7)
    if kind == "close":
        d.line([(a, a), (b, b)], fill=255, width=t)
        d.line([(a, b), (b, a)], fill=255, width=t)
    elif kind == "max":
        d.rectangle([a, a, b, b], outline=255, width=max(SS, t // 2))
        d.rectangle([a, a, b, a + t], fill=255)
    elif kind == "restore":
        o = round(S * 0.16)
        d.rectangle([a + o, a, b, b - o], outline=255, width=max(SS, t // 2))
        d.rectangle([a + o, a, b, a + t // 1.4], fill=255)
        d.rectangle([a, a + o, b - o, b], fill=0)
        d.rectangle([a, a + o, b - o, b], outline=255, width=max(SS, t // 2))
        d.rectangle([a, a + o, b - o, a + o + t // 1.4], fill=255)
    elif kind == "min":
        d.rectangle([a, round(S * 0.64), b, round(S * 0.64) + t], fill=255)
    elif kind == "help":
        r = round(S * 0.22)
        cx = S // 2
        d.arc([cx - r, a, cx + r, a + 2 * r], 200, 90, fill=255, width=t)
        d.line([(cx, a + 2 * r), (cx, round(S * 0.62))], fill=255, width=t)
        d.ellipse([cx - t // 1.6, round(S * 0.72), cx + t // 1.6, round(S * 0.72) + t * 1.2], fill=255)
    return m


def glyph(src, name, kind):
    meta = src.meta[name]
    w = meta["width"]
    n = max(1, meta["height"] // w) if meta["height"] % w == 0 else 1
    h = meta["height"] // n
    S = max(w, h) * SS
    shape = glyph_shape(kind, S)
    frames = []
    for i in range(n):
        active = n < 8 or i < 4
        state = STATES[i % 4]
        core = WHITE if active else (190, 180, 212)
        glow_col = {"close": HOT, "help": CYAN}.get(kind, NEON_VIOLET if state != "hot" else CYAN)
        alpha = 0.45 if state == "disabled" else 1.0
        im = Image.new("RGBA", (S, S))
        if active and w >= 9:
            halo = shape.filter(ImageFilter.GaussianBlur(S * 0.06))
            col = Image.new("RGBA", (S, S), glow_col + (255,))
            im.paste(col, (0, 0), halo.point(lambda v: round(v * 0.9 * alpha)))
        im.paste(Image.new("RGBA", (S, S), core + (255,)), (0, 0), shape.point(lambda v: round(v * alpha)))
        frames.append(im.resize((w, h), Image.LANCZOS))
    return stack(frames)


# ----------------------------------------------------------------- taskbar

def taskbar(src, name):
    m = src.meta[name]
    w, h = m["width"], m["height"]
    rows = vgrad([(0, (44, 16, 84)), (0.5, (24, 9, 48)), (1, (12, 5, 24))], h)
    rows[0], rows[1] = PINK, mix(PINK, rows[1], 0.55)
    for y in range(2, min(h, 14)):
        rows[y] = mix(rows[y], WHITE, 0.08 * (1 - (y - 2) / 12))
    for y in range(3, h, 2):
        rows[y] = mix(rows[y], VOID, 0.14)
    rows[h - 1] = mix(rows[h - 1], CYAN, 0.25)
    im = Image.new("RGBA", (w, h))
    d = ImageDraw.Draw(im)
    for y, c in enumerate(rows):
        d.line([(0, y), (w, y)], fill=c + (255,))
    return im


def tray(src, name):
    f = src.img(name)
    mask = key_mask(f, RED_KEY)
    w, h = f.size
    rows = vgrad([(0, (30, 12, 58)), (1, (8, 3, 16))], h)
    im = Image.new("RGBA", (w, h))
    px = im.load()
    for y in range(h):
        for x in range(w):
            px[x, y] = rows[y] + (255,)
    for x in range(w):
        px[x, 0] = CYAN + (255,)
        px[x, 1] = mix(CYAN, rows[1], 0.6) + (255,)
    for y in range(h):
        row = [x for x in range(w) if not mask[y][x]]
        if row:
            px[row[0], y] = CYAN + (255,)
            if len(row) > 1:
                px[row[1], y] = mix(CYAN, rows[y], 0.65) + (255,)
    return apply_key(im, mask, RED_KEY)


TASKBAND = [
    ((48, 20, 92), (24, 9, 48), (106, 63, 181)),   # normal
    ((72, 32, 130), (36, 16, 74), CYAN),          # hot
    ((12, 5, 24), (30, 12, 58), PINK),            # pressed
    ((28, 20, 40), (24, 18, 34), (58, 48, 80)),   # disabled
    ((10, 4, 20), (34, 13, 66), PINK),            # checked (active window)
    ((22, 10, 44), (48, 20, 92), (255, 107, 230)),  # checked + hot
]


def taskband_button(src, name):
    m = src.meta[name]
    n = 6
    out = []
    for i, f in enumerate(src.frames(name, n)):
        top, bottom, border = TASKBAND[i]
        mask = key_mask(f, MAGENTA_KEY)
        inside = [[not k for k in row] for row in mask]
        w, h = f.size
        rows = vgrad([(0, top), (1, bottom)], h)
        im = Image.new("RGBA", (w, h))
        px = im.load()
        for y in range(h):
            for x in range(w):
                c = rows[y]
                if y < h * 0.45 and i not in (2, 4):
                    c = mix(c, WHITE, 0.10 * (1 - y / (h * 0.45)))
                px[x, y] = c + (255,)
        for x, y in edge_pixels(inside):
            px[x, y] = border + (255,)
        if i in (4, 5):  # active window: neon underline
            for x in range(w):
                for y, a in ((h - 3, 0.9), (h - 4, 0.4)):
                    if inside[y][x]:
                        px[x, y] = mix(px[x, y][:3], PINK, a) + (255,)
        out.append(apply_key(im, mask, MAGENTA_KEY))
    return stack(out)


def start_button(src, name):
    """Slanted neon bar. The fixed right 52 px carry the slant and three
    speed stripes; the stretched middle is a plain vertical gradient."""
    out = []
    for i, f in enumerate(src.frames(name, 3)):
        w, h = f.size
        W, H = w * SS, h * SS
        lift = (0.0, 0.22, -0.3)[i]
        body_end = W - 30 * SS  # where the slant ends at the bottom
        slant = 14 * SS
        poly = [(0, 0), (body_end + slant, 0), (body_end, H - 1), (0, H - 1)]
        mask = Image.new("L", (W, H))
        md = ImageDraw.Draw(mask)
        md.polygon(poly, fill=255)
        for k, off in enumerate((7, 14, 21)):  # speed stripes
            x0 = body_end + off * SS
            md.polygon([(x0 + slant, 0), (x0 + slant + 3 * SS, 0), (x0 + 3 * SS, H - 1), (x0, H - 1)], fill=255 - k * 70)
        grad = Image.new("RGBA", (W, H))
        gd = ImageDraw.Draw(grad)
        rows = vgrad([(0, (255, 120, 235)), (0.48, PINK), (0.52, (196, 24, 170)), (1, (92, 20, 190))], H)
        for y, c in enumerate(rows):
            if lift > 0:
                c = mix(c, WHITE, lift)
            elif lift < 0:
                c = mix(c, VOID, -lift)
            gd.line([(0, y), (W, y)], fill=c + (255,))
        # cyan stripes
        stripes = Image.new("L", (W, H))
        sd = ImageDraw.Draw(stripes)
        for off in (7, 14, 21):
            x0 = body_end + off * SS
            sd.polygon([(x0 + slant, 0), (x0 + slant + 3 * SS, 0), (x0 + 3 * SS, H - 1), (x0, H - 1)], fill=255)
        grad.paste(Image.new("RGBA", (W, H), CYAN + (255,)), (0, 0), stripes)
        # outline along the top and the slant
        od = ImageDraw.Draw(grad)
        od.line([(0, SS // 2), (body_end + slant, SS // 2)], fill=(255, 210, 250, 255), width=SS)
        od.line([(body_end + slant, 0), (body_end, H - 1)], fill=(255, 210, 250, 255), width=SS)
        im = Image.new("RGBA", (W, H))
        im.paste(grad, (0, 0), mask)
        out.append(im.resize((w, h), Image.LANCZOS))
    return stack(out)


# ---------------------------------------------------------- start menu panes

def dark_pane(src, name, key=MAGENTA_KEY, grid=True):
    f = src.img(name)
    mask = key_mask(f, key)
    w, h = f.size
    rows = vgrad([(0, (64, 22, 120)), (0.55, DUSK), (1, VOID)], h)
    im = Image.new("RGBA", (w, h))
    d = ImageDraw.Draw(im)
    for y, c in enumerate(rows):
        d.line([(0, y), (w, y)], fill=c + (255,))
    d.line([(0, 0), (w, 0)], fill=PINK + (255,))
    d.line([(0, 1), (w, 1)], fill=mix(PINK, rows[1], 0.55) + (255,))
    if grid:
        for y, a in ((h - 18, 0.12), (h - 11, 0.2), (h - 6, 0.3)):
            if 0 < y < h:
                d.line([(0, y), (w, y)], fill=mix(rows[y], PINK, a) + (255,))
    d.line([(0, h - 1), (w, h - 1)], fill=mix(CYAN, VOID, 0.3) + (255,))
    return apply_key(im, mask, key)


def hgrad_pane(src, name, left, right, edge=None, edge_side="right"):
    m = src.meta[name]
    w, h = m["width"], m["height"]
    im = Image.new("RGBA", (w, h))
    d = ImageDraw.Draw(im)
    for x in range(w):
        d.line([(x, 0), (x, h)], fill=mix(left, right, x / max(1, w - 1)) + (255,))
    if edge:
        x = w - 1 if edge_side == "right" else 0
        d.line([(x, 0), (x, h)], fill=edge + (255,))
    return im


def separator(src, name):
    m = src.meta[name]
    w, h = m["width"], m["height"]
    im = Image.new("RGBA", (w, h))
    d = ImageDraw.Draw(im)
    for x in range(w):
        t = abs(x / max(1, w - 1) - 0.5) * 2
        d.point((x, 0), fill=mix(PINK, DUSK, t ** 0.7) + (255,))
        if h > 1:
            d.point((x, 1), fill=VOID + (255,))
    return im


def more_programs(src, name):
    """Strip behind "All Programs": dark, with the MFU column's pink edge."""
    m = src.meta[name]
    w, h = m["width"], m["height"]
    im = Image.new("RGBA", (w, h), (28, 11, 56, 255))
    for y in range(h):
        im.putpixel((w - 1, y), PINK + (255,))
    return im


def arrow(src, name, color):
    """Recolor the green "All Programs" arrow, keeping its shape and alpha."""
    f = src.img(name)
    px = f.load()
    for y in range(f.height):
        for x in range(f.width):
            r, g, b, a = px[x, y]
            if a:
                light = max(r, g, b) / 255
                px[x, y] = mix(VOID, color, min(1.0, light * 1.25)) + (a,)
    return f


# ----------------------------------------------------------- push buttons

PUSH = [
    ((252, 250, 255), (233, 224, 255), (124, 58, 237), None),        # normal
    ((255, 255, 255), (226, 246, 255), (41, 184, 255), (155, 233, 255)),  # hot
    ((221, 208, 255), (239, 233, 255), (109, 40, 217), None),        # pressed
    ((246, 244, 249), (240, 238, 244), (201, 194, 214), None),       # disabled
    ((252, 250, 255), (233, 224, 255), (192, 38, 211), (240, 171, 252)),  # default
]


def push_button(src, name):
    out = []
    for i, f in enumerate(src.frames(name, 5)):
        w, h = f.size
        alpha = f.getchannel("A")
        top, bottom, border, inner = PUSH[i]
        rows = vgrad([(0, top), (1, bottom)], h)
        im = Image.new("RGBA", (w, h))
        p = im.load()
        a = alpha.load()
        inside = [[a[x, y] > 128 for x in range(w)] for y in range(h)]
        for y in range(h):
            for x in range(w):
                p[x, y] = rows[y] + (255,)
        edge = set(edge_pixels(inside))
        if inner:
            ring = set()
            for x, y in edge:
                for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                    q = (x + dx, y + dy)
                    if 0 <= q[0] < w and 0 <= q[1] < h and inside[q[1]][q[0]] and q not in edge:
                        ring.add(q)
            for x, y in ring:
                p[x, y] = inner + (255,)
        for x, y in edge:
            p[x, y] = border + (255,)
        im.putalpha(alpha)
        out.append(im)
    return stack(out)


def progress_chunk(src, name, vertical):
    f = src.img(name)
    w, h = f.size
    o = f.load()
    im = f.copy()
    p = im.load()
    n = w if vertical else h
    cols = vgrad([(0, (255, 140, 240)), (0.35, PINK), (1, (120, 40, 240))], n)
    for y in range(h):
        for x in range(w):
            r, g, b, _ = o[x, y]
            if g > r + 25 and g > b + 25:  # Royale's green chunk pixels
                p[x, y] = cols[x if vertical else y] + (255,)
    return im


# ------------------------------------------------------------------- main

def main():
    src = Src(Path(sys.argv[1]))
    out = Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    R = "ROYALE_"
    parts = {
        "FRAMECAPTION_BMP": lambda: caption(src, R + "FRAMECAPTION_BMP", 28, 35),
        "FRAMEMAXIMIZED_BMP": lambda: caption(src, R + "FRAMEMAXIMIZED_BMP", 28, 35),
        "FRAMECAPTIONMIN_BMP": lambda: caption(src, R + "FRAMECAPTIONMIN_BMP", 23, 26, horizon=False),
        "SMALLFRAMECAPTION_BMP": lambda: caption(src, R + "SMALLFRAMECAPTION_BMP", 24, 37),
        "FRAMELEFT_BMP": lambda: side_frame(src, R + "FRAMELEFT_BMP", False),
        "FRAMERIGHT_BMP": lambda: side_frame(src, R + "FRAMERIGHT_BMP", True),
        "FRAMEBOTTOM_BMP": lambda: bottom_frame(src, R + "FRAMEBOTTOM_BMP"),
        "CAPTIONBUTTON_BMP": lambda: caption_button(src, R + "CAPTIONBUTTON_BMP", False),
        "CLOSEBUTTON_BMP": lambda: caption_button(src, R + "CLOSEBUTTON_BMP", True),
        "SMALLCLOSEBUTTON_BMP": lambda: caption_button(src, R + "SMALLCLOSEBUTTON_BMP", True, small=True),
        "TASKBARBACKGROUND_BMP": lambda: taskbar(src, R + "TASKBARBACKGROUND_BMP"),
        "TASKBARTRAY_BMP": lambda: tray(src, R + "TASKBARTRAY_BMP"),
        "TASKBANDBUTTON_BMP": lambda: taskband_button(src, R + "TASKBANDBUTTON_BMP"),
        "STARTBUTTON_BMP": lambda: start_button(src, R + "STARTBUTTON_BMP"),
        "STARTUSERPANEL_BMP": lambda: dark_pane(src, R + "STARTUSERPANEL_BMP"),
        "STARTPANELLOGOFFBACKGROUND_BMP": lambda: dark_pane(src, R + "STARTPANELLOGOFFBACKGROUND_BMP", grid=False),
        "BUTTON_BMP": lambda: push_button(src, R + "BUTTON_BMP"),
        "STARTPANELMFUBACKGROUND_BMP": lambda: hgrad_pane(src, R + "STARTPANELMFUBACKGROUND_BMP", (20, 8, 40), (30, 12, 60), PINK),
        "STARTPANELPLACESBACKGROUND_BMP": lambda: hgrad_pane(src, R + "STARTPANELPLACESBACKGROUND_BMP", (40, 16, 80), (24, 9, 48)),
        "STARTPANELMOREPROGBACKGROUND_BMP": lambda: more_programs(src, R + "STARTPANELMOREPROGBACKGROUND_BMP"),
        "STARTPANELMOREPROGARROW_BMP": lambda: arrow(src, R + "STARTPANELMOREPROGARROW_BMP", PINK),
        "STARTPANELMOREPROGARROWHOT_BMP": lambda: arrow(src, R + "STARTPANELMOREPROGARROWHOT_BMP", CYAN),
        "STARTPROGRAMSSEPARATOR_BMP": lambda: separator(src, R + "STARTPROGRAMSSEPARATOR_BMP"),
        "STARTPLACESSEPARATOR_BMP": lambda: separator(src, R + "STARTPLACESSEPARATOR_BMP"),
        "PROGRESSCHUNK_BMP": lambda: progress_chunk(src, R + "PROGRESSCHUNK_BMP", False),
        "PROGRESSCHUNKVERT_BMP": lambda: progress_chunk(src, R + "PROGRESSCHUNKVERT_BMP", True),
    }
    for kind, stem in (("close", "CLOSEGLYPH"), ("max", "MAXIMIZEGLYPH"), ("restore", "RESTOREGLYPH"),
                       ("min", "MINIMIZEGLYPH"), ("help", "HELPGLYPH")):
        for suffix in ("6", "9", "", "19", "23"):
            name = f"{stem}{suffix}_BMP"
            parts[name] = (lambda k=kind, n=name: glyph(src, R + n, k))
    for kind, name in (("close", "SMALLCLOSEGLYPH_BMP"), ("close", "MDIGLYPHCLOSE_BMP"),
                       ("restore", "MDIGLYPHRESTORE_BMP"), ("min", "MDIGLYPHMINIMIZE_BMP")):
        parts[name] = (lambda k=kind, n=name: glyph(src, R + n, k))

    for name, make in parts.items():
        im = make()
        meta = src.meta[R + name]
        assert im.size == (meta["width"], meta["height"]), (name, im.size, meta)
        if meta["bpp"] != 32:
            # color-keyed part: hard edge against the magenta key, no alpha
            key = Image.new("RGBA", im.size, MAGENTA_KEY + (255,))
            solid = im.copy()
            solid.putalpha(im.getchannel("A").point(lambda v: 255 if v >= 128 else 0))
            im = Image.alpha_composite(key, solid).convert("RGB")
        im.save(out / f"{R}{name}.png")
    print(f"{len(parts)} bitmaps written to {out}")


if __name__ == "__main__":
    main()
