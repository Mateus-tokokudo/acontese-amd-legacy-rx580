// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Os idiomas do lançador. A chave de cada texto é o próprio texto em português que está no código: quem desenha chama
//! `tr` (o `Gfx` já faz isso sozinho) e recebe a tradução, ou o português se ela faltar.
//!
//! Um texto montado com `format!` é reconhecido pelo molde: a chave `Perfil "{0}" aplicado.` casa com
//! `Perfil "Qualidade" aplicado.`, e o que está no lugar de `{0}` também é traduzido. Os catálogos ficam em
//! `idiomas/<tag>.json` e entram no executável.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

/// Tag, nome no próprio idioma e catálogo. O português é o texto do código e não tem catálogo.
const IDIOMAS: [(&str, &str, &str); 7] = [
    ("pt-BR", "Português", ""),
    ("en", "English", include_str!("../idiomas/en.json")),
    ("es", "Español", include_str!("../idiomas/es.json")),
    ("fr", "Français", include_str!("../idiomas/fr.json")),
    ("ru", "Русский", include_str!("../idiomas/ru.json")),
    ("ar", "العربية", include_str!("../idiomas/ar.json")),
    ("tr", "Türkçe", include_str!("../idiomas/tr.json")),
];
const ARABE: usize = 5;

struct Molde {
    /// Os pedaços fixos da chave, em volta dos `{n}`.
    pedacos: Vec<String>,
    /// O número de cada `{n}` da chave, na ordem.
    ordem: Vec<usize>,
    traducao: String,
    fixos: usize,
}

#[derive(Default)]
struct Catalogo {
    textos: HashMap<String, String>,
    moldes: Vec<Molde>,
}

static ATUAL: AtomicUsize = AtomicUsize::new(0);
static CATALOGOS: [OnceLock<Catalogo>; IDIOMAS.len()] = [const { OnceLock::new() }; IDIOMAS.len()];
static PRONTOS: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

/// As opções do seletor de idioma: tag e nome no próprio idioma.
pub fn idiomas() -> impl Iterator<Item = (&'static str, &'static str)> {
    IDIOMAS.iter().map(|&(tag, nome, _)| (tag, nome))
}

pub fn nome(tag: &str) -> Option<&'static str> {
    achar(tag).map(|i| IDIOMAS[i].1)
}

/// `pt`, `pt_BR.UTF-8` e `pt-PT` acham o português; um idioma que não temos volta `None`.
fn achar(tag: &str) -> Option<usize> {
    let tag = tag.trim().split(['.', '@']).next()?.replace('_', "-").to_ascii_lowercase();
    let base = tag.split('-').next()?;
    if base.is_empty() {
        return None;
    }
    IDIOMAS.iter().position(|i| i.0.eq_ignore_ascii_case(&tag) || i.0.split('-').next() == Some(base))
}

/// O idioma do sistema entre os que temos; os outros caem no inglês.
pub fn do_sistema() -> &'static str {
    let i = crate::sistema::idiomas().iter().find_map(|t| achar(t)).unwrap_or(1);
    IDIOMAS[i].0
}

/// Troca o idioma do lançador na hora. Uma tag desconhecida (um idioma que só o motor tem) mostra o inglês.
pub fn definir(tag: &str) {
    ATUAL.store(achar(tag).unwrap_or(1), Ordering::Relaxed);
    *PRONTOS.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn atual() -> &'static str {
    IDIOMAS[ATUAL.load(Ordering::Relaxed)].0
}

/// A tela é espelhada: o idioma atual se lê da direita para a esquerda.
pub fn rtl() -> bool {
    ATUAL.load(Ordering::Relaxed) == ARABE
}

/// `s` tem letra árabe: a linha começa do lado direito. Um caminho de pasta ou um número sozinho continua como é.
pub fn texto_rtl(s: &str) -> bool {
    s.chars().any(|c| matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFC))
}

