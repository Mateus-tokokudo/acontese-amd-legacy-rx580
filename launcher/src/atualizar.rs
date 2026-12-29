// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Atualização automática pela página do projeto no GTA Hub (git.gtahub.st).
//!
//! O lançador pergunta qual é a última versão. Se for mais nova, a pessoa clica em atualizar: ele baixa o instalador daquela
//! versão para este sistema, confere a assinatura e o roda sobre esta mesma pasta ([`crate::instalador`]), que troca o
//! motor, o lançador e o que mais mudou e deixa saves e configurações como estão.
//!
//! A assinatura (`<instalador>.sig`, em hexadecimal) é ECDSA P-256 com SHA-256 sobre o nome e o conteúdo do arquivo: um
//! instalador antigo, mesmo assinado, não passa por um novo. A chave privada fica só com quem publica (`--gerar-chave` e
//! `--assinar`); a pública é a de `chave_publica.txt`, e sem ela nada é aceito.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;

use p256::ecdsa::signature::{DigestSigner, DigestVerifier};
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};

use crate::json::{self, Value};
use crate::{config, instalador, launch, net, sistema};

/// A página do projeto, para os botões do Sobre.
pub const PAGINA: &str = "https://git.gtahub.st/baianoleek2/acontese-amd-legacy";
/// O Discord oficial, para acompanhar o projeto.
pub const DISCORD: &str = "https://discord.gg/nJYdTDy462";
/// A lista, e não `releases/latest`: esse endereço pula as versões marcadas como pré-lançamento, e as nossas são.
const VERSOES: &str = "https://git.gtahub.st/api/v1/repos/baianoleek2/acontese-amd-legacy/releases?limit=10";
/// A chave pública (ponto P-256 sem compressão, em hexadecimal).
const CHAVE_PUBLICA: &str = include_str!("../chave_publica.txt");

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Versao {
    pub tag: String,
    pub nome: String,
    /// Os endereços do instalador deste sistema e da assinatura dele, e o tamanho do primeiro.
    instalador: String,
    assinatura: String,
    tamanho: u64,
}

pub fn versao_atual() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

fn chave_publica() -> Option<VerifyingKey> {
    VerifyingKey::from_sec1_bytes(&de_hex(CHAVE_PUBLICA)?).ok()
}

pub fn configurada() -> bool {
    static VALIDA: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *VALIDA.get_or_init(|| chave_publica().is_some())
}

/// O instalador de uma versão para este sistema, como sai na página do projeto.
fn nome_do_instalador(tag: &str) -> String {
    let fim = if cfg!(windows) { ".exe" } else { "-linux-x64" };
    format!("Instalar-{}-{}{fim}", curto!(), tag.trim_start_matches('v'))
}

fn numeros(v: &str) -> Option<[u32; 3]> {
    let mut n = v.trim().trim_start_matches('v').split('.').map(|p| p.parse().ok());
    let r = [n.next()??, n.next()??, n.next()??];
    n.next().is_none().then_some(r)
}

/// A versão nova, se houver uma para este sistema.
pub fn procurar() -> Result<Option<Versao>, String> {
    Ok(ultima()?.filter(|v| numeros(&v.tag) > numeros(versao_atual())))
}

/// A última versão publicada para este sistema, se não for mais antiga que esta: a que o conserto do motor baixa.
pub fn ultima() -> Result<Option<Versao>, String> {
    let corpo = net::baixar_pequeno(VERSOES, &AtomicBool::new(false))?;
    let corpo = String::from_utf8(corpo).map_err(|_| "resposta inesperada do GTA Hub")?;
    Ok(mais_nova(&corpo)?.filter(|v| numeros(&v.tag) >= numeros(versao_atual())))
}

/// A de número maior entre as que servem para este sistema.
fn mais_nova(corpo: &str) -> Result<Option<Versao>, String> {
    let lista = json::parse(corpo).map_err(|e| format!("resposta inesperada do GTA Hub: {e}"))?;
    let versoes = lista.as_array().ok_or("resposta inesperada do GTA Hub")?.iter().map(ler_versao).collect::<Result<Vec<_>, _>>()?;
    Ok(versoes.into_iter().flatten().max_by_key(|v| numeros(&v.tag)))
}

