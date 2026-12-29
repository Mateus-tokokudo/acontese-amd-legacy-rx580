// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! O que muda de uma edição do launcher para outra: o nome, a pasta e os arquivos. Cada edição se instala ao lado das
//! outras, com os próprios saves e configurações.

/// O nome sem espaços: executável, pasta de trabalho, configuração e registro do Windows. As cópias já instaladas usam
/// este, e o atualizador delas procura por ele: não muda.
macro_rules! curto {
    () => {
        "AconteseAMDLegacy"
    };
}

/// O nome que a pessoa vê.
macro_rules! nome {
    () => {
        "Acontese"
    };
}

pub const NOME: &str = nome!();

/// O atalho do Windows de antes da troca do nome (até a 0.6.0), que o novo substitui.
#[cfg(windows)]
pub const ATALHO_ANTIGO: Option<&str> = Some("Acontese AMD Legacy.lnk");

/// O atalho do Linux.
#[cfg(not(windows))]
pub const DESKTOP: &str = "acontese-amd-legacy.desktop";

/// No Linux as edições dividem o Proton, na pasta do usuário. O que é só de uma fica nesta subpasta ("" = na raiz).
#[cfg(not(windows))]
pub const SUBPASTA: &str = "";
/// Onde as outras edições anotam onde estão.
#[cfg(not(windows))]
pub const OUTRAS: [&str; 1] = ["multiplayer"];

/// O mod menu desta edição, em `engine/amd/mods`.
pub const MENU_DLL: &str = "indiano_mod.dll";

/// O nome do projeto como está nos textos do código, que são também as chaves das traduções.
const NOS_TEXTOS: &str = "Acontese AMD Legacy";

/// `s` com o nome desta edição.
pub fn com_o_nome(s: std::borrow::Cow<'_, str>) -> std::borrow::Cow<'_, str> {
    if s.contains(NOS_TEXTOS) { s.replace(NOS_TEXTOS, NOME).into() } else { s }
}
