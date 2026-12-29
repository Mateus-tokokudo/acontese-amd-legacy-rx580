// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.12.1, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Os mods de quem joga: os `.dll` e `.asi` da pasta `mods`, cada um desligado até a pessoa ligar. O motor só abre os que o
//! launcher diz (`LARP_MODS_ONLY`); os arquivos não mudam de nome nem de lugar.

use std::path::{Path, PathBuf};

use crate::config::{self, Launcher};

/// O Car Loader tem a chave dele, na página dos carros.
pub const CARLOADER: &str = "carloader.dll";

/// A pasta de quem joga: fora da do motor, para uma atualização não mexer nela.
pub fn pasta() -> PathBuf {
    config::dados_dir().join("mods")
}

fn e_mod(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll") || e.eq_ignore_ascii_case("asi"))
}

/// Os mods que a pessoa pôs, na pasta dela e na do motor (onde ficavam até a 0.6.0).
pub fn listar(motor: &Path) -> Vec<String> {
    let mut nomes: Vec<String> = [pasta(), motor.join("mods")]
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flatten()
        .flatten()
        .filter(|f| e_mod(&f.path()) && f.path().is_file())
        .map(|f| f.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.eq_ignore_ascii_case(CARLOADER) && !n.eq_ignore_ascii_case(crate::edicao::MENU_DLL))
        .collect();
    nomes.sort_by_key(|n| n.to_lowercase());
    nomes.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    nomes
}

/// Os nomes guardados na configuração, separados por `|`, que não cabe num nome de arquivo.
fn guardados(cfg: &Launcher) -> impl Iterator<Item = &str> {
    cfg.mods_ligados.split('|').filter(|n| !n.is_empty())
}

pub fn ligado(cfg: &Launcher, nome: &str) -> bool {
    guardados(cfg).any(|n| n.eq_ignore_ascii_case(nome))
}

pub fn alternar(cfg: &mut Launcher, nome: &str) {
    let ligar = !ligado(cfg, nome);
    let mut v: Vec<&str> = guardados(cfg).filter(|n| !n.eq_ignore_ascii_case(nome)).collect();
    if ligar {
        v.push(nome);
    }
    cfg.mods_ligados = v.join("|");
}

/// O que o motor precisa saber para abrir só o que está ligado.
pub fn ambiente(cfg: &Launcher) -> Vec<(String, String)> {
    let mut ligados: Vec<&str> = Vec::new();
    if cfg.mod_menu {
        ligados.push(crate::edicao::MENU_DLL);
    }
    if cfg.carros {
        ligados.push(CARLOADER);
    }
    ligados.extend(guardados(cfg));
    [
        ("LARP_NO_MODS", if ligados.is_empty() { "1" } else { "0" }.to_owned()),
        ("LARP_MODS_ONLY", ligados.join("|")),
        ("LARP_MODS_DIR", crate::motor::caminho(&pasta())),
        // Lido pelo Car Loader e pelo mod menu, que esconde os carros quando eles estão desligados.
        ("CARLOADER", if cfg.carros { "1" } else { "0" }.to_owned()),
    ]
    .map(|(k, v)| (k.to_owned(), v))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valor(cfg: &Launcher, chave: &str) -> String {
        ambiente(cfg).into_iter().find(|(k, _)| k == chave).unwrap().1
    }

    #[test]
    fn tudo_vem_desligado_e_so_abre_o_que_a_pessoa_ligou() {
        let mut cfg = Launcher { mod_menu: false, ..Launcher::default() };
        assert_eq!((valor(&cfg, "LARP_NO_MODS"), valor(&cfg, "LARP_MODS_ONLY"), valor(&cfg, "CARLOADER")), ("1".into(), String::new(), "0".into()));
        alternar(&mut cfg, "Outro.asi");
        cfg.carros = true;
        assert_eq!((valor(&cfg, "LARP_NO_MODS"), valor(&cfg, "LARP_MODS_ONLY"), valor(&cfg, "CARLOADER")), ("0".into(), "carloader.dll|Outro.asi".into(), "1".into()));
        assert!(ligado(&cfg, "outro.ASI"));
        alternar(&mut cfg, "outro.asi");
        assert!(cfg.mods_ligados.is_empty());
    }

    #[test]
    fn a_lista_nao_mostra_os_nossos() {
        let p = std::env::temp_dir().join(format!("acontese-mods-{}", std::process::id()));
        let m = p.join("mods");
        std::fs::create_dir_all(m.join("carloader")).unwrap();
        for n in [CARLOADER, crate::edicao::MENU_DLL, "indiano.ini", "b.ASI", "A.dll", "c.dll.disabled"] {
            std::fs::write(m.join(n), b"x").unwrap();
        }
        assert_eq!(listar(&p), ["A.dll", "b.ASI"]);
        std::fs::remove_dir_all(p).unwrap();
    }
}
