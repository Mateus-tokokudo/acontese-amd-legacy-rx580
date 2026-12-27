// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! As imagens de fundo no Linux: decodifica PNG e JPG numa thread, cuida do rodízio e guarda o fundo já montado no
//! tamanho da janela (nítido e desfocado), para cada quadro ser só uma cópia.

use std::collections::HashSet;
use std::io::BufReader;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tiny_skia::{FilterQuality, Paint, Pattern, PixmapRef, Rect, SpreadMode, Transform};

use super::super::{bytes_da_imagem, espelhar};
use super::{Area, Enquadra, Pixels, Ret, Tela, desfocar, enquadrar, misturar};
use crate::ui::theme::FUNDO;

/// Quanto dura a troca suave entre duas imagens de fundo.
const TROCA: Duration = Duration::from_millis(900);
/// De quanto em quanto tempo o fundo muda sozinho quando há mais de uma imagem.
const RODIZIO: Duration = Duration::from_secs(30);

/// Uma imagem de fundo decodificada: a nítida e a desfocada (para o efeito de vidro).
struct Imagem {
    caminho: String,
    nitida: Pixels,
    borrada: Pixels,
}

/// O que identifica um fundo já montado.
#[derive(Clone, PartialEq)]
struct Montado {
    /// `None` é o pôr do sol desenhado, ou a cor lisa enquanto a primeira imagem carrega.
    imagem: Option<String>,
    carregando: bool,
    borrada: bool,
    janela: Ret,
    enq: Enquadra,
    tamanho: (u32, u32),
    escala: f32,
}

type Entregas = Arc<Mutex<Vec<(String, Result<Imagem, String>)>>>;

/// O rodízio das imagens de fundo.
pub(super) struct Fundos {
    lista: Vec<String>,
    idx: usize,
    atual: Option<Arc<Imagem>>,
    anterior: Option<Arc<Imagem>>,
    troca: Option<Instant>,
    trocou: Instant,
    pedido: Option<String>,
    caixa: Entregas,
    falhas: HashSet<String>,
    montados: std::cell::RefCell<Vec<(Montado, Rc<Vec<u8>>)>>,
}

impl Fundos {
    pub(super) fn new() -> Self {
        Fundos {
            lista: Vec::new(),
            idx: 0,
            atual: None,
            anterior: None,
            troca: None,
            trocou: Instant::now(),
            pedido: None,
            caixa: Arc::default(),
            falhas: HashSet::new(),
            montados: Default::default(),
        }
    }
}

impl Tela {
    /// As imagens que podem ir no fundo, na ordem do rodízio. Uma lista vazia mostra o pôr do sol desenhado.
    pub fn definir_fundos(&mut self, lista: &[String]) {
        if self.fundos.lista == lista {
            return;
        }
        self.fundos.lista = lista.to_vec();
        self.fundos.falhas.retain(|f| lista.contains(f));
        if let Some(a) = &self.fundos.atual
            && let Some(i) = lista.iter().position(|p| *p == a.caminho)
        {
            self.fundos.idx = i;
            return;
        }
        self.fundos.idx = 0;
        if lista.is_empty() {
            self.fundos.pedido = None;
            self.fundos.anterior = self.fundos.atual.take();
            self.fundos.troca = Some(Instant::now());
            return;
        }
        self.pedir_fundo();
    }

    /// Vai para a próxima imagem do rodízio; `false` se só há uma.
    pub fn proximo_fundo(&mut self) -> bool {
        let n = self.fundos.lista.len();
        if n < 2 || self.fundos.pedido.is_some() {
            return false;
        }
        self.fundos.idx = (self.fundos.idx + 1) % n;
        self.pedir_fundo();
        true
    }

    /// O nome do arquivo da imagem que está no fundo agora.
    pub fn fundo_atual(&self) -> Option<&str> {
        self.fundos.atual.as_ref().map(|i| i.caminho.as_str())
    }

    pub fn qtd_fundos(&self) -> usize {
        self.fundos.lista.len()
    }

    /// Há alguma imagem que ainda pode ir no fundo?
    fn ha_imagem(&self) -> bool {
        self.fundos.lista.iter().any(|f| !self.fundos.falhas.contains(f))
    }

