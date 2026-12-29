// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! O desenho da janela no Linux, por software: as formas pelo tiny-skia, o texto pelo cosmic-text (`linux/texto.rs`) e
//! as imagens de fundo em `linux/fundo.rs`. O modelo do visual é o `win.rs`: os mesmos métodos, as mesmas medidas.
//!
//! O quadro é montado num `Pixmap` em pixels físicos. O azul e o vermelho vão trocados (ver `tinta`), então os bytes já
//! saem em BGRA, que é o que a janela copia para a tela.

mod fundo;
mod texto;

use std::cell::RefCell;
use std::collections::HashMap;

use tiny_skia::{
    FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path, PathBuilder, Pixmap, Point, Rect, Shader, SpreadMode, Stroke, StrokeDash, Transform,
};

use super::{Alinha, Cor, Enquadra, Estilo, Familia, PaletaGrafico, Pixels, Ret, cor_no_degrade, curva_suave, desfocar, enquadrar};

/// Um retângulo em pixels inteiros (`x1` e `y1` ficam de fora).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Area {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

impl Area {
    fn cruzar(self, o: Area) -> Area {
        let (x0, y0) = (self.x0.max(o.x0), self.y0.max(o.y0));
        Area { x0, y0, x1: self.x1.min(o.x1).max(x0), y1: self.y1.min(o.y1).max(y0) }
    }
    fn vazia(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
}

/// O que pinta uma forma ou as letras.
#[derive(Clone, Copy)]
enum Pintura<'a> {
    Cor(Cor),
    /// Paradas, começo e fim, em DIPs.
    Degrade(&'a [(f32, Cor)], (f32, f32), (f32, f32)),
}

/// Uma cor em BGRA pré-multiplicado.
fn bgra(c: Cor) -> [u8; 4] {
    let a = c.3.clamp(0.0, 1.0);
    let q = |v: f32| (v.clamp(0.0, 1.0) * a * 255.0 + 0.5) as u8;
    [q(c.2), q(c.1), q(c.0), (a * 255.0 + 0.5) as u8]
}

/// `c` com a cobertura `cov` (de 0 a 1).
fn com_cobertura(c: [u8; 4], cov: f32) -> [u8; 4] {
    if cov >= 1.0 {
        return c;
    }
    let t = (cov.max(0.0) * 256.0) as u32;
    c.map(|v| ((v as u32 * t + 128) >> 8) as u8)
}

/// A mesma cor por cima de um trecho de linha.
fn pintar_trecho(trecho: &mut [u8], c: [u8; 4]) {
    match c[3] {
        0 => {}
        255 => trecho.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&c)),
        // Em blocos de 8 pixels o compilador usa as instruções vetoriais.
        _ => {
            let fonte: [u8; 32] = std::array::from_fn(|i| c[i % 4]);
            let resto = 255 - c[3] as u16;
            let (blocos, sobra) = trecho.as_chunks_mut::<32>();
            for bloco in blocos {
                for (d, f) in bloco.iter_mut().zip(fonte) {
                    let v = *d as u16 * resto + 128;
                    *d = f.wrapping_add(((v + (v >> 8)) >> 8) as u8);
                }
            }
            sobra.chunks_exact_mut(4).for_each(|p| por_cima(p, c));
        }
    }
}

/// Uma camada aberta: o que havia embaixo, para misturar de volta em `fim_camada`.
struct Camada {
    area: Area,
    antes: Vec<u8>,
    opacidade: f32,
    /// O retângulo arredondado (em pixels) fora do qual nada da camada aparece.
    mascara: Option<(Ret, f32)>,
}

/// Uma imagem pequena pronta (a sombra), com o canto onde ela vai em relação ao retângulo.
struct Selo {
    pm: Pixmap,
    dx: i32,
    dy: i32,
}

/// O alvo do desenho e o estado dele.
struct Quadro {
    pm: Pixmap,
    /// Pixels por DIP.
    e: f32,
    recortes: Vec<Area>,
    camadas: Vec<Camada>,
    mascaras: HashMap<Area, Mask>,
    sombras: HashMap<[u32; 9], Selo>,
}

pub struct Tela {
    q: RefCell<Quadro>,
    texto: RefCell<texto::Texto>,
    largura: u32,
    altura: u32,
    dpi: f32,
    quadro: u64,
    fundos: fundo::Fundos,
}

/// A cor para o tiny-skia, com o vermelho e o azul trocados (o quadro fica em BGRA).
fn tinta(c: Cor) -> tiny_skia::Color {
    let f = |v: f32| v.clamp(0.0, 1.0);
    tiny_skia::Color::from_rgba(f(c.2), f(c.1), f(c.0), f(c.3)).unwrap_or(tiny_skia::Color::TRANSPARENT)
}

fn solido(c: Cor) -> Shader<'static> {
    Shader::SolidColor(tinta(c))
}

fn paradas_skia(paradas: &[(f32, Cor)]) -> Vec<GradientStop> {
    paradas.iter().map(|&(p, c)| GradientStop::new(p, tinta(c))).collect()
}

fn linear(paradas: &[(f32, Cor)], de: (f32, f32), ate: (f32, f32)) -> Shader<'static> {
    let reserva = paradas.last().map_or(Cor(0.0, 0.0, 0.0, 0.0), |p| p.1);
    LinearGradient::new(Point::from_xy(de.0, de.1), Point::from_xy(ate.0, ate.1), paradas_skia(paradas), SpreadMode::Pad, Transform::identity())
        .unwrap_or_else(|| solido(reserva))
}

/// Um retângulo de cantos arredondados (os raios são limitados à metade de cada lado, como no Direct2D).
fn caminho_arredondado(r: Ret, raio: f32) -> Option<Path> {
    if r.w <= 0.0 || r.h <= 0.0 {
        return None;
    }
    let (rx, ry) = (raio.min(r.w / 2.0).max(0.0), raio.min(r.h / 2.0).max(0.0));
    if rx <= 0.0 || ry <= 0.0 {
        return Some(PathBuilder::from_rect(Rect::from_xywh(r.x, r.y, r.w, r.h)?));
    }
    let (kx, ky) = (rx * 0.447_715, ry * 0.447_715);
    let (x0, y0, x1, y1) = (r.x, r.y, r.direita(), r.baixo());
    let mut p = PathBuilder::new();
    p.move_to(x0 + rx, y0);
    p.line_to(x1 - rx, y0);
    p.cubic_to(x1 - kx, y0, x1, y0 + ky, x1, y0 + ry);
    p.line_to(x1, y1 - ry);
    p.cubic_to(x1, y1 - ky, x1 - kx, y1, x1 - rx, y1);
    p.line_to(x0 + rx, y1);
    p.cubic_to(x0 + kx, y1, x0, y1 - ky, x0, y1 - ry);
    p.line_to(x0, y0 + ry);
    p.cubic_to(x0, y0 + ky, x0 + kx, y0, x0 + rx, y0);
    p.close();
    p.finish()
}

