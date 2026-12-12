//! Acontese AMD Legacy — lançador portátil em Rust nativo (Win32 e Direct2D)
//! para o motor LARP.
//!
//! Uso:
//! - Sem argumentos: abre a interface gráfica (ou o Assistente de Primeiros Passos).
//! - `--play`: inicia o jogo diretamente com as configurações salvas.
//! - `--gerar-chave <pasta>` / `--assinar <zip> <priv.bin>` / `--conferir <zip>`:
//!   ferramentas de assinatura ECDSA P-256 para Releases do GitHub.

#![windows_subsystem = "windows"]

mod atualizar;
mod changelog;
mod config;
mod dialog;
mod hardware;
mod icone;
mod instalacao;
mod json;
mod larp_cfg;
mod launch;
mod net;
mod nvidia;
mod profiles;
mod saves;
mod setup;
mod telemetry;
mod ui;

use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cfg = config::Launcher::load();

    if args.iter().any(|a| a == "--play") {
        let vendor = hardware::detectar(&cfg.engine_path(), &cfg.logs_path()).vendor;
        if let Err(e) = launch::play(&cfg, vendor) {
            message_box(&e);
            std::process::exit(1);
        }
        return;
    }

    // acontese-amdlegacy: `--simular <arquivo>` grava o comando e o ambiente que o Jogar usaria, sem abrir o jogo.
    if let Some(i) = args.iter().position(|a| a == "--simular") {
        let saida = args.get(i + 1).cloned().unwrap_or_else(|| "simulacao.txt".to_owned());
        let hw = hardware::detectar(&cfg.engine_path(), &cfg.logs_path());
        // `--gravar-ini`: também faz o que a interface faz (lê o settings.ini e grava os .ini do LARP), para testar
        // numa pasta de dados de cópia.
        if args.iter().any(|a| a == "--gravar-ini") {
            let mut c = cfg.clone();
            larp_cfg::importar_de_settings(&mut c);
            if let Err(e) = larp_cfg::sincronizar_para_larp(&c) {
                let _ = std::fs::write(&saida, format!("ERRO gravando ini: {e}\r\n"));
                return;
            }
        }
        let texto = match launch::play_ou_simular(&cfg, hw.vendor, true) {
            Ok(p) => format!("vendor: {:?}\r\nmotor: {}\r\n{p}", hw.vendor, cfg.engine_path_for(hw.vendor).display()),
            Err(e) => format!("ERRO: {e}\r\n"),
        };
        let _ = std::fs::write(&saida, texto);
        return;
    }

    if let Some(i) = args.iter().position(|a| a == "--gerar-chave") {
        let Some(pasta) = args.get(i + 1) else { return };
        match atualizar::gerar_chave(Path::new(pasta)) {
            Ok((privada, publica)) => message_box(&format!(
                "Chaves ECDSA P-256 criadas.\n\nPRIVADA (nunca publicar):\n{}\n\nPÚBLICA:\n{}",
                privada.display(),
                publica.display()
            )),
            Err(e) => {
                message_box(&e);
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(i) = args.iter().position(|a| a == "--assinar") {
        let (Some(zip), Some(chave)) = (args.get(i + 1), args.get(i + 2)) else {
            std::process::exit(2);
        };
        match atualizar::assinar_pacote(Path::new(zip), Path::new(chave)) {
            Ok(_) => std::process::exit(0),
            Err(e) => {
                let _ = std::fs::write(format!("{zip}.sig.erro.txt"), e);
                std::process::exit(1);
            }
        }
    }

    if let Some(i) = args.iter().position(|a| a == "--conferir") {
        let Some(zip) = args.get(i + 1) else {
            std::process::exit(2);
        };
        match atualizar::conferir_pacote(Path::new(zip)) {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                let _ = std::fs::write(format!("{zip}.sig.erro.txt"), e);
                std::process::exit(1);
            }
        }
    }

    atualizar::limpar_restos(&cfg.engine_path());
    if !config::file().exists() {
        let _ = cfg.save();
    }
    let atualizado = args
        .iter()
        .position(|a| a == "--atualizado")
        .and_then(|i| args.get(i + 1))
        .cloned();
    ui::run(cfg, atualizado);
}

pub(crate) fn message_box(text: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_OK, MessageBoxW};
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (text, title) = (wide(text), wide("Acontese AMD Legacy"));
    // SAFETY: textos NUL-terminated válidos durante a chamada.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING) };
}
