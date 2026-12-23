#!/usr/bin/env python3
"""Refaz as fontes embutidas do lançador no Linux: baixa as originais das fontes oficiais (commit e SHA-256 fixos),
tira as instâncias usadas e corta o que não serve. Uso: `python3 gerar.py <pasta de baixados>` (precisa do fontTools).
As fontes prontas ficam ao lado deste arquivo e entram no executável por `include_bytes!`."""

import hashlib
import io
import shutil
import sys
import urllib.parse
import urllib.request
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.ttLib.tables import ttProgram
from fontTools.varLib.instancer import instantiateVariableFont

GOOGLE = "https://raw.githubusercontent.com/google/fonts/ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9/ofl/"
MATERIAL = "https://raw.githubusercontent.com/google/material-design-icons/10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7/"
SIMBOLOS = "variablefont/MaterialSymbolsOutlined[FILL,GRAD,opsz,wght]"

ORIGENS = {
    "NotoSans.ttf": (GOOGLE + "notosans/NotoSans[wdth,wght].ttf", "bfb7bb691513f12e734dc346c03a03f784912432d7e3fa8e56efcf906fe86b3d"),
    "NotoSansArabic.ttf": (GOOGLE + "notosansarabic/NotoSansArabic[wdth,wght].ttf", "63111b5b2e074dd48cc67692e0a2726d86ee94c1c37fe8598257b7b4e87e869e"),
    "NotoSansMono.ttf": (GOOGLE + "notosansmono/NotoSansMono[wdth,wght].ttf", "2cb2adb378a8f574213e23df697050b83c54c27df465a2015552740b2769a081"),
    "Barlow-Bold.ttf": (GOOGLE + "barlow/Barlow-Bold.ttf", "84e6a4d61e7c3e21f3c50ea6a4f7e5303a3467864c038be6ea3759bab8d547f9"),
    "Barlow-SemiBold.ttf": (GOOGLE + "barlow/Barlow-SemiBold.ttf", "86577cb32f8abe3673db53ca0f4221e6856751a4f6730c867e00f720f8bb1fc5"),
    "OFL-NotoSans.txt": (GOOGLE + "notosans/OFL.txt", "cee9892f9f0cc8fe882c9e9537ee6a89621d86ee7ceaf70b02e2b2b1c25c061a"),
    "OFL-NotoSansArabic.txt": (GOOGLE + "notosansarabic/OFL.txt", "07fc70bfeb985cc1a87a8587d0a0c80bab11c86c9dc3fd95b6f0cb332f983e96"),
    "OFL-NotoSansMono.txt": (GOOGLE + "notosansmono/OFL.txt", "cee9892f9f0cc8fe882c9e9537ee6a89621d86ee7ceaf70b02e2b2b1c25c061a"),
    "OFL-Barlow.txt": (GOOGLE + "barlow/OFL.txt", "186d750eb496a4c17a76385f82be6aea2ac1cf2de074a811d63786cf374ea73f"),
    "MaterialSymbols.ttf": (MATERIAL + SIMBOLOS + ".ttf", "f7837ba8573d9a7a74931618ced8307bc81f96d49af296bf6c8052c772ed5282"),
    "MaterialSymbols.codepoints": (MATERIAL + SIMBOLOS + ".codepoints", "a7404d9e5a1b63f496cf05ace45d386075886b5a7f123fba9f29527cb6006fde"),
    "LICENSE-MaterialSymbols.txt": (MATERIAL + "LICENSE", "58d1e17ffe5109a7ae296caafcadfdbe6a7d176f0bc4ab01e12a689b0499d8bd"),
}

# Latim (com o turco), cirílico, pontuação, moedas, setas e formas.
LATIM = "U+0020-007E,U+00A0-024F,U+0259,U+02B0-036F,U+0400-052F,U+1E00-1EFF,U+2000-206F,U+20A0-20C0,U+2100-214F,U+2190-21FF,U+2200-22FF,U+25A0-25FF,U+2713-2717,U+FFFD"
ARABE = "U+0020-0040,U+00A0,U+00AB,U+00BB,U+0600-06FF,U+0750-077F,U+08A0-08FF,U+200C-200F,U+2010-2027,U+25CC,U+FB50-FDFF,U+FE70-FEFF"

