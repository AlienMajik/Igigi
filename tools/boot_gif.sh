#!/bin/sh
# Render the boot animation exactly as the firmware draws it into docs/boot.gif.
# Needs Python with Pillow. Run after changing draw_boot_frame().
set -e
cd "$(dirname "$0")/.."
D=$(mktemp -d); trap 'rm -rf "$D"' EXIT
(cd crypto-kat && UI_DUMP_DIR="$D" cargo test --quiet boot_animation_frames >/dev/null 2>&1)
python3 - "$D" docs/boot.gif <<'PY'
import glob, sys
from PIL import Image
files = sorted(glob.glob(sys.argv[1] + "/boot-*.pbm"))
frames = []
for f in files:
    # PBM: a set (lit) pixel reads as black.
    lit = Image.open(f).convert("L").resize((512, 256), Image.NEAREST)
    im = Image.new("P", (544, 288)); im.putpalette([8, 10, 14, 236, 244, 255] + [0] * 762)
    im.paste(lit.point(lambda v: 1 if v < 128 else 0), (16, 16))
    frames.append(im)
# Board timing: about 50 ms a frame, a pause on the name and at the end.
ms = [50] * len(frames); ms[9] = 550; ms[-1] = 1500
frames[0].save(sys.argv[2], save_all=True, append_images=frames[1:], duration=ms, loop=0, optimize=False)
PY
ls -l docs/boot.gif