/// Quanto do pixel de centro (`x`, `y`) está dentro do retângulo arredondado (de 0 a 1).
fn cobertura(r: Ret, raio: f32, x: f32, y: f32) -> f32 {
    let raio = raio.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let dx = (r.x + raio - x).max(x - (r.direita() - raio));
    let dy = (r.y + raio - y).max(y - (r.baixo() - raio));
    let d = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - raio;
    (0.5 - d).clamp(0.0, 1.0)
}

/// Quanto do pixel `p` está entre `a` e `b` (de 0 a 1).
fn faixa(p: i32, a: f32, b: f32) -> f32 {
    ((p as f32 + 1.0).min(b) - (p as f32).max(a)).clamp(0.0, 1.0)
}

/// Mistura `a` e `b` (bytes), com `t` de 0 a 256.
fn misturar(a: u8, b: u8, t: u32) -> u8 {
    ((a as u32 * (256 - t) + b as u32 * t + 128) >> 8) as u8
}

/// `fonte` (BGRA pré-multiplicado) por cima de `destino`.
fn por_cima(destino: &mut [u8], fonte: [u8; 4]) {
    let resto = 255 - fonte[3] as u32;
    for (d, f) in destino.iter_mut().zip(fonte) {
        let v = *d as u32 * resto + 128;
        *d = f.saturating_add(((v + (v >> 8)) >> 8) as u8);
    }
}

impl Quadro {
    fn inteira(&self) -> Area {
        Area { x0: 0, y0: 0, x1: self.pm.width() as i32, y1: self.pm.height() as i32 }
    }

    fn recorte(&self) -> Area {
        self.recortes.last().copied().unwrap_or_else(|| self.inteira())
    }

    /// Os pixels que um retângulo em DIPs toca.
    fn area(&self, r: Ret) -> Area {
        let e = self.e;
        Area { x0: (r.x * e).floor() as i32, y0: (r.y * e).floor() as i32, x1: (r.direita() * e).ceil() as i32, y1: (r.baixo() * e).ceil() as i32 }
    }

    /// Desenha `caminho` (em DIPs), cortado pelo recorte atual; `traco` desenha só o contorno.
    fn pintar_caminho(&mut self, caminho: &Path, shader: Shader<'_>, traco: Option<&Stroke>) {
        let b = caminho.bounds();
        let folga = traco.map_or(0.0, |t| t.width);
        let area = self.area(Ret::new(b.left() - folga, b.top() - folga, b.width() + 2.0 * folga, b.height() + 2.0 * folga));
        let recorte = self.recorte();
        let visivel = area.cruzar(recorte);
        if visivel.vazia() {
            return;
        }
        let paint = Paint { shader, anti_alias: true, ..Paint::default() };
        let t = Transform::from_scale(self.e, self.e);
        // A máscara só entra quando a forma passa do recorte: ela custa caro.
        let mascara = if visivel == area.cruzar(self.inteira()) {
            None
        } else {
            let (w, h) = (self.pm.width(), self.pm.height());
            if self.mascaras.len() > 16 {
                self.mascaras.clear();
            }
            Some(&*self.mascaras.entry(recorte).or_insert_with(|| {
                let mut m = Mask::new(w, h).expect("o quadro tem tamanho");
                let (l, a) = ((recorte.x1 - recorte.x0) as f32, (recorte.y1 - recorte.y0) as f32);
                if let Some(r) = Rect::from_xywh(recorte.x0 as f32, recorte.y0 as f32, l, a) {
                    m.fill_path(&PathBuilder::from_rect(r), FillRule::Winding, false, Transform::identity());
                }
                m
            }))
        };
        match traco {
            None => self.pm.fill_path(caminho, &paint, FillRule::Winding, t, mascara),
            Some(s) => self.pm.stroke_path(caminho, &paint, s, t, mascara),
        }
    }

