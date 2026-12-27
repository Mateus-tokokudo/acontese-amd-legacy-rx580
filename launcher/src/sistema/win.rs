// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! As funções do sistema no Windows.

fn largo(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Um aviso com OK.
pub fn avisar(texto: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_OK, MessageBoxW};
    let (t, c) = (largo(texto), largo("Acontese AMD Legacy"));
    // SAFETY: textos terminados em zero válidos durante a chamada.
    unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), MB_OK | MB_ICONWARNING) };
}

/// Uma pergunta de sim ou não; o "não" é o padrão.
pub fn confirmar(texto: &str) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, MessageBoxW,
    };
    let (t, c) = (largo(texto), largo("Acontese AMD Legacy"));
    let modo = MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_TOPMOST | MB_SETFOREGROUND;
    // SAFETY: textos terminados em zero válidos durante a chamada.
    unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), modo) == IDYES }
}

/// Os idiomas da interface do Windows, na ordem de preferência do usuário.
pub fn idiomas() -> Vec<String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserPreferredUILanguages(flags: u32, count: *mut u32, names: *mut u16, size: *mut u32) -> i32;
    }
    const MUI_LANGUAGE_NAME: u32 = 8;
    let (mut n, mut tam) = (0, 0);
    // SAFETY: a primeira chamada só pede o tamanho; a segunda recebe um buffer desse tamanho.
    unsafe {
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut n, std::ptr::null_mut(), &mut tam) == 0 {
            return Vec::new();
        }
        let mut nomes = vec![0u16; tam as usize];
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut n, nomes.as_mut_ptr(), &mut tam) == 0 {
            return Vec::new();
        }
        nomes.split(|&u| u == 0).take_while(|t| !t.is_empty()).map(String::from_utf16_lossy).collect()
    }
}

/// Os bytes livres no disco de `caminho` (que pode ainda não existir).
pub fn espaco_livre(caminho: &std::path::Path) -> Option<u64> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetDiskFreeSpaceExW(pasta: *const u16, livre: *mut u64, total: *mut u64, livre_total: *mut u64) -> i32;
    }
    let existente = caminho.ancestors().find(|p| p.is_dir())?;
    let (pasta, mut livre) = (largo(&existente.to_string_lossy()), 0);
    // SAFETY: texto terminado em zero; a função aceita nulo nas saídas que não interessam.
    (unsafe { GetDiskFreeSpaceExW(pasta.as_ptr(), &mut livre, std::ptr::null_mut(), std::ptr::null_mut()) } != 0).then_some(livre)
}

/// O programa `cmd` abre sem janela de console.
pub fn sem_janela(cmd: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW)
}

/// O motor está aberto.
pub fn jogo_aberto() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };

    // SAFETY: snapshot Win32 fechado antes do retorno.
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap as isize == -1 {
            return false;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = false;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                let end = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                if name.eq_ignore_ascii_case("larp.exe") || name.eq_ignore_ascii_case("victory.exe") {
                    found = true;
                    break;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        found
    }
}

/// O que uma thread de trabalho precisa antes de usar as APIs do Windows (COM, para o WIC e o shell).
pub fn iniciar_thread() {
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    // SAFETY: COM nesta thread; uma segunda chamada só devolve S_FALSE.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

/// Abre uma pasta, um arquivo ou um endereço no programa padrão.
pub fn abrir_externo(alvo: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let op: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = alvo.encode_utf16().chain(Some(0)).collect();
    // SAFETY: strings NUL-terminated válidas durante ShellExecuteW.
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), op.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
    }
}

/// Põe `text` na área de transferência.
pub fn copiar(text: &str) -> bool {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    const CF_UNICODETEXT: u32 = 13;

    let wide: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    let bytes = wide.len() * 2;
    // SAFETY: alocação Win32 padrão para CF_UNICODETEXT em área de transferência.
    unsafe {
        if OpenClipboard(std::ptr::null_mut()) == 0 {
            return false;
        }
        let _ = EmptyClipboard();
        let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes);
        if hmem.is_null() {
            let _ = CloseClipboard();
            return false;
        }
        let ptr = GlobalLock(hmem) as *mut u16;
        if ptr.is_null() {
            let _ = CloseClipboard();
            return false;
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
        let _ = GlobalUnlock(hmem);
        let ok = !SetClipboardData(CF_UNICODETEXT, hmem).is_null();
        let _ = CloseClipboard();
        ok
    }
}
