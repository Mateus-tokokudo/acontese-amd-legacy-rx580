// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Os atalhos `.lnk` do Windows.

use std::path::{Path, PathBuf};

use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree, IPersistFile};
use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Downloads, FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, ShellLink};
use windows::core::{GUID, HSTRING, Interface};

const NOME_DO_ATALHO: &str = concat!(nome!(), ".lnk");

fn texto(p: &Path) -> HSTRING {
    HSTRING::from(p.to_string_lossy().as_ref())
}

/// Uma pasta conhecida do Windows (área de trabalho, Menu Iniciar).
fn pasta_conhecida(id: &GUID) -> Option<PathBuf> {
    // SAFETY: o caminho que o shell devolve é copiado e liberado com CoTaskMemFree.
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

/// Onde os navegadores guardam o que se baixa.
pub fn pasta_downloads() -> Option<PathBuf> {
    pasta_conhecida(&FOLDERID_Downloads)
}

/// Cria os atalhos do lançador no Windows.
pub fn criar_atalhos(exe: &Path) -> Result<Vec<PathBuf>, String> {
    let mut feitos = Vec::new();
    for pasta in [FOLDERID_Desktop, FOLDERID_Programs] {
        let base = pasta_conhecida(&pasta).ok_or("não achei a pasta do atalho")?;
        feitos.push(criar_atalho_em(&base, exe)?);
        if let Some(antigo) = crate::edicao::ATALHO_ANTIGO {
            let _ = std::fs::remove_file(base.join(antigo));
        }
    }
    Ok(feitos)
}

pub fn remover_atalhos() {
    for pasta in [FOLDERID_Desktop, FOLDERID_Programs] {
        if let Some(p) = pasta_conhecida(&pasta) {
            for nome in [Some(NOME_DO_ATALHO), crate::edicao::ATALHO_ANTIGO].into_iter().flatten() {
                let _ = std::fs::remove_file(p.join(nome));
            }
        }
    }
}

fn criar_atalho_em(base: &Path, exe: &Path) -> Result<PathBuf, String> {
    let lnk = base.join(NOME_DO_ATALHO);
    // SAFETY: objetos COM nossos, na thread de quem chama (a da janela é STA, iniciada no `ui::run`).
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
        link.SetPath(&texto(exe)).map_err(|e| e.to_string())?;
        if let Some(dir) = exe.parent() {
            let _ = link.SetWorkingDirectory(&texto(dir));
        }
        let _ = link.SetDescription(&HSTRING::from(crate::edicao::NOME));
        let arquivo: IPersistFile = link.cast().map_err(|e| e.to_string())?;
        arquivo.Save(&texto(&lnk), true).map_err(|e| format!("não deu para gravar {}: {e}", lnk.display()))?;
    }
    Ok(lnk)
}

#[cfg(test)]
mod tests {
    use super::criar_atalho_em;

    fn com() {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
        // SAFETY: COM na thread do teste.
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    }

    /// Um atalho numa pasta temporária (a área de trabalho do usuário não é tocada).
    #[test]
    fn atalho_numa_pasta() {
        com();
        let pasta = std::env::temp_dir().join(format!("acontese-atalho-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let exe = std::env::current_exe().unwrap();
        let lnk = criar_atalho_em(&pasta, &exe).unwrap();
        assert!(std::fs::metadata(&lnk).is_ok_and(|m| m.len() > 0));
        let _ = std::fs::remove_dir_all(&pasta);
    }
}
