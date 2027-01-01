"""Bangun vidrust.ico dari frame PNG (16px micro, 24..256 downscale)."""
import io
import os
import struct
from PIL import Image
import render_icon
import render_micro

OUT = os.path.dirname(os.path.abspath(__file__))


def build():
    m = render_icon.render()
    frames = [
        (16, render_micro.make16()),
        (24, m.resize((24, 24), Image.LANCZOS)),
        (32, m.resize((32, 32), Image.LANCZOS)),
        (48, m.resize((48, 48), Image.LANCZOS)),
        (64, m.resize((64, 64), Image.LANCZOS)),
        (128, m.resize((128, 128), Image.LANCZOS)),
        (256, m.resize((256, 256), Image.LANCZOS)),
    ]
    blobs = []
    for sz, im in frames:
        buf = io.BytesIO()
        im.save(buf, format="PNG")
        blobs.append((sz, buf.getvalue()))

    header = struct.pack("<HHH", 0, 1, len(blobs))
    offset = 6 + 16 * len(blobs)
    entries = b""
    data = b""
    for sz, blob in blobs:
        w = 0 if sz >= 256 else sz
        entries += struct.pack("<BBBBHHII", w, w, 0, 0, 1, 32, len(blob), offset)
        offset += len(blob)
        data += blob

    path = os.path.join(OUT, "vidrust.ico")
    with open(path, "wb") as f:
        f.write(header + entries + data)

    check = Image.open(path)
    print("sizes:", sorted(check.info.get("sizes", [])))
    print("bytes:", os.path.getsize(path))


if __name__ == "__main__":
    build()
