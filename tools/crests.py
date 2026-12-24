"""Makes the small crests the site loads from the originals in web/logos. Needs Pillow.
    python tools/crests.py
Each logo becomes web/crests/<club>.webp for large places and <club>-s.webp for rows and tables."""
from pathlib import Path
from PIL import Image

root = Path(__file__).resolve().parent.parent / 'web'
(root / 'crests').mkdir(exist_ok=True)
logos = sorted((root / 'logos').glob('*.png'))
for file in logos:
    with Image.open(file) as original:
        picture = original.convert('RGBA')
    for ending, side in (('', 320), ('-s', 128)):
        small = picture.copy()
        small.thumbnail((side, side), Image.LANCZOS)
        small.save(root / 'crests' / f'{file.stem}{ending}.webp', quality=88, method=6, alpha_quality=95)
names = {file.stem for file in logos}
for old in (root / 'crests').glob('*.webp'):
    if old.stem.removesuffix('-s') not in names:
        old.unlink()
print(len(logos), 'crests')