    fn pedir_fundo(&mut self) {
        let n = self.fundos.lista.len();
        // Pula as que não abriram.
        for _ in 0..n {
            if !self.fundos.falhas.contains(&self.fundos.lista[self.fundos.idx]) {
                break;
            }
            self.fundos.idx = (self.fundos.idx + 1) % n;
        }
        let Some(caminho) = self.fundos.lista.get(self.fundos.idx).cloned() else { return };
        if self.fundos.falhas.contains(&caminho) || self.fundos.pedido.as_ref() == Some(&caminho) {
            return;
        }
        if self.fundos.atual.as_ref().is_some_and(|a| a.caminho == caminho) {
            return;
        }
        self.fundos.pedido = Some(caminho.clone());
        let caixa = self.fundos.caixa.clone();
        std::thread::spawn(move || {
            let r = decodificar(&caminho);
            caixa.lock().unwrap_or_else(|e| e.into_inner()).push((caminho, r));
        });
    }

    /// Recebe as imagens decodificadas, cuida do rodízio e da troca suave; `true` se a tela precisa ser redesenhada.
    pub fn tick_fundos(&mut self) -> bool {
        let entregues: Vec<_> = std::mem::take(&mut *self.fundos.caixa.lock().unwrap_or_else(|e| e.into_inner()));
        let mut sujo = false;
        for (caminho, r) in entregues {
            if self.fundos.pedido.as_ref() != Some(&caminho) {
                continue;
            }
            self.fundos.pedido = None;
            match r {
                Ok(img) => {
                    self.fundos.anterior = self.fundos.atual.take();
                    self.fundos.atual = Some(Arc::new(img));
                    self.fundos.troca = Some(Instant::now());
                    self.fundos.trocou = Instant::now();
                    sujo = true;
                }
                Err(_) => {
                    sujo = true;
                    self.fundos.falhas.insert(caminho);
                    if self.fundos.lista.len() > 1 {
                        self.fundos.idx = (self.fundos.idx + 1) % self.fundos.lista.len();
                        self.pedir_fundo();
                    }
                }
            }
        }
        if self.fundos.lista.len() > 1 && self.fundos.pedido.is_none() && self.fundos.trocou.elapsed() >= RODIZIO {
            self.fundos.trocou = Instant::now();
            self.proximo_fundo();
        }
        if let Some(t) = self.fundos.troca {
            sujo = true;
            if t.elapsed() >= TROCA {
                self.fundos.troca = None;
                self.fundos.anterior = None;
            }
        }
        sujo
    }

    /// Desenha a parte `parte` do fundo da janela `janela` (a imagem atual, com a troca suave da anterior, ou o pôr do
    /// sol desenhado quando não há imagem).
    pub fn fundo(&self, janela: Ret, parte: Ret, enq: Enquadra, borrada: bool, opacidade: f32) {
        let t = self.fundos.troca.map_or(1.0, |t| (t.elapsed().as_secs_f32() / TROCA.as_secs_f32()).clamp(0.0, 1.0));
        let t = t * t * (3.0 - 2.0 * t);
        let atual = self.montar(self.fundos.atual.as_deref(), janela, enq, borrada);
        let antes = (t < 1.0).then(|| self.montar(self.fundos.anterior.as_deref(), janela, enq, borrada));
        self.colar(parte, &atual, antes.as_deref().map(|a| (a.as_slice(), t)), opacidade);
    }

    /// O fundo inteiro (pôr do sol ou imagem) no tamanho do quadro; feito uma vez e guardado.
    fn montar(&self, img: Option<&Imagem>, janela: Ret, enq: Enquadra, borrada: bool) -> Rc<Vec<u8>> {
        let chave = {
            let q = self.q.borrow();
            Montado {
                imagem: img.map(|i| i.caminho.clone()),
                carregando: img.is_none() && self.ha_imagem(),
                borrada,
                janela,
                enq,
                tamanho: (q.pm.width(), q.pm.height()),
                escala: q.e,
            }
        };
        if let Some((_, p)) = self.fundos.montados.borrow().iter().find(|(c, _)| *c == chave) {
            return p.clone();
        }
        // Desenha no lugar do quadro, num quadro vazio, e devolve o quadro depois.
        let (guardado, recortes, camadas) = {
            let mut q = self.q.borrow_mut();
            let (w, h) = chave.tamanho;
            let vazio = tiny_skia::Pixmap::new(w, h).expect("o quadro tem tamanho");
            (std::mem::replace(&mut q.pm, vazio), std::mem::take(&mut q.recortes), std::mem::take(&mut q.camadas))
        };
        match img {
            None if chave.carregando => self.retangulo(janela, FUNDO),
            None => self.cenario(janela, !borrada, 1.0),
            Some(img) => self.imagem(img, janela, enq, borrada),
        }
        let pronto = {
            let mut q = self.q.borrow_mut();
            (q.recortes, q.camadas) = (recortes, camadas);
            Rc::new(std::mem::replace(&mut q.pm, guardado).take())
        };
        let mut m = self.fundos.montados.borrow_mut();
        // Nítido, desfocado e desfocado no centro (atrás de uma tarefa), da imagem atual e da anterior.
        if m.len() >= 6 {
            m.remove(0);
        }
        m.push((chave, pronto.clone()));
        pronto
    }

