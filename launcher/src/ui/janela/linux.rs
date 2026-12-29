// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! A janela no Linux: winit (Wayland ou X11) com moldura própria, o quadro por software copiado pelo softbuffer,
//! mouse, teclado e o controle por `/dev/input/js*`.

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::num::NonZeroU32;
use std::os::unix::fs::OpenOptionsExt;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::platform::wayland::WindowAttributesExtWayland;
use winit::window::{CursorIcon, ResizeDirection, Window, WindowId};

use super::gfx::Tela;
use super::{Acao, App, Launcher, Modal, Pedido, TOPO, Tecla};

use crate::edicao::NOME;
const PASSO: Duration = Duration::from_millis(33);
const DUPLO_CLIQUE: Duration = Duration::from_millis(400);
/// A largura das bordas que redimensionam, em DIPs.
const BORDA: f32 = 6.0;

struct Saida {
    janela: Rc<Window>,
    superficie: softbuffer::Surface<OwnedDisplayHandle, Rc<Window>>,
    // O contexto tem de viver tanto quanto a superfície.
    _contexto: softbuffer::Context<OwnedDisplayHandle>,
}

struct Janela {
    cfg: Option<(Launcher, Option<String>)>,
    app: Option<App>,
    saida: Option<Saida>,
    controle: Controle,
    proximo: Instant,
    mouse: PhysicalPosition<f64>,
    teclas: ModifiersState,
    /// Quando e onde foi o último clique na barra de cima (o duplo clique maximiza).
    clique_topo: Option<(Instant, PhysicalPosition<f64>)>,
    /// A janela de escolha do sistema aberta numa thread.
    escolha: Option<Receiver<(Modal, Option<String>)>>,
    /// A pergunta "há uma tarefa em andamento" aberta numa thread.
    fechando: Option<Receiver<bool>>,
    /// A pessoa confirmou: sai quando a tarefa parar, para não deixar um download ou o Proton rodando sozinho.
    saindo: Option<std::time::Instant>,
}

pub fn run(cfg: Launcher, atualizado: Option<String>) {
    let laco = match EventLoop::new() {
        Ok(l) => l,
        Err(e) => return crate::message_box(&format!("A janela não abriu: {e}")),
    };
    let mut j = Janela {
        cfg: Some((cfg, atualizado)),
        app: None,
        saida: None,
        controle: Controle::default(),
        proximo: Instant::now(),
        mouse: PhysicalPosition::new(0.0, 0.0),
        teclas: ModifiersState::empty(),
        clique_topo: None,
        escolha: None,
        fechando: None,
        saindo: None,
    };
    if let Err(e) = laco.run_app(&mut j) {
        crate::message_box(&format!("A janela não abriu: {e}"));
    }
}

/// Que borda da janela (de `w` por `h` pixels) está sob o ponto, se alguma.
fn borda(x: f64, y: f64, w: f64, h: f64, b: f64) -> Option<ResizeDirection> {
    use ResizeDirection::*;
    match (x < b, x >= w - b, y < b, y >= h - b) {
        (true, _, true, _) => Some(NorthWest),
        (_, true, true, _) => Some(NorthEast),
        (true, _, _, true) => Some(SouthWest),
        (_, true, _, true) => Some(SouthEast),
        (true, ..) => Some(West),
        (_, true, ..) => Some(East),
        (_, _, true, _) => Some(North),
        (_, _, _, true) => Some(South),
        _ => None,
    }
}

impl Janela {
    fn criar(&mut self, laco: &ActiveEventLoop) -> Result<(), String> {
        let txt = |e: &dyn std::fmt::Display| e.to_string();
        // Cabe no monitor, como no Windows.
        let (mut w, mut h) = (1180.0_f64, 740.0_f64);
        let monitor = laco.primary_monitor().or_else(|| laco.available_monitors().next());
        if let Some(m) = &monitor {
            let area = m.size().to_logical::<f64>(m.scale_factor());
            if area.width > 200.0 && area.height > 200.0 {
                (w, h) = (w.min(area.width - 40.0), h.min(area.height - 40.0));
            }
        }
        let atributos = Window::default_attributes()
            .with_title(NOME)
            .with_name(NOME, NOME)
            .with_decorations(false)
            .with_inner_size(LogicalSize::new(w, h))
            .with_min_inner_size(LogicalSize::new(960.0, 620.0));
        let janela = Rc::new(laco.create_window(atributos).map_err(|e| txt(&e))?);
        let contexto = softbuffer::Context::new(laco.owned_display_handle()).map_err(|e| txt(&e))?;
        let superficie = softbuffer::Surface::new(&contexto, janela.clone()).map_err(|e| txt(&e))?;
        let escala = janela.scale_factor() as f32;
        let tam = janela.inner_size();
        if let Some((cfg, atualizado)) = self.cfg.take() {
            let mut tela = Tela::new();
            tela.set_dpi(escala * 96.0);
            tela.redimensionar(tam.width, tam.height);
            let mut app = App::novo(cfg, atualizado, tela, escala);
            #[cfg(debug_assertions)]
            teste(&mut app);
            self.app = Some(app);
        }
        janela.request_redraw();
        self.saida = Some(Saida { janela, superficie, _contexto: contexto });
        Ok(())
    }

