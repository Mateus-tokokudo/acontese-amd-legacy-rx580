// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! A janela no Windows: Win32 com moldura própria, mouse, teclado e controle Xbox (XInput).

use std::cell::RefCell;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromWindow, PAINTSTRUCT, ScreenToClient,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{MARGINS, WM_MOUSELEAVE};
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForWindow, GetSystemMetricsForDpi,
    SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::Input::XboxController::{XINPUT_STATE, XInputGetState};
use windows::Win32::UI::WindowsAndMessaging::{
    CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow,
    DispatchMessageW, GetClientRect, GetMessageW, IDC_ARROW, IDC_HAND, IDI_APPLICATION, IDYES,
    IsZoomed, LoadCursorW, LoadIconW, MB_DEFBUTTON2,
    MB_ICONWARNING, MB_YESNO, MINMAXINFO, MSG, MessageBoxW, NCCALCSIZE_PARAMS, PostQuitMessage,
    PostMessageW, RegisterClassExW, SC_MAXIMIZE, SC_MINIMIZE, SC_RESTORE, SM_CXFRAME, SM_CXPADDEDBORDER, SW_SHOW, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetCursor, SetTimer, SetWindowPos, ShowWindow,
    TranslateMessage, WINDOW_EX_STYLE, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND,
    WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_NCACTIVATE, WM_NCCALCSIZE, WM_NCHITTEST, WM_PAINT, WM_SETCURSOR, WM_SIZE, WM_SYSCOMMAND,
    WM_TIMER, WNDCLASSEXW, WS_OVERLAPPEDWINDOW,
};
use windows::core::HSTRING;

use super::gfx::Tela;
use super::{Acao, App, Launcher, Pedido, TOPO, Tecla};

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static PAD: RefCell<Pad> = const { RefCell::new(Pad { slot: None, procurado: None, botoes: 0 }) };
}

fn com_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(f)))
}

fn escala(hwnd: HWND) -> f32 {
    // SAFETY: GetDpiForWindow lê apenas o DPI atual da janela.
    (unsafe { GetDpiForWindow(hwnd) }.max(96)) as f32 / 96.0
}

fn baixo16(v: isize) -> i32 {
    (v & 0xffff) as u16 as i16 as i32
}

fn alto16(v: isize) -> i32 {
    ((v >> 16) & 0xffff) as u16 as i16 as i32
}

pub fn run(cfg: Launcher, atualizado: Option<String>) {
    // SAFETY: DPI por monitor e COM STA nesta thread da UI.
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    // SAFETY: criação da janela Win32 principal.
    let hwnd = match unsafe { criar_janela() } {
        Ok(h) => h,
        Err(e) => return crate::message_box(&format!("A janela não abriu: {e}")),
    };
    let tela = match Tela::new(hwnd) {
        Ok(t) => t,
        Err(e) => return crate::message_box(&format!("Direct2D falhou ao iniciar: {e}")),
    };
    let app = App::novo(cfg, atualizado, tela, escala(hwnd));
    APP.with(|a| *a.borrow_mut() = Some(app));

    // SAFETY: laço principal de mensagens até o fechamento da janela.
    unsafe {
        aparencia(hwnd);
        posicionar(hwnd);
        SetTimer(Some(hwnd), 1, 33, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    APP.with(|a| a.borrow_mut().take());
}

unsafe fn criar_janela() -> windows::core::Result<HWND> {
    // SAFETY: classe e janela nossas.
    unsafe {
        let inst: HINSTANCE = GetModuleHandleW(None)?.into();
        let nome_da_classe = HSTRING::from(concat!(curto!(), ".Janela"));
        let classe = windows::core::PCWSTR(nome_da_classe.as_ptr());
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(janela),
            hInstance: inst,
            // O ícone 1 do executável (build.rs); sem ele, o genérico.
            hIcon: LoadIconW(Some(inst), windows::core::PCWSTR(1 as *const u16)).or_else(|_| LoadIconW(None, IDI_APPLICATION)).unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: classe,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            classe,
            &HSTRING::from(crate::edicao::NOME),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1180,
            740,
            None,
            None,
            Some(inst),
            None,
        )
    }
}

unsafe fn aparencia(hwnd: HWND) {
    // SAFETY: atributos DWM para moldura escura e cantos arredondados.
    unsafe {
        let escuro: i32 = 1;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const escuro).cast(), 4);
        let canto = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const canto).cast(), size_of_val(&canto) as u32);
        let margem = MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margem);
    }
}

unsafe fn posicionar(hwnd: HWND) {
    // SAFETY: centraliza a janela no monitor de trabalho.
    unsafe {
        let e = escala(hwnd);
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(monitor, &mut info);
        let area = info.rcWork;
        let (aw, ah) = (area.right - area.left, area.bottom - area.top);
        let largura = ((1180.0 * e) as i32).min(aw - 40);
        let altura = ((740.0 * e) as i32).min(ah - 40);
        let x = area.left + (aw - largura) / 2;
        let y = area.top + (ah - altura) / 2;
        let _ = SetWindowPos(hwnd, None, x, y, largura, altura, SWP_NOZORDER | SWP_FRAMECHANGED);
    }
    com_app(|a| {
        a.est.escala = escala(hwnd);
        a.gfx.tela().set_dpi(a.est.escala * 96.0);
    });
}

