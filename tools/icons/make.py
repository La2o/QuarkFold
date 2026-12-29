"""Draw the file type icons in assets/types. Needs Pillow.

    python tools/icons/make.py                    draw the sizes up to 64 pixels again
    python tools/icons/make.py --large FOLDER     also replace the large pictures with NAME-128.png and NAME-256.png
    python tools/icons/make.py --sheet sheet.png  also show every size side by side for review

The large pictures are renders of the same signs as folded card. Without --large they stay as they are.
The finished icons are committed, so building QuarkFold needs neither Python nor Pillow.
"""
import argparse
import io
import struct
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
DRAWN = (16, 20, 24, 32, 40, 48, 64)
LARGE = (128, 256)
WHITE = (255, 255, 255)
NIGHT = (8, 14, 40)


def rgb(text):
    return tuple(bytes.fromhex(text))


def mix(a, b, part):
    return tuple(round(x + (y - x) * part) for x, y in zip(a, b))


class Art:
    """A canvas in design units, drawn large and averaged down once."""

    def __init__(self, size, units):
        self.size, self.fine = size, 16
        self.scale = size / units
        self.image = Image.new("RGBA", (size * self.fine,) * 2)

    def place(self, points):
        # Whole pixels keep straight edges sharp where a blurred edge would be a visible share of the sign.
        # The small drawings also ask for half pixels to soften a slope.
        step = 2 if self.size <= 24 else 1
        return [tuple(round(v * self.scale * step) * self.fine / step for v in point) for point in points]

    def mask(self, *shapes):
        mask = Image.new("L", self.image.size)
        for points in shapes:
            corners = self.place(points)
            # Pillow also paints the last row and column. Leave them to the neighbor.
            right, bottom = (max(c[i] for c in corners) for i in (0, 1))
            ImageDraw.Draw(mask).polygon([(x - (x == right), y - (y == bottom)) for x, y in corners], fill=255)
        return mask

    def fill(self, mask, color, to=None):
        """Paint through a mask, evenly or as a gradient from top left to bottom right."""
        side = self.image.width
        layer = Image.new("RGBA", self.image.size, color + (255,))
        if to:
            ramp = Image.linear_gradient("L").transform(self.image.size, Image.Transform.AFFINE, (0, 0, 128, 128 / side, 128 / side, 0), Image.Resampling.BILINEAR)
            layer = Image.composite(Image.new("RGBA", self.image.size, to + (255,)), layer, ramp)
        self.image.paste(layer, (0, 0), mask)

    def shape(self, points, color):
        self.fill(self.mask(points), color)

    def bar(self, left, top, right, bottom, color):
        self.shape(box(left, top, right, bottom), color)

    def finish(self):
        # Average with premultiplied color, otherwise edges pick up the black of empty pixels.
        red, green, blue, alpha = self.image.split()
        small = [ImageChops.multiply(c, alpha).resize((self.size,) * 2, Image.Resampling.BOX) for c in (red, green, blue)]
        alpha = alpha.resize((self.size,) * 2, Image.Resampling.BOX)
        out = Image.merge("RGBA", (*small, alpha))
        data = bytearray(out.tobytes())
        for i in range(0, len(data), 4):
            a = data[i + 3]
            data[i:i + 3] = bytes(min(255, round(c * 255 / a)) if a else 0 for c in data[i:i + 3])
        return Image.frombytes("RGBA", out.size, bytes(data))


def box(left, top, right, bottom):
    return [(left, top), (right, top), (right, bottom), (left, bottom)]


def cut(left, top, right, bottom, corner):
    """A box with the cut corners of the QuarkFold sign."""
    return [(left + corner, top), (right - corner, top), (right, top + corner), (right, bottom - corner),
            (right - corner, bottom), (left + corner, bottom), (left, bottom - corner), (left, top + corner)]


class Kind:
    def __init__(self, color, shade, small, large, light=False, tip=None):
        self.small, self.large = small, large
        self.color, self.shade = rgb(color), rgb(shade)
        self.deep = mix(self.shade, NIGHT, .35)
        # The rim keeps dark tiles visible on dark backgrounds.
        self.edge = mix(self.color, WHITE, .4)
        # A pale tile needs a dark sign.
        self.ink = mix(self.shade, NIGHT, .82) if light else WHITE
        self.soft = mix(self.ink, self.color, .3)
        self.tip = rgb(tip) if tip else mix(self.color, WHITE, .68)

    def draw(self, size):
        if size <= 24:
            art = Art(size, size)
            corner = size // 4
            art.shape(cut(0, 0, size, size, corner), self.edge)
            art.shape(cut(1, 1, size - 1, size - 1, corner), self.color)
            self.small(art, self, size)
        else:
            art = Art(size, 256)
            rim = max(256 / size, 4)
            tile = art.mask(cut(8, 8, 248, 248, 56))
            art.fill(tile, self.edge)
            inner = art.mask(cut(8 + rim, 8 + rim, 248 - rim, 248 - rim, 56 - rim * .4))
            art.fill(inner, mix(self.color, WHITE, .2), self.color)
            fold = art.mask([(192, 8), (248, 64), (248, 192), (192, 248), (64, 248)])
            art.fill(ImageChops.multiply(inner, fold), mix(self.color, self.shade, .4), self.shade)
            art.tile = inner
            self.large(art, self)
        return art.finish()


