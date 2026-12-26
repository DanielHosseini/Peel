"""Makes every size of Peel's icon from the two drawings in src-tauri/icons: icon.svg, and mark.svg for 32 pixels and less, where the tile would leave too little room.
Run it in the project folder after changing one of them: python scripts/icons.py (needs Pillow)."""
import shutil, struct, subprocess, tempfile
from io import BytesIO
from pathlib import Path
from PIL import Image

icons = Path("src-tauri/icons")
tile, mark = (icons / "icon.svg").read_text("utf-8"), (icons / "mark.svg").read_text("utf-8")

work = tempfile.TemporaryDirectory()  # gone when the script ends

def draw(svg, *sizes):
    """Tauri draws them, all into one new folder. Without sizes it makes its usual set."""
    to = Path(tempfile.mkdtemp(dir=work.name))
    (to / "in.svg").write_text(svg, "utf-8")
    subprocess.run(["node", "node_modules/@tauri-apps/cli/tauri.js", "icon", str(to / "in.svg"), "-o", str(to), *[f"--png={s}" for s in sizes]], check=True, capture_output=True)
    return to

def layer(picture):
    """One size inside icon.ico. Only the largest may be a PNG, the others are plain pixels from the bottom up, and a mask that nobody uses any more."""
    size = picture.width
    if size == 256:
        out = BytesIO(); picture.save(out, "PNG", optimize=True); return out.getvalue()
    pixels = picture.transpose(Image.Transpose.FLIP_TOP_BOTTOM).tobytes("raw", "BGRA")
    return struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0, len(pixels), 0, 0, 0, 0) + pixels + bytes((size + 31) // 32 * 4 * size)

usual = draw(tile)
for old in icons.glob("*.png"): shutil.copy(usual / old.name, old)
# macOS leaves an edge around every icon, or this one would look bigger than the others in the Dock.
shutil.copy(draw(tile.replace('viewBox="0 0 1024 1024"', 'viewBox="-124 -124 1272 1272"', 1)) / "icon.icns", icons / "icon.icns")

small, large = [32, 16, 20, 24], [40, 48, 64, 72, 96, 128, 256]  # 32 has to be first: Tauri takes that one for the tray and the window
a, b = draw(mark, *small), draw(tile, *large)
shutil.copy(a / "32x32.png", icons / "32x32.png")  # the tray on a Mac
shutil.copy(icons / "128x128.png", "static/favicon.png")
layers = [(s, layer(Image.open(d / f"{s}x{s}.png").convert("RGBA"))) for d, sizes in ((a, small), (b, large)) for s in sizes]
head, at = struct.pack("<HHH", 0, 1, len(layers)), 6 + 16 * len(layers)
for size, data in layers:
    head += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), at); at += len(data)
(icons / "icon.ico").write_bytes(head + b"".join(data for _, data in layers))
print("Made", ", ".join(sorted(p.name for p in icons.iterdir())))