    /// Preenche o retângulo de cantos `raio` (em DIPs), ou só a borda de largura `borda` dele. É o desenho mais
    /// comum (e o de áreas grandes), por isso é feito aqui, linha a linha: o miolo de cada linha é uma cor só.
    fn preencher(&mut self, r: Ret, raio: f32, borda: Option<f32>, pintura: Pintura) {
        if r.w <= 0.0 || r.h <= 0.0 {
            return;
        }
        let e = self.e;
        let o = Ret::new(r.x * e, r.y * e, r.w * e, r.h * e);
        let raio = (raio * e).min(o.w / 2.0).min(o.h / 2.0).max(0.0);
        let dentro = borda.map(|l| (o.expandir(-l * e), (raio - l * e).max(0.0))).filter(|(i, _)| i.w > 0.0 && i.h > 0.0);
        let a = self.area(r).cruzar(self.recorte());
        if a.vazia() {
            return;
        }
        // O degradê: uma tabela de cores e, em cada pixel, a posição ao longo de `de` → `ate`.
        let mut tabela = Vec::new();
        let (mut de, mut passo) = ((0.0, 0.0), (0.0, 0.0));
        let mut solida = [0; 4];
        match pintura {
            Pintura::Cor(c) => solida = bgra(c),
            Pintura::Degrade(paradas, d, ate) => {
                let (dx, dy) = (ate.0 - d.0, ate.1 - d.1);
                let n = (dx * dx + dy * dy).max(1e-6) * e;
                (de, passo) = ((d.0 * e, d.1 * e), (dx / n, dy / n));
                tabela = (0..1024).map(|i| bgra(cor_no_degrade(paradas, i as f32 / 1023.0))).collect();
            }
        }
        let cor_em = |x: f32, y: f32| {
            if tabela.is_empty() {
                solida
            } else {
                let t = (x - de.0) * passo.0 + (y - de.1) * passo.1;
                tabela[(t.clamp(0.0, 1.0) * 1023.0 + 0.5) as usize]
            }
        };
        let lisa = tabela.is_empty() || passo.0.abs() < 1e-7;
        let cob = |r: Ret, raio: f32, x: i32, y: i32| {
            if raio > 0.0 {
                cobertura(r, raio, x as f32 + 0.5, y as f32 + 0.5)
            } else {
                faixa(x, r.x, r.direita()) * faixa(y, r.y, r.baixo())
            }
        };
        // Fora deste trecho ficam os cantos e as bordas, que são calculados pixel a pixel.
        let margem = raio.max(1.0).max(borda.map_or(0.0, |l| l * e + 1.0));
        let m0 = ((o.x + margem).ceil() as i32).clamp(a.x0, a.x1);
        let m1 = ((o.direita() - margem).floor() as i32).clamp(m0, a.x1);
        // Num degradê horizontal todas as linhas têm as mesmas cores: calculadas uma vez só.
        let colunas: Vec<u8> = if !lisa && passo.1.abs() < 1e-7 {
            (m0..m1).flat_map(|x| cor_em(x as f32 + 0.5, de.1)).collect()
        } else {
            Vec::new()
        };
        let w = self.pm.width() as usize;
        let dados = self.pm.data_mut();
        for y in a.y0..a.y1 {
            let linha = &mut dados[y as usize * w * 4..][..w * 4];
            let yc = y as f32 + 0.5;
            let ponto = |linha: &mut [u8], x: i32| {
                let c = cob(o, raio, x, y) - dentro.map_or(0.0, |(i, ri)| cob(i, ri, x, y));
                if c > 0.0 {
                    por_cima(&mut linha[x as usize * 4..][..4], com_cobertura(cor_em(x as f32 + 0.5, yc), c));
                }
            };
            for x in (a.x0..m0).chain(m1..a.x1) {
                ponto(linha, x);
            }
            let c = faixa(y, o.y, o.baixo()) - dentro.map_or(0.0, |(i, _)| faixa(y, i.y, i.baixo()));
            if c <= 0.0 {
                continue;
            }
            let miolo = &mut linha[m0 as usize * 4..m1 as usize * 4];
            if lisa {
                pintar_trecho(miolo, com_cobertura(cor_em(de.0, yc), c));
            } else if c >= 1.0 && !colunas.is_empty() {
                for (p, f) in miolo.chunks_exact_mut(4).zip(colunas.chunks_exact(4)) {
                    por_cima(p, [f[0], f[1], f[2], f[3]]);
                }
            } else {
                for (i, p) in miolo.chunks_exact_mut(4).enumerate() {
                    por_cima(p, com_cobertura(cor_em((m0 + i as i32) as f32 + 0.5, yc), c));
                }
            }
        }
    }

    /// Um círculo com as cores mudando do centro (`paradas` em 0) para a borda (em 1).
    fn luz(&mut self, x: f32, y: f32, raio: f32, paradas: &[(f32, Cor)]) {
        let (x, y, raio) = (x * self.e, y * self.e, raio * self.e);
        if raio <= 0.0 {
            return;
        }
        let area = Area { x0: (x - raio).floor() as i32, y0: (y - raio).floor() as i32, x1: (x + raio).ceil() as i32, y1: (y + raio).ceil() as i32 };
        let a = area.cruzar(self.recorte());
        if a.vazia() {
            return;
        }
        let tabela: Vec<[u8; 4]> = (0..512).map(|i| bgra(cor_no_degrade(paradas, i as f32 / 511.0))).collect();
        let w = self.pm.width() as usize;
        let dados = self.pm.data_mut();
        for py in a.y0..a.y1 {
            let dy = py as f32 + 0.5 - y;
            let linha = &mut dados[(py as usize * w + a.x0 as usize) * 4..][..(a.x1 - a.x0) as usize * 4];
            for (i, p) in linha.chunks_exact_mut(4).enumerate() {
                let dx = (a.x0 + i as i32) as f32 + 0.5 - x;
                let d = (dx * dx + dy * dy).sqrt();
                if d < raio {
                    por_cima(p, tabela[(d / raio * 511.0) as usize]);
                }
            }
        }
    }

    /// Copia uma imagem pronta para (`x`, `y`) em pixels, por cima do que está lá.
    fn compor(pm: &mut Pixmap, recorte: Area, selo: &Pixmap, x: i32, y: i32) {
        let (sw, pw) = (selo.width() as i32, pm.width() as usize);
        let v = Area { x0: x, y0: y, x1: x + sw, y1: y + selo.height() as i32 }.cruzar(recorte);
        if v.vazia() {
            return;
        }
        let (origem, destino) = (selo.data(), pm.data_mut());
        for py in v.y0..v.y1 {
            let o = (((py - y) * sw + (v.x0 - x)) * 4) as usize;
            let d = (py as usize * pw + v.x0 as usize) * 4;
            let n = (v.x1 - v.x0) as usize * 4;
            for (dst, src) in destino[d..d + n].chunks_exact_mut(4).zip(origem[o..o + n].chunks_exact(4)) {
                match src[3] {
                    0 => {}
                    255 => dst.copy_from_slice(src),
                    _ => por_cima(dst, [src[0], src[1], src[2], src[3]]),
                }
            }
        }
    }

    fn copiar_area(&self, a: Area) -> Vec<u8> {
        let (dados, w) = (self.pm.data(), self.pm.width() as usize);
        let n = (a.x1 - a.x0) as usize * 4;
        let mut out = Vec::with_capacity(n * (a.y1 - a.y0) as usize);
        for y in a.y0..a.y1 {
            let i = (y as usize * w + a.x0 as usize) * 4;
            out.extend_from_slice(&dados[i..i + n]);
        }
        out
    }

    fn abrir_camada(&mut self, r: Ret, opacidade: f32, mascara: Option<(Ret, f32)>) {
        let area = self.area(r).cruzar(self.recorte());
        // Opaca e sem máscara não precisa da cópia: sobra só o recorte.
        let antes = if opacidade >= 1.0 && mascara.is_none() { Vec::new() } else { self.copiar_area(area) };
        self.camadas.push(Camada { area, antes, opacidade: opacidade.clamp(0.0, 1.0), mascara });
        self.recortes.push(area);
    }

