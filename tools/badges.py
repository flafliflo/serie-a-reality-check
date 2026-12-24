"""Draws plain round badges for clubs whose crest we may not show: python tools/badges.py (needs Pillow)

They are our own drawings in the colours of the club, not its crest. A file that is already in web/logos stays as it is,
so a crest supplied later simply takes the place of the badge. Run tools/crests.py afterwards.
"""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

BADGES = {  # letters, ground, ring and letters
    'ALA': ('ALA', '#0761AF', '#FFFFFF'), 'ATH': ('ATH', '#EE2523', '#FFFFFF'), 'CEL': ('CEL', '#8AC3EE', '#12355B'),
    'DEP': ('DEP', '#0072CE', '#FFFFFF'), 'ELC': ('ELC', '#05642C', '#FFFFFF'), 'ESP': ('ESP', '#007FC8', '#FFFFFF'),
    'GET': ('GET', '#005999', '#FFFFFF'), 'LEV': ('LEV', '#005CA5', '#FFFFFF'), 'MLG': ('MLG', '#0099D8', '#FFFFFF'),
    'OSA': ('OSA', '#D91A21', '#FFFFFF'), 'RAC': ('RAC', '#008C44', '#FFFFFF'), 'RAY': ('RAY', '#FFFFFF', '#E53027'),
    'RSO': ('RSO', '#0067B1', '#FFFFFF'), 'SEV': ('SEV', '#FFFFFF', '#D8061C'), 'VAL': ('VAL', '#FFFFFF', '#1A1A1A'),
}
SIDE, FINE = 320, 4
FONT = ImageFont.truetype('C:/Windows/Fonts/seguisb.ttf', 118 * FINE)

for club, (letters, ground, mark) in BADGES.items():
    file = Path('web/logos') / f'{club}.png'
    if file.exists():
        continue
    image = Image.new('RGBA', (SIDE * FINE,) * 2)
    pen = ImageDraw.Draw(image)
    edge = SIDE * FINE - 1
    pen.ellipse((0, 0, edge, edge), fill=ground)
    pen.ellipse((13 * FINE,) * 2 + (edge - 13 * FINE,) * 2, outline=mark, width=7 * FINE)
    pen.text((SIDE * FINE / 2,) * 2, letters, font=FONT, fill=mark, anchor='mm')
    image.resize((SIDE, SIDE), Image.LANCZOS).save(file)
    print(file)
