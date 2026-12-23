#!/usr/bin/env python3
"""Desenha icone.png (256 px) e icone.ico: a marca do lançador (o "A" no quadrado vermelho). Precisa do Pillow."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
B = Path(__file__).resolve().parent; L = 1024
fonte = B.parent / 'fontes/titulo-700.ttf'
im = Image.new('RGBA', (L, L), (0, 0, 0, 0)); d = ImageDraw.Draw(im)
d.rounded_rectangle((40, 40, L - 40, L - 40), radius=236, fill=(0xA7, 0x2D, 0x38, 255))
d.text((L / 2, L / 2), 'A', font=ImageFont.truetype(str(fonte), 640), fill='white', anchor='mm')
im.resize((256, 256), Image.LANCZOS).save(B / 'icone.png', optimize=True)
im.save(B / 'icone.ico', sizes=[(s, s) for s in (16, 24, 32, 48, 64, 128, 256)])
print(fonte.name, (B / 'icone.ico').stat().st_size)