    fn fechar_camada(&mut self) {
        let Some(c) = self.camadas.pop() else { return };
        self.recortes.pop();
        if c.antes.is_empty() {
            return;
        }
        let (a, w) = (c.area, self.pm.width() as usize);
        let n = (a.x1 - a.x0) as usize * 4;
        let dados = self.pm.data_mut();
        let op = (c.opacidade * 256.0).round() as u32;
        for y in a.y0..a.y1 {
            let i = (y as usize * w + a.x0 as usize) * 4;
            let antes = &c.antes[(y - a.y0) as usize * n..][..n];
            // Com a camada opaca, o que está inteiro dentro da máscara já está certo.
            let cheio = c.mascara.filter(|_| op >= 256).map_or(0..0, |(r, raio)| {
                let (yc, margem) = (y as f32, raio.min(r.w / 2.0).min(r.h / 2.0));
                if yc < r.y || yc + 1.0 > r.baixo() {
                    return 0..0;
                }
                let reto = yc >= r.y + margem && yc + 1.0 <= r.baixo() - margem;
                let margem = if reto { 0.0 } else { margem };
                let de = ((r.x + margem).ceil() as i32 - a.x0).max(0);
                let ate = ((r.direita() - margem).floor() as i32 - a.x0).max(de);
                de as usize..ate as usize
            });
            for (x, (novo, velho)) in dados[i..i + n].chunks_exact_mut(4).zip(antes.chunks_exact(4)).enumerate() {
                if cheio.contains(&x) {
                    continue;
                }
                let t = match c.mascara {
                    Some((r, raio)) => (op as f32 * cobertura(r, raio, (a.x0 as usize + x) as f32 + 0.5, y as f32 + 0.5)) as u32,
                    None => op,
                };
                if t < 256 {
                    for (d, &v) in novo.iter_mut().zip(velho) {
                        *d = misturar(v, *d, t);
                    }
                }
            }
        }
    }
}

impl Tela {
    pub fn new() -> Self {
        Self {
            q: RefCell::new(Quadro {
                pm: Pixmap::new(1180, 740).expect("tamanho fixo"),
                e: 1.0,
                recortes: Vec::new(),
                camadas: Vec::new(),
                mascaras: HashMap::new(),
                sombras: HashMap::new(),
            }),
            texto: RefCell::new(texto::Texto::new()),
            largura: 1180,
            altura: 740,
            dpi: 96.0,
            quadro: 0,
            fundos: fundo::Fundos::new(),
        }
    }

    pub fn set_dpi(&mut self, dpi: f32) {
        self.dpi = dpi.max(48.0);
        self.q.get_mut().e = self.dpi / 96.0;
    }

    pub fn redimensionar(&mut self, largura: u32, altura: u32) {
        self.largura = largura.clamp(1, 16384);
        self.altura = altura.clamp(1, 16384);
    }

    /// Os pixels do último quadro (BGRA) e o tamanho dele, para a janela copiar.
    pub fn pixels(&mut self) -> (&[u8], u32, u32) {
        let pm = &self.q.get_mut().pm;
        (pm.data(), pm.width(), pm.height())
    }

    /// Começa um quadro; `false` se não há onde desenhar.
    pub fn comecar(&mut self, fundo: Cor) -> bool {
        self.quadro += 1;
        let (w, h) = (self.largura, self.altura);
        let q = self.q.get_mut();
        if (q.pm.width(), q.pm.height()) != (w, h) {
            let Some(pm) = Pixmap::new(w, h) else { return false };
            q.pm = pm;
            q.mascaras.clear();
        }
        q.recortes.clear();
        q.camadas.clear();
        q.pm.fill(tinta(fundo));
        true
    }

    pub fn terminar(&mut self) {
        // Textos sem uso há um tempo saem do cache.
        let q = self.quadro;
        self.texto.get_mut().limpar(q);
        let s = &mut self.q.get_mut().sombras;
        if s.len() > 128 {
            s.clear();
        }
    }

    /// O tamanho da área de desenho, em DIPs.
    pub fn tamanho(&self) -> (f32, f32) {
        let e = self.dpi / 96.0;
        (self.largura as f32 / e, self.altura as f32 / e)
    }

    pub fn retangulo(&self, r: Ret, cor: Cor) {
        self.q.borrow_mut().preencher(r, 0.0, None, Pintura::Cor(cor));
    }

    fn forma(&self, caminho: Option<Path>, shader: Shader<'_>, traco: Option<&Stroke>) {
        if let Some(c) = caminho {
            self.q.borrow_mut().pintar_caminho(&c, shader, traco);
        }
    }

    pub fn arredondado(&self, r: Ret, raio: f32, cor: Cor) {
        self.q.borrow_mut().preencher(r, raio, None, Pintura::Cor(cor));
    }

    pub fn contorno(&self, r: Ret, raio: f32, cor: Cor, largura: f32) {
        // Como no Direct2D: o traço fica por dentro de `r` e o raio é o do meio do traço.
        self.q.borrow_mut().preencher(r, raio + largura / 2.0, Some(largura), Pintura::Cor(cor));
    }

    pub fn linha(&self, x0: f32, y0: f32, x1: f32, y1: f32, cor: Cor, largura: f32) {
        let mut p = PathBuilder::new();
        p.move_to(x0, y0);
        p.line_to(x1, y1);
        self.forma(p.finish(), solido(cor), Some(&Stroke { width: largura, ..Stroke::default() }));
    }

    pub fn circulo(&self, x: f32, y: f32, raio: f32, cor: Cor) {
        self.forma(PathBuilder::from_circle(x, y, raio), solido(cor), None);
    }

    pub fn anel(&self, x: f32, y: f32, raio: f32, cor: Cor, largura: f32) {
        self.forma(PathBuilder::from_circle(x, y, raio), solido(cor), Some(&Stroke { width: largura, ..Stroke::default() }));
    }

