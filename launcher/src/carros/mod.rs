// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.12.1, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Os carros de mod que o launcher instala.
//!
//! Nenhum carro vem de nós: a lista diz o nome, o autor, a página dele e a soma do
//! arquivo conferido. Quem joga baixa na página do autor, e o launcher confere o arquivo, tira dele só os dados (nunca
//! roda o instalador que vem junto), junta as listas de carros e guarda o que fez para poder desfazer.

mod instalar;
mod listas;
#[cfg(test)]
mod listas_testes;
#[cfg(test)]
mod testes;

use crate::atualizar::sha256_hex;
use crate::json::{self, Value};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::AtomicBool;

pub use instalar::{remover, tem_carloader};

type Res<T> = Result<T, String>;

const EMBUTIDA: &str = include_str!("lista.json");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Carloader {
    pub versao: String,
    pub autor: String,
    pub pagina: String,
    url: String,
    /// Do `carloader.dll` que está dentro do pacote.
    sha256: String,
}

/// O registro de carros do jogo com os itens de um carro: sai do arquivo do jogo e de uma diferença que vem no pacote.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Catalogo {
    arquivo: String,
    lugar: u64,
    tamanho: usize,
    delta: String,
    sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Tipo {
    /// Um carro a mais no jogo.
    Novo { modelo: String },
    /// Outro modelo no lugar de um carro do jogo.
    Troca { destino: String, menu: String, catalogo: Option<Catalogo> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Carro {
    pub id: String,
    pub nome: String,
    pub autor: String,
    pub pagina: String,
    pub resumo: String,
    pub arquivo: String,
    tamanho: u64,
    sha256: String,
    /// Onde estão os arquivos dentro do pacote do autor.
    pasta: String,
    tipo: Tipo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lista {
    pub carloader: Carloader,
    pub carros: Vec<Carro>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Situacao {
    Livre,
    Instalado,
    /// Está no jogo, mas quem pôs não foi o launcher: ele não mexe.
    PorFora,
    /// O launcher instalou e alguém apagou arquivos dele.
    Incompleto,
}

/// Um nome que pode virar pasta sem sair do lugar.
fn nome_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 60 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

fn soma_ok(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

impl Lista {
    pub fn ler(texto: &str) -> Res<Self> {
        let v = json::parse(texto)?;
        let inteiro = |v: &Value, c: &str| v.get(c).and_then(Value::as_u64).ok_or_else(|| format!("falta {c} na lista de carros"));
        let campo = |v: &Value, c: &str| {
            v.get(c).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned).ok_or_else(|| format!("falta {c} na lista de carros"))
        };
        let link = |v: &Value, c: &str| campo(v, c).and_then(|l| if l.starts_with("https://") { Ok(l) } else { Err(format!("endereço sem https na lista de carros: {l}")) });
        let soma = |v: &Value| campo(v, "sha256").and_then(|s| if soma_ok(&s) { Ok(s) } else { Err("soma inválida na lista de carros".to_owned()) });
        let nome = |v: &Value, c: &str| campo(v, c).and_then(|n| if nome_ok(&n) { Ok(n) } else { Err(format!("nome inválido na lista de carros: {n}")) });
        let c = v.get("carloader").ok_or("falta carloader na lista de carros")?;
        let carloader = Carloader { versao: campo(c, "versao")?, autor: campo(c, "autor")?, pagina: link(c, "pagina")?, url: link(c, "url")?, sha256: soma(c)? };
        let mut carros = Vec::new();
        for c in v.get("carros").and_then(Value::as_array).unwrap_or(&[]) {
            let tipo = match campo(c, "tipo")?.as_str() {
                "novo" => Tipo::Novo { modelo: nome(c, "modelo").map(|m| m.to_ascii_lowercase())? },
                "troca" => {
                    let catalogo = match c.get("catalogo") {
                        None => None,
                        Some(k) => Some(Catalogo {
                            arquivo: campo(k, "arquivo").and_then(|a| if nome_ok(&a.replace('.', "_")) { Ok(a) } else { Err(format!("nome inválido na lista de carros: {a}")) })?,
                            lugar: inteiro(k, "lugar")?,
                            tamanho: inteiro(k, "tamanho")? as usize,
                            delta: campo(k, "delta")?,
                            sha256: soma(k)?,
                        }),
                    };
                    let menu = campo(c, "menu")?;
                    if menu.contains(['\r', '\n']) {
                        return Err("linha de menu inválida na lista de carros".to_owned());
                    }
                    Tipo::Troca { destino: nome(c, "destino")?, menu, catalogo }
                }
                // Um jeito de instalar que só um launcher mais novo conhece.
                _ => continue,
            };
            carros.push(Carro {
                id: nome(c, "id")?,
                nome: campo(c, "nome")?,
                autor: campo(c, "autor")?,
                pagina: link(c, "pagina")?,
                resumo: campo(c, "resumo")?,
                arquivo: campo(c, "arquivo")?,
                tamanho: inteiro(c, "tamanho")?,
                sha256: soma(c)?,
                pasta: campo(c, "pasta")?,
                tipo,
            });
        }
        Ok(Self { carloader, carros })
    }

    fn embutida() -> Self {
        Self::ler(EMBUTIDA).unwrap_or_else(|e| unreachable!("lista embutida: {e}"))
    }
}

/// A que veio dentro deste launcher.
pub fn lista() -> &'static Lista {
    static LISTA: OnceLock<Lista> = OnceLock::new();
    LISTA.get_or_init(Lista::embutida)
}

pub fn carro(id: &str) -> Option<&'static Carro> {
    lista().carros.iter().find(|c| c.id == id)
}

/// Instala o carro e depois o Car Loader, se ele ainda não estiver lá. `diz` conta em que pé está.
pub fn instalar(mods: &Path, jogo: &Path, c: &Carro, dados: &[u8], diz: &mut dyn FnMut(&str), cancelar: &AtomicBool) -> Res<()> {
    diz("Conferindo o arquivo e juntando a lista de carros…");
    instalar::instalar(mods, jogo, c, dados)?;
    if tem_carloader(mods) {
        return Ok(());
    }
    diz("Baixando o Car Loader da página oficial…");
    instalar::instalar_carloader(mods, &lista().carloader, cancelar).map_err(|e| {
        let volta = remover(mods, c).err().map_or(String::new(), |e| format!(" ({e})"));
        format!("{e}{volta}")
    })
}

/// Com o mod menu ligado, a lista de carros é a dele; sem ele, a do próprio Car Loader (F4). O arquivo que a desliga só é
/// nosso se tiver exatamente este conteúdo.
pub fn escolher_menu(mods: &Path, mod_menu: bool) {
    let p = mods.join("carloader").join("menu.txt");
    if !mod_menu && std::fs::read(&p).is_ok_and(|t| t == instalar::MENU_DESLIGADO) {
        let _ = std::fs::remove_file(p);
    } else if mod_menu && tem_carloader(mods) && !p.exists() {
        let _ = std::fs::create_dir_all(mods.join("carloader")).and_then(|()| std::fs::write(p, instalar::MENU_DESLIGADO));
    }
}

impl Carro {
    pub fn situacao(&self, mods: &Path) -> Situacao {
        instalar::situacao(mods, self)
    }

    /// Se este arquivo é o que foi conferido.
    fn confere(&self, dados: &[u8]) -> bool {
        dados.len() as u64 == self.tamanho && sha256_hex(dados) == self.sha256
    }

    /// O pacote do autor numa destas pastas, com qualquer nome.
    pub fn achar_baixado(&self, pastas: &[PathBuf]) -> Option<PathBuf> {
        arquivos(pastas).find(|(p, tam, _)| *tam == self.tamanho && std::fs::read(p).is_ok_and(|d| self.confere(&d))).map(|x| x.0)
    }

    /// Um pacote com o nome deste carro que chegou depois de `desde` e não é o que foi conferido: o autor lançou outra
    /// versão.
    pub fn outra_versao(&self, pastas: &[PathBuf], desde: std::time::SystemTime) -> bool {
        let limpo = |n: &str| {
            let (nome, tipo) = n.rsplit_once('.').unwrap_or((n, ""));
            let nome = nome.split(" (").next().unwrap_or(nome);
            (nome.to_lowercase(), tipo.to_lowercase())
        };
        let meu = limpo(&self.arquivo);
        arquivos(pastas).any(|(p, tam, quando)| {
            let parcial = || ["part", "crdownload"].iter().any(|e| PathBuf::from(format!("{}.{e}", p.display())).exists());
            tam > 0 && tam != self.tamanho && quando >= desde && p.file_name().is_some_and(|n| limpo(&n.to_string_lossy()) == meu) && !parcial()
        })
    }
}

fn arquivos(pastas: &[PathBuf]) -> impl Iterator<Item = (PathBuf, u64, std::time::SystemTime)> {
    pastas.iter().filter_map(|p| std::fs::read_dir(p).ok()).flatten().flatten().filter_map(|e| {
        let m = e.metadata().ok().filter(std::fs::Metadata::is_file)?;
        Some((e.path(), m.len(), m.modified().ok()?))
    })
}