    fn redesenhar(&self) {
        if let Some(s) = &self.saida {
            s.janela.request_redraw();
        }
    }

    fn pintar(&mut self) {
        let (Some(app), Some(s)) = (&mut self.app, &mut self.saida) else { return };
        let tam = s.janela.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(tam.width), NonZeroU32::new(tam.height)) else { return };
        app.gfx.tela().redimensionar(tam.width, tam.height);
        app.pintar();
        let (pixels, pw, ph) = app.gfx.tela().pixels();
        if (pw, ph) != (w.get(), h.get()) || s.superficie.resize(w, h).is_err() {
            return;
        }
        let Ok(mut destino) = s.superficie.buffer_mut() else { return };
        for (d, p) in destino.iter_mut().zip(pixels.chunks_exact(4)) {
            *d = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
        }
        s.janela.pre_present_notify();
        let _ = destino.present();
    }

    /// A borda de redimensionar sob o mouse (nunca com a janela maximizada).
    fn borda_sob_mouse(&self) -> Option<ResizeDirection> {
        let s = self.saida.as_ref()?;
        if s.janela.is_maximized() {
            return None;
        }
        let tam = s.janela.inner_size();
        let b = f64::from(BORDA) * s.janela.scale_factor();
        borda(self.mouse.x, self.mouse.y, f64::from(tam.width), f64::from(tam.height), b)
    }

    fn cursor(&self) {
        let (Some(s), Some(app)) = (&self.saida, &self.app) else { return };
        let icone = match self.borda_sob_mouse() {
            Some(d) => CursorIcon::from(d),
            None if app.sobre_alvo() => CursorIcon::Pointer,
            None => CursorIcon::Default,
        };
        s.janela.set_cursor(icone);
    }

    fn apertar(&mut self) {
        if let (Some(d), Some(s)) = (self.borda_sob_mouse(), &self.saida) {
            let _ = s.janela.drag_resize_window(d);
            return;
        }
        let (Some(app), Some(s)) = (&mut self.app, &self.saida) else { return };
        let (px, py) = (self.mouse.x as f32, self.mouse.y as f32);
        let (x, y) = app.ponto(px, py);
        let em_botao = app.est.alvos.iter().any(|a| a.r.contem(x, y));
        if py / app.est.escala < TOPO && !em_botao {
            let agora = Instant::now();
            let perto = |p: PhysicalPosition<f64>| (p.x - self.mouse.x).abs() < 6.0 && (p.y - self.mouse.y).abs() < 6.0;
            if self.clique_topo.take().is_some_and(|(t, p)| agora - t < DUPLO_CLIQUE && perto(p)) {
                s.janela.set_maximized(!s.janela.is_maximized());
            } else {
                self.clique_topo = Some((agora, self.mouse));
                let _ = s.janela.drag_window();
            }
            return;
        }
        app.apertar(px, py);
    }

    fn agir(&mut self, acao: Acao) {
        let Some(app) = &mut self.app else { return };
        // Com uma janela de escolha já aberta não se abre outra.
        if let Some(m) = app.executar(acao)
            && self.escolha.is_none()
        {
            let (envia, recebe) = channel();
            std::thread::spawn(move || {
                let caminho = super::perguntar(0, &m);
                let _ = envia.send((m, caminho));
            });
            self.escolha = Some(recebe);
        }
    }

    fn tecla(&mut self, t: Tecla) {
        if let Some(acao) = self.app.as_mut().and_then(|a| a.navegar(t)) {
            self.agir(acao);
        }
    }

    /// Faz o que a última ação pediu para a janela.
    fn atender(&mut self, laco: &ActiveEventLoop) {
        let pedidos = self.app.as_mut().map(|a| std::mem::take(&mut a.est.pedidos)).unwrap_or_default();
        for p in pedidos {
            let Some(s) = &self.saida else { return };
            match p {
                Pedido::Minimizar => s.janela.set_minimized(true),
                Pedido::Maximizar => s.janela.set_maximized(!s.janela.is_maximized()),
                Pedido::Fechar => self.fechar(laco),
            }
        }
    }

    fn fechar(&mut self, laco: &ActiveEventLoop) {
        if !self.app.as_ref().is_some_and(|a| a.est.ocupado()) {
            return laco.exit();
        }
        if self.fechando.is_none() {
            let (envia, recebe) = channel();
            std::thread::spawn(move || {
                let pergunta = crate::i18n::tr("Há uma tarefa em andamento. Deseja realmente fechar agora?");
                let _ = envia.send(!crate::sistema::tem_dialogo() || crate::sistema::confirmar(&pergunta));
            });
            self.fechando = Some(recebe);
        }
    }

    /// A volta do relógio: o App, o controle e as respostas das janelas do sistema.
    fn tick(&mut self, laco: &ActiveEventLoop) {
        let Some(app) = &mut self.app else { return };
        let mut sujo = app.tick();
        if let Some(r) = &self.escolha
            && let Ok((m, caminho)) = r.try_recv()
        {
            self.escolha = None;
            if let Some(c) = caminho {
                app.escolhido(m, c);
                sujo = true;
            }
        }
        if let Some(r) = &self.fechando
            && let Ok(sim) = r.try_recv()
        {
            self.fechando = None;
            if sim {
                app.cancelar_tarefa();
                self.saindo = Some(std::time::Instant::now());
            }
        }
        if self.saindo.is_some_and(|t| !app.est.ocupado() || t.elapsed().as_secs() >= 8) {
            return laco.exit();
        }
        self.atender(laco);
        for t in self.controle.ler() {
            self.tecla(t);
            sujo = true;
        }
        self.atender(laco);
        if sujo {
            self.redesenhar();
        }
    }
}

