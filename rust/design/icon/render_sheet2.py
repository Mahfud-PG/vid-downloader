"""Lembar pratinjau final: ukuran asli + zoom 16px micro vs master."""
import os
from PIL import Image, ImageDraw, ImageFont
import render_icon
import render_micro

OUT = os.path.dirname(os.path.abspath(__file__))


def main():
    master = render_icon.render()
    micro16 = render_micro.make16()

    W, H = 1240, 780
    sheet = Image.new("RGB", (W, H))
    dr = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 22)
        font_s = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 16)
    except OSError:
        font = font_s = ImageFont.load_default()

    panels = [
        ("Latar gelap", (32, 33, 36), (240, 240, 240)),
        ("Latar terang", (243, 243, 243), (30, 30, 30)),
    ]
    for i, (label, bg, fg) in enumerate(panels):
        x0 = i * W // 2
        dr.rectangle([x0, 0, x0 + W // 2, H], fill=bg)
        dr.text((x0 + 36, 24), label, fill=fg, font=font)

        y = 96
        x = x0 + 36
        for sz in (256, 64, 48, 32):
            ic = master.resize((sz, sz), Image.LANCZOS)
            sheet.paste(ic, (x, y), ic)
            dr.text((x, y - 24), f"{sz}px", fill=fg, font=font_s)
            x += sz + 24
        sheet.paste(micro16, (x, y), micro16)
        dr.text((x, y - 24), "16px", fill=fg, font=font_s)

        dr.text((x0 + 36, 396), "Contoh ukuran desktop / taskbar:", fill=fg, font=font_s)
        bar = Image.new("RGB", (520, 64), bg)
        bd = ImageDraw.Draw(bar)
        ic32 = master.resize((32, 32), Image.LANCZOS)
        bar.paste(ic32, (12, 16), ic32)
        bd.text((54, 20), "vid-rust", fill=fg, font=font)
        sheet.paste(bar, (x0 + 36, 424))
        bar2 = Image.new("RGB", (520, 40), bg)
        bd2 = ImageDraw.Draw(bar2)
        bar2.paste(micro16, (12, 12), micro16)
        bd2.text((54, 10), "vid-rust", fill=fg, font=font_s)
        sheet.paste(bar2, (x0 + 36, 494))

        # zoom perbandingan 16px (dua blok, label masing-masing)
        z1 = micro16.resize((160, 160), Image.NEAREST)
        sheet.paste(z1, (x0 + 36, 556), z1)
        dr.text((x0 + 36, 726), "16px micro (pixel-hint)", fill=fg, font=font_s)
        z2 = master.resize((16, 16), Image.LANCZOS).resize((160, 160), Image.NEAREST)
        sheet.paste(z2, (x0 + 400, 556), z2)
        dr.text((x0 + 344, 726), "16px master (downscale)", fill=fg, font=font_s)

    sheet.save(os.path.join(OUT, "pratinjau-ikon.png"))
    print("ok")


if __name__ == "__main__":
    main()
