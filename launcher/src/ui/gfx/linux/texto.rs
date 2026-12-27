// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! O texto no Linux: o cosmic-text dispõe (junção das letras árabes, sentido da escrita, quebra e "…") e o swash
//! desenha cada letra. Só valem as fontes embutidas (`launcher/fontes/`), para a tela sair igual em qualquer distribuição.

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use cosmic_text::{
    Align, Attrs, Buffer, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, LayoutGlyph, Metrics, Shaping, SwashCache,
    SwashContent, Weight, Wrap, fontdb,
};
use tiny_skia::Pixmap;

use super::{Alinha, Area, Estilo, Familia, Pintura, bgra, com_cobertura, cor_no_degrade, por_cima};

macro_rules! fontes {
    ($($a:literal),*) => { [$(include_bytes!(concat!("../../../../fontes/", $a)) as &[u8]),*] };
}

const FONTES: [&[u8]; 11] = fontes!(
    "texto-400.ttf",
    "texto-600.ttf",
    "texto-700.ttf",
    "arabe-400.ttf",
    "arabe-600.ttf",
    "arabe-700.ttf",
    "titulo-600.ttf",
    "titulo-700.ttf",
    "cirilico-titulo-700.ttf",
    "mono-400.ttf",
    "icones.ttf"
);

#[derive(PartialEq, Eq, Hash)]
struct Chave {
    texto: String,
    estilo: Estilo,
    largura: u32,
    alinha: Alinha,
    quebra: bool,
}

/// Um texto já disposto: cada letra com a linha de base dela, em DIPs.
pub(super) struct Disposto {
    letras: Vec<(LayoutGlyph, f32)>,
    pub(super) w: f32,
    pub(super) h: f32,
}

pub(super) struct Texto {
    fontes: FontSystem,
    letras: SwashCache,
    cache: HashMap<Chave, (Rc<Disposto>, u64)>,
}

impl Texto {
    pub(super) fn new() -> Self {
        let mut db = fontdb::Database::new();
        for dados in FONTES {
            db.load_font_source(fontdb::Source::Binary(Arc::new(dados)));
        }
        Texto { fontes: FontSystem::new_with_locale_and_db("pt-BR".to_owned(), db), letras: SwashCache::new(), cache: HashMap::new() }
    }

    pub(super) fn limpar(&mut self, quadro: u64) {
        if self.cache.len() > 600 {
            self.cache.retain(|_, (_, usado)| quadro.saturating_sub(*usado) < 120);
        }
    }

    pub(super) fn dispor(&mut self, texto: &str, e: Estilo, largura: f32, alinha: Alinha, quebra: bool, quadro: u64) -> Rc<Disposto> {
        let chave = Chave { texto: texto.to_owned(), estilo: e, largura: (largura * 4.0) as u32, alinha, quebra };
        if let Some((d, usado)) = self.cache.get_mut(&chave) {
            *usado = quadro;
            return d.clone();
        }
        let d = Rc::new(self.montar(texto, e, largura.max(1.0), alinha, quebra));
        self.cache.insert(chave, (d.clone(), quadro));
        d
    }