unsafe extern "system" fn janela(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // SAFETY: despacho padrão de mensagens Win32 para a nossa janela.
    unsafe {
        match msg {
            WM_NCCALCSIZE if wp.0 != 0 => {
                if IsZoomed(hwnd).as_bool() {
                    let p = &mut *(lp.0 as *mut NCCALCSIZE_PARAMS);
                    let dpi = GetDpiForWindow(hwnd);
                    let borda = GetSystemMetricsForDpi(SM_CXFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                    let r = &mut p.rgrc[0];
                    r.left += borda;
                    r.top += borda;
                    r.right -= borda;
                    r.bottom -= borda;
                }
                LRESULT(0)
            }
            WM_NCACTIVATE => DefWindowProcW(hwnd, msg, wp, LPARAM(-1)),
            WM_NCHITTEST => LRESULT(onde(hwnd, lp)),
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                BeginPaint(hwnd, &mut ps);
                com_app(|a| a.pintar());
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_TIMER => {
                let sujo = com_app(|a| a.tick()).unwrap_or(false);
                atender(hwnd);
                let teclas = PAD.with(|p| p.borrow_mut().ler());
                let mexeu = !teclas.is_empty();
                for t in teclas {
                    tecla(hwnd, t);
                }
                if sujo || mexeu {
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_SIZE => {
                let (w, h) = (baixo16(lp.0) as u16 as u32, alto16(lp.0) as u16 as u32);
                let maximizada = IsZoomed(hwnd).as_bool();
                com_app(|a| {
                    a.est.maximizada = maximizada;
                    a.gfx.tela().redimensionar(w, h);
                });
                LRESULT(0)
            }
            WM_DPICHANGED => {
                let r = &*(lp.0 as *const RECT);
                let _ = SetWindowPos(hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                com_app(|a| {
                    a.est.escala = escala(hwnd);
                    a.gfx.tela().set_dpi(a.est.escala * 96.0);
                });
                LRESULT(0)
            }
            WM_GETMINMAXINFO => {
                let mm = &mut *(lp.0 as *mut MINMAXINFO);
                let e = escala(hwnd);
                mm.ptMinTrackSize = POINT { x: (960.0 * e) as i32, y: (620.0 * e) as i32 };
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let armar = com_app(|a| a.mover(baixo16(lp.0) as f32, alto16(lp.0) as f32)).unwrap_or(false);
                if armar {
                    let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                    let _ = TrackMouseEvent(&mut t);
                }
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_MOUSELEAVE => {
                com_app(|a| a.est.mouse = None);
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_MOUSEWHEEL => {
                let delta = alto16(wp.0 as isize) as f32 / 120.0;
                com_app(|a| {
                    a.est.scroll = (a.est.scroll - delta * 46.0).clamp(0.0, a.est.scroll_max);
                });
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                com_app(|a| a.apertar(baixo16(lp.0) as f32, alto16(lp.0) as f32));
                SetCapture(hwnd);
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                if let Some(Some(acao)) = com_app(|a| a.soltar_botao(baixo16(lp.0) as f32, alto16(lp.0) as f32)) {
                    agir(hwnd, acao);
                }
                let _ = InvalidateRect(Some(hwnd), None, false);
                LRESULT(0)
            }
            WM_SETCURSOR if (lp.0 & 0xffff) == 1 => {
                let mao = com_app(|a| a.sobre_alvo()).unwrap_or(false);
                SetCursor(LoadCursorW(None, if mao { IDC_HAND } else { IDC_ARROW }).ok());
                LRESULT(1)
            }
            WM_KEYDOWN => {
                let shift = GetKeyState(0x10) < 0;
                let t = match wp.0 as u16 {
                    0x74 => Some(Tecla::JogarAtalho), // F5
                    0x26 => Some(Tecla::Cima),
                    0x28 => Some(Tecla::Baixo),
                    0x25 => Some(Tecla::Esquerda),
                    0x27 => Some(Tecla::Direita),
                    0x0D | 0x20 => Some(Tecla::Confirmar),
                    0x1B | 0x08 => Some(Tecla::Voltar),
                    0x09 if shift => Some(Tecla::Anterior),
                    0x09 => Some(Tecla::Proximo),
                    0x21 | 0x51 => Some(Tecla::AbaAnterior),
                    0x22 | 0x45 => Some(Tecla::AbaSeguinte),
                    _ => None,
                };
                if let Some(t) = t {
                    tecla(hwnd, t);
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                let ocupado = com_app(|a| a.est.ocupado()).unwrap_or(false);
                if ocupado {
                    let pergunta = HSTRING::from(&*crate::i18n::tr("Há uma tarefa em andamento. Deseja realmente fechar agora?"));
                    let r = MessageBoxW(
                        Some(hwnd),
                        &pergunta,
                        &HSTRING::from(crate::edicao::NOME),
                        MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
                    );
                    if r != IDYES {
                        return LRESULT(0);
                    }
                }
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}

unsafe fn onde(hwnd: HWND, lp: LPARAM) -> isize {
    // SAFETY: consulta retângulo cliente e bordas da janela.
    unsafe {
        let mut p = POINT { x: baixo16(lp.0), y: alto16(lp.0) };
        let _ = ScreenToClient(hwnd, &mut p);
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let e = escala(hwnd);
        if !IsZoomed(hwnd).as_bool() {
            let borda = (6.0 * e) as i32;
            let (esq, dir, cima, baixo) = (p.x < borda, p.x >= rc.right - borda, p.y < borda, p.y >= rc.bottom - borda);
            let ht = match (esq, dir, cima, baixo) {
                (true, _, true, _) => 13,
                (_, true, true, _) => 14,
                (true, _, _, true) => 16,
                (_, true, _, true) => 17,
                (true, _, _, _) => 10,
                (_, true, _, _) => 11,
                (_, _, true, _) => 12,
                (_, _, _, true) => 15,
                _ => 0,
            };
            if ht != 0 {
                return ht;
            }
        }
        let y = p.y as f32 / e;
        let em_botao = com_app(|a| {
            let (x, y) = a.ponto(p.x as f32, p.y as f32);
            a.est.alvos.iter().any(|al| al.r.contem(x, y))
        })
        .unwrap_or(true);
        if y < TOPO && !em_botao { 2 } else { 1 }
    }
}

fn agir(hwnd: HWND, acao: Acao) {
    if let Some(Some(m)) = com_app(|a| a.executar(acao)) {
        // A escolha roda o próprio laço de mensagens: o App fica livre enquanto ela está aberta.
        if let Some(caminho) = super::perguntar(hwnd.0 as isize, &m) {
            com_app(|a| a.escolhido(m, caminho));
        }
    }
    atender(hwnd);
}

/// Faz o que a última ação pediu para a janela.
fn atender(hwnd: HWND) {
    for p in com_app(|a| std::mem::take(&mut a.est.pedidos)).unwrap_or_default() {
        // Maximizar e fechar vão pela fila de mensagens: o WM_SIZE que vem em seguida precisa do App livre.
        // SAFETY: mensagens para a nossa janela.
        unsafe {
            match p {
                Pedido::Minimizar => {
                    SendMessageW(hwnd, WM_SYSCOMMAND, Some(WPARAM(SC_MINIMIZE as usize)), Some(LPARAM(0)));
                }
                Pedido::Maximizar => {
                    let cmd = if IsZoomed(hwnd).as_bool() { SC_RESTORE } else { SC_MAXIMIZE };
                    let _ = PostMessageW(Some(hwnd), WM_SYSCOMMAND, WPARAM(cmd as usize), LPARAM(0));
                }
                Pedido::Fechar => {
                    let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
        }
    }
}

fn tecla(hwnd: HWND, t: Tecla) {
    if let Some(Some(acao)) = com_app(|a| a.navegar(t)) {
        agir(hwnd, acao);
    }
}

/// O controle Xbox: as teclas que ele acabou de apertar.
struct Pad {
    slot: Option<u32>,
    procurado: Option<Instant>,
    botoes: u16,
}

impl Pad {
    fn ler(&mut self) -> Vec<Tecla> {
        let mut out = Vec::new();
        let agora = Instant::now();
        if self.slot.is_none()
            && self.procurado.is_none_or(|p| agora.duration_since(p) >= Duration::from_secs(2))
        {
            self.procurado = Some(agora);
            for slot in 0..4 {
                let mut st = XINPUT_STATE::default();
                // SAFETY: struct válida.
                if unsafe { XInputGetState(slot, &mut st) } == 0 {
                    self.slot = Some(slot);
                    break;
                }
            }
        }
        let Some(slot) = self.slot else { return out };
        let mut st = XINPUT_STATE::default();
        // SAFETY: struct válida.
        if unsafe { XInputGetState(slot, &mut st) } != 0 {
            self.slot = None;
            self.botoes = 0;
            return out;
        }
        let b = st.Gamepad.wButtons.0;
        let pressed = b & !self.botoes;
        self.botoes = b;
        for (bit, t) in [
            (0x0001u16, Tecla::Cima),
            (0x0002, Tecla::Baixo),
            (0x0004, Tecla::Esquerda),
            (0x0008, Tecla::Direita),
            (0x1000, Tecla::Confirmar), // A
            (0x2000, Tecla::Voltar),    // B
            (0x0100, Tecla::AbaAnterior), // LB
            (0x0200, Tecla::AbaSeguinte), // RB
        ] {
            if pressed & bit != 0 {
                out.push(t);
            }
        }
        out
    }
}
