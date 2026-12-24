"""Makes the smaller prints of the match balls for phones: python tools/balls.py (needs Pillow)

A ball on a phone is about 300 pixels wide, so half the width of the print is enough.
"""
from pathlib import Path
from PIL import Image

for path in sorted(Path("web/balls").glob("*.webp")):
    if path.stem.endswith(("-still", "-small")):
        continue
    with Image.open(path) as image:
        small = image.resize((image.width // 2, image.height // 2), Image.LANCZOS)
    small.save(path.with_name(f"{path.stem}-small.webp"), quality=84, method=6)