fn ler_versao(v: &Value) -> Result<Option<Versao>, String> {
    let texto = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
    let tag = texto(v, "tag_name");
    if numeros(&tag).is_none() {
        return Ok(None);
    }
    let nome = nome_do_instalador(&tag);
    let anexos = v.get("assets").and_then(Value::as_array).unwrap_or(&[]);
    let anexo = |n: &str| anexos.iter().find(|a| texto(a, "name") == n);
    // Uma versão só para o outro sistema, ou sem assinatura, não é oferecida.
    let (Some(i), Some(a)) = (anexo(&nome), anexo(&format!("{nome}.sig"))) else { return Ok(None) };
    let versao = Versao {
        nome: texto(v, "name"),
        instalador: texto(i, "browser_download_url"),
        assinatura: texto(a, "browser_download_url"),
        tamanho: i.get("size").and_then(Value::as_u64).unwrap_or(0),
        tag,
    };
    let nossa = format!("{PAGINA}/releases/download/{}/", versao.tag);
    if ![&versao.instalador, &versao.assinatura].iter().all(|u| u.starts_with(&nossa)) {
        return Err("o instalador não vem da página do projeto: nada foi baixado".to_owned());
    }
    Ok(Some(versao))
}

/// Baixa, confere e roda o instalador de `v` sobre esta pasta. Devolve o lançador que ficou no lugar.
pub fn instalar(v: &Versao, jogo: &str, progresso: &mut dyn FnMut(u64, u64, &str), cancelar: &AtomicBool) -> Result<PathBuf, String> {
    if launch::game_running() {
        return Err("Feche o jogo antes de atualizar.".to_owned());
    }
    let chave = chave_publica().ok_or("as atualizações estão desligadas nesta versão")?;
    let pasta = config::dados_dir().join("atualizacao");
    std::fs::create_dir_all(&pasta).map_err(|e| format!("não deu para criar {}: {e}", pasta.display()))?;
    let nome = nome_do_instalador(&v.tag);
    let arquivo = pasta.join(&nome);
    progresso(0, v.tamanho, "baixando a assinatura…");
    let assinatura = net::baixar_pequeno(&v.assinatura, cancelar)?;
    let texto = format!("baixando a versão {}", v.tag);
    if std::fs::metadata(&arquivo).map_or(0, |m| m.len()) != v.tamanho {
        net::baixar_arquivo(&v.instalador, &arquivo, &mut |n| progresso(n, v.tamanho, &texto), cancelar)?;
    }
    progresso(v.tamanho, v.tamanho, "conferindo a assinatura…");
    let dados = std::fs::read(&arquivo).map_err(|e| format!("não deu para ler {}: {e}", arquivo.display()))?;
    if !confere(&nome, &dados, &String::from_utf8_lossy(&assinatura), &chave) {
        let _ = std::fs::remove_file(&arquivo);
        return Err("a assinatura do instalador não confere: nada foi instalado".to_owned());
    }
    drop(dados);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&arquivo, std::fs::Permissions::from_mode(0o755));
    }
    let destino = config::exe_dir();
    let mut cmd = Command::new(&arquivo);
    cmd.args(["--instalar", jogo, "--destino"]).arg(&destino).arg("--sem-atalhos");
    rodar(&mut cmd, progresso)?;
    let _ = std::fs::remove_dir_all(&pasta);
    Ok(destino.join(instalador::NOME))
}

/// Roda o instalador sem janela; ele conta as etapas e o erro, se houver, na saída de erros
/// ([`instalador::pela_linha_de_comando`]).
fn rodar(cmd: &mut Command, progresso: &mut dyn FnMut(u64, u64, &str)) -> Result<(), String> {
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    let mut filho = sistema::sem_janela(cmd).spawn().map_err(|e| format!("o instalador não abriu: {e}"))?;
    let mut ultima = String::new();
    for linha in filho.stderr.take().into_iter().flat_map(|e| BufReader::new(e).lines()).map_while(Result::ok) {
        if let Some(etapa) = linha.strip_prefix("  ") {
            progresso(0, 0, etapa);
        } else if !linha.trim().is_empty() {
            ultima = linha;
        }
    }
    match filho.wait() {
        Ok(s) if s.success() => Ok(()),
        _ => Err(ultima.strip_prefix("ERRO: ").unwrap_or(&ultima).to_owned()),
    }
}

/// O que um instalador aberto por cima deste deixou: um programa aberto muda de nome em vez de ser trocado.
pub fn limpar_restos() {
    let velho = |p: PathBuf| {
        let mut s = p.into_os_string();
        s.push(".velho");
        let _ = std::fs::remove_file(s);
    };
    velho(config::exe_dir().join(instalador::NOME));
    velho(config::Launcher::engine_amd_padrao());
}

// ------------------------------------------------------------------ assinatura