    fn colar(&self, parte: Ret, fundo: &[u8], antes: Option<(&[u8], f32)>, opacidade: f32) {
        let mut q = self.q.borrow_mut();
        let a: Area = q.area(parte).cruzar(q.recorte());
        let w = q.pm.width() as usize;
        let n = (a.x1 - a.x0) as usize * 4;
        let dados = q.pm.data_mut();
        let op = (opacidade.clamp(0.0, 1.0) * 256.0) as u32;
        for y in a.y0..a.y1 {
            let i = (y as usize * w + a.x0 as usize) * 4;
            let destino = &mut dados[i..i + n];
            match antes {
                None if op >= 256 => destino.copy_from_slice(&fundo[i..i + n]),
                None => {
                    for (d, &f) in destino.iter_mut().zip(&fundo[i..i + n]) {
                        *d = misturar(*d, f, op);
                    }
                }
                Some((velho, t)) => {
                    let t = (t * 256.0) as u32;
                    for ((d, &f), &v) in destino.iter_mut().zip(&fundo[i..i + n]).zip(&velho[i..i + n]) {
                        *d = misturar(*d, misturar(v, f, t), op);
                    }
                }
            }
        }
    }

    fn imagem(&self, img: &Imagem, janela: Ret, enq: Enquadra, borrada: bool) {
        let p = if borrada { &img.borrada } else { &img.nitida };
        let Some(pm) = PixmapRef::from_bytes(&p.bgra, p.w, p.h) else { return };
        let (iw, ih) = (img.nitida.w as f32, img.nitida.h as f32);
        let (ox, oy, s) = enquadrar(iw, ih, janela, enq);
        let mut q = self.q.borrow_mut();
        let e = q.e;
        let escala = s * iw / p.w as f32 * e;
        let paint = Paint {
            shader: Pattern::new(pm, SpreadMode::Pad, FilterQuality::Bilinear, 1.0, Transform::from_row(escala, 0.0, 0.0, escala, ox * e, oy * e)),
            ..Paint::default()
        };
        if let Some(r) = Rect::from_xywh(janela.x * e, janela.y * e, janela.w * e, janela.h * e) {
            q.pm.fill_rect(r, &paint, Transform::identity(), None);
        }
    }
}

// -------------------------------------------------------------------------------------------------------------
// Decodificação das imagens (thread à parte)
// -------------------------------------------------------------------------------------------------------------

/// Lê um PNG ou JPG em BGRA pré-multiplicado. O tipo vem do conteúdo, não do nome.
fn ler(caminho: &str) -> Result<Pixels, String> {
    let dados = bytes_da_imagem(caminho)?;
    let grande = |w: usize, h: usize| w.saturating_mul(h) > 64 * 1024 * 1024;
    if dados.starts_with(&[0x89, b'P', b'N', b'G']) {
        let mut d = png::Decoder::new(BufReader::new(std::io::Cursor::new(&*dados)));
        d.set_transformations(png::Transformations::normalize_to_color8());
        let mut r = d.read_info().map_err(|e| e.to_string())?;
        let (w, h) = (r.info().width, r.info().height);
        if grande(w as usize, h as usize) {
            return Err("imagem grande demais".to_owned());
        }
        let mut cru = vec![0u8; r.output_buffer_size().ok_or("imagem grande demais")?];
        let info = r.next_frame(&mut cru).map_err(|e| e.to_string())?;
        let canais = info.color_type.samples();
        let mut bgra = Vec::with_capacity(w as usize * h as usize * 4);
        for p in cru[..info.buffer_size()].chunks_exact(canais) {
            let (r, g, b, a) = match canais {
                1 => (p[0], p[0], p[0], 255),
                2 => (p[0], p[0], p[0], p[1]),
                3 => (p[0], p[1], p[2], 255),
                _ => (p[0], p[1], p[2], p[3]),
            };
            let m = |v: u8| ((v as u32 * a as u32 + 127) / 255) as u8;
            bgra.extend_from_slice(&[m(b), m(g), m(r), a]);
        }
        return Ok(Pixels { w, h, bgra });
    }
    if dados.starts_with(&[0xFF, 0xD8]) {
        use zune_jpeg::zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
        let opcoes = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::BGRA);
        let mut d = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(&*dados), opcoes);
        d.decode_headers().map_err(|e| e.to_string())?;
        let (w, h) = d.dimensions().ok_or("imagem sem tamanho")?;
        if grande(w, h) {
            return Err("imagem grande demais".to_owned());
        }
        let bgra = d.decode().map_err(|e| e.to_string())?;
        return Ok(Pixels { w: w as u32, h: h as u32, bgra });
    }
    Err("não é PNG nem JPG".to_owned())
}

