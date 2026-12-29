// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! O desenho da janela. `Gfx` é o que as telas usam; quem desenha de fato é a `Tela` de cada sistema: Direct2D no
//! Windows (`win.rs`) e um desenho próprio por software no Linux (`linux.rs`). As duas têm os mesmos métodos.
//!
//! Duas coisas acontecem aqui, no caminho de todo desenho, para as telas não precisarem saber delas:
//! - o texto é traduzido (`crate::i18n::tr`);
//! - em árabe a tela inteira é espelhada (a barra lateral vai para a direita), e as setas trocam de lado.
//!
//! As medidas são DIPs, pixels a 96 DPI.

#[cfg(windows)]
mod win;
#[cfg(windows)]
use win as plataforma;
#[cfg(not(windows))]
mod linux;
#[cfg(not(windows))]
use linux as plataforma;

pub use plataforma::Tela;

use super::theme::ic;
use crate::i18n::{self, tr};

/// As imagens de fundo que vêm no próprio launcher, com o nome que vai na lista de fundos no lugar do caminho.
/// São cenários originais: a arte do jogo só é lida da cópia de quem joga.
pub static EMBUTIDAS: [(&str, &[u8]); 3] = [
    ("Entardecer em Leonida", include_bytes!("../../../assets/fundos/entardecer.jpg")),
    ("Noite na baía", include_bytes!("../../../assets/fundos/noite.jpg")),
    ("Neon à beira-mar", include_bytes!("../../../assets/fundos/neon.jpg")),
];

/// O que vem antes do nome de uma embutida quando ela vai espelhada, junto com a tela em árabe: a parte escura dela
/// tem que continuar atrás dos painéis.
const ESPELHADA: &str = "espelhada:";

/// Vira a imagem da esquerda para a direita, se `caminho` pede.
fn espelhar(caminho: &str, p: &mut Pixels) {
    if caminho.starts_with(ESPELHADA) {
        for linha in p.bgra.chunks_exact_mut(p.w as usize * 4) {
            linha.as_chunks_mut::<4>().0.reverse();
        }
    }
}

/// O arquivo de uma imagem de fundo: uma das embutidas ou um do disco.
fn bytes_da_imagem(caminho: &str) -> Result<std::borrow::Cow<'static, [u8]>, String> {
    let caminho = caminho.strip_prefix(ESPELHADA).unwrap_or(caminho);
    match EMBUTIDAS.iter().find(|(nome, _)| *nome == caminho) {
        Some((_, dados)) => Ok((*dados).into()),
        None => std::fs::read(caminho).map(Into::into).map_err(|e| e.to_string()),
    }
}

/// Uma cor RGBA, de 0 a 1 (alfa direto, não pré-multiplicado).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cor(pub f32, pub f32, pub f32, pub f32);

impl Cor {
    pub const fn hex(rgb: u32) -> Self {
        Cor(((rgb >> 16) & 0xff) as f32 / 255.0, ((rgb >> 8) & 0xff) as f32 / 255.0, (rgb & 0xff) as f32 / 255.0, 1.0)
    }
    pub const fn a(self, alfa: f32) -> Self {
        Cor(self.0, self.1, self.2, alfa)
    }
}

/// Um retângulo em DIPs.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ret {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Ret {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Ret { x, y, w, h }
    }
    pub fn contem(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
    pub fn direita(&self) -> f32 {
        self.x + self.w
    }
    pub fn baixo(&self) -> f32 {
        self.y + self.h
    }
    pub fn expandir(&self, d: f32) -> Ret {
        Ret::new(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
    pub fn centro_y(&self) -> f32 {
        self.y + self.h * 0.5
    }
}

/// As famílias de letra que a tela usa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Familia {
    /// Bahnschrift: títulos, números e o botão JOGAR.
    Titulos,
    /// Segoe UI Variable (Windows 11) ou Segoe UI: o texto corrido.
    Texto,
    /// Segoe Fluent Icons (Windows 11) ou Segoe MDL2 Assets (Windows 10): os ícones.
    Icones,
    Mono,
}

/// Os tipos de letra da tela.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Estilo {
    Heroi,
    Titulo,
    Marca,
    Jogar,
    Secao,
    /// Os números grandes das caixas do Performance Center.
    Kpi,
    Aba,
    Botao,
    Sub,
    Corpo,
    Forte,
    FortePequeno,
    Pequeno,
    Mini,
    Mono,
    IconeP,
    Icone,
    IconeG,
}

