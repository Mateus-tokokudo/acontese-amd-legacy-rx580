// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! As funções do sistema no Linux.

use std::process::{Command, Stdio};

fn rodar(programa: &str, args: &[&str]) -> Option<bool> {
    Command::new(programa).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().ok().map(|s| s.success())
}

/// Um aviso com OK.
pub fn avisar(texto: &str) {
    eprintln!("{texto}");
    let _ = rodar("kdialog", &["--title", crate::edicao::NOME, "--msgbox", texto])
        .or_else(|| rodar("zenity", &["--warning", "--no-markup", "--title", crate::edicao::NOME, "--text", texto]))
        .or_else(|| rodar("xmessage", &["-center", texto]));
}

/// Há com o que perguntar numa janela.
pub fn tem_dialogo() -> bool {
    crate::proton::no_path("kdialog") || crate::proton::no_path("zenity")
}

/// Uma pergunta de sim ou não. Sem nenhum programa de diálogo instalado, a resposta é "não".
pub fn confirmar(texto: &str) -> bool {
    rodar("kdialog", &["--title", crate::edicao::NOME, "--warningyesno", texto])
        .or_else(|| rodar("zenity", &["--question", "--no-markup", "--default-cancel", "--title", crate::edicao::NOME, "--text", texto]))
        .unwrap_or(false)
}

/// Os idiomas da sessão, na ordem de preferência do usuário.
pub fn idiomas() -> Vec<String> {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    let locale = var("LC_ALL").or_else(|| var("LC_MESSAGES")).or_else(|| var("LANG")).unwrap_or_default();
    // LANGUAGE é a lista de preferência e não vale quando o locale é "C".
    let mut out: Vec<String> = Vec::new();
    if !matches!(locale.as_str(), "" | "C" | "POSIX" | "C.UTF-8") {
        out.extend(var("LANGUAGE").unwrap_or_default().split(':').filter(|t| !t.is_empty()).map(str::to_owned));
        out.push(locale);
    }
    out
}

/// Os bytes livres no disco de `caminho` (que pode ainda não existir).
pub fn espaco_livre(caminho: &std::path::Path) -> Option<u64> {
    crate::proton::livre(caminho)
}

/// O que uma thread de trabalho precisa antes de usar o sistema: nada, no Linux.
pub fn iniciar_thread() {}

/// No Linux nenhum programa abre janela de console.
pub fn sem_janela(cmd: &mut Command) -> &mut Command {
    cmd
}

/// O motor está aberto (o Wine mostra a linha de comando do Windows).
pub fn jogo_aberto() -> bool {
    let Ok(procs) = std::fs::read_dir("/proc") else { return false };
    procs.flatten().filter(|p| p.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())).any(|p| {
        std::fs::read(p.path().join("cmdline")).is_ok_and(|c| {
            let mut args = c.split(|&b| b == 0).map(|a| String::from_utf8_lossy(a).to_ascii_lowercase());
            args.next().is_some_and(|a| crate::config::eh_o_motor(a.rsplit(['\\', '/']).next().unwrap_or_default())) && args.next().as_deref() == Some("run")
        })
    })
}

/// Abre uma pasta, um arquivo ou um endereço no programa padrão.
pub fn abrir_externo(alvo: &str) {
    if let Ok(mut filho) = Command::new("xdg-open").arg(alvo).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        std::thread::spawn(move || filho.wait());
    }
}

/// Põe `text` na área de transferência.
pub fn copiar(text: &str) -> bool {
    use std::io::Write;
    let com = |programa: &str, args: &[&str]| {
        let mut c = Command::new(programa).args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()?;
        c.stdin.take()?.write_all(text.as_bytes()).ok()?;
        // O xclip fica aberto segurando o texto: só se confere que ele aceitou.
        std::thread::spawn(move || c.wait());
        Some(())
    };
    com("wl-copy", &[]).or_else(|| com("xclip", &["-selection", "clipboard"])).or_else(|| com("xsel", &["-ib"])).is_some()
}