/// `Perfil "{0}" aplicado.` vira os pedaços `Perfil "` e `" aplicado.` e a ordem `[0]`; sem `{n}`, `None`.
fn quebrar(chave: &str) -> Option<(Vec<String>, Vec<usize>)> {
    let (mut pedacos, mut ordem, mut fixo, mut resto) = (Vec::new(), Vec::new(), String::new(), chave);
    while let Some(a) = resto.find('{') {
        let fim = resto[a..].find('}').map(|f| a + f);
        match fim.and_then(|f| resto[a + 1..f].parse::<usize>().ok().map(|n| (f, n))) {
            Some((f, n)) => {
                fixo.push_str(&resto[..a]);
                pedacos.push(std::mem::take(&mut fixo));
                ordem.push(n);
                resto = &resto[f + 1..];
            }
            None => {
                fixo.push_str(&resto[..=a]);
                resto = &resto[a + 1..];
            }
        }
    }
    fixo.push_str(resto);
    pedacos.push(fixo);
    (!ordem.is_empty()).then_some((pedacos, ordem))
}

fn carregar(texto: &str) -> Catalogo {
    let mut c = Catalogo::default();
    let Ok(crate::json::Value::Object(pares)) = crate::json::parse(texto) else { return c };
    for (chave, valor) in pares {
        let crate::json::Value::String(traducao) = valor else { continue };
        if let Some((pedacos, ordem)) = quebrar(&chave) {
            let fixos = pedacos.iter().map(String::len).sum();
            c.moldes.push(Molde { pedacos, ordem, traducao, fixos });
        } else {
            c.textos.insert(chave, traducao);
        }
    }
    // O molde com mais texto fixo é o mais específico: vale antes dos outros.
    c.moldes.sort_by_key(|m| std::cmp::Reverse(m.fixos));
    c
}

/// Os trechos de `s` no lugar dos `{n}` do molde, se os pedaços fixos casam do começo ao fim.
fn casar<'a>(m: &Molde, s: &'a str) -> Option<Vec<&'a str>> {
    let mut resto = s.strip_prefix(m.pedacos[0].as_str())?;
    let mut partes = Vec::with_capacity(m.ordem.len());
    for (i, p) in m.pedacos[1..].iter().enumerate() {
        if i + 2 == m.pedacos.len() {
            partes.push(resto.strip_suffix(p.as_str())?);
        } else {
            let a = resto.find(p.as_str())?;
            partes.push(&resto[..a]);
            resto = &resto[a + p.len()..];
        }
    }
    Some(partes)
}

fn traduzir(c: &Catalogo, s: &str, nivel: u8) -> Option<String> {
    if let Some(t) = c.textos.get(s) {
        return Some(t.clone());
    }
    if nivel == 0 {
        return None;
    }
    let por_molde = c.moldes.iter().find_map(|m| {
        let partes = casar(m, s)?;
        let mut out = m.traducao.clone();
        for (parte, n) in partes.iter().zip(&m.ordem) {
            let t = traduzir(c, parte, nivel - 1);
            out = out.replace(&format!("{{{n}}}"), t.as_deref().unwrap_or(parte));
        }
        Some(out)
    });
    // Textos juntados por " · ": cada um por si.
    por_molde.or_else(|| {
        let partes: Vec<&str> = s.split(" · ").collect();
        let novas: Vec<Option<String>> = partes.iter().map(|p| if partes.len() > 1 { traduzir(c, p, nivel - 1) } else { None }).collect();
        novas.iter().any(Option::is_some).then(|| {
            partes.iter().zip(novas).map(|(p, n)| n.unwrap_or_else(|| (*p).to_owned())).collect::<Vec<_>>().join(" · ")
        })
    })
}

/// `s` traduzido e em maiúsculas; em turco, o "i" vira "İ".
pub fn maiusculas(s: &str) -> String {
    let t = tr(s);
    if atual() == "tr" { t.replace('i', "İ").to_uppercase() } else { t.to_uppercase() }
}

/// `s` no idioma atual; sem tradução, o próprio `s`.
pub fn tr(s: &str) -> Cow<'_, str> {
    crate::edicao::com_o_nome(traduzido(s))
}

