// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Os atalhos `.desktop` do Linux: o menu de aplicativos e a área de trabalho.

use std::path::{Path, PathBuf};

use crate::edicao::DESKTOP as NOME;

/// Um caminho entre aspas, com o que o formato `Exec` pede.
fn entre_aspas(p: &Path) -> String {
    let mut s = String::from("\"");
    for c in p.to_string_lossy().chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            s.push('\\');
        }
        s.push(c);
        if c == '%' {
            s.push('%');
        }
    }
    s + "\""
}

fn criar_em(pasta: &Path, exe: &Path) -> Result<PathBuf, String> {
    use std::os::unix::fs::PermissionsExt;
    let destino = pasta.join(NOME);
    let icone = exe.with_file_name(crate::config::PASTA_BASE).join("icone.png");
    let texto = format!(
        "[Desktop Entry]\nType=Application\nName={}\nExec={}\nPath={}\nIcon={}\nCategories=Game;\nTerminal=false\n",
        crate::edicao::NOME,
        entre_aspas(exe).replace('\\', "\\\\"),
        exe.parent().unwrap_or(Path::new("/")).display(),
        if icone.is_file() { icone.to_string_lossy().into_owned() } else { "applications-games".to_owned() },
    );
    std::fs::create_dir_all(pasta)
        .and_then(|()| std::fs::write(&destino, texto))
        .and_then(|()| std::fs::set_permissions(&destino, std::fs::Permissions::from_mode(0o755)))
        .map_err(|e| format!("não deu para gravar {}: {e}", destino.display()))?;
    Ok(destino)
}

/// O menu de aplicativos e a área de trabalho, se houver.
fn pastas() -> Option<(PathBuf, Option<PathBuf>)> {
    let casa = PathBuf::from(std::env::var_os("HOME")?);
    let dados = std::env::var_os("XDG_DATA_HOME").map_or_else(|| casa.join(".local/share"), PathBuf::from);
    // O nome da área de trabalho muda com o idioma do sistema.
    let mesa = std::process::Command::new("xdg-user-dir").arg("DESKTOP").output().ok();
    let mesa = mesa.map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim())).filter(|p| p.is_dir() && *p != casa);
    Some((dados.join("applications"), mesa))
}

/// Onde os navegadores guardam o que se baixa.
pub fn pasta_downloads() -> Option<PathBuf> {
    let p = std::process::Command::new("xdg-user-dir").arg("DOWNLOAD").output().ok()?;
    Some(PathBuf::from(String::from_utf8_lossy(&p.stdout).trim())).filter(|p| p.is_dir()).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join("Downloads")))
}

/// Cria os atalhos do lançador no menu de aplicativos e na área de trabalho.
pub fn criar_atalhos(exe: &Path) -> Result<Vec<PathBuf>, String> {
    let (menu, mesa) = pastas().ok_or("não achei a pasta do usuário")?;
    let mut feitos = vec![criar_em(&menu, exe)?];
    if let Some(mesa) = mesa {
        feitos.push(criar_em(&mesa, exe)?);
    }
    Ok(feitos)
}

pub fn remover_atalhos() {
    if let Some((menu, mesa)) = pastas() {
        for p in [Some(menu), mesa].into_iter().flatten() {
            let _ = std::fs::remove_file(p.join(NOME));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atalho_com_espaco_no_caminho() {
        let pasta = std::env::temp_dir().join(format!("acontese-atalho-{}", std::process::id()));
        let feito = criar_em(&pasta, Path::new("/jogos/Meu GTA/AconteseAMDLegacy")).unwrap();
        let texto = std::fs::read_to_string(feito).unwrap();
        assert!(texto.contains("Exec=\"/jogos/Meu GTA/AconteseAMDLegacy\"\n"), "{texto}");
        assert!(texto.contains("Path=/jogos/Meu GTA\n"));
        let _ = std::fs::remove_dir_all(&pasta);
    }
}
