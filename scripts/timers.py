"""Makes src-tauri/data/timers.gray for hud::board: League's green cross, and the digits and colon of its font.

Needed again only when Riot changes how the relic timers on the ARAM scoreboard look. Needs Pillow, and two files from CommunityDragon
(raw.communitydragon.org/latest/game/): assets/ux/scoreboard/neutraltimersatlas.png and assets/ux/fonts/beaufortforlol-bold.otf.

    python scripts/timers.py <atlas.png> <font.otf>
"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

atlas, font = sys.argv[1:]
out = bytearray()
# The place of the cross is in lolhaneutraltimerviewcontroller/uibase. Only how much greener than red it is counts.
cross = Image.open(atlas).convert("RGBA").crop((393, 260, 447, 316))
for y in range(56):
    for x in range(54):
        r, g, b, a = cross.getpixel((x, y))
        out.append(max(0, g - r) * a // 255)
# 20 x 27 each, for letters of 36, drawn 8 times as large and averaged.
face = ImageFont.truetype(font, 36 * 8)
for c in "0123456789:":
    im = Image.new("L", (20 * 8, 27 * 8))
    ImageDraw.Draw(im).text((0, -0.3 * 36 * 8), c, font=face, fill=255)
    out += im.resize((20, 27), Image.BOX).tobytes()
Path(__file__).parent.parent.joinpath("src-tauri/data/timers.gray").write_bytes(out)
print(len(out), "bytes")