fn traduzido(s: &str) -> Cow<'_, str> {
    let i = ATUAL.load(Ordering::Relaxed);
    if i == 0 || !s.chars().any(char::is_alphabetic) {
        return Cow::Borrowed(s);
    }
    let mut prontos = PRONTOS.lock().unwrap_or_else(|e| e.into_inner());
    let prontos = prontos.get_or_insert_default();
    if let Some(p) = prontos.get(s) {
        return p.clone().map_or(Cow::Borrowed(s), Cow::Owned);
    }
    if prontos.len() > 4096 {
        prontos.clear();
    }
    let c = CATALOGOS[i].get_or_init(|| carregar(IDIOMAS[i].2));
    let t = traduzir(c, s, 3);
    prontos.insert(s.to_owned(), t.clone());
    t.map_or(Cow::Borrowed(s), Cow::Owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat() -> Catalogo {
        carregar(
            r#"{"Qualidade": "Quality", "Perfil \"{0}\" aplicado.": "Profile \"{0}\" applied.",
                "Placa: {0}": "Card: {0}", "{0} de {1} MB": "{0} of {1} MB", "Erro: {0} em {1}": "{1}: error {0}"}"#,
        )
    }

    #[test]
    fn traduz_texto_fixo_e_molde() {
        let c = cat();
        assert_eq!(traduzir(&c, "Qualidade", 3).as_deref(), Some("Quality"));
        assert_eq!(traduzir(&c, "Perfil \"Qualidade\" aplicado.", 3).as_deref(), Some("Profile \"Quality\" applied."));
        assert_eq!(traduzir(&c, "Placa: Radeon RX 580", 3).as_deref(), Some("Card: Radeon RX 580"));
        assert_eq!(traduzir(&c, "12 de 40 MB", 3).as_deref(), Some("12 of 40 MB"));
        assert_eq!(traduzir(&c, "Erro: Qualidade em C:\\x", 3).as_deref(), Some("C:\\x: error Quality"));
        assert_eq!(traduzir(&c, "sem tradução", 3), None);
        assert_eq!(traduzir(&c, "Qualidade · FSR", 3).as_deref(), Some("Quality · FSR"));
        assert_eq!(traduzir(&c, "FSR · 30", 3), None);
    }

    #[test]
    fn acha_o_idioma_do_sistema() {
        assert_eq!(achar("pt_BR.UTF-8"), Some(0));
        assert_eq!(achar("pt-PT"), Some(0));
        assert_eq!(achar("en-GB"), Some(1));
        assert_eq!(achar("ar-EG"), Some(ARABE));
        assert_eq!(IDIOMAS[ARABE].0, "ar");
        assert_eq!(achar("ja-JP"), None);
        assert_eq!(achar(""), None);
    }

    #[test]
    fn so_texto_arabe_corre_da_direita() {
        assert!(texto_rtl("الإعدادات"));
        assert!(!texto_rtl("C:\\Jogos\\GTA"));
    }

    /// Todos os catálogos têm as mesmas chaves, e cada tradução tem os mesmos `{n}` da chave.
    #[test]
    fn catalogos_completos() {
        let ler = |t: &str| match crate::json::parse(t) {
            Ok(crate::json::Value::Object(m)) => m,
            outro => panic!("catálogo inválido: {outro:?}"),
        };
        let base = ler(IDIOMAS[1].2);
        for (tag, _, texto) in &IDIOMAS[1..] {
            let m = ler(texto);
            let falta: Vec<_> = base.keys().filter(|k| !m.contains_key(*k)).collect();
            let sobra: Vec<_> = m.keys().filter(|k| !base.contains_key(*k)).collect();
            assert!(falta.is_empty() && sobra.is_empty(), "{tag}: falta {falta:?}, sobra {sobra:?}");
            for (k, v) in &m {
                let numeros = |s: &str| {
                    let mut n = quebrar(s).map(|q| q.1).unwrap_or_default();
                    n.sort_unstable();
                    n
                };
                assert_eq!(numeros(k), numeros(v.as_str().unwrap_or_default()), "{tag}: {k}");
            }
        }
    }
}
