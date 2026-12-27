// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Como abrir o `larp.exe`: direto no Windows, pelo Proton no Linux.

use std::path::Path;
use std::process::Command;

use crate::config::Launcher;

/// O caminho como o motor o entende. No Linux, o disco `Z:` do Wine é a raiz do sistema.
pub fn caminho(p: &Path) -> String {
    let s = p.to_string_lossy();
    if cfg!(windows) || !s.starts_with('/') { s.into_owned() } else { format!("Z:{}", s.replace('/', "\\")) }
}

/// O comando que roda o motor `engine`, já com o que o sistema precisa; faltam os argumentos do motor.
#[cfg(windows)]
pub fn comando(_cfg: &Launcher, engine: &Path) -> Result<Command, String> {
    let mut cmd = Command::new(engine);
    crate::sistema::sem_janela(&mut cmd);
    Ok(cmd)
}

#[cfg(not(windows))]
pub fn comando(cfg: &Launcher, engine: &Path) -> Result<Command, String> {
    crate::proton::comando(cfg, engine)
}