impl ApplicationHandler for Janela {
    fn resumed(&mut self, laco: &ActiveEventLoop) {
        if self.saida.is_none()
            && let Err(e) = self.criar(laco)
        {
            crate::message_box(&format!("A janela não abriu: {e}"));
            laco.exit();
        }
    }

    fn about_to_wait(&mut self, laco: &ActiveEventLoop) {
        if Instant::now() >= self.proximo {
            self.proximo = Instant::now() + PASSO;
            self.tick(laco);
        }
        laco.set_control_flow(ControlFlow::WaitUntil(self.proximo));
    }

    fn window_event(&mut self, laco: &ActiveEventLoop, _id: WindowId, evento: WindowEvent) {
        match evento {
            WindowEvent::CloseRequested => self.fechar(laco),
            WindowEvent::RedrawRequested => self.pintar(),
            WindowEvent::Resized(_) => {
                if let (Some(app), Some(s)) = (&mut self.app, &self.saida) {
                    app.est.maximizada = s.janela.is_maximized();
                }
                self.redesenhar();
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Some(app) = &mut self.app {
                    app.est.escala = scale_factor as f32;
                    app.gfx.tela().set_dpi(scale_factor as f32 * 96.0);
                }
                self.redesenhar();
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse = position;
                if let Some(app) = &mut self.app {
                    app.mover(position.x as f32, position.y as f32);
                }
                self.cursor();
                self.redesenhar();
            }
            WindowEvent::CursorLeft { .. } => {
                if let Some(app) = &mut self.app {
                    app.est.mouse = None;
                }
                self.redesenhar();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if let Some(app) = &mut self.app {
                    let d = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y * 46.0,
                        MouseScrollDelta::PixelDelta(p) => p.y as f32 / app.est.escala,
                    };
                    app.est.scroll = (app.est.scroll - d).clamp(0.0, app.est.scroll_max);
                }
                self.redesenhar();
            }
            WindowEvent::MouseInput { state, button: MouseButton::Left, .. } => {
                if state == ElementState::Pressed {
                    self.apertar();
                } else {
                    let (x, y) = (self.mouse.x as f32, self.mouse.y as f32);
                    if let Some(acao) = self.app.as_mut().and_then(|a| a.soltar_botao(x, y)) {
                        self.agir(acao);
                        self.atender(laco);
                    }
                }
                self.redesenhar();
            }
            WindowEvent::ModifiersChanged(m) => self.teclas = m.state(),
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key, state: ElementState::Pressed, .. }, is_synthetic: false, .. } => {
                if let Some(t) = tecla_de(&logical_key, self.teclas.shift_key()) {
                    self.tecla(t);
                    self.atender(laco);
                    self.redesenhar();
                }
            }
            _ => {}
        }
    }
}