/// O que é assinado: de quem é, o nome e o conteúdo.
fn resumo(nome: &str, dados: &[u8]) -> Sha256 {
    Sha256::new().chain_update("Acontese AMD Legacy\n").chain_update(nome).chain_update("\n").chain_update(dados)
}

fn confere(nome: &str, dados: &[u8], assinatura: &str, chave: &VerifyingKey) -> bool {
    de_hex(assinatura)
        .and_then(|a| Signature::from_slice(&a).ok())
        .is_some_and(|a| chave.verify_digest(resumo(nome, dados), &a).is_ok())
}

/// `--gerar-chave <pasta>`: cria o par de chaves de quem publica. Nunca escreve por cima de uma chave.
pub fn gerar_chave(pasta: &Path) -> Result<(PathBuf, PathBuf), String> {
    let (privada, publica) = (pasta.join("acontese-chave-privada.txt"), pasta.join("chave_publica.txt"));
    std::fs::create_dir_all(pasta).map_err(|e| format!("não deu para criar {}: {e}", pasta.display()))?;
    let chave = SigningKey::random(&mut p256::elliptic_curve::rand_core::OsRng);
    let mut novo = std::fs::OpenOptions::new();
    novo.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut novo, 0o600);
    let mut arquivo = novo.open(&privada).map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => format!("já existe {}: não escrevo por cima de uma chave", privada.display()),
        _ => format!("não deu para gravar a chave privada: {e}"),
    })?;
    std::io::Write::write_all(&mut arquivo, para_hex(&chave.to_bytes()).as_bytes()).map_err(|e| format!("não deu para gravar a chave privada: {e}"))?;
    let ponto = chave.verifying_key().to_encoded_point(false);
    std::fs::write(&publica, para_hex(ponto.as_bytes())).map_err(|e| format!("não deu para gravar a chave pública: {e}"))?;
    Ok((privada, publica))
}

/// `--assinar <instalador> <chave privada>`: grava `<instalador>.sig` e confere com a chave pública deste lançador.
pub fn assinar(arquivo: &Path, chave: &Path) -> Result<PathBuf, String> {
    let nome = arquivo.file_name().and_then(|n| n.to_str()).ok_or("nome de arquivo inválido")?;
    let dados = std::fs::read(arquivo).map_err(|e| format!("não deu para ler {}: {e}", arquivo.display()))?;
    let texto = std::fs::read_to_string(chave).map_err(|e| format!("não deu para ler a chave privada: {e}"))?;
    let chave = de_hex(&texto).and_then(|b| SigningKey::from_slice(&b).ok()).ok_or("a chave privada é inválida")?;
    let assinatura: Signature = chave.sign_digest(resumo(nome, &dados));
    let assinatura = para_hex(&assinatura.to_bytes());
    if !chave_publica().is_some_and(|p| confere(nome, &dados, &assinatura, &p)) {
        return Err("esta chave privada não é a do lançador: ninguém conseguiria instalar".to_owned());
    }
    let mut saida = arquivo.as_os_str().to_owned();
    saida.push(".sig");
    let saida = PathBuf::from(saida);
    std::fs::write(&saida, assinatura).map_err(|e| format!("não deu para gravar {}: {e}", saida.display()))?;
    Ok(saida)
}

pub fn sha256_hex(dados: &[u8]) -> String {
    para_hex(&Sha256::digest(dados))
}

fn para_hex(dados: &[u8]) -> String {
    dados.iter().map(|b| format!("{b:02x}")).collect()
}