# Signs from 32 pixels, in 256 units. Multiples of 8 fall on whole pixels at 32 and 64.

def qfold(art, k):
    ring = ImageChops.subtract(art.mask(cut(56, 48, 200, 192, 40)), art.mask(cut(88, 80, 168, 160, 20)))
    art.fill(ring, WHITE)
    shade = art.mask([(160, 48), (200, 88), (168, 100), (148, 80)], [(56, 152), (88, 140), (108, 160), (96, 192)])
    art.fill(ImageChops.multiply(ring, shade), k.soft)
    art.shape([(112, 152), (168, 136), (224, 208), (176, 208)], k.tip)


def zipped(art, k):
    for left, right, color in ((80, 176, mix(k.shade, k.deep, .15)), (120, 136, k.deep)):
        art.fill(ImageChops.multiply(art.tile, art.mask(box(left, 0, right, 256))), color)
    for i in range(5):
        top = 24 + i * 24
        art.bar(96, top, 132, top + 12, k.ink)
        art.bar(124, top + 12, 160, top + 24, k.ink)
    art.shape([(88, 136), (168, 136), (152, 184), (104, 184)], k.ink)
    art.shape(cut(104, 176, 152, 232, 12), k.ink)
    art.bar(120, 192, 136, 216, k.color)


def seven(art, k):
    art.shape([(64, 56), (192, 56), (192, 88), (184, 96), (64, 96)], WHITE)
    art.shape([(192, 56), (192, 88), (128, 208), (80, 208), (144, 96)], k.soft)
    art.shape([(192, 56), (192, 88), (184, 96), (144, 96)], WHITE)


def bound(art, k):
    for left, right in ((56, 96), (108, 148), (160, 200)):
        art.shape(cut(left, 48, right, 208, 8), WHITE)
        art.bar(left, 64, right, 76, k.soft)
        art.bar(left, 180, right, 192, k.soft)
    art.bar(40, 108, 216, 148, k.deep)
    art.shape(cut(100, 96, 156, 160, 8), k.tip)
    art.bar(116, 112, 140, 144, k.deep)


def cabinet(art, k):
    art.bar(72, 200, 96, 216, k.soft)
    art.bar(160, 200, 184, 216, k.soft)
    art.shape(cut(56, 40, 200, 208, 8), k.ink)
    for top in (56, 128):
        art.bar(72, top, 184, top + 64, k.color)
        art.bar(104, top + 24, 152, top + 40, k.ink)


def layers(art, k):
    for down, color in ((80, k.soft), (40, mix(k.soft, WHITE, .5)), (0, WHITE)):
        art.shape([(128, 40 + down), (216, 84 + down), (128, 128 + down), (40, 84 + down)], k.deep)
        art.shape([(128, 48 + down), (208, 84 + down), (128, 124 + down), (48, 84 + down)], color)


def package(art, k):
    art.shape([(128, 40), (208, 80), (128, 120), (48, 80)], WHITE)
    art.shape([(48, 80), (128, 120), (128, 216), (48, 176)], k.tip)
    art.shape([(208, 80), (128, 120), (128, 216), (208, 176)], mix(k.color, WHITE, .42))
    # A strip of tape over the lid and down the front.
    art.shape([(160, 56), (176, 64), (96, 104), (80, 96)], k.tip)
    art.shape([(80, 96), (96, 104), (96, 136), (80, 128)], WHITE)


def comic(art, k):
    art.shape([(48, 48), (136, 48), (112, 112), (48, 112)], WHITE)
    art.shape([(152, 48), (208, 48), (208, 112), (128, 112)], k.tip)
    art.bar(48, 128, 208, 208, WHITE)
    art.shape(cut(72, 140, 184, 180, 8), k.shade)
    art.shape([(88, 176), (112, 176), (88, 200)], k.shade)


# Small signs, in pixels, for 16, 20 and 24.

def small_qfold(art, k, n):
    a, b = {16: (3, 13), 20: (4, 16), 24: (4, 19)}[n]
    w = n // 8
    ring = ImageChops.subtract(art.mask(cut(a, a - .5, b, b - .5, 3 if n < 24 else 4)), art.mask(cut(a + w, a + w - .5, b - w, b - w - .5, 1)))
    art.fill(ring, WHITE)
    art.shape([(n / 2 - 1, n / 2 + 2), (n / 2 + 2, n / 2 + 1), (b + 1, b + 1), (b - 2, b + 1)], k.tip)