/// O mesmo mapa de teclas da janela do Windows.
fn tecla_de(k: &Key, shift: bool) -> Option<Tecla> {
    Some(match k {
        Key::Named(NamedKey::F5) => Tecla::JogarAtalho,
        Key::Named(NamedKey::ArrowUp) => Tecla::Cima,
        Key::Named(NamedKey::ArrowDown) => Tecla::Baixo,
        Key::Named(NamedKey::ArrowLeft) => Tecla::Esquerda,
        Key::Named(NamedKey::ArrowRight) => Tecla::Direita,
        Key::Named(NamedKey::Enter | NamedKey::Space) => Tecla::Confirmar,
        Key::Named(NamedKey::Escape | NamedKey::Backspace) => Tecla::Voltar,
        Key::Named(NamedKey::Tab) if shift => Tecla::Anterior,
        Key::Named(NamedKey::Tab) => Tecla::Proximo,
        Key::Named(NamedKey::PageUp) => Tecla::AbaAnterior,
        Key::Named(NamedKey::PageDown) => Tecla::AbaSeguinte,
        Key::Character(c) if c.eq_ignore_ascii_case("q") => Tecla::AbaAnterior,
        Key::Character(c) if c.eq_ignore_ascii_case("e") => Tecla::AbaSeguinte,
        _ => return None,
    })
}

/// Só na compilação de teste: abre direto numa tela (`ACONTESE_TESTE_TELA`) e num idioma (`ACONTESE_TESTE_IDIOMA`),
/// para as fotos numa tela virtual, sem mouse nem teclado.
#[cfg(debug_assertions)]
fn teste(app: &mut App) {
    if let Ok(tag) = std::env::var("ACONTESE_TESTE_IDIOMA") {
        crate::i18n::definir(&tag);
    }
    if let Ok(tela) = std::env::var("ACONTESE_TESTE_TELA") {
        ir_para(app, &tela);
    }
}

#[cfg(any(test, debug_assertions))]
fn ir_para(app: &mut App, tela: &str) {
    use super::Pagina;
    let pagina = match tela {
        "inicio" => Pagina::Inicio,
        "graficos" => Pagina::Graficos,
        "controles" => Pagina::Controles,
        "saves" => Pagina::Saves,
        "carros" | "mods" => {
            app.est.subaba = u8::from(tela == "mods");
            Pagina::Mods
        }
        "desempenho" => Pagina::Telemetria,
        "sistema" => Pagina::Sistema,
        _ => {
            app.est.wizard_ativo = true;
            return;
        }
    };
    app.est.wizard_ativo = false;
    app.est.pagina = pagina;
}

/// O controle: os aparelhos `/dev/input/js*` que deram para abrir, procurados de novo de tempos em tempos.
#[derive(Default)]
struct Controle {
    abertos: Vec<Aparelho>,
    procurado: Option<Instant>,
}

struct Aparelho {
    numero: u8,
    arquivo: File,
    /// O lado em que estão os eixos do direcional (6 e 7).
    lados: [i8; 2],
}

/// Um evento do joystick do Linux (`struct js_event`): tempo, valor, tipo e número. Devolve a tecla, se houve aperto.
fn tecla_do_evento(e: &[u8], lados: &mut [i8; 2]) -> Option<Tecla> {
    let (valor, tipo, numero) = (i16::from_ne_bytes([e[4], e[5]]), e[6], e[7]);
    match (tipo, numero) {
        // Os eventos iniciais (tipo com 0x80) só contam o estado de quando o aparelho abriu.
        (1, _) if valor == 1 => match numero {
            0 => Some(Tecla::Confirmar),   // A
            1 => Some(Tecla::Voltar),      // B
            4 => Some(Tecla::AbaAnterior), // LB
            5 => Some(Tecla::AbaSeguinte), // RB
            _ => None,
        },
        (2, 6 | 7) => {
            let eixo = usize::from(numero - 6);
            let lado = if valor > 16000 { 1 } else if valor < -16000 { -1 } else { 0 };
            if std::mem::replace(&mut lados[eixo], lado) == lado {
                return None;
            }
            match (eixo, lado) {
                (0, -1) => Some(Tecla::Esquerda),
                (0, 1) => Some(Tecla::Direita),
                (1, -1) => Some(Tecla::Cima),
                (1, 1) => Some(Tecla::Baixo),
                _ => None,
            }
        }
        _ => None,
    }
}

