"""Varian 16px yang di-pixel-hint manual (bukan sekadar downscale master)."""
import os
from PIL import Image, ImageDraw

OUT = os.path.dirname(os.path.abspath(__file__))
C1 = (0x1E, 0x64, 0xD6)
C2 = (0x12, 0xA6, 0xA0)


def make16():
    img = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    px = img.load()
    for y in range(16):
        for x in range(16):
            # ubin membulat radius 3
            dx = min(x, 15 - x)
            dy = min(y, 15 - y)
            if dx + dy < 3:
                continue
            t = (x + y) / 30
            px[x, y] = (
                round(C1[0] + (C2[0] - C1[0]) * t),
                round(C1[1] + (C2[1] - C1[1]) * t),
                round(C1[2] + (C2[2] - C1[2]) * t),
                255,
            )

    white = (255, 255, 255, 255)
    # segitiga play: baris 2..7 (6 baris), alas di x=5, puncak di x=8
    widths = [2, 3, 4, 4, 3, 2]
    for i, w in enumerate(widths):
        for x in range(5, 5 + w):
            img.putpixel((x, 2 + i), white)
    # batang panah: baris 9..10, lebar 2 (x=7,8)
    for y in (9, 10):
        for x in (7, 8):
            img.putpixel((x, y), white)
    # kepala panah: baris 11..13
    for x in range(5, 11):
        img.putpixel((x, 11), white)
    for x in range(6, 10):
        img.putpixel((x, 12), white)
    for x in range(7, 9):
        img.putpixel((x, 13), white)
    return img


if __name__ == "__main__":
    ic = make16()
    ic.save(os.path.join(OUT, "vidrust-icon-16-micro.png"))
    ic.resize((256, 256), Image.NEAREST).save(os.path.join(OUT, "vidrust-icon-16-micro-zoom.png"))
    print("ok")
