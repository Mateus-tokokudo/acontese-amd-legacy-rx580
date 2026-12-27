// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! As janelas de escolha no Linux: `kdialog` no KDE, `zenity` nos outros.

use std::process::{Command, Stdio};

/// `Some(None)`: o usuário cancelou. `None`: o programa não existe.
fn rodar(programa: &str, args: &[&str]) -> Option<Option<String>> {
    let out = Command::new(programa).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    let escolhido = String::from_utf8_lossy(&out.stdout).trim_end_matches(['\r', '\n']).to_owned();
    Some((out.status.success() && !escolhido.is_empty()).then_some(escolhido))
}

fn escolher(kde: &[&str], gtk: &[&str]) -> Option<String> {
    let no_kde = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE"));
    let ordem = if no_kde { [("kdialog", kde), ("zenity", gtk)] } else { [("zenity", gtk), ("kdialog", kde)] };
    for (programa, args) in ordem {
        if let Some(r) = rodar(programa, args) {
            return r;
        }
    }
    crate::message_box("Instale o zenity ou o kdialog para escolher arquivos por aqui.");
    None
}

/// Os padrões do Windows (`*.png;*.jpg`) no formato dos dois programas; `*.exe` também acha `*.EXE`.
fn padroes(padrao: &str) -> String {
    padrao.split(';').flat_map(|p| [p.to_ascii_lowercase(), p.to_ascii_uppercase()]).collect::<Vec<_>>().join(" ")
}

fn casa() -> String {
    std::env::var("HOME").unwrap_or_else(|_| "/".to_owned())
}

/// A pasta escolhida, ou `None` se o usuário cancelou.
pub fn pick_folder(_owner: isize, title: &str) -> Option<String> {
    let title = &crate::i18n::tr(title);
    escolher(&["--title", title, "--getexistingdirectory", &casa()], &["--file-selection", "--directory", "--title", title])
}

/// Um arquivo do tipo `padrao` (ex.: `*.exe`), ou `None` se o usuário cancelou.
pub fn pick_file(_owner: isize, title: &str, nome: &str, padrao: &str) -> Option<String> {
    let (title, nome, p) = (&crate::i18n::tr(title), crate::i18n::tr(nome), padroes(padrao));
    escolher(
        &["--title", title, "--getopenfilename", &casa(), &format!("{nome} ({p})")],
        &["--file-selection", "--title", title, "--file-filter", &format!("{nome} | {p}")],
    )
}

/// O destino de um arquivo novo.
pub fn save_file(_owner: isize, title: &str, default_name: &str, _default_ext: &str, nome: &str, padrao: &str) -> Option<String> {
    let (title, nome, p) = (&crate::i18n::tr(title), crate::i18n::tr(nome), padroes(padrao));
    let destino = format!("{}/{default_name}", casa());
    escolher(
        &["--title", title, "--getsavefilename", &destino, &format!("{nome} ({p})")],
        &["--file-selection", "--save", "--filename", &destino, "--title", title],
    )
}