fn de_hex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if s.is_empty() || !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versoes_pelo_numero() {
        assert!(numeros("v0.10.0") > numeros("0.9.9"));
        assert_eq!(numeros("v0.6.0"), Some([0, 6, 0]));
        assert!(["", "v1", "v1.2", "v1.2.3.4", "v1.2.x", "teste"].iter().all(|v| numeros(v).is_none()));
        assert!(numeros(versao_atual()).is_some());
    }

    #[test]
    fn le_a_versao_da_pagina() {
        let nome = nome_do_instalador("v9.1.0");
        let release = |anexos: &[(&str, &str)]| {
            let a: Vec<String> = anexos.iter().map(|(n, u)| format!(r#"{{"name":"{n}","size":7,"browser_download_url":"{u}"}}"#)).collect();
            mais_nova(&format!(r#"[{{"tag_name":"v9.1.0","name":"Nova","assets":[{}]}}]"#, a.join(",")))
        };
        let url = |n: &str| format!("{PAGINA}/releases/download/v9.1.0/{n}");
        let sig = format!("{nome}.sig");
        let v = release(&[("SHA256.txt", "x"), (&nome, &url(&nome)), (&sig, &url(&sig))]).unwrap().unwrap();
        assert_eq!((v.tag.as_str(), v.nome.as_str(), v.tamanho), ("v9.1.0", "Nova", 7));
        assert_eq!((v.instalador, v.assinatura), (url(&nome), url(&sig)));
        // Sem assinatura, ou só para o outro sistema: não é oferecida. De outro lugar: recusada.
        assert_eq!(release(&[(&nome, &url(&nome))]), Ok(None));
        assert_eq!(release(&[]), Ok(None));
        assert!(release(&[(&nome, "https://exemplo.com/x"), (&sig, &url(&sig))]).is_err());
        assert!(mais_nova("<html>").is_err());
        assert!(mais_nova(r#"{"message":"não achei"}"#).is_err());
        assert_eq!(mais_nova(r#"[{"tag_name":"teste"}]"#), Ok(None));
        // Vale o número, não a ordem; a mais nova sem instalador para este sistema não esconde a anterior.
        let uma = |tag: &str| {
            let n = nome_do_instalador(tag);
            let a = [n.clone(), format!("{n}.sig")].map(|n| format!(r#"{{"name":"{n}","size":7,"browser_download_url":"{PAGINA}/releases/download/{tag}/{n}"}}"#));
            format!(r#"{{"tag_name":"{tag}","prerelease":true,"assets":[{}]}}"#, a.join(","))
        };
        let lista = format!(r#"[{},{},{{"tag_name":"v9.11.0","assets":[]}}]"#, uma("v9.2.0"), uma("v9.10.0"));
        assert_eq!(mais_nova(&lista).unwrap().unwrap().tag, "v9.10.0");
    }

    #[test]
    fn assinatura_vale_para_o_nome_e_o_conteudo() {
        let pasta = std::env::temp_dir().join(format!("acontese-chave-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        let (privada, publica) = gerar_chave(&pasta).unwrap();
        assert!(gerar_chave(&pasta).unwrap_err().contains("já existe"));
        let ler = |p: &Path| de_hex(&std::fs::read_to_string(p).unwrap()).unwrap();
        let privada = SigningKey::from_slice(&ler(&privada)).unwrap();
        let publica = VerifyingKey::from_sec1_bytes(&ler(&publica)).unwrap();
        let a: Signature = privada.sign_digest(resumo("a.exe", b"dados"));
        let a = para_hex(&a.to_bytes());
        assert!(confere("a.exe", b"dados", &format!("{a}\n"), &publica));
        assert!(!confere("b.exe", b"dados", &a, &publica));
        assert!(!confere("a.exe", b"dadoz", &a, &publica));
        assert!(!confere("a.exe", b"dados", "zz", &publica));
        let outra = SigningKey::random(&mut p256::elliptic_curve::rand_core::OsRng);
        assert!(!confere("a.exe", b"dados", &a, outra.verifying_key()));
        std::fs::remove_dir_all(pasta).unwrap();
    }

    /// Um roteiro no lugar do instalador: as etapas aparecem e o erro volta inteiro.
    #[cfg(unix)]
    #[test]
    fn o_instalador_conta_as_etapas_e_o_erro() {
        let roda = |texto: &str| {
            let mut etapas = Vec::new();
            let r = rodar(Command::new("sh").args(["-c", texto]), &mut |_, _, t| etapas.push(t.to_owned()));
            (r, etapas)
        };
        assert_eq!(roda("echo '  copiando' >&2; echo 'instalado em x' >&2"), (Ok(()), vec!["copiando".to_owned()]));
        assert_eq!(roda("echo 'ERRO: O disco encheu.' >&2; exit 1").0, Err("O disco encheu.".to_owned()));
    }

    /// Pergunta à página de verdade: `cargo test -- --ignored`.
    #[test]
    #[ignore = "usa a internet"]
    fn pergunta_ao_gta_hub() {
        let corpo = net::baixar_pequeno(VERSOES, &AtomicBool::new(false)).unwrap();
        let v = json::parse(std::str::from_utf8(&corpo).unwrap()).unwrap();
        let tags: Vec<_> = v.as_array().unwrap().iter().filter_map(|v| v.get("tag_name")?.as_str()).collect();
        println!("{tags:?}");
        assert!(tags.iter().any(|t| numeros(t).is_some()));
        println!("{:?}", procurar().unwrap());
    }
}