/// Reduz pela média das áreas.
fn reduzir(p: &Pixels, nw: u32, nh: u32) -> Pixels {
    let (w, h) = (p.w as usize, p.h as usize);
    let mut bgra = vec![0u8; nw as usize * nh as usize * 4];
    let faixa = |i: usize, n: usize, total: usize| {
        let a = i * total / n;
        a..((i + 1) * total / n).max(a + 1)
    };
    for y in 0..nh as usize {
        let linhas = faixa(y, nh as usize, h);
        for x in 0..nw as usize {
            let colunas = faixa(x, nw as usize, w);
            let mut soma = [0u32; 4];
            for ly in linhas.clone() {
                for px in p.bgra[(ly * w + colunas.start) * 4..(ly * w + colunas.end) * 4].chunks_exact(4) {
                    for c in 0..4 {
                        soma[c] += px[c] as u32;
                    }
                }
            }
            let n = (linhas.len() * colunas.len()) as u32;
            for c in 0..4 {
                bgra[(y * nw as usize + x) * 4 + c] = ((soma[c] + n / 2) / n) as u8;
            }
        }
    }
    Pixels { w: nw, h: nh, bgra }
}

fn decodificar(caminho: &str) -> Result<Imagem, String> {
    let cheia = ler(caminho)?;
    let (w, h) = (cheia.w, cheia.h);
    if w < 8 || h < 8 {
        return Err("imagem pequena demais".to_owned());
    }
    // Imagens enormes (fotos em 4K ou mais) são reduzidas: a janela nunca precisa de mais que isso.
    let escala = (2560.0 / w as f32).min(1600.0 / h as f32).min(1.0);
    let (nw, nh) = (((w as f32 * escala).round() as u32).max(8), ((h as f32 * escala).round() as u32).max(8));
    let mut nitida = if (nw, nh) == (w, h) { cheia } else { reduzir(&cheia, nw, nh) };
    espelhar(caminho, &mut nitida);
    let mut borrada = reduzir(&nitida, (nw / 4).max(8), (nh / 4).max(8));
    desfocar(&mut borrada, 6, 3);
    Ok(Imagem { caminho: caminho.to_owned(), nitida, borrada })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_e_jpg_viram_fundo() {
        let pasta = std::env::temp_dir().join(format!("aal-fundo-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        // Um PNG com o nome errado: vale o conteúdo.
        let caminho = pasta.join("a.jpg");
        let mut e = png::Encoder::new(std::fs::File::create(&caminho).unwrap(), 40, 24);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&[200, 100, 50].repeat(40 * 24)).unwrap();
        let img = decodificar(caminho.to_str().unwrap()).unwrap();
        assert_eq!((img.nitida.w, img.nitida.h, img.borrada.w, img.borrada.h), (40, 24, 10, 8));
        assert_eq!(img.nitida.bgra[..4], [50, 100, 200, 255]);
        for (nome, _) in crate::ui::gfx::EMBUTIDAS {
            let img = decodificar(nome).unwrap();
            assert_eq!((img.nitida.w, img.nitida.h), (1920, 1080), "{nome}");
            let virada = decodificar(&format!("espelhada:{nome}")).unwrap();
            assert_eq!(img.nitida.bgra[..4], virada.nitida.bgra[1919 * 4..1920 * 4], "{nome}");
        }
        std::fs::write(&caminho, b"nada disso").unwrap();
        assert!(decodificar(caminho.to_str().unwrap()).is_err());
        let _ = std::fs::remove_dir_all(&pasta);
    }
}