impl Controle {
    fn ler(&mut self) -> Vec<Tecla> {
        if self.procurado.is_none_or(|p| p.elapsed() >= Duration::from_secs(2)) {
            self.procurado = Some(Instant::now());
            for numero in 0..8 {
                if self.abertos.iter().any(|a| a.numero == numero) {
                    continue;
                }
                // 0o4000 é O_NONBLOCK no Linux. Sem permissão ou sem aparelho, segue sem controle.
                if let Ok(arquivo) = File::options().read(true).custom_flags(0o4000).open(format!("/dev/input/js{numero}")) {
                    self.abertos.push(Aparelho { numero, arquivo, lados: [0; 2] });
                }
            }
        }
        let mut out = Vec::new();
        self.abertos.retain_mut(|a| {
            let mut buf = [0u8; 8 * 64];
            loop {
                match a.arquivo.read(&mut buf) {
                    Ok(0) => return false,
                    Ok(n) => out.extend(buf[..n].chunks_exact(8).filter_map(|e| tecla_do_evento(e, &mut a.lados))),
                    Err(e) => return e.kind() == ErrorKind::WouldBlock,
                }
            }
        });
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evento(valor: i16, tipo: u8, numero: u8) -> [u8; 8] {
        let v = valor.to_ne_bytes();
        [0, 0, 0, 0, v[0], v[1], tipo, numero]
    }

    #[test]
    fn controle_vira_tecla_uma_vez() {
        let mut l = [0; 2];
        assert!(tecla_do_evento(&evento(1, 1, 0), &mut l) == Some(Tecla::Confirmar));
        assert!(tecla_do_evento(&evento(0, 1, 0), &mut l).is_none());
        assert!(tecla_do_evento(&evento(1, 0x81, 0), &mut l).is_none());
        assert!(tecla_do_evento(&evento(-32767, 2, 7), &mut l) == Some(Tecla::Cima));
        assert!(tecla_do_evento(&evento(-32767, 2, 7), &mut l).is_none());
        assert!(tecla_do_evento(&evento(0, 2, 7), &mut l).is_none());
        assert!(tecla_do_evento(&evento(32767, 2, 6), &mut l) == Some(Tecla::Direita));
    }

    #[test]
    fn bordas_da_janela() {
        assert_eq!(borda(2.0, 2.0, 100.0, 100.0, 6.0), Some(ResizeDirection::NorthWest));
        assert_eq!(borda(99.0, 50.0, 100.0, 100.0, 6.0), Some(ResizeDirection::East));
        assert_eq!(borda(50.0, 50.0, 100.0, 100.0, 6.0), None);
    }

    /// Desenha as telas de verdade sem abrir janela, a 1280x800, mede o tempo por quadro e grava uma foto de cada uma em
    /// `ACONTESE_FOTOS` (se definida). `cargo test --release medir_quadros -- --ignored --nocapture`
    #[test]
    #[ignore = "medição à mão"]
    fn medir_quadros() {
        let mut cfg = Launcher::load();
        cfg.wizard_done = false;
        let mut tela = Tela::new();
        tela.redimensionar(1280, 800);
        let mut app = App::novo(cfg, None, tela, 1.0);
        for _ in 0..40 {
            std::thread::sleep(PASSO);
            app.tick();
        }
        let pasta = std::env::var_os("ACONTESE_FOTOS").map(std::path::PathBuf::from);
        for idioma in ["pt-BR", "ar", "ru", "tr"] {
            crate::i18n::definir(idioma);
            for nome in ["assistente", "inicio", "graficos", "controles", "desempenho", "sistema"] {
                ir_para(&mut app, nome);
                app.est.aba_desde = Instant::now() - Duration::from_secs(5);
                let t = Instant::now();
                app.pintar();
                let primeiro = t.elapsed();
                let mut tempos: Vec<Duration> = (0..30)
                    .map(|i| {
                        app.mover(300.0 + i as f32 * 10.0, 400.0);
                        let t = Instant::now();
                        app.pintar();
                        t.elapsed()
                    })
                    .collect();
                tempos.sort();
                println!("{idioma} {nome}: 1º {primeiro:?}, mediana {:?}, pior {:?}", tempos[15], tempos[29]);
                if let Some(p) = &pasta {
                    app.est.mouse = None;
                    app.pintar();
                    let (bgra, w, h) = app.gfx.tela().pixels();
                    let rgba: Vec<u8> = bgra.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
                    let mut e = png::Encoder::new(File::create(p.join(format!("{idioma}-{nome}.png"))).unwrap(), w, h);
                    e.set_color(png::ColorType::Rgba);
                    e.write_header().unwrap().write_image_data(&rgba).unwrap();
                }
            }
        }
    }
}
