"""Render kandidat ikon vid-rust: ubin gradasi biru->sian, play + panah unduh."""
import os
from PIL import Image, ImageDraw, ImageFont

OUT = os.path.dirname(os.path.abspath(__file__))
S = 4096  # kanvas kerja (supersample)

C1 = (0x1E, 0x64, 0xD6)  # biru
C2 = (0x12, 0xA6, 0xA0)  # sian


def gradient(size, c1, c2):
    img = Image.new("RGB", (size, size))
    px = img.load()
    for y in range(size):
        for x in range(size):
            t = (x + y) / (2 * size - 2)
            px[x, y] = (
                round(c1[0] + (c2[0] - c1[0]) * t),
                round(c1[1] + (c2[1] - c1[1]) * t),
                round(c1[2] + (c2[2] - c1[2]) * t),
            )
    return img


def render(play_h=0.31, shaft_w=0.085, head_w=0.21, shaft_end=0.635, tip=0.800,
           play_top=0.185):
    """Gambar di kanvas S lalu keluaran RGBA 1024. Koordinat 0..1 terhadap ubin."""
    tile = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    grad = gradient(S, C1, C2).convert("RGBA")
    mask = Image.new("L", (S, S), 0)
    d = ImageDraw.Draw(mask)
    d.rounded_rectangle([0, 0, S - 1, S - 1], radius=int(S * 0.22), fill=255)
    tile.paste(grad, (0, 0), mask)

    d = ImageDraw.Draw(tile)
    white = (255, 255, 255, 255)

    # Segitiga play, optis sedikit ke kiri
    ph = S * play_h
    pw = ph * 0.87
    cx = S * 0.505
    cy = S * (play_top + play_h / 2)
    d.polygon(
        [(cx - pw / 2, cy - ph / 2), (cx - pw / 2, cy + ph / 2), (cx + pw / 2, cy)],
        fill=white,
    )

    # Panah unduh
    sw = S * shaft_w
    hw = S * head_w
    d.rectangle([S / 2 - sw / 2, S * play_top + ph + S * 0.02, S / 2 + sw / 2, S * shaft_end], fill=white)
    d.polygon(
        [(S / 2 - hw / 2, S * shaft_end - 2), (S / 2 + hw / 2, S * shaft_end - 2), (S / 2, S * tip)],
        fill=white,
    )

    return tile.resize((1024, 1024), Image.LANCZOS)


def alt(size=16):
    """Versi khusus ukuran kecil: panah lebih tebal, jarak lebih lega."""
    img = render(shaft_w=0.11, head_w=0.25, play_h=0.32)
    k = 128
    return img.resize((k, k), Image.LANCZOS).resize((size, size), Image.LANCZOS)


def main():
    master = render()
    master.save(os.path.join(OUT, "vidrust-icon-1024.png"))
    for sz in (256, 128, 64, 48, 32, 24, 16):
        master.resize((sz, sz), Image.LANCZOS).save(
            os.path.join(OUT, f"vidrust-icon-{sz}.png")
        )
    alt(16).save(os.path.join(OUT, "vidrust-icon-16-alt.png"))
    alt(32).save(os.path.join(OUT, "vidrust-icon-32-alt.png"))

    # Lembar pratinjau 2 panel: gelap & terang, ukuran asli + zoom 16px (x12)
    W, H = 1600, 760
    sheet = Image.new("RGB", (W, H))
    dr = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 22)
        font_s = ImageFont.truetype("C:/Windows/Fonts/segoeui.ttf", 16)
    except OSError:
        font = ImageFont.load_default()
        font_s = font

    panels = [
        ("Latar gelap", (32, 33, 36), (240, 240, 240)),
        ("Latar terang", (243, 243, 243), (30, 30, 30)),
    ]
    for i, (label, bg, fg) in enumerate(panels):
        x0 = i * W // 2
        dr.rectangle([x0, 0, x0 + W // 2, H], fill=bg)
        dr.text((x0 + 40, 30), label, fill=fg, font=font)

        x = x0 + 40
        for sz in (256, 128, 48, 32, 16):
            ic = master.resize((sz, sz), Image.LANCZOS)
            sheet.paste(ic, (x, 120), ic)
            dr.text((x, 120 + 256 + 8), f"{sz}px", fill=fg, font=font_s)
            x += 290 if sz == 256 else 150

        # baris zoom 16px (x12, nearest supaya piksel terlihat) + alt
        big16 = master.resize((16, 16), Image.LANCZOS).resize((192, 192), Image.NEAREST)
        sheet.paste(big16, (x0 + 40, 440), big16)
        dr.text((x0 + 40, 640), "16px zoom x12", fill=fg, font=font_s)

        alt16 = alt(16).resize((192, 192), Image.NEAREST)
        sheet.paste(alt16, (x0 + 270, 440), alt16)
        dr.text((x0 + 270, 640), "16px zoom (varian tebal)", fill=fg, font=font_s)

        png256 = master.resize((256, 256), Image.LANCZOS)
        sheet.paste(png256, (x0 + 500, 420), png256)
        dr.text((x0 + 500, 640), "256px", fill=fg, font=font_s)

    sheet.save(os.path.join(OUT, "pratinjau-ikon.png"))
    print("ok", OUT)


if __name__ == "__main__":
    main()