    /// Uma sombra suave em volta de `r`: camadas cada vez maiores e mais transparentes. As seis camadas são desenhadas
    /// uma vez numa imagem à parte e depois só copiadas.
    pub fn sombra(&self, r: Ret, raio: f32, cor: Cor, espalhar: f32, desce: f32) {
        let mut q = self.q.borrow_mut();
        let e = q.e;
        let (ox, oy) = ((r.x * e).floor(), (r.y * e).floor());
        let (fx, fy) = (r.x * e - ox, r.y * e - oy);
        let folga = ((espalhar.abs() + desce.abs()) * e).ceil() + 2.0;
        let chave = [r.w, r.h, raio, espalhar, desce, fx, fy, e, f32::from_bits(u32::from_le_bytes([(cor.0 * 255.0) as u8, (cor.1 * 255.0) as u8, (cor.2 * 255.0) as u8, (cor.3 * 255.0) as u8]))]
            .map(f32::to_bits);
        let q = &mut *q;
        if !q.sombras.contains_key(&chave) {
            let (w, h) = ((r.w * e + 2.0 * folga + 1.0).ceil(), (r.h * e + 2.0 * folga + 1.0).ceil());
            if !(1.0..=16384.0).contains(&w) || !(1.0..=16384.0).contains(&h) {
                return;
            }
            let Some(mut pm) = Pixmap::new(w as u32, h as u32) else { return };
            let t = Transform::from_row(e, 0.0, 0.0, e, folga + fx, folga + fy);
            let passos = 6;
            for i in (1..=passos).rev() {
                let f = i as f32 / passos as f32;
                let d = espalhar * f;
                let rr = Ret::new(-d, -d + desce * f, r.w + 2.0 * d, r.h + 2.0 * d);
                if let Some(c) = caminho_arredondado(rr, raio + d) {
                    let paint = Paint { shader: solido(cor.a(cor.3 * (1.0 - f) * 0.45 + cor.3 * 0.04)), anti_alias: true, ..Paint::default() };
                    pm.fill_path(&c, &paint, FillRule::Winding, t, None);
                }
            }
            q.sombras.insert(chave, Selo { pm, dx: -(folga as i32), dy: -(folga as i32) });
        }
        let recorte = q.recorte();
        let s = &q.sombras[&chave];
        Quadro::compor(&mut q.pm, recorte, &s.pm, ox as i32 + s.dx, oy as i32 + s.dy);
    }

    /// Um retângulo (com cantos de `raio`) pintado com o degradê `nome`, de `de` até `ate`. Cada nome tem paradas fixas.
    pub fn degrade(&self, _nome: &'static str, paradas: &[(f32, Cor)], r: Ret, raio: f32, de: (f32, f32), ate: (f32, f32)) {
        self.q.borrow_mut().preencher(r, raio, None, Pintura::Degrade(paradas, de, ate));
    }

    /// Um ponto de luz que some para as bordas, com a opacidade `alfa`.
    pub fn brilho(&self, _nome: &'static str, cor: Cor, x: f32, y: f32, raio: f32, alfa: f32) {
        let a = alfa.clamp(0.0, 1.0);
        let paradas = [(0.0, cor.a(a)), (0.35, cor.a(0.4 * a)), (1.0, cor.a(0.0))];
        self.q.borrow_mut().luz(x, y, raio, &paradas);
    }

    /// Uma barra de progresso arredondada: a trilha escura e, por cima, `frac` (de 0 a 1) preenchido com o degradê
    /// `nome`. O degradê ocupa a trilha inteira (a cor da ponta mostra o quanto encheu) e o preenchimento ganha um brilho
    /// suave em volta.
    pub fn barra_gradiente(&self, r: Ret, frac: f32, nome: &'static str, paradas: &[(f32, Cor)]) {
        let raio = r.h * 0.5;
        self.arredondado(r, raio, Cor(0.0, 0.0, 0.0, 0.38));
        self.contorno(r, raio, Cor(1.0, 1.0, 1.0, 0.07), 1.0);
        let f = frac.clamp(0.0, 1.0);
        if f <= 0.002 {
            return;
        }
        let cheio = Ret::new(r.x, r.y, (r.w * f).max(r.h), r.h);
        self.sombra(cheio, raio, cor_no_degrade(paradas, f).a(0.5), r.h * 0.9, 0.0);
        self.degrade(nome, paradas, cheio, raio, (r.x, r.y), (r.direita(), r.y));
        if r.h >= 6.0 {
            let reflexo = Ret::new(cheio.x + 1.0, cheio.y + 1.0, (cheio.w - 2.0).max(1.0), cheio.h * 0.4);
            self.arredondado(reflexo, raio * 0.6, Cor(1.0, 1.0, 1.0, 0.16));
        }
    }