# Cada código de `ic::*` (ui/theme.rs) → o ícone do Material Symbols e o tamanho em relação ao desenho original.
# O Segoe enche o quadrado inteiro e o Material deixa margem (1,15); os botões da janela são menores.
ICONES = {
    0xE80F: ("home", 1.15), 0xE7F4: ("desktop_windows", 1.15), 0xE7FC: ("sports_esports", 1.15),
    0xE9D9: ("monitoring", 1.1), 0xE713: ("settings", 1.15), 0xE768: ("play_arrow", 1.25), 0xE73E: ("check", 1.15),
    0xE7BA: ("warning", 1.1), 0xE783: ("error", 1.15), 0xE946: ("info", 1.15), 0xE896: ("download", 1.15),
    0xE8B7: ("folder", 1.15), 0xE895: ("sync", 1.15), 0xE76B: ("chevron_left", 1.25), 0xE76C: ("chevron_right", 1.25),
    0xE921: ("remove", 1.6), 0xE922: ("check_box_outline_blank", 1.1), 0xE923: ("filter_none", 1.05),
    0xE8BB: ("close", 1.6), 0xEC4A: ("speed", 1.15), 0xE9D2: ("bar_chart", 1.25), 0xE945: ("bolt", 1.15),
    0xE91B: ("image", 1.15), 0xE897: ("help", 1.15), 0xEA18: ("shield", 1.15), 0xE8C8: ("content_copy", 1.15),
    0xE7B8: ("deployed_code", 1.15), 0xE765: ("keyboard", 1.15), 0xE962: ("mouse", 1.15), 0xE706: ("light_mode", 1.15),
    0xE72C: ("refresh", 1.15), 0xE711: ("close", 1.15), 0xE72B: ("arrow_back", 1.15), 0xE72A: ("arrow_forward", 1.15),
    0xE734: ("star", 1.15), 0xEC0A: ("eco", 1.15), 0xEC49: ("speed", 1.15), 0xE8A7: ("open_in_new", 1.15),
    0xE8E5: ("draft", 1.15), 0xE74E: ("save", 1.15), 0xE774: ("language", 1.15), 0xE70E: ("keyboard_arrow_up", 1.25),
}
ESTRELA_CHEIA = 0xE735


def baixar(pasta):
    pasta.mkdir(parents=True, exist_ok=True)
    for nome, (url, sha) in ORIGENS.items():
        destino = pasta / nome
        if not destino.is_file():
            with urllib.request.urlopen(urllib.parse.quote(url, safe=":/"), timeout=90) as r:
                destino.write_bytes(r.read())
        achado = hashlib.sha256(destino.read_bytes()).hexdigest()
        if achado != sha:
            sys.exit(f"SHA-256 errado em {nome}: {achado}")


def cortar(fonte, unicodes, saida):
    opcoes = subset.Options()
    opcoes.layout_features = ["*"]
    opcoes.name_IDs = [0, 1, 2, 4, 6, 13, 14]
    opcoes.hinting = False
    opcoes.notdef_outline = True
    s = subset.Subsetter(opcoes)
    s.populate(unicodes=subset.parse_unicodes(unicodes))
    s.subset(fonte)
    fonte.recalcTimestamp = False
    fonte.save(saida)


def renomear(fonte, familia, peso):
    for r in fonte["name"].names:
        if r.nameID in (1, 4, 6):
            r.string = familia.replace(" ", "") if r.nameID == 6 else familia
    fonte["OS/2"].usWeightClass = peso
    fonte["OS/2"].usWidthClass = 5


def texto(origem, saida, unicodes, familia, peso, eixos=None):
    fonte = TTFont(origem, recalcTimestamp=False)
    if eixos:
        fonte = instantiateVariableFont(fonte, eixos)
    renomear(fonte, familia, peso)
    cortar(fonte, unicodes, saida)


def estatica(origem, eixos):
    b = io.BytesIO()
    instantiateVariableFont(TTFont(origem, recalcTimestamp=False), eixos).save(b)
    b.seek(0)
    return TTFont(b, recalcTimestamp=False)