def small_zip(art, k, n):
    m, t = n // 2, {16: 2, 20: 3, 24: 3}[n]
    for i in range({16: 4, 20: 5, 24: 6}[n]):
        art.bar(m - t, 1 + 2 * i, m, 2 + 2 * i, k.ink)
        art.bar(m, 2 + 2 * i, m + t, 3 + 2 * i, k.ink)
    top = {16: 9, 20: 11, 24: 13}[n]
    art.bar(m - t, top, m + t, n - 2, k.ink)
    art.bar(m - 1, top + 2, m + 1, n - 4, k.color)


def small_seven(art, k, n):
    a, b, w = {16: (4, 12, 2), 20: (5, 15, 3), 24: (6, 18, 3)}[n]
    art.bar(a, a - 1, b, a - 1 + w, WHITE)
    art.shape([(b - w - .5, a - 1 + w), (b, a - 1 + w), (a + w + 1.5, b + 1), (a + 1, b + 1)], WHITE)


def small_bound(art, k, n):
    a, b = {16: (3, 13), 20: (4, 16), 24: (4, 20)}[n]
    wide, thin = {16: (3, 2), 20: (3, 4), 24: (4, 6)}[n]
    m = n // 2
    for left, right in ((a, a + wide), (m - thin // 2, m + thin // 2), (b - wide, b)):
        art.bar(left, a, right, b, WHITE)
    strap, buckle = n // 12, n // 8
    art.bar(a - 1, m - strap, b + 1, m + strap, k.deep)
    art.bar(m - buckle, m - buckle, m + buckle, m + buckle, k.tip)


def small_cabinet(art, k, n):
    side, top, drawer, handle = {16: (4, 2, 5, 1), 20: (5, 4, 5, 2), 24: (6, 4, 7, 2)}[n]
    m = n // 2
    art.bar(side, top, n - side, top + 2 * drawer + 1, k.ink)
    art.bar(side + 1, top + drawer, n - side - 1, top + drawer + 1, k.color)
    for y in (top + drawer // 2, top + drawer + 1 + drawer // 2):
        art.bar(m - handle, y, m + handle, y + 1, k.color)


def small_layers(art, k, n):
    m, half, rise, step = {16: (8, 6, 3, 3), 20: (10, 7, 3.5, 4), 24: (12, 9, 4.5, 4)}[n]
    top = {16: 2, 20: 2.5, 24: 3}[n]
    for i in (2, 1, 0):
        y = top + rise + i * step
        art.shape([(m, y - rise), (m + half, y), (m, y + rise), (m - half, y)], WHITE)
        if i:
            # The gap below the layer above.
            y -= step - 1.5
            art.shape([(m, y - rise), (m + half, y), (m, y + rise), (m - half, y)], k.color)


def small_package(art, k, n):
    m, half, rise, tall = {16: (8, 5, 2.5, 6), 20: (10, 6, 3, 8), 24: (12, 8, 4, 9)}[n]
    top = {16: 2.5, 20: 3, 24: 3.5}[n]
    y = top + rise
    art.shape([(m, top), (m + half, y), (m, y + rise), (m - half, y)], WHITE)
    art.shape([(m - half, y), (m, y + rise), (m, y + rise + tall), (m - half, y + tall)], k.tip)
    art.shape([(m + half, y), (m, y + rise), (m, y + rise + tall), (m + half, y + tall)], mix(k.color, WHITE, .35))


def small_comic(art, k, n):
    a, b, m = {16: (3, 13, 6), 20: (4, 16, 8), 24: (4, 20, 10)}[n]
    art.bar(a, a, b, b, WHITE)
    art.bar(a, m, b, m + 1, k.color)
    # One step in the gap keeps its slant without a blurred edge, which would fade into the panels.
    half, step = n // 2, (a + m) // 2
    art.bar(half + 1, a, half + 2, step, k.color)
    art.bar(half, step, half + 1, m, k.color)
    # The speech bubble.
    left, right, low = {16: (4, 11, 10), 20: (5, 14, 13), 24: (6, 17, 17)}[n]
    art.shape(cut(left, m + 2, right, low, 1), k.shade)
    art.bar(left + 1, low, left + 3, low + 1, k.shade)
    art.bar(left + 1, low + 1, left + 2, low + 2, k.shade)


KINDS = {
    "qfold": Kind("0a5cff", "0036cc", small_qfold, qfold, tip="00d4ff"),
    "zip": Kind("ffc21f", "f39c08", small_zip, zipped, light=True),
    "7z": Kind("465069", "2a3146", small_seven, seven),
    "rar": Kind("a62fbd", "741b8c", small_bound, bound, tip="ffd23f"),
    "cab": Kind("4fd2d0", "1d9fa6", small_cabinet, cabinet, light=True),
    "tar": Kind("e2661c", "b0450a", small_layers, layers),
    "package": Kind("127038", "0a4f27", small_package, package),
    "comic": Kind("f9689f", "d63575", small_comic, comic),
}


def icon(pictures):
    """An icon file with PNG pictures, as in assets/quarkfold.ico."""
    files = []
    for picture in pictures:
        data = io.BytesIO()
        picture.save(data, "PNG", optimize=True)
        files.append(data.getvalue())
    head, at = struct.pack("<3H", 0, 1, len(files)), 6 + 16 * len(files)
    for picture, data in zip(pictures, files):
        head += struct.pack("<4B2H2I", picture.width % 256, picture.height % 256, 0, 0, 1, 32, len(data), at)
        at += len(data)
    return head + b"".join(files)


# Full color blindness on linear light, after Machado, Oliveira and Fernandes (2009).
BLIND = {
    "no red": ((.152286, 1.052583, -.204868), (.114503, .786281, .099216), (-.003882, -.048116, 1.051998)),
    "no green": ((.367322, .860646, -.227968), (.280085, .672501, .047413), (-.011820, .042940, .968881)),
    "gray": ((.2126, .7152, .0722),) * 3,
}


def simulate(picture, rows):
    def seen(pixel):
        light = [(v / 255) ** 2.2 for v in pixel[:3]]
        return tuple(round(255 * min(1, max(0, sum(a * b for a, b in zip(row, light)))) ** (1 / 2.2)) for row in rows)
    out = Image.new("RGBA", picture.size)
    for at in ((x, y) for y in range(picture.height) for x in range(picture.width)):
        pixel = picture.getpixel(at)
        out.putpixel(at, seen(pixel) + pixel[3:])
    return out


def sheet(drawn, path):
    grounds = (("light", WHITE), ("dark", (32, 32, 32)), ("selected", (0, 103, 192)))
    # Label, size, enlargement, simulation.
    plain = [(f"{s} x4", s, 4, None) for s in (16, 20, 24)] + [(str(s), s, 1, None) for s in (16, 20, 24, 32, 48, 64, 256)]
    blind = [(name, 16, 4, rows) for name, rows in BLIND.items()]
    font, gap, left, top = ImageFont.load_default(14), 14, 76, 44
    blocks = [(label, ground, plain) for label, ground in grounds] + [("color-blind, 16 x4", WHITE, blind)]
    widths = [sum(s * z + gap for _, s, z, _ in cells) + gap for _, _, cells in blocks]
    row = 256 + 2 * gap
    out = Image.new("RGB", (left + sum(widths), top + row * len(drawn)), (238, 238, 238))
    pen, x = ImageDraw.Draw(out), left
    for (label, ground, cells), wide in zip(blocks, widths):
        pen.rectangle((x, top, x + wide - 1, out.height), fill=ground)
        pen.text((x + gap, 2), label, fill=0, font=font)
        at = x + gap
        for title, size, zoom, rows in cells:
            pen.text((at, 22), title, fill=0, font=font)
            for r, pictures in enumerate(drawn.values()):
                picture = simulate(pictures[size], rows) if rows else pictures[size]
                picture = picture.resize((size * zoom,) * 2, Image.Resampling.NEAREST)
                out.paste(picture, (at, top + r * row + (row - size * zoom) // 2), picture)
            at += size * zoom + gap
        x += wide
    for r, name in enumerate(drawn):
        pen.text((10, top + r * row + row // 2 - 8), name, fill=0, font=font)
    out.save(path)


def large(name, folder):
    """The finished large pictures, from a folder or from the present icon."""
    pictures = {}
    for size in LARGE:
        if folder:
            picture = Image.open(folder / f"{name}-{size}.png")
        else:
            picture = Image.open(ROOT / "assets" / "types" / f"{name}.ico")
            picture.size = (size, size)
        pictures[size] = picture.convert("RGBA")
        assert pictures[size].size == (size, size)
    return pictures


def main():
    options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    options.add_argument("--large", type=Path, metavar="FOLDER")
    options.add_argument("--sheet", type=Path)
    args = options.parse_args()
    drawn = {name: {size: kind.draw(size) for size in DRAWN} | large(name, args.large) for name, kind in KINDS.items()}
    folder = ROOT / "assets" / "types"
    folder.mkdir(parents=True, exist_ok=True)
    for name, pictures in drawn.items():
        (folder / f"{name}.ico").write_bytes(icon(list(pictures.values())))
    if args.sheet:
        sheet(drawn, args.sheet)


if __name__ == "__main__":
    main()