    /// Um gráfico de linha suave (Bézier pela `curva_suave`) com a área embaixo em degradê vertical semitransparente e
    /// linhas-guia horizontais tracejadas, rotuladas numa calha de 28 DIPs à esquerda de `r`. `valores` vão do mais
    /// antigo (esquerda) ao mais novo (direita) numa escala de 0 a `teto`; o ponto mais novo ganha um ponto de luz. Com
    /// menos de 2 valores só as guias aparecem (quem chama desenha o estado vazio por cima).
    pub fn grafico_linha_area(&self, r: Ret, valores: &[f32], teto: f32, guias: &[f32], p: &PaletaGrafico) {
        let calha = 28.0;
        let area = Ret::new(r.x + calha, r.y + 7.0, (r.w - calha).max(10.0), (r.h - 14.0).max(10.0));
        let teto = teto.max(1.0);
        let y_de = |v: f32| area.baixo() - (v / teto).clamp(0.0, 1.0) * area.h;
        for &g in guias {
            let gy = y_de(g);
            let cor = Cor(1.0, 1.0, 1.0, if g <= 0.0 { 0.13 } else { 0.075 });
            let tracejado = Stroke { width: 1.0, dash: StrokeDash::new(vec![2.0, 2.0], 0.0), ..Stroke::default() };
            let mut pb = PathBuilder::new();
            pb.move_to(area.x, gy);
            pb.line_to(area.direita(), gy);
            self.forma(pb.finish(), solido(cor), Some(&tracejado));
            self.texto(&format!("{g:.0}"), Estilo::Mini, Ret::new(r.x, gy - 7.0, calha - 7.0, 14.0), Alinha::Dir, Cor(1.0, 1.0, 1.0, 0.4));
        }
        let n = valores.len();
        if n < 2 {
            return;
        }
        let passo = area.w / (n - 1) as f32;
        let pts: Vec<(f32, f32)> = valores.iter().enumerate().map(|(i, &v)| (area.x + i as f32 * passo, y_de(v))).collect();
        let segs = curva_suave(&pts, area.y, area.baixo());
        let ((x0, y0), (xn, yn)) = (pts[0], pts[n - 1]);
        let curva = |pb: &mut PathBuilder| {
            for s in &segs {
                pb.cubic_to(s[0].0, s[0].1, s[1].0, s[1].1, s[2].0, s[2].1);
            }
        };
        let mut linha = PathBuilder::new();
        linha.move_to(x0, y0);
        curva(&mut linha);
        let mut cheia = PathBuilder::new();
        cheia.move_to(x0, area.baixo());
        cheia.line_to(x0, y0);
        curva(&mut cheia);
        cheia.line_to(xn, area.baixo());
        cheia.close();
        // A área: forte em cima, sumindo embaixo.
        let paradas_area = [(0.0, p.inicio.a(0.34)), (0.55, p.fim.a(0.1)), (1.0, p.fim.a(0.0))];
        self.forma(cheia.finish(), linear(&paradas_area, (area.x, area.y), (area.x, area.baixo())), None);
        // Um brilho largo e fraco por baixo e a linha nítida por cima, os dois de `inicio` a `fim`.
        let Some(linha) = linha.finish() else { return };
        for (largura, alfa) in [(7.0, 0.22), (2.2, 1.0)] {
            let paradas = [(0.0, p.inicio.a(alfa)), (1.0, p.fim.a(alfa))];
            let traco = Stroke { width: largura, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
            self.q.borrow_mut().pintar_caminho(&linha, linear(&paradas, (area.x, 0.0), (area.direita(), 0.0)), Some(&traco));
        }
        self.brilho(p.ponto, p.fim, xn, yn, 15.0, 0.6);
        self.circulo(xn, yn, 4.2, Cor(1.0, 1.0, 1.0, 1.0));
        self.circulo(xn, yn, 2.4, p.fim);
    }

    /// O pôr do sol de Leonida (o mesmo do fundo sem imagem) dentro de um retângulo arredondado: a miniatura das
    /// novidades. É desenho nosso, nada da arte do jogo.
    pub fn cena_miniatura(&self, r: Ret, raio: f32) {
        self.camada_redonda(r, raio);
        self.cenario(r, true, 1.0);
        self.fim_camada();
    }

    fn camada_redonda(&self, r: Ret, raio: f32) {
        let mut q = self.q.borrow_mut();
        let e = q.e;
        q.abrir_camada(r, 1.0, Some((Ret::new(r.x * e, r.y * e, r.w * e, r.h * e), raio * e)));
    }

    /// O horizonte de Leonida bem discreto para o pé da barra lateral: o brilho do pôr do sol subindo do horizonte, o sol
    /// listrado, o mar com o reflexo e as palmeiras em silhueta (as mesmas formas do `cenario`), tudo com `opacidade`.
    pub fn horizonte(&self, r: Ret, opacidade: f32) {
        let ok = self.camada(r, opacidade);
        self.recortar(r);
        let horiz = r.y + r.h * 0.6;
        let ceu = Ret::new(r.x, r.y, r.w, horiz - r.y);
        let ceu_p = [
            (0.0, Cor::hex(0x8A2A73).a(0.0)),
            (0.55, Cor::hex(0x8A2A73).a(0.3)),
            (0.85, Cor::hex(0xE0487A).a(0.55)),
            (1.0, Cor::hex(0xFF8A4C).a(0.72)),
        ];
        self.degrade("horizonte_ceu", &ceu_p, ceu, 0.0, (r.x, r.y), (r.x, horiz));
        let raio = r.h * 0.21;
        let (cx, cy) = (r.x + r.w * 0.62, horiz - raio * 0.35);
        self.brilho("horizonte_halo", Cor::hex(0xFF7A6A), cx, cy, raio * 2.6, 0.45);
        self.recortar(ceu);
        let sol = [(0.0, Cor::hex(0xFFD36E)), (1.0, Cor::hex(0xFF4D8D))];
        self.forma(PathBuilder::from_circle(cx, cy, raio), linear(&sol, (cx, cy - raio), (cx, cy + raio)), None);
        let (mut y, mut faixa) = (cy, raio * 0.07);
        while y < horiz {
            self.retangulo(Ret::new(cx - raio - 1.0, y, raio * 2.0 + 2.0, faixa), Cor::hex(0x1A0B26).a(0.85));
            y += faixa + raio * 0.15;
            faixa *= 1.35;
        }
        self.soltar();
        self.retangulo(Ret::new(r.x, horiz - 0.5, r.w, 1.0), Cor::hex(0xFFB08A).a(0.5));
        let mar = Ret::new(r.x, horiz, r.w, r.baixo() - horiz);
        self.degrade("horizonte_mar", &[(0.0, Cor::hex(0x6A2366).a(0.6)), (1.0, Cor::hex(0x0D0816).a(0.0))], mar, 0.0, (r.x, horiz), (r.x, r.baixo()));
        for i in 0..4 {
            let f = i as f32 / 4.0;
            let largura = raio * (1.5 - f);
            let ry = horiz + 5.0 + f * f * mar.h * 0.7;
            self.retangulo(Ret::new(cx - largura * 0.5, ry, largura, 1.5 + f * 2.0), Cor::hex(0xFF7A8A).a(0.3 * (1.0 - f)));
        }
        let silhueta = Cor::hex(0x0B0614);
        self.palmeira(r.x + r.w * 0.15, horiz + 10.0, r.h * 0.66, false, silhueta);
        self.palmeira(r.x + r.w * 0.3, horiz + 8.0, r.h * 0.42, true, silhueta.a(0.9));
        self.palmeira(r.x + r.w * 0.92, horiz + 9.0, r.h * 0.5, true, silhueta);
        self.soltar();
        if ok {
            self.fim_camada();
        }
    }

    pub fn recortar(&self, r: Ret) {
        let mut q = self.q.borrow_mut();
        let a = q.area(r).cruzar(q.recorte());
        q.recortes.push(a);
    }

    pub fn soltar(&self) {
        self.q.borrow_mut().recortes.pop();
    }

    /// Tudo o que for desenhado até `fim_camada` sai com a opacidade `opacidade` (as transições e os avisos).
    pub fn camada(&self, r: Ret, opacidade: f32) -> bool {
        self.q.borrow_mut().abrir_camada(r, opacidade, None);
        true
    }

    pub fn fim_camada(&self) {
        self.q.borrow_mut().fechar_camada();
    }

    /// O efeito de vidro: dentro do retângulo arredondado `r`, o fundo da janela desfocado (com o mesmo enquadramento
    /// da imagem nítida que está atrás).
    pub fn vidro(&self, janela: Ret, r: Ret, raio: f32, enq: Enquadra) {
        self.camada_redonda(r, raio);
        self.fundo(janela, r, enq, true, 1.0);
        self.fim_camada();
    }

    /// Figuras fechadas pintadas juntas com o degradê `nome`; uma dentro da outra, no sentido contrário, é um furo.
    pub fn figuras(&self, _nome: &'static str, figuras: &[Vec<(f32, f32)>], paradas: &[(f32, Cor)], de: (f32, f32), ate: (f32, f32)) {
        let mut pb = PathBuilder::new();
        for f in figuras {
            for (i, &(x, y)) in f.iter().enumerate() {
                if i == 0 { pb.move_to(x, y) } else { pb.line_to(x, y) }
            }
            pb.close();
        }
        self.forma(pb.finish(), linear(paradas, de, ate), None);
    }

    /// O pôr do sol de Leonida desenhado em código (céu, sol listrado, mar e palmeiras): o fundo quando não há imagem.
    /// A versão de trás do vidro (`nitido` falso) leva só as formas grandes, sem linhas finas que vazariam no desfoque.
    fn cenario(&self, r: Ret, nitido: bool, opacidade: f32) {
        let ceu: [(f32, Cor); 5] = [
            (0.0, Cor::hex(0x120726)),
            (0.42, Cor::hex(0x3B1252)),
            (0.62, Cor::hex(0x8A2A73)),
            (0.8, Cor::hex(0xE0487A)),
            (1.0, Cor::hex(0xFF8A4C)),
        ];
        let sol: [(f32, Cor); 2] = [(0.0, Cor::hex(0xFFD36E)), (1.0, Cor::hex(0xFF4D8D))];
        let mar: [(f32, Cor); 3] = [(0.0, Cor::hex(0x6A2366)), (0.2, Cor::hex(0x2A0F3E)), (1.0, Cor::hex(0x0D0816))];
        let horiz = r.y + r.h * 0.64;
        let ceu_r = Ret::new(r.x, r.y, r.w, horiz - r.y);
        let ok = self.camada(r, opacidade);
        self.degrade("cenario_ceu", &ceu, ceu_r, 0.0, (r.x, r.y), (r.x, horiz));
        // Sol listrado, cortado no horizonte.
        let (cx, cy, raio) = (r.x + r.w * 0.72, horiz - r.h * 0.06, r.h * 0.2);
        self.brilho("cenario_halo", Cor::hex(0xFF7A6A), cx, cy, raio * 2.1, 0.35);
        self.recortar(ceu_r);
        self.forma(PathBuilder::from_circle(cx, cy, raio), linear(&sol, (cx, cy - raio), (cx, cy + raio)), None);
        let mut y = if nitido { cy - raio * 0.05 } else { horiz };
        let mut faixa = raio * 0.035;
        while y < horiz {
            let fr = Ret::new(cx - raio - 2.0, y, raio * 2.0 + 4.0, faixa);
            self.degrade("cenario_ceu", &ceu, fr, 0.0, (r.x, r.y), (r.x, horiz));
            y += faixa + raio * 0.11;
            faixa *= 1.32;
        }
        self.soltar();
        // Mar com o reflexo do sol.
        let mar_r = Ret::new(r.x, horiz, r.w, r.baixo() - horiz);
        self.degrade("cenario_mar", &mar, mar_r, 0.0, (r.x, horiz), (r.x, r.baixo()));
        if nitido {
            self.retangulo(Ret::new(r.x, horiz - 0.5, r.w, 1.5), Cor::hex(0xFFB08A).a(0.35));
            for i in 0..7 {
                let f = i as f32 / 7.0;
                let ry = horiz + 6.0 + f * f * (r.baixo() - horiz) * 0.8;
                let largura = raio * (1.4 - f * 0.9);
                self.retangulo(Ret::new(cx - largura * 0.5, ry, largura, 2.0 + f * 3.0), Cor::hex(0xFF7A8A).a(0.32 * (1.0 - f)));
            }
            let cor = Cor::hex(0x0B0614);
            self.palmeira(r.x + r.w * 0.93, horiz + r.h * 0.12, r.h * 0.78, false, cor);
            self.palmeira(r.x + r.w * 0.83, horiz + r.h * 0.06, r.h * 0.52, true, cor);
            self.palmeira(r.x + r.w * 0.36, horiz + r.h * 0.1, r.h * 0.46, true, cor.a(0.92));
        }
        if ok {
            self.fim_camada();
        }
    }

    fn palmeira(&self, x: f32, y: f32, altura: f32, espelhar: bool, cor: Cor) {
        let m = Transform::from_row(if espelhar { -altura } else { altura }, 0.0, 0.0, altura, x, y);
        self.forma(palmeira().and_then(|p| p.transform(m)), solido(cor), None);
    }

    // ---------------------------------------------------------------------------------------------------------
    // Texto
    // ---------------------------------------------------------------------------------------------------------

    fn escrever(&self, s: &str, e: Estilo, r: Ret, al: Alinha, quebra: bool, pintura: Pintura) -> (f32, f32) {
        let mut t = self.texto.borrow_mut();
        let l = t.dispor(s, e, r.w, al, quebra, self.quadro);
        let mut q = self.q.borrow_mut();
        let (escala, recorte) = (q.e, q.recorte());
        t.desenhar(&l, (r.x, r.y), escala, recorte, &mut q.pm, pintura);
        (l.w, l.h)
    }

    /// Uma linha de texto em `r` (cortada com "…" se não couber); volta a largura e a altura do texto.
    pub fn texto(&self, s: &str, e: Estilo, r: Ret, al: Alinha, cor: Cor) -> (f32, f32) {
        self.escrever(s, e, r, al, false, Pintura::Cor(cor))
    }

    /// Uma linha de texto centrada na vertical em `r`.
    pub fn texto_meio(&self, s: &str, e: Estilo, r: Ret, al: Alinha, cor: Cor) -> (f32, f32) {
        let (_, th) = self.medir(s, e);
        self.texto(s, e, Ret::new(r.x, r.y + ((r.h - th) * 0.5).max(0.0), r.w, th.max(1.0)), al, cor)
    }

    /// Uma linha de texto pintada com o degradê `nome` na direção de `de` para `ate` (coordenadas da janela).
    #[allow(clippy::too_many_arguments)]
    pub fn texto_degrade(&self, s: &str, e: Estilo, r: Ret, al: Alinha, _nome: &'static str, paradas: &[(f32, Cor)], de: (f32, f32), ate: (f32, f32)) {
        self.escrever(s, e, r, al, false, Pintura::Degrade(paradas, de, ate));
    }

    /// Texto em várias linhas na largura de `r`; volta a altura usada.
    pub fn paragrafo(&self, s: &str, e: Estilo, r: Ret, al: Alinha, cor: Cor) -> f32 {
        self.escrever(s, e, r, al, true, Pintura::Cor(cor)).1
    }

    /// A altura que `s` ocupa em várias linhas na largura `largura`.
    pub fn altura_paragrafo(&self, s: &str, e: Estilo, largura: f32) -> f32 {
        self.texto.borrow_mut().dispor(s, e, largura, Alinha::Esq, true, self.quadro).h
    }

    /// A largura e a altura de `s` numa linha.
    pub fn medir(&self, s: &str, e: Estilo) -> (f32, f32) {
        let l = self.texto.borrow_mut().dispor(s, e, 4096.0, Alinha::Esq, false, self.quadro);
        (l.w, l.h)
    }
}

/// O desenho de uma palmeira em unidades: base em (0, 0), altura 1 para cima (y negativo).
fn palmeira() -> Option<Path> {
    let mut p = PathBuilder::new();
    // Tronco levemente curvo.
    p.move_to(-0.03, 0.0);
    p.cubic_to(-0.02, -0.4, 0.0, -0.75, 0.055, -0.98);
    p.line_to(0.085, -0.98);
    p.cubic_to(0.03, -0.75, 0.012, -0.4, 0.03, 0.0);
    p.close();
    // Folhas saindo da copa.
    let (cx, cy) = (0.07, -0.98);
    let folhas: [(f32, f32, f32); 7] = [
        (-0.55, 0.02, 0.16),
        (-0.47, -0.2, 0.08),
        (-0.18, -0.33, 0.02),
        (0.12, -0.34, 0.02),
        (0.42, -0.2, 0.08),
        (0.56, 0.04, 0.16),
        (0.3, 0.18, 0.1),
    ];
    for (dx, dy, queda) in folhas {
        p.move_to(cx, cy);
        p.cubic_to(
            cx + dx * 0.3,
            cy + dy * 0.3 - 0.09,
            cx + dx * 0.72,
            cy + dy * 0.72 - 0.05 + queda * 0.4,
            cx + dx,
            cy + dy + queda,
        );
        p.cubic_to(cx + dx * 0.66, cy + dy * 0.66 + 0.02 + queda * 0.5, cx + dx * 0.3, cy + dy * 0.3 + 0.03, cx, cy);
        p.close();
    }
    p.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tela(w: u32, h: u32) -> Tela {
        let mut t = Tela::new();
        t.redimensionar(w, h);
        assert!(t.comecar(Cor::hex(0x000000)));
        t
    }

    fn pixel(t: &mut Tela, x: u32, y: u32) -> [u8; 4] {
        let (d, w, _) = t.pixels();
        let i = ((y * w + x) * 4) as usize;
        [d[i], d[i + 1], d[i + 2], d[i + 3]]
    }

    #[test]
    fn os_bytes_saem_em_bgra() {
        let mut t = tela(4, 4);
        t.retangulo(Ret::new(0.0, 0.0, 4.0, 4.0), Cor::hex(0x112233));
        assert_eq!(pixel(&mut t, 1, 1), [0x33, 0x22, 0x11, 0xff]);
    }

    #[test]
    fn recorte_e_camada_valem_para_tudo() {
        let mut t = tela(40, 40);
        let branco = Cor::hex(0xFFFFFF);
        t.recortar(Ret::new(0.0, 0.0, 20.0, 40.0));
        t.arredondado(Ret::new(0.0, 0.0, 40.0, 40.0), 8.0, branco);
        t.soltar();
        assert_eq!(pixel(&mut t, 10, 20)[0], 255);
        assert_eq!(pixel(&mut t, 30, 20)[0], 0);
        assert!(t.camada(Ret::new(20.0, 0.0, 20.0, 40.0), 0.5));
        t.retangulo(Ret::new(0.0, 0.0, 40.0, 40.0), branco);
        t.fim_camada();
        assert!((126..=129).contains(&pixel(&mut t, 30, 20)[0]));
        assert_eq!(pixel(&mut t, 10, 20)[0], 255);
    }

    #[test]
    fn todo_icone_tem_desenho() {
        use crate::ui::theme::ic;
        let todos = [
            ic::CASA, ic::MONITOR, ic::CONTROLE, ic::PULSO, ic::ENGRENAGEM, ic::PLAY, ic::OK, ic::AVISO, ic::ERRO, ic::INFO,
            ic::BAIXAR, ic::PASTA, ic::SYNC, ic::ESQ, ic::DIR, ic::MIN, ic::MAX, ic::RESTAURAR, ic::FECHAR, ic::VELOCIDADE,
            ic::GRAFICO, ic::RAIO, ic::FOTO, ic::AJUDA, ic::ESCUDO, ic::COPIAR, ic::PACOTE, ic::TECLADO, ic::MOUSE,
            ic::BRILHO, ic::ATUALIZAR, ic::CANCELAR, ic::VOLTAR, ic::AVANCAR, ic::ESTRELA, ic::ESTRELA_CHEIA, ic::FOLHA,
            ic::VELOCIMETRO, ic::ABRIR, ic::ARQUIVO, ic::SALVAR,
        ];
        for icone in todos {
            let mut t = tela(32, 32);
            t.texto(icone, Estilo::IconeG, Ret::new(4.0, 4.0, 24.0, 24.0), Alinha::Centro, Cor::hex(0xFFFFFF));
            let aceso = t.pixels().0.chunks_exact(4).filter(|p| p[0] > 60).count();
            assert!(aceso > 8, "ícone sem desenho: U+{:04X}", icone.chars().next().unwrap() as u32);
        }
    }

    #[test]
    fn texto_corta_quebra_e_junta_o_arabe() {
        let t = tela(64, 64);
        let longo = "um texto comprido que não cabe aqui";
        let (inteiro, linha) = t.medir(longo, Estilo::Corpo);
        let (cortado, _) = t.texto(longo, Estilo::Corpo, Ret::new(0.0, 0.0, 60.0, 20.0), Alinha::Esq, Cor::hex(0xFFFFFF));
        assert!(inteiro > 150.0 && cortado <= 60.5, "{inteiro} {cortado}");
        assert!(t.altura_paragrafo(longo, Estilo::Corpo, 60.0) >= 3.0 * linha - 0.1);
        // Letras ligadas ocupam menos que as mesmas letras soltas.
        let juntas = t.medir("\u{628}\u{628}\u{628}", Estilo::Corpo).0;
        let soltas = 3.0 * t.medir("\u{628}", Estilo::Corpo).0;
        assert!(juntas > 0.0 && juntas < soltas * 0.8, "{juntas} {soltas}");
    }
}