impl Estilo {
    /// Família, tamanho, peso, largura (4 semicondensada, 5 normal) e espaço entre as letras.
    fn spec(self) -> (Familia, f32, i32, i32, f32) {
        match self {
            Estilo::Heroi => (Familia::Titulos, 60.0, 700, 4, 3.0),
            Estilo::Titulo => (Familia::Titulos, 30.0, 700, 4, 1.5),
            Estilo::Marca => (Familia::Titulos, 17.0, 700, 5, 2.5),
            Estilo::Jogar => (Familia::Titulos, 21.0, 700, 5, 3.0),
            Estilo::Secao => (Familia::Titulos, 12.0, 600, 5, 1.6),
            Estilo::Kpi => (Familia::Titulos, 26.0, 700, 4, 0.4),
            Estilo::Aba => (Familia::Texto, 13.5, 600, 5, 0.0),
            Estilo::Botao => (Familia::Texto, 12.5, 600, 5, 0.0),
            Estilo::Sub => (Familia::Texto, 15.0, 400, 5, 0.0),
            Estilo::Corpo => (Familia::Texto, 13.0, 400, 5, 0.0),
            Estilo::Forte => (Familia::Texto, 13.5, 600, 5, 0.0),
            Estilo::FortePequeno => (Familia::Texto, 12.0, 600, 5, 0.0),
            Estilo::Pequeno => (Familia::Texto, 11.5, 400, 5, 0.0),
            Estilo::Mini => (Familia::Texto, 9.5, 700, 5, 0.6),
            Estilo::Mono => (Familia::Mono, 11.5, 400, 5, 0.0),
            Estilo::IconeP => (Familia::Icones, 12.0, 400, 5, 0.0),
            Estilo::Icone => (Familia::Icones, 16.0, 400, 5, 0.0),
            Estilo::IconeG => (Familia::Icones, 20.0, 400, 5, 0.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Alinha {
    Esq,
    Centro,
    Dir,
}

/// Como a imagem de fundo é enquadrada na janela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Enquadra {
    /// A tela inicial com a imagem de fundo preenchendo a janela.
    Heroi,
    /// As outras telas: a imagem cobrindo tudo, centrada.
    Centro,
}

/// As cores de um gráfico de linha (`Gfx::grafico_linha_area`): a linha vai de `inicio` (à esquerda) a `fim` (à direita)
/// e a área embaixo nasce forte em cima e some embaixo. Cada paleta tem os próprios nomes de pincel no cache: um nome,
/// uma paleta (como em `Gfx::degrade`).
#[derive(Clone, Copy, Debug)]
pub struct PaletaGrafico {
    pub linha: &'static str,
    pub brilho: &'static str,
    pub area: &'static str,
    pub ponto: &'static str,
    pub inicio: Cor,
    pub fim: Cor,
}

/// Pixels BGRA pré-multiplicados, prontos para virar imagem.
pub(super) struct Pixels {
    pub(super) w: u32,
    pub(super) h: u32,
    pub(super) bgra: Vec<u8>,
}

/// Os segmentos de Bézier (controle 1, controle 2, ponto final) de uma curva suave que passa por todos os `pts`
/// (Catmull-Rom uniforme). Os controles ficam presos entre `min_y` e `max_y`: como a curva fica dentro do contorno dos
/// seus pontos de controle, ela nunca sai da área do gráfico.
pub(crate) fn curva_suave(pts: &[(f32, f32)], min_y: f32, max_y: f32) -> Vec<[(f32, f32); 3]> {
    let n = pts.len();
    let mut out = Vec::with_capacity(n.saturating_sub(1));
    for i in 0..n.saturating_sub(1) {
        let p0 = pts[i.saturating_sub(1)];
        let (p1, p2) = (pts[i], pts[i + 1]);
        let p3 = pts[(i + 2).min(n - 1)];
        let c1 = (p1.0 + (p2.0 - p0.0) / 6.0, (p1.1 + (p2.1 - p0.1) / 6.0).clamp(min_y, max_y));
        let c2 = (p2.0 - (p3.0 - p1.0) / 6.0, (p2.1 - (p3.1 - p1.1) / 6.0).clamp(min_y, max_y));
        out.push([c1, c2, p2]);
    }
    out
}

/// A cor do degradê `paradas` na posição `t` (de 0 a 1), misturando as duas paradas vizinhas.
pub(crate) fn cor_no_degrade(paradas: &[(f32, Cor)], t: f32) -> Cor {
    let Some(&(p0, c0)) = paradas.first() else { return Cor(1.0, 1.0, 1.0, 1.0) };
    if t <= p0 {
        return c0;
    }
    for par in paradas.windows(2) {
        let ((pa, a), (pb, b)) = (par[0], par[1]);
        if t <= pb {
            let f = if pb > pa { (t - pa) / (pb - pa) } else { 1.0 };
            return Cor(a.0 + (b.0 - a.0) * f, a.1 + (b.1 - a.1) * f, a.2 + (b.2 - a.2) * f, a.3 + (b.3 - a.3) * f);
        }
    }
    paradas.last().map_or(c0, |p| p.1)
}

/// Centraliza a imagem dentro da janela, preservando a razão de aspecto.
fn enquadrar(iw: f32, ih: f32, janela: Ret, enq: Enquadra) -> (f32, f32, f32) {
    let capa = (janela.w / iw).max(janela.h / ih);
    let zoom = if matches!(enq, Enquadra::Centro) { 1.08 } else { 1.0 };
    let s = capa * zoom;
    let (dw, dh) = (iw * s, ih * s);
    let ox = (janela.x + (janela.w - dw) / 2.0).clamp(janela.direita() - dw, janela.x);
    let oy = (janela.y + (janela.h - dh) / 2.0).clamp(janela.baixo() - dh, janela.y);
    (ox, oy, s)
}

/// Desfoque por caixas (`passes` vezes na horizontal e na vertical): com 3 passes fica bem perto do gaussiano.
fn desfocar(img: &mut Pixels, raio: usize, passes: usize) {
    let (w, h) = (img.w as usize, img.h as usize);
    let mut tmp = vec![0u8; img.bgra.len()];
    for _ in 0..passes {
        caixa(&img.bgra, &mut tmp, w, h, raio, true);
        caixa(&tmp, &mut img.bgra, w, h, raio, false);
    }
}

fn caixa(src: &[u8], dst: &mut [u8], w: usize, h: usize, raio: usize, horizontal: bool) {
    let (linhas, compr) = if horizontal { (h, w) } else { (w, h) };
    let div = (2 * raio + 1) as u32;
    let idx = |l: usize, i: usize| if horizontal { (l * w + i) * 4 } else { (i * w + l) * 4 };
    for l in 0..linhas {
        for c in 0..4 {
            let px = |i: isize| src[idx(l, i.clamp(0, compr as isize - 1) as usize) + c] as u32;
            let mut soma: u32 = (-(raio as isize)..=raio as isize).map(px).sum();
            for i in 0..compr {
                dst[idx(l, i) + c] = ((soma + div / 2) / div) as u8;
                soma += px(i as isize + raio as isize + 1);
                soma -= px(i as isize - raio as isize);
            }
        }
    }
}


/// A marca num quadro de 64 por 64, já cortada pela lâmina: o contorno e o furo do "A" acima do corte e abaixo dele.
fn marca() -> Vec<Vec<(f32, f32)>> {
    const CONTORNO: [(f32, f32); 8] = [(24.0, 6.0), (43.0, 6.0), (58.0, 58.0), (43.0, 58.0), (40.4, 48.0), (22.0, 48.0), (17.0, 58.0), (2.0, 58.0)];
    const FURO: [(f32, f32); 3] = [(34.5, 19.0), (26.0, 37.0), (38.0, 37.0)];
    // A lâmina desce 14 da direita para a esquerda e tem 5 de altura.
    let acima = |p: (f32, f32)| 44.0 - 14.0 / 64.0 * p.0 - p.1;
    let abaixo = |p: (f32, f32)| p.1 - (49.0 - 14.0 / 64.0 * p.0);
    let cortar = |f: &[(f32, f32)], lado: &dyn Fn((f32, f32)) -> f32| {
        let mut fica = Vec::new();
        for i in 0..f.len() {
            let (a, b) = (f[i], f[(i + 1) % f.len()]);
            let (da, db) = (lado(a), lado(b));
            if da >= 0.0 {
                fica.push(a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                let t = da / (da - db);
                fica.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            }
        }
        fica
    };
    let mut figuras = Vec::new();
    for lado in [&acima as &dyn Fn((f32, f32)) -> f32, &abaixo] {
        figuras.extend([&CONTORNO[..], &FURO].map(|f| cortar(f, lado)));
    }
    figuras.retain(|f| f.len() > 2);
    figuras
}

/// O desenho que as telas usam: traduz, espelha (em árabe) e passa para a `Tela` do sistema.
pub struct Gfx {
    t: Tela,
}

impl Gfx {
    pub fn nova(t: Tela) -> Self {
        Gfx { t }
    }

    /// O desenho do sistema, para a janela (tamanho, DPI, imagens de fundo).
    pub fn tela(&mut self) -> &mut Tela {
        &mut self.t
    }

    /// A posição `x` no desenho espelhado: o mouse passa por aqui antes de procurar os botões.
    pub fn espelha_x(&self, x: f32) -> f32 {
        if i18n::rtl() { self.t.tamanho().0 - x } else { x }
    }

    fn m(&self, r: Ret) -> Ret {
        if i18n::rtl() { Ret::new(self.t.tamanho().0 - r.x - r.w, r.y, r.w, r.h) } else { r }
    }

    fn p(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (self.espelha_x(x), y)
    }

    fn al(al: Alinha) -> Alinha {
        match al {
            Alinha::Esq if i18n::rtl() => Alinha::Dir,
            Alinha::Dir if i18n::rtl() => Alinha::Esq,
            outro => outro,
        }
    }

    /// As setas dos ícones trocam de lado na tela espelhada; todo o resto é texto e passa pela tradução.
    fn t(s: &str) -> std::borrow::Cow<'_, str> {
        if i18n::rtl() {
            for (a, b) in [(ic::ESQ, ic::DIR), (ic::VOLTAR, ic::AVANCAR)] {
                if s == a {
                    return b.into();
                }
                if s == b {
                    return a.into();
                }
            }
        }
        tr(s)
    }

    pub fn comecar(&mut self, fundo: Cor) -> bool {
        self.t.comecar(fundo)
    }
    pub fn terminar(&mut self) {
        self.t.terminar();
    }
    pub fn tamanho(&self) -> (f32, f32) {
        self.t.tamanho()
    }
    pub fn retangulo(&self, r: Ret, cor: Cor) {
        self.t.retangulo(self.m(r), cor);
    }
    pub fn arredondado(&self, r: Ret, raio: f32, cor: Cor) {
        self.t.arredondado(self.m(r), raio, cor);
    }
    pub fn contorno(&self, r: Ret, raio: f32, cor: Cor, largura: f32) {
        self.t.contorno(self.m(r), raio, cor, largura);
    }
    pub fn linha(&self, x0: f32, y0: f32, x1: f32, y1: f32, cor: Cor, largura: f32) {
        self.t.linha(self.espelha_x(x0), y0, self.espelha_x(x1), y1, cor, largura);
    }
    pub fn circulo(&self, x: f32, y: f32, raio: f32, cor: Cor) {
        self.t.circulo(self.espelha_x(x), y, raio, cor);
    }
    pub fn anel(&self, x: f32, y: f32, raio: f32, cor: Cor, largura: f32) {
        self.t.anel(self.espelha_x(x), y, raio, cor, largura);
    }
    pub fn sombra(&self, r: Ret, raio: f32, cor: Cor, espalhar: f32, desce: f32) {
        self.t.sombra(self.m(r), raio, cor, espalhar, desce);
    }
    pub fn degrade(&self, nome: &'static str, paradas: &[(f32, Cor)], r: Ret, raio: f32, de: (f32, f32), ate: (f32, f32)) {
        self.t.degrade(nome, paradas, self.m(r), raio, self.p(de), self.p(ate));
    }
    pub fn brilho(&self, nome: &'static str, cor: Cor, x: f32, y: f32, raio: f32, alfa: f32) {
        self.t.brilho(nome, cor, self.espelha_x(x), y, raio, alfa);
    }
    pub fn barra_gradiente(&self, r: Ret, frac: f32, nome: &'static str, paradas: &[(f32, Cor)]) {
        self.t.barra_gradiente(self.m(r), frac, nome, paradas);
    }
    pub fn grafico_linha_area(&self, r: Ret, valores: &[f32], teto: f32, guias: &[f32], p: &PaletaGrafico) {
        self.t.grafico_linha_area(self.m(r), valores, teto, guias, p);
    }
    pub fn cena_miniatura(&self, r: Ret, raio: f32) {
        self.t.cena_miniatura(self.m(r), raio);
    }
    pub fn horizonte(&self, r: Ret, opacidade: f32) {
        self.t.horizonte(self.m(r), opacidade);
    }
    pub fn recortar(&self, r: Ret) {
        self.t.recortar(self.m(r));
    }
    pub fn soltar(&self) {
        self.t.soltar();
    }
    /// Tudo o que for desenhado até `fim_camada` sai com a opacidade `opacidade`; `false` se a camada não abriu.
    pub fn camada(&self, r: Ret, opacidade: f32) -> bool {
        self.t.camada(self.m(r), opacidade)
    }
    pub fn fim_camada(&self) {
        self.t.fim_camada();
    }
    pub fn vidro(&self, janela: Ret, r: Ret, raio: f32, enq: Enquadra) {
        self.t.vidro(self.m(janela), self.m(r), raio, enq);
    }
    pub fn fundo(&self, janela: Ret, parte: Ret, enq: Enquadra, borrada: bool, opacidade: f32) {
        self.t.fundo(self.m(janela), self.m(parte), enq, borrada, opacidade);
    }
    pub fn definir_fundos(&mut self, lista: &[String]) {
        if !i18n::rtl() {
            return self.t.definir_fundos(lista);
        }
        let embutida = |f: &String| EMBUTIDAS.iter().any(|(nome, _)| nome == f);
        let lista: Vec<String> = lista.iter().map(|f| if embutida(f) { format!("{ESPELHADA}{f}") } else { f.clone() }).collect();
        self.t.definir_fundos(&lista);
    }
    pub fn proximo_fundo(&mut self) -> bool {
        self.t.proximo_fundo()
    }
    pub fn fundo_atual(&self) -> Option<&str> {
        self.t.fundo_atual().map(|f| f.strip_prefix(ESPELHADA).unwrap_or(f))
    }
    pub fn qtd_fundos(&self) -> usize {
        self.t.qtd_fundos()
    }
    pub fn tick_fundos(&mut self) -> bool {
        self.t.tick_fundos()
    }
    /// A marca do Acontese no meio de `r`: o "A" inclinado, cortado por uma lâmina, com as cores do pôr do sol. É a mesma
    /// que o motor desenha no F9 e no F10 (`larp-gpu/src/overlay/tema.rs`, `mark`) e a do ícone (`icone/gerar.py`).
    pub fn logo_marca(&self, r: Ret) {
        let r = self.m(r);
        let lado = r.w.min(r.h);
        let (x, y) = (r.x + (r.w - lado) / 2.0, r.y + (r.h - lado) / 2.0);
        let mut figuras = marca();
        for p in figuras.iter_mut().flatten() {
            *p = (x + p.0 * lado / 64.0, y + p.1 * lado / 64.0);
        }
        self.t.figuras("marca", &figuras, &super::theme::POR_DO_SOL, (x, y), (x + lado, y + lado));
    }

    /// Uma linha de texto em `r` (cortada com "…" se não couber); volta a largura e a altura do texto.
    pub fn texto(&self, s: &str, e: Estilo, r: Ret, al: Alinha, cor: Cor) -> (f32, f32) {
        self.t.texto(&Self::t(s), e, self.m(r), Self::al(al), cor)
    }
    /// Uma linha de texto centrada na vertical em `r`.
    pub fn texto_meio(&self, s: &str, e: Estilo, r: Ret, al: Alinha, cor: Cor) -> (f32, f32) {
        self.t.texto_meio(&Self::t(s), e, self.m(r), Self::al(al), cor)
    }
    /// Uma linha de texto pintada com o degradê `nome` na direção de `de` para `ate` (coordenadas da janela).
    #[allow(clippy::too_many_arguments)]
    pub fn texto_degrade(&self, s: &str, e: Estilo, r: Ret, al: Alinha, nome: &'static str, paradas: &[(f32, Cor)], de: (f32, f32), ate: (f32, f32)) {
        self.t.texto_degrade(&Self::t(s), e, self.m(r), Self::al(al), nome, paradas, self.p(de), self.p(ate));
    }
    /// Texto em várias linhas na largura de `r`; volta a altura usada.
    pub fn paragrafo(&self, s: &str, e: Estilo, r: Ret, cor: Cor) -> f32 {
        self.t.paragrafo(&Self::t(s), e, self.m(r), Self::al(Alinha::Esq), cor)
    }
    /// A altura que `s` ocupa em várias linhas na largura `largura`.
    pub fn altura_paragrafo(&self, s: &str, e: Estilo, largura: f32) -> f32 {
        self.t.altura_paragrafo(&Self::t(s), e, largura)
    }
    /// A largura e a altura de `s` numa linha.
    pub fn medir(&self, s: &str, e: Estilo) -> (f32, f32) {
        self.t.medir(&Self::t(s), e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_marca_e_cortada_pela_lamina() {
        let f = marca();
        assert_eq!(f.len(), 3, "em cima o contorno e o furo, embaixo só o contorno");
        let na_lamina = |p: &(f32, f32)| (44.01 - 14.0 / 64.0 * p.0 < p.1) && (p.1 < 48.99 - 14.0 / 64.0 * p.0);
        assert!(f.iter().flatten().all(|p| !na_lamina(p) && (0.0..=64.0).contains(&p.0) && (0.0..=64.0).contains(&p.1)));
    }

    #[test]
    fn desfoque_mantem_imagem_lisa() {
        let mut p = Pixels { w: 16, h: 9, bgra: vec![200; 16 * 9 * 4] };
        desfocar(&mut p, 3, 3);
        assert!(p.bgra.iter().all(|&v| v == 200));
    }

    #[test]
    fn desfoque_espalha_um_ponto() {
        let mut p = Pixels { w: 21, h: 21, bgra: vec![0; 21 * 21 * 4] };
        let centro = (10 * 21 + 10) * 4;
        p.bgra[centro..centro + 4].copy_from_slice(&[255, 255, 255, 255]);
        desfocar(&mut p, 2, 1);
        assert!(p.bgra[centro] < 255);
        assert!(p.bgra[(10 * 21 + 12) * 4] > 0);
        assert_eq!(p.bgra[0], 0);
    }

    #[test]
    fn imagem_de_fundo_cobre_a_janela() {
        let (ox, oy, s) = enquadrar(1920.0, 1080.0, Ret::new(0.0, 0.0, 1180.0, 740.0), Enquadra::Heroi);
        assert!(ox <= 0.0 && oy <= 0.0 && 1920.0 * s >= 1180.0 && 1080.0 * s >= 740.0);
    }

    #[test]
    fn curva_suave_passa_pelos_pontos_e_nao_sai_da_area() {
        let pts = [(0.0, 50.0), (10.0, 0.0), (20.0, 100.0), (30.0, 0.0), (40.0, 60.0)];
        let segs = curva_suave(&pts, 0.0, 100.0);
        assert_eq!(segs.len(), pts.len() - 1);
        for (i, s) in segs.iter().enumerate() {
            // Cada segmento termina no ponto seguinte e os controles ficam entre os dois pontos e dentro da área.
            assert_eq!(s[2], pts[i + 1]);
            for c in [s[0], s[1]] {
                assert!(c.0 >= pts[i].0 && c.0 <= pts[i + 1].0, "controle fora do intervalo: {c:?}");
                assert!((0.0..=100.0).contains(&c.1), "controle fora da área: {c:?}");
            }
        }
        assert!(curva_suave(&pts[..1], 0.0, 100.0).is_empty());
    }

    #[test]
    fn cor_no_degrade_mistura_as_paradas() {
        let p = [(0.0, Cor(0.0, 0.0, 0.0, 1.0)), (0.5, Cor(1.0, 0.0, 0.0, 1.0)), (1.0, Cor(1.0, 1.0, 0.0, 1.0))];
        assert_eq!(cor_no_degrade(&p, -1.0), p[0].1);
        assert_eq!(cor_no_degrade(&p, 0.25), Cor(0.5, 0.0, 0.0, 1.0));
        assert_eq!(cor_no_degrade(&p, 0.75), Cor(1.0, 0.5, 0.0, 1.0));
        assert_eq!(cor_no_degrade(&p, 2.0), p[2].1);
    }

    #[test]
    fn ret_centro_e_bordas() {
        let r = Ret::new(10.0, 20.0, 100.0, 40.0);
        assert_eq!(r.direita(), 110.0);
        assert_eq!(r.baixo(), 60.0);
        assert_eq!(r.centro_y(), 40.0);
        assert!(r.contem(10.0, 20.0) && !r.contem(110.0, 20.0));
    }

}
