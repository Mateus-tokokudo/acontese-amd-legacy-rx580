#!/usr/bin/env python3
"""Desenha icone.png (256 px) e icone.ico: a marca do Acontese, o "A" inclinado cortado por uma lâmina, com as cores do
pôr do sol num quadrado escuro. As formas são as de src/ui/gfx/mod.rs (marca) e do motor. Precisa do Pillow."""
from pathlib import Path
from PIL import Image, ImageChops, ImageDraw
B = Path(__file__).resolve().parent; L = 1024
CONTORNO = [(24, 6), (43, 6), (58, 58), (43, 58), (40.4, 48), (22, 48), (17, 58), (2, 58)]
FURO = [(34.5, 19), (26, 37), (38, 37)]
LAMINA = [(0, 44), (64, 30), (64, 35), (0, 49)]
SOL = [(0.0, (255, 77, 141)), (0.55, (255, 111, 106)), (1.0, (255, 154, 60))]
FUNDO = [(0.0, (46, 20, 68)), (1.0, (14, 7, 24))]


def degrade(paradas, soma):
    """Um quadro L por L com o degradê de cima à esquerda até embaixo à direita (`soma`) ou de cima para baixo."""
    t = Image.new('RGB', (L, L))
    for i in range(2 * L if soma else L):
        k = i / (2 * L - 1 if soma else L - 1)
        (a, ca), (b, cb) = next((p, q) for p, q in zip(paradas, paradas[1:]) if k <= q[0])
        cor = tuple(round(x + (y - x) * (k - a) / (b - a)) for x, y in zip(ca, cb))
        ImageDraw.Draw(t).line(((i, 0), (0, i)) if soma else ((0, i), (L, i)), fill=cor, width=2 if soma else 1)
    return t


G = 4 * L  # as formas são desenhadas maiores e reduzidas, para a borda sair lisa
lado, onde = 0.66 * G, 0.17 * G
em = lambda f: [(onde + x * lado / 64, onde + y * lado / 64) for x, y in f]
quadro = Image.new('L', (G, G)); ImageDraw.Draw(quadro).rounded_rectangle((G * 0.04, G * 0.04, G * 0.96, G * 0.96), radius=G * 0.23, fill=255)
letra = Image.new('L', (G, G)); d = ImageDraw.Draw(letra)
d.polygon(em(CONTORNO), fill=255); d.polygon(em(FURO), fill=0); d.polygon(em(LAMINA), fill=0)
quadro, letra = (m.resize((L, L), Image.LANCZOS) for m in (quadro, ImageChops.multiply(letra, quadro)))
im = Image.new('RGBA', (L, L)); im.paste(degrade(FUNDO, False), (0, 0), quadro)
im = Image.composite(degrade(SOL, True).convert('RGBA'), im, letra)
im.resize((256, 256), Image.LANCZOS).save(B / 'icone.png', optimize=True)
im.save(B / 'icone.ico', sizes=[(s, s) for s in (16, 24, 32, 48, 64, 128, 256)])
print((B / 'icone.ico').stat().st_size)