    fn montar(&mut self, texto: &str, e: Estilo, largura: f32, alinha: Alinha, quebra: bool) -> Disposto {
        let (familia, tamanho, peso, _, espaco) = e.spec();
        // A Barlow é um pouco mais larga que a Bahnschrift neste tamanho: com o espaço menor, "NOVIDADES" cabe.
        let espaco = if e == Estilo::Secao { 1.3 } else { espaco };
        // As alturas de linha da Segoe UI, da Bahnschrift e da Consolas.
        let (nome, linha) = match familia {
            Familia::Titulos if texto.chars().any(|c| matches!(c as u32, 0x0400..=0x052F)) => ("AAL Cirilico", 1.2),
            Familia::Titulos => ("AAL Titulo", 1.2),
            Familia::Texto => ("AAL Texto", 1.33),
            Familia::Icones => ("AAL Icones", 1.0),
            Familia::Mono => ("AAL Mono", 1.17),
        };
        let rtl = crate::i18n::texto_rtl(texto);
        let mut attrs = Attrs::new().family(Family::Name(nome)).weight(Weight(peso as u16));
        if espaco > 0.0 && !rtl {
            attrs = attrs.letter_spacing(espaco / tamanho);
        }
        // Com letra árabe a linha é da direita para a esquerda mesmo que comece por uma palavra latina (a marca U+200F).
        let com_marca;
        let texto = if rtl {
            com_marca = texto.split('\n').map(|l| format!("\u{200F}{l}")).collect::<Vec<_>>().join("\n");
            &com_marca
        } else {
            texto
        };
        let alinha = match alinha {
            Alinha::Esq => Align::Left,
            Alinha::Centro => Align::Center,
            Alinha::Dir => Align::Right,
        };
        let altura = tamanho * linha;
        let mut b = Buffer::new(&mut self.fontes, Metrics::new(tamanho, altura));
        b.set_wrap(if quebra { Wrap::WordOrGlyph } else { Wrap::None });
        if !quebra {
            b.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
        }
        // A folga evita cortar um texto que tem exatamente a largura medida.
        b.set_size(Some(largura + 0.5), None);
        b.set_text(texto, &attrs, Shaping::Advanced, Some(alinha));
        b.shape_until_scroll(&mut self.fontes, false);
        let mut d = Disposto { letras: Vec::new(), w: 0.0, h: 0.0 };
        for run in b.layout_runs() {
            d.w = d.w.max(run.line_w);
            d.h = d.h.max(run.line_top + run.line_height);
            // Os ícones ocupam o quadrado do tamanho da letra, com a linha de base embaixo dele.
            let base = if familia == Familia::Icones { run.line_top + tamanho } else { run.line_y };
            d.letras.extend(run.glyphs.iter().map(|g| (g.clone(), base)));
        }
        if d.h == 0.0 {
            d.h = altura;
        }
        d
    }

    /// Desenha `d` com o canto em `origem` (DIPs) num quadro de `escala` pixels por DIP.
    pub(super) fn desenhar(&mut self, d: &Disposto, origem: (f32, f32), escala: f32, recorte: Area, pm: &mut Pixmap, pintura: Pintura) {
        let largura = pm.width() as usize;
        let pixels = pm.data_mut();
        for (g, base) in &d.letras {
            let f = g.physical((origem.0 * escala, (origem.1 + base) * escala), escala);
            let Some(img) = self.letras.get_image(&mut self.fontes, f.cache_key) else { continue };
            if img.content != SwashContent::Mask {
                continue;
            }
            let (x, y) = (f.x + img.placement.left, f.y - img.placement.top);
            let w = img.placement.width as i32;
            let v = Area { x0: x, y0: y, x1: x + w, y1: y + img.placement.height as i32 }.cruzar(recorte);
            for py in v.y0..v.y1 {
                for px in v.x0..v.x1 {
                    let c = img.data[((py - y) * w + (px - x)) as usize];
                    if c == 0 {
                        continue;
                    }
                    let cor = match pintura {
                        Pintura::Cor(c) => c,
                        Pintura::Degrade(paradas, de, ate) => {
                            let (dx, dy) = (ate.0 - de.0, ate.1 - de.1);
                            let n = (dx * dx + dy * dy).max(1e-6);
                            let t = (((px as f32 + 0.5) / escala - de.0) * dx + ((py as f32 + 0.5) / escala - de.1) * dy) / n;
                            cor_no_degrade(paradas, t.clamp(0.0, 1.0))
                        }
                    };
                    let i = (py as usize * largura + px as usize) * 4;
                    por_cima(&mut pixels[i..i + 4], com_cobertura(bgra(cor), c as f32 / 255.0));
                }
            }
        }
    }
}
