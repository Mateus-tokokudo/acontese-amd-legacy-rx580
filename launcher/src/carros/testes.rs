// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.12.1, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Instalar e remover numa pasta de mentira. Os que usam os pacotes de verdade só rodam com `ACONTESE_TESTE_CARROS`.

use super::instalar::{instalar, instalar_carloader, situacao};
use super::*;
use std::collections::BTreeMap;

/// `ACONTESE_TESTE_CARROS=<pasta com os pacotes dos autores>` e `ACONTESE_TESTE_JOGO=<pasta do jogo>`.
fn da_variavel(nome: &str) -> PathBuf {
    std::env::var_os(nome).map(PathBuf::from).unwrap_or_default()
}

struct Pasta(PathBuf);
impl Pasta {
    fn nova(nome: &str) -> Self {
        let p = std::env::temp_dir().join(format!("acontese-teste-carros-{}-{nome}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }
}
impl Drop for Pasta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn com_pacotes() -> bool {
    std::env::var_os("ACONTESE_TESTE_CARROS").is_some()
}

fn carro(id: &str) -> Carro {
    Lista::embutida().carros.into_iter().find(|c| c.id == id).unwrap()
}

fn por(mods: &Path, id: &str) -> Result<(), String> {
    let c = carro(id);
    let p = c.achar_baixado(&[da_variavel("ACONTESE_TESTE_CARROS")]).expect("o pacote de verdade");
    instalar(mods, &da_variavel("ACONTESE_TESTE_JOGO"), &c, &std::fs::read(p).unwrap())
}

/// Tudo o que há na pasta, menos o que é só do launcher.
fn retrato(p: &Path) -> BTreeMap<String, blake3::Hash> {
    let (mut saida, mut pilha) = (BTreeMap::new(), vec![p.to_path_buf()]);
    while let Some(d) = pilha.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let rel = e.path().strip_prefix(p).unwrap().to_string_lossy().replace('\\', "/");
            if rel == "acontese-carros" {
                continue;
            }
            if e.path().is_dir() {
                pilha.push(e.path());
            } else {
                saida.insert(rel, blake3::hash(&std::fs::read(e.path()).unwrap()));
            }
        }
    }
    saida
}

fn listas_de(mods: &Path) -> BTreeMap<String, blake3::Hash> {
    retrato(mods).into_iter().filter(|(n, _)| n.starts_with("carloader/new/") && n.matches('/').count() == 2).collect()
}

#[test]
fn a_lista_embutida_vale() {
    let l = Lista::embutida();
    assert_eq!(l.carros.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["vectra", "jetta", "saveiro", "trailblazer-pmesp"]);
    assert!(l.carros.iter().all(|c| c.pagina.starts_with("https://gta6-mods.fr/")));
    assert!(l.carloader.url.starts_with("https://github.com/Lqpv/Czft/releases/download/"));
}

#[test]
fn lista_ruim_e_recusada() {
    let troca = |a: &str, b: &str| Lista::ler(&EMBUTIDA.replacen(a, b, 1));
    assert!(troca("\"modelo\": \"vetra\"", "\"modelo\": \"../../x\"").is_err());
    assert!(troca("\"destino\": \"Saveiro-RDTK\"", "\"destino\": \"..\"").is_err());
    assert!(troca("https://gta6-mods.fr/pt/saveiro/", "file:///c:/x").is_err());
    assert!(troca("8fe87aff", "zzzzzzzz").is_err());
    assert!(troca("\"packs.rpf\"", "\"../packs.rpf\"").is_err());
    // Um tipo que este launcher não conhece some da lista sem derrubar os outros.
    assert_eq!(troca("\"tipo\": \"novo\"", "\"tipo\": \"barco\"").unwrap().carros.len(), 3);
}

#[test]
fn arquivo_trocado_e_recusado() {
    let p = Pasta::nova("trocado");
    let e = instalar(&p.0, &p.0, &carro("saveiro"), b"PK lixo").unwrap_err();
    assert!(e.contains("conferido"), "{e}");
    assert!(retrato(&p.0).is_empty());
    assert!(remover(&p.0, &carro("saveiro")).is_err());
}

/// Baixa de verdade: `cargo test carloader_oficial -- --ignored`.
#[test]
#[ignore = "usa a internet"]
fn carloader_oficial() {
    let (p, nunca) = (Pasta::nova("carloader"), AtomicBool::new(false));
    instalar_carloader(&p.0, &Lista::embutida().carloader, &nunca).unwrap();
    assert!(tem_carloader(&p.0));
    let outro = Carloader { sha256: "0".repeat(64), ..Lista::embutida().carloader };
    let q = Pasta::nova("carloader2");
    assert!(instalar_carloader(&q.0, &outro, &nunca).unwrap_err().contains("não é o que foi conferido"));
    assert!(retrato(&q.0).is_empty());
}

#[test]
fn a_lista_do_car_loader_so_aparece_sem_o_mod_menu() {
    let p = Pasta::nova("menu");
    let menu = p.0.join("carloader/menu.txt");
    escolher_menu(&p.0, true);
    assert!(!menu.exists(), "sem o Car Loader não há o que escolher");
    std::fs::write(p.0.join("carloader.dll"), b"x").unwrap();
    escolher_menu(&p.0, true);
    assert_eq!(std::fs::read(&menu).unwrap(), b"off");
    escolher_menu(&p.0, false);
    assert!(!menu.exists());
    std::fs::write(&menu, b"F6").unwrap();
    escolher_menu(&p.0, false);
    escolher_menu(&p.0, true);
    assert_eq!(std::fs::read(&menu).unwrap(), b"F6", "o que a pessoa escreveu fica");
}

#[test]
fn acha_o_que_foi_baixado() {
    let p = Pasta::nova("baixado");
    let pastas = [p.0.clone()];
    let mut c = carro("vectra");
    c.tamanho = 4;
    c.sha256 = sha256_hex(b"abcd");
    let antes = std::time::SystemTime::now() - std::time::Duration::from_secs(5);
    assert!(c.achar_baixado(&pastas).is_none());
    std::fs::write(p.0.join("Chevrolet-Vectra-2003-GTA6.rar"), b"").unwrap();
    assert!(!c.outra_versao(&pastas, antes), "o navegador ainda está baixando");
    std::fs::write(p.0.join("Chevrolet-Vectra-2003-GTA6 (1).rar"), b"abcde").unwrap();
    assert!(c.outra_versao(&pastas, antes));
    std::fs::write(p.0.join("abcd.bin"), b"abcx").unwrap();
    assert!(c.achar_baixado(&pastas).is_none(), "mesmo tamanho não basta");
    std::fs::write(p.0.join("qualquer nome.rar"), b"abcd").unwrap();
    assert_eq!(c.achar_baixado(&pastas), Some(p.0.join("qualquer nome.rar")));
}

#[test]
fn instala_todos_e_tira_todos() {
    if !com_pacotes() {
        return;
    }
    let p = Pasta::nova("todos");
    let m = &p.0;
    let e = por(m, "trailblazer-pmesp").unwrap_err();
    assert!(e.contains("Vectra ou o Jetta"), "{e}");
    assert!(retrato(m).is_empty(), "uma recusa não deixa nada");
    por(m, "saveiro").unwrap();
    assert!(listas_de(m).is_empty(), "a Saveiro não precisa de listas");
    por(m, "vectra").unwrap();
    let so_vectra = listas_de(m);
    por(m, "jetta").unwrap();
    por(m, "trailblazer-pmesp").unwrap();
    assert!(por(m, "jetta").is_err(), "já está instalado");
    for c in Lista::embutida().carros {
        assert_eq!(situacao(m, &c), Situacao::Instalado, "{}", c.nome);
    }
    let menu = std::fs::read_to_string(m.join("carros-do-menu.txt")).unwrap();
    assert_eq!(menu.lines().count(), 2);

    let quatro = listas_de(m);
    remover(m, &carro("vectra")).unwrap();
    assert!(!m.join("carloader/new/vetra").exists());
    assert_ne!(listas_de(m), quatro);
    let e = remover(m, &carro("jetta")).unwrap_err();
    assert!(e.contains("remova o outro antes"), "{e}");
    por(m, "vectra").unwrap();
    assert_eq!(listas_de(m), quatro, "tirar e pôr de novo dá as mesmas listas");
    remover(m, &carro("trailblazer-pmesp")).unwrap();
    remover(m, &carro("jetta")).unwrap();
    assert_eq!(listas_de(m), so_vectra, "sobra exatamente a lista do Vectra");
    remover(m, &carro("vectra")).unwrap();
    remover(m, &carro("saveiro")).unwrap();
    assert_eq!(retrato(m).into_keys().collect::<Vec<_>>(), ["carloader/menu.txt"], "não sobra nada de carro");
}

/// O `.rar` é aberto por programa do sistema; todos os tentados reconhecem o tipo pelo conteúdo.
#[test]
fn o_pacote_fechado_por_fora_e_aberto() {
    if cfg!(windows) || std::process::Command::new("bsdtar").arg("--version").output().is_err() {
        return;
    }
    let p = Pasta::nova("rar");
    std::fs::create_dir_all(p.0.join("a/b")).unwrap();
    std::fs::write(p.0.join("a/b/c.zft"), b"modelo").unwrap();
    let ok = std::process::Command::new("bsdtar").args(["-cf", "x.tar", "a"]).current_dir(&p.0).status().unwrap();
    assert!(ok.success());
    let pacote = super::instalar::abrir_pacote(&std::fs::read(p.0.join("x.tar")).unwrap()).unwrap();
    assert_eq!(pacote, [("a/b/c.zft".to_owned(), b"modelo".to_vec())]);
    assert!(super::instalar::abrir_pacote(b"isto nao e um pacote").is_err());
}

#[test]
fn falha_no_meio_volta_ao_que_era() {
    if !com_pacotes() {
        return;
    }
    let p = Pasta::nova("meio");
    let m = &p.0;
    por(m, "vectra").unwrap();
    let antes = retrato(m);
    por(m, "jetta").unwrap();
    // Apagar um arquivo à mão: ainda dá para remover e instalar de novo.
    std::fs::remove_file(m.join("carloader/new/jetta/jetta_hi.zft")).unwrap();
    assert_eq!(situacao(m, &carro("jetta")), Situacao::Incompleto);
    por(m, "jetta").unwrap();
    assert_eq!(situacao(m, &carro("jetta")), Situacao::Instalado);
    remover(m, &carro("jetta")).unwrap();
    assert_eq!(retrato(m), antes);
}