def icones(pasta, saida):
    nomes = dict(l.split() for l in (pasta / "MaterialSymbols.codepoints").read_text().splitlines())
    eixos = {"FILL": 0, "GRAD": 0, "opsz": 20, "wght": 300}
    fonte = estatica(pasta / "MaterialSymbols.ttf", eixos)
    cheia = estatica(pasta / "MaterialSymbols.ttf", eixos | {"FILL": 1})
    cmap = fonte.getBestCmap()
    glifos, metricas = fonte["glyf"], fonte["hmtx"]
    upm = fonte["head"].unitsPerEm
    meio = upm / 2

    def glifo(origem, nome):
        g = cmap[int(nomes[nome], 16)]
        # O preenchido é outro glifo (`.fill`), que a fonte troca por uma regra de substituição, não pelo cmap.
        if origem is cheia:
            g += ".fill"
        return origem["glyf"][g]

    # Cada código novo ganha o seu próprio glifo (dois códigos podem usar o mesmo desenho em tamanhos diferentes),
    # posto por cima de um ícone que não usamos.
    usados = {cmap[int(nomes[n], 16)] for n, _ in ICONES.values()}
    # Sem repetir: vários códigos do Material apontam para o mesmo glifo.
    vagas = iter(dict.fromkeys(g for c, g in sorted(cmap.items()) if c >= 0xE000 and g not in usados))
    mapa = {}
    pedidos = [(c, fonte, n, e) for c, (n, e) in ICONES.items()] + [(ESTRELA_CHEIA, cheia, "star", 1.15)]
    for codigo, origem, nome, escala in pedidos:
        g = glifo(origem, nome)
        coords, fins, flags = g.getCoordinates(origem["glyf"])
        novo = type(g)()
        novo.numberOfContours = g.numberOfContours
        novo.coordinates = coords.copy()
        novo.coordinates.translate((-meio, -meio))
        novo.coordinates.scale((escala, escala))
        novo.coordinates.translate((meio, meio))
        novo.coordinates.toInt()
        novo.endPtsOfContours, novo.flags = list(fins), flags.copy()
        novo.program = ttProgram.Program()
        novo.program.fromBytecode(b"")
        vaga = next(vagas)
        glifos[vaga] = novo
        novo.recalcBounds(glifos)
        metricas[vaga] = (upm, novo.xMin)
        mapa[codigo] = vaga
    for tabela in fonte["cmap"].tables:
        if tabela.isUnicode():
            tabela.cmap.update(mapa)
    renomear(fonte, "AAL Icones", 400)
    fonte["name"].setName("Material Symbols Outlined (subconjunto), Google, Apache-2.0", 0, 3, 1, 0x409)
    for t in ("GSUB", "GPOS", "GDEF"):
        if t in fonte:
            del fonte[t]
    cortar(fonte, ",".join(f"U+{c:04X}" for c in mapa), saida)


def main():
    pasta = Path(sys.argv[1] if len(sys.argv) > 1 else "baixados")
    aqui = Path(__file__).resolve().parent
    baixar(pasta)
    # A largura 93 do Noto Sans é a que mais se aproxima da Segoe UI (mesma frase, mesma largura).
    for peso in (400, 600, 700):
        texto(pasta / "NotoSans.ttf", aqui / f"texto-{peso}.ttf", LATIM, "AAL Texto", peso, {"wght": peso, "wdth": 93})
        texto(pasta / "NotoSansArabic.ttf", aqui / f"arabe-{peso}.ttf", ARABE, "Noto Sans Arabic", peso, {"wght": peso, "wdth": 93})
    # Os títulos (no Windows, Bahnschrift): Barlow no latim (a largura normal é a que mais se aproxima); o cirílico vem do Noto Sans semicondensado.
    texto(pasta / "Barlow-Bold.ttf", aqui / "titulo-700.ttf", LATIM, "AAL Titulo", 700)
    texto(pasta / "Barlow-SemiBold.ttf", aqui / "titulo-600.ttf", LATIM, "AAL Titulo", 600)
    texto(pasta / "NotoSans.ttf", aqui / "cirilico-titulo-700.ttf", LATIM, "AAL Cirilico", 700, {"wght": 700, "wdth": 87.5})
    texto(pasta / "NotoSansMono.ttf", aqui / "mono-400.ttf", LATIM + ",U+2500-259F", "AAL Mono", 400, {"wght": 400, "wdth": 87.5})
    icones(pasta, aqui / "icones.ttf")
    for nome in ORIGENS:
        if nome.startswith(("OFL-", "LICENSE-")):
            shutil.copyfile(pasta / nome, aqui / nome)


if __name__ == "__main__":
    main()
