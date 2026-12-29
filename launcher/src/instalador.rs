// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! O instalador: o próprio lançador com o pacote (um ZIP) colado no fim do executável. Sem o ZIP, o mesmo programa é o
//! lançador; com ele, abre as telas de instalação ([`crate::ui`]) ou instala direto (`--instalar <pasta do jogo>`).
//!
//! Fica na pasta do jogo, em arquivos só nossos. No Linux, se ela estiver num disco do Windows ou não der para gravar nela,
//! vai para uma pasta do usuário: o motor só lê a pasta do jogo.
//!
//! O fim do arquivo: ZIP, [`MARCA`], tamanho do ZIP, tamanho dos arquivos abertos (u64, little-endian) e BLAKE3 do ZIP.

use std::collections::BTreeSet;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::config::{self, Launcher};
use crate::profiles::{self, Perfil};
use crate::{icone, larp_cfg, launch, net, setup, sistema};

const MARCA: &[u8; 16] = b"ACONTESE-PACOTE1";
const RODAPE: u64 = 16 + 8 + 8 + 32;
/// O lançador instalado.
pub const NOME: &str = if cfg!(windows) { concat!(curto!(), ".exe") } else { concat!(curto!(), "-linux") };
/// A lista do que instalamos, para atualizar e desinstalar sem tocar em mais nada.
const LISTA: &str = "instalado.txt";
const TEMPORARIA: &str = ".acontese-instalando";
const TRAVA: &str = ".acontese-instalando.lock";
/// O arquivo de ajustes que a documentação manda editar.
const AJUSTES: &str = concat!(curto!(), "/rx580_env.txt");
/// O BLAKE3 do que veio na 0.3.0, que não tinha a lista de instalados.
const AJUSTES_030: &str = "54c01b60df5ea2e49f6519c206bb45c68160b8a17d30552ee3bfc54e3959ebc4";
/// O que os shaders costumam ocupar depois de umas horas de jogo.
pub const ESPACO_SHADERS: u64 = 5 << 30;

// ------------------------------------------------------------------ o pacote no fim do executável

pub struct Pacote {
    exe: PathBuf,
    /// Onde o ZIP começa, que é também o tamanho do lançador sem ele.
    inicio: u64,
    tamanho: u64,
    /// Quanto os arquivos ocupam depois de abertos.
    pub aberto: u64,
    soma: [u8; 32],
}

fn ler_rodape(exe: &Path) -> Option<Pacote> {
    let mut f = fs::File::open(exe).ok()?;
    let total = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(total.checked_sub(RODAPE)?)).ok()?;
    let mut r = [0u8; RODAPE as usize];
    f.read_exact(&mut r).ok()?;
    if &r[..16] != MARCA {
        return None;
    }
    let tamanho = u64::from_le_bytes(r[16..24].try_into().ok()?);
    Some(Pacote {
        exe: exe.to_path_buf(),
        inicio: total.checked_sub(RODAPE)?.checked_sub(tamanho)?,
        tamanho,
        aberto: u64::from_le_bytes(r[24..32].try_into().ok()?),
        soma: r[32..64].try_into().ok()?,
    })
}

/// O pacote deste executável; `None` no lançador instalado.
pub fn pacote() -> Option<&'static Pacote> {
    static PACOTE: OnceLock<Option<Pacote>> = OnceLock::new();
    PACOTE.get_or_init(|| ler_rodape(&std::env::current_exe().ok()?)).as_ref()
}

/// Um instalador baixado pela metade ainda abre, mas perdeu o fim, onde está o pacote.
pub fn incompleto() -> bool {
    let nome = std::env::current_exe().ok().and_then(|e| e.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()));
    nome.is_some_and(|n| n.starts_with("instalar")) && pacote().is_none()
}

/// Junta o lançador e o ZIP do pacote num instalador (`--montar-instalador`, usado ao preparar uma versão).
pub fn montar(lancador: &Path, zip: &Path, saida: &Path) -> Result<(), String> {
    let mut tudo = fs::read(lancador).map_err(|e| erro("ler", lancador, e))?;
    let zip = fs::read(zip).map_err(|e| erro("ler", zip, e))?;
    if ler_rodape(lancador).is_some() {
        return Err("este lançador já é um instalador".to_owned());
    }
    let mut aberto = tudo.len() as u64;
    setup::para_cada_no_zip(&zip, &mut |nome, dados| {
        aberto += dados.len() as u64;
        if dentro(&nome) { Ok(()) } else { Err(format!("caminho inválido no pacote: {nome}")) }
    })?;
    tudo.extend_from_slice(&zip);
    tudo.extend_from_slice(MARCA);
    tudo.extend_from_slice(&(zip.len() as u64).to_le_bytes());
    tudo.extend_from_slice(&aberto.to_le_bytes());
    tudo.extend_from_slice(blake3::hash(&zip).as_bytes());
    fs::write(saida, tudo).map_err(|e| erro("gravar", saida, e))
}

impl Pacote {
    /// O lançador sem o pacote e o ZIP, conferido.
    fn ler(&self) -> Result<(Vec<u8>, Vec<u8>), String> {
        let quebrado = "O instalador está incompleto ou foi alterado. Baixe de novo.";
        let mut tudo = fs::read(&self.exe).map_err(|e| format!("não deu para ler {}: {e}", self.exe.display()))?;
        let mut zip = tudo.split_off(usize::try_from(self.inicio).map_err(|_| quebrado)?);
        zip.truncate(usize::try_from(self.tamanho).map_err(|_| quebrado)?);
        if blake3::hash(&zip).as_bytes() != &self.soma {
            return Err(quebrado.to_owned());
        }
        Ok((tudo, zip))
    }
}

// ------------------------------------------------------------------ onde instalar

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motivo {
    /// Na pasta do jogo, o normal.
    PastaDoJogo,
    /// O jogo está num disco do Windows (NTFS, exFAT), visto do Linux.
    #[cfg_attr(windows, allow(dead_code))]
    DiscoDoWindows,
    /// Não dá para gravar na pasta do jogo.
    SemGravar,
    /// A pessoa escolheu outra pasta.
    Escolhida,
}

/// A pasta do usuário para quando a do jogo não serve.
pub fn pasta_do_usuario() -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Programs").join(curto!())
    }
    #[cfg(not(windows))]
    {
        crate::proton::pasta_da_edicao().join("app")
    }
}

fn da_para_gravar(pasta: &Path) -> bool {
    let teste = pasta.join(format!(".acontese-{}.tmp", std::process::id()));
    let ok = fs::write(&teste, b"ok").is_ok();
    let _ = fs::remove_file(teste);
    ok
}

/// Onde o último instalador pôs o Acontese, se ele ainda estiver lá: instalar de novo atualiza essa cópia, que tem os saves.
/// A que mora na pasta de outra cópia do jogo não conta.
fn instalacao_anterior(jogo: &Path) -> Option<PathBuf> {
    #[cfg(windows)]
    let d = registro::onde()?;
    #[cfg(not(windows))]
    let d = PathBuf::from(fs::read_to_string(crate::proton::pasta_da_edicao().join(crate::proton::ONDE)).ok()?.trim_end_matches('\n'));
    let de_outro_jogo = d != jogo && d.join("MicrosoftGame.Config").is_file();
    (instalado_em(&d) && !de_outro_jogo && da_para_gravar(&d)).then_some(d)
}

pub fn destino_padrao(jogo: &Path) -> (PathBuf, Motivo) {
    if let Some(d) = instalacao_anterior(jogo).filter(|d| d != jogo) {
        return (d, Motivo::Escolhida);
    }
    #[cfg(not(windows))]
    if !crate::proton::em_disco_de_linux(jogo) {
        return (pasta_do_usuario(), Motivo::DiscoDoWindows);
    }
    if da_para_gravar(jogo) { (jogo.to_path_buf(), Motivo::PastaDoJogo) } else { (pasta_do_usuario(), Motivo::SemGravar) }
}

/// Dentro da pasta que a pessoa escolheu, uma só nossa, a não ser que ela já seja a nossa ou a do jogo.
pub fn destino_escolhido(pasta: &Path, jogo: &Path) -> (PathBuf, Motivo) {
    if pasta == jogo {
        return (pasta.to_path_buf(), Motivo::PastaDoJogo);
    }
    // A subpasta do Acontese: a instalação é a pasta de fora.
    if let Some(pai) = pasta.parent()
        && pasta.file_name().is_some_and(|n| n == config::PASTA_BASE)
        && (pai == jogo || pai.join(NOME).is_file())
    {
        return (pai.to_path_buf(), if pai == jogo { Motivo::PastaDoJogo } else { Motivo::Escolhida });
    }
    let nossa = pasta.join(NOME).is_file() || pasta.file_name().is_some_and(|n| n == curto!());
    (if nossa { pasta.to_path_buf() } else { pasta.join(curto!()) }, Motivo::Escolhida)
}

/// Já há um Acontese em `destino`: instalar vira atualizar.
pub fn instalado_em(destino: &Path) -> bool {
    let motor = destino.join(config::PASTA_BASE).join("engine/amd");
    [config::MOTOR, config::MOTOR_ANTIGO].iter().any(|m| motor.join(m).is_file())
}

// ------------------------------------------------------------------ instalar

pub struct Escolhas {
    pub jogo: PathBuf,
    pub destino: PathBuf,
    /// `None`: fica o idioma que já estava.
    pub idioma: Option<String>,
    /// `None`: fica o modo que já estava.
    pub modo: Option<Perfil>,
    /// `None`: fica como estava.
    pub mod_menu: Option<bool>,
    pub atalhos: bool,
}

/// Um caminho do pacote ou da lista só vale se ficar dentro da pasta de instalação.
pub fn dentro(nome: &str) -> bool {
    !nome.is_empty() && !nome.contains([':', '\\']) && Path::new(nome).components().all(|c| matches!(c, Component::Normal(_)))
}

fn erro(verbo: &str, p: &Path, e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::StorageFull {
        return format!("O disco encheu. Libere espaço em {} e tente de novo.", p.display());
    }
    format!("não deu para {verbo} {}: {e}", p.display())
}

fn gravar(p: &Path, dados: &[u8]) -> Result<(), String> {
    if let Some(pai) = p.parent() {
        fs::create_dir_all(pai).map_err(|e| erro("criar", pai, e))?;
    }
    fs::write(p, dados).map_err(|e| erro("gravar", p, e))
}

/// Põe `de` no lugar de `para`. No Windows um executável aberto não é trocado, mas pode mudar de nome.
fn por_no_lugar(de: &Path, para: &Path) -> Result<(), String> {
    if let Some(pai) = para.parent() {
        fs::create_dir_all(pai).map_err(|e| erro("criar", pai, e))?;
    }
    if fs::rename(de, para).is_ok() {
        return Ok(());
    }
    // Sumiu da pasta temporária (um antivírus, por exemplo): o que estava instalado não é mexido.
    if !de.is_file() {
        return Err(format!("não deu para trocar {}: o arquivo novo sumiu. Veja o antivírus e tente de novo.", para.display()));
    }
    let mut velho = para.as_os_str().to_owned();
    velho.push(".velho");
    let _ = fs::remove_file(&velho);
    let _ = fs::rename(para, &velho);
    fs::rename(de, para).map_err(|e| {
        let _ = fs::rename(&velho, para);
        erro("trocar", para, e)
    })?;
    let _ = fs::remove_file(&velho);
    Ok(())
}

fn ler_lista(destino: &Path) -> BTreeSet<String> {
    let texto = fs::read_to_string(destino.join(config::PASTA_BASE).join(LISTA)).unwrap_or_default();
    texto.lines().map(str::to_owned).filter(|l| dentro(l) && !l.contains('=')).collect()
}

/// Se a pessoa editou o `rx580_env.txt`, guarda o dela antes de pôr o novo. Devolve onde ficou.
fn guardar_ajustes(destino: &Path, novo: &Path) -> Option<PathBuf> {
    let atual = fs::read(destino.join(AJUSTES)).ok()?;
    let soma = blake3::hash(&atual).to_hex().to_string();
    let lista = fs::read_to_string(destino.join(config::PASTA_BASE).join(LISTA)).unwrap_or_default();
    let original = lista.lines().find_map(|l| l.strip_prefix(AJUSTES)?.strip_prefix('=')).unwrap_or(AJUSTES_030);
    if soma == original || fs::read(novo).is_ok_and(|n| n == atual) {
        return None;
    }
    let copia = destino.join(config::PASTA_BASE).join("rx580_env.anterior.txt");
    fs::write(&copia, atual).ok().map(|()| copia)
}

/// Abre o pacote numa pasta temporária do mesmo disco e só então troca os arquivos: faltar espaço ou cancelar no meio não
/// estraga o que já estava instalado. Devolve onde ficou o `rx580_env.txt` que a pessoa tinha editado.
fn extrair(p: &Pacote, destino: &Path, progresso: &mut dyn FnMut(u64, u64, &str), cancelar: &AtomicBool) -> Result<Option<PathBuf>, String> {
    progresso(0, 0, "conferindo o instalador…");
    let (lancador, zip) = p.ler()?;
    fs::create_dir_all(destino).map_err(|e| erro("criar", destino, e))?;
    // Dois instaladores abertos usariam a mesma pasta temporária.
    let trava = fs::File::create(destino.join(TRAVA)).map_err(|e| erro("gravar", destino, e))?;
    if matches!(trava.try_lock(), Err(fs::TryLockError::WouldBlock)) {
        return Err("Já há uma instalação em andamento nesta pasta.".to_owned());
    }
    let r = trocar_arquivos(p, destino, (&lancador, &zip), progresso, cancelar);
    drop(trava);
    let _ = fs::remove_file(destino.join(TRAVA));
    r
}

fn trocar_arquivos(
    p: &Pacote,
    destino: &Path,
    (lancador, zip): (&[u8], &[u8]),
    progresso: &mut dyn FnMut(u64, u64, &str),
    cancelar: &AtomicBool,
) -> Result<Option<PathBuf>, String> {
    let temp = destino.join(TEMPORARIA);
    let _ = fs::remove_dir_all(&temp);
    let mut nomes = BTreeSet::new();
    let mut feito = 0;
    let r = setup::para_cada_no_zip(zip, &mut |nome, dados| {
        if cancelar.load(Ordering::Relaxed) {
            return Err("Instalação cancelada.".to_owned());
        }
        if !dentro(&nome) {
            return Err("O instalador está incompleto ou foi alterado. Baixe de novo.".to_owned());
        }
        gravar(&temp.join(&nome), &dados)?;
        feito += dados.len() as u64;
        progresso(feito, p.aberto, "copiando os arquivos…");
        nomes.insert(nome);
        Ok(())
    })
    .and_then(|()| gravar(&temp.join(NOME), lancador));
    if let Err(e) = r {
        let _ = fs::remove_dir_all(&temp);
        return Err(e);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(temp.join(NOME), fs::Permissions::from_mode(0o755));
    }
    nomes.insert(NOME.to_owned());
    progresso(1, 1, "pondo os arquivos no lugar…");
    let mut antiga = ler_lista(destino);
    // A 0.3.0 era um ZIP, sem lista: o motor dela ficaria sobrando ao lado do novo, que tem outro nome.
    antiga.insert(format!("{}/engine/amd/{}", config::PASTA_BASE, config::MOTOR_ANTIGO));
    let guardado = guardar_ajustes(destino, &temp.join(AJUSTES));
    let ajustes = fs::read(temp.join(AJUSTES)).map(|b| format!("{AJUSTES}={}\n", blake3::hash(&b).to_hex())).unwrap_or_default();
    for n in &nomes {
        por_no_lugar(&temp.join(n), &destino.join(n))?;
    }
    let _ = fs::remove_dir_all(&temp);
    for n in antiga.difference(&nomes) {
        let _ = fs::remove_file(destino.join(n));
    }
    let texto: String = nomes.iter().map(|n| format!("{n}\n")).chain([ajustes]).collect();
    gravar(&destino.join(config::PASTA_BASE).join(LISTA), texto.as_bytes())?;
    Ok(guardado)
}

/// Instala ou atualiza. Devolve os avisos do que não impediu a instalação.
pub fn instalar(e: &Escolhas, progresso: &mut dyn FnMut(u64, u64, &str), cancelar: &AtomicBool) -> Result<Vec<String>, String> {
    let p = pacote().ok_or("O instalador está incompleto ou foi alterado. Baixe de novo.")?;
    if launch::game_running() {
        return Err("Feche o jogo antes de instalar.".to_owned());
    }
    if let Some(livre) = sistema::espaco_livre(&e.destino)
        && livre < p.aberto + (200 << 20)
    {
        return Err(format!("O disco encheu. Libere espaço em {} e tente de novo.", e.destino.display()));
    }
    let guardado = extrair(p, &e.destino, progresso, cancelar)?;

    // Daqui em diante, "o lançador" é o que acabou de ser instalado.
    let mut avisos = Vec::new();
    if let Some(g) = guardado {
        avisos.push(format!("O seu rx580_env.txt foi trocado pelo da versão nova. O antigo ficou em {}.", g.display()));
    }
    config::usar_pasta(&e.destino);
    let mut cfg = Launcher::load();
    cfg.game_dir = e.jogo.to_string_lossy().into_owned();
    // O que foi mudado no menu F10 pode ainda não estar no TOML.
    larp_cfg::importar_de_settings(&mut cfg);
    if let Some(i) = &e.idioma {
        cfg.definir_idioma(i);
    }
    if let Some(m) = e.modo {
        profiles::aplicar(&mut cfg, m);
    }
    profiles::conferir(&mut cfg);
    cfg.mod_menu = e.mod_menu.unwrap_or(cfg.mod_menu && mod_instalado());
    // O que já está na pasta é atualizado mesmo desligado: quem o ligasse depois ficaria com o antigo.
    if (cfg.mod_menu || mod_instalado())
        && let Err(m) = instalar_mod(progresso, cancelar)
    {
        cfg.mod_menu &= mod_instalado();
        avisos.push(if mod_instalado() {
            format!("O mod menu não foi atualizado: {m}. O que você já tinha continua.")
        } else {
            format!("O mod menu não foi instalado: {m}. Dá para pôr depois, na página Mods.")
        });
    }
    cfg.wizard_done = true;
    cfg.save()?;
    let _ = larp_cfg::sincronizar_para_larp(&cfg);

    let exe = e.destino.join(NOME);
    if e.atalhos
        && let Err(m) = icone::criar_atalhos(&exe)
    {
        avisos.push(format!("O atalho não foi criado: {m}"));
    }
    #[cfg(windows)]
    if let Err(m) = registro::anotar(&e.destino, p.aberto) {
        avisos.push(m);
    }
    #[cfg(not(windows))]
    let _ = gravar(&crate::proton::pasta_da_edicao().join(crate::proton::ONDE), format!("{}\n", e.destino.display()).as_bytes());
    #[cfg(not(windows))]
    match crate::proton::instalar(progresso, cancelar) {
        Ok(_) => {}
        Err(m) => avisos.push(format!("Falta preparar o Proton: {m}")),
    }
    Ok(avisos)
}

// ------------------------------------------------------------------ mod menu

const MOD_ZIP: &str = "indiano-mod-v2.0-acontese-1.20.0.zip";
const MOD_URL: &str =
    "https://git.gtahub.st/baianoleek2/acontese-amd-legacy/releases/download/v1.20.0/indiano-mod-v2.0-acontese-1.20.0.zip";
/// Os arquivos do mod dentro do ZIP dele e o BLAKE3 de cada um: outro conteúdo não é instalado.
const MOD_ARQUIVOS: [(&str, &str); 3] = [
    ("indiano_mod.dll", "f1b712f37b3d5a2cf240df4c797eca6347612bf3a8ed26eba5847e0cbb33957a"),
    ("indiano.ini", "d157729e77c644101e28263bf987278e2661b5f3f5de340f34fc7c1d3ee0a91d"),
    ("indiano_licencas.txt", "c92a60b5cec28b274bb23c2c090911e398f6906286550183156b14d26a04c7cf"),
];

fn pasta_mods() -> PathBuf {
    config::base_dir().join("engine").join("amd").join("mods")
}

pub fn mod_instalado() -> bool {
    pasta_mods().join(MOD_ARQUIVOS[0].0).is_file()
}

/// Baixa o INDIANO MOD da página do projeto (ou usa o ZIP que estiver ao lado do instalador), confere e põe na pasta `mods`.
pub fn instalar_mod(progresso: &mut dyn FnMut(u64, u64, &str), cancelar: &AtomicBool) -> Result<(), String> {
    // Já está lá, e é este mesmo: atualizar sem internet não pode desligar o mod.
    let em_dia = fs::read(pasta_mods().join(MOD_ARQUIVOS[0].0)).is_ok_and(|d| blake3::hash(&d).to_hex().as_str() == MOD_ARQUIVOS[0].1);
    if em_dia && MOD_ARQUIVOS.iter().all(|(n, _)| pasta_mods().join(n).is_file()) {
        return Ok(());
    }
    // Um ZIP de outra versão ao lado não impede de baixar o certo.
    let ao_lado = std::env::current_exe().ok().and_then(|e| fs::read(e.with_file_name(MOD_ZIP)).ok());
    if ao_lado.is_some_and(|z| por_mod(&z, &pasta_mods()).is_ok()) {
        return Ok(());
    }
    progresso(0, 0, "baixando o mod menu…");
    por_mod(&net::baixar_pequeno(MOD_URL, cancelar)?, &pasta_mods())
}

fn por_mod(zip: &[u8], pasta: &Path) -> Result<(), String> {
    let mut achados = Vec::new();
    for (nome, dados) in setup::ler_zip(zip)? {
        let curto = nome.rsplit('/').next().unwrap_or_default();
        if let Some(&(n, soma)) = MOD_ARQUIVOS.iter().find(|(n, _)| *n == curto) {
            if blake3::hash(&dados).to_hex().as_str() != soma {
                return Err("o arquivo baixado não é o esperado".to_owned());
            }
            achados.push((n, dados));
        }
    }
    if achados.len() != MOD_ARQUIVOS.len() {
        return Err("o arquivo baixado não é o esperado".to_owned());
    }
    for (n, dados) in achados {
        // As teclas que a pessoa trocou no .ini ficam.
        if !n.ends_with(".ini") || !pasta.join(n).exists() {
            gravar(&pasta.join(n), &dados)?;
        }
    }
    Ok(())
}

pub fn remover_mod() -> Result<(), String> {
    let pasta = pasta_mods();
    for n in MOD_ARQUIVOS.iter().map(|(n, _)| *n).chain(["indiano_mod.log"]) {
        let p = pasta.join(n);
        if p.exists() {
            fs::remove_file(&p).map_err(|e| erro("apagar", &p, e))?;
        }
    }
    let _ = fs::remove_dir(pasta);
    Ok(())
}

// ------------------------------------------------------------------ desinstalar

/// O lançador em uso foi posto pelo instalador (quem extraiu um ZIP apaga a pasta à mão).
pub fn da_para_desinstalar() -> bool {
    config::base_dir().join(LISTA).is_file()
}

/// Apaga o que a lista diz que é nosso e o que o jogo refaz sozinho (shaders, registros, Proton). Saves, configurações e a
/// pasta do jogo ficam.
fn apagar_instalacao(destino: &Path) -> Result<(), String> {
    // O launcher primeiro: enquanto ele estiver aberto, o Windows não o apaga, e o resto precisa continuar inteiro para
    // tentar de novo. Quem chamou a desinstalação ainda pode estar fechando.
    let exe = destino.join(NOME);
    for _ in 0..20 {
        if !exe.exists() || fs::remove_file(&exe).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    if exe.exists() {
        return Err(format!("não deu para apagar {}: feche o launcher e tente de novo", exe.display()));
    }
    let base = destino.join(config::PASTA_BASE);
    let lista = ler_lista(destino);
    let mut pastas = BTreeSet::new();
    for n in lista.iter().map(String::as_str).chain([
        concat!(curto!(), "/engine/amd/mods/indiano_mod.dll"),
        concat!(curto!(), "/engine/amd/mods/indiano.ini"),
        concat!(curto!(), "/engine/amd/mods/indiano_licencas.txt"),
        concat!(curto!(), "/engine/amd/mods/indiano_mod.log"),
    ]) {
        let _ = fs::remove_file(destino.join(n));
        pastas.extend(Path::new(n).ancestors().skip(1).filter(|p| !p.as_os_str().is_empty()).map(Path::to_path_buf));
    }
    for d in ["cache", "cache-radv", "logs", "mod-menu"] {
        let _ = fs::remove_dir_all(base.join(d));
    }
    let _ = fs::remove_dir_all(destino.join(TEMPORARIA));
    let _ = fs::remove_file(base.join(LISTA));
    // De dentro para fora; as que ainda têm alguma coisa da pessoa ficam.
    for p in pastas.iter().rev() {
        let _ = fs::remove_dir(destino.join(p));
    }
    let _ = fs::remove_dir(destino);
    Ok(())
}

/// Sem kdialog nem zenity não há como perguntar numa janela.
#[cfg(not(windows))]
pub fn como_desinstalar() -> String {
    format!("Para desinstalar, abra um terminal e rode: \"{}\" --desinstalar --sem-perguntar", config::exe_dir().join(NOME).display())
}

/// `--desinstalar`: pergunta, e no Windows continua numa cópia temporária, porque um programa aberto não se apaga.
pub fn desinstalar(perguntar: bool) -> i32 {
    let destino = config::exe_dir();
    let dados = config::dados_dir();
    if !da_para_desinstalar() {
        crate::message_box("Esta cópia não foi posta pelo instalador. Para remover, guarde a pasta data, que tem os seus saves, e apague a pasta AconteseAMDLegacy.");
        return 1;
    }
    if launch::game_running() {
        crate::message_box("Feche o jogo antes de desinstalar.");
        return 1;
    }
    let texto = format!(
        "Remover o Acontese AMD Legacy de {}?\n\nO jogo não é tocado. Seus saves e configurações ficam em {}.",
        destino.display(),
        dados.display()
    );
    #[cfg(not(windows))]
    if perguntar && !sistema::tem_dialogo() {
        eprintln!("{}", crate::i18n::tr(&como_desinstalar()));
        return 1;
    }
    #[allow(unused_mut)]
    let mut texto = crate::i18n::tr(&texto).to_string();
    // Só o launcher sabe desfazer a correção: avisa antes de ele sumir.
    #[cfg(windows)]
    if perguntar && crate::correcao_win::diagnosticar().feito_por_nos {
        texto.push_str("\n\n");
        texto.push_str(&crate::i18n::tr("A correção da memória da placa continua ligada. Para desfazer, clique em Não e use antes a página Correções."));
    }
    if perguntar && !sistema::confirmar(&texto) {
        return 0;
    }
    #[cfg(windows)]
    {
        let copia = std::env::temp_dir().join(concat!(curto!(), "-desinstalar.exe"));
        let r = std::env::current_exe().and_then(|e| fs::copy(e, &copia)).and_then(|_| {
            let mut c = std::process::Command::new(&copia);
            c.arg("--desinstalar-de").arg(&destino).current_dir(std::env::temp_dir());
            if !perguntar {
                c.arg("--sem-perguntar");
            }
            c.spawn()
        });
        if let Err(e) = r {
            crate::message_box(&format!("não deu para desinstalar: {e}"));
            return 1;
        }
        0
    }
    #[cfg(not(windows))]
    {
        concluir_remocao(&destino, perguntar)
    }
}

/// A remoção em si; `avisar` mostra o resultado numa janela.
pub fn concluir_remocao(destino: &Path, avisar: bool) -> i32 {
    #[cfg(windows)]
    sistema::iniciar_thread();
    if ler_lista(destino).is_empty() {
        if avisar {
            crate::message_box(&format!("não achei a lista de arquivos instalados em {}", destino.display()));
        }
        return 1;
    }
    let r = apagar_instalacao(destino);
    if r.is_ok() {
        icone::remover_atalhos();
        #[cfg(windows)]
        registro::apagar();
        #[cfg(not(windows))]
        crate::proton::remover();
    }
    let ok = r.is_ok();
    if avisar {
        crate::message_box(&r.map_or_else(|e| e, |()| "O Acontese AMD Legacy foi removido. O jogo e os seus saves continuam no lugar.".to_owned()));
    }
    i32::from(!ok)
}

/// "Aplicativos instalados" do Windows, só para este usuário.
#[cfg(windows)]
mod registro {
    use std::path::Path;

    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW};

    const CHAVE: &str = concat!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\", curto!());

    fn largo(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(Some(0)).collect()
    }

    fn por(nome: &str, tipo: u32, dados: &[u8]) -> bool {
        let (c, n) = (largo(CHAVE), largo(nome));
        // SAFETY: textos terminados em zero e dados válidos durante a chamada.
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, c.as_ptr(), n.as_ptr(), tipo, dados.as_ptr().cast(), dados.len() as u32) == 0 }
    }

    pub fn anotar(destino: &Path, bytes: u64) -> Result<(), String> {
        let exe = destino.join(super::NOME).display().to_string();
        let texto = |s: &str| largo(s).iter().flat_map(|u| u.to_le_bytes()).collect::<Vec<u8>>();
        let ok = [
            ("DisplayName", crate::edicao::NOME.to_owned()),
            ("DisplayVersion", env!("CARGO_PKG_VERSION").to_owned()),
            ("Publisher", "Equipe Acontese".to_owned()),
            ("DisplayIcon", exe.clone()),
            ("InstallLocation", destino.display().to_string()),
            ("UninstallString", format!("\"{exe}\" --desinstalar")),
        ]
        .iter()
        .all(|(n, v)| por(n, REG_SZ, &texto(v)))
            && [("EstimatedSize", (bytes >> 10) as u32), ("NoModify", 1), ("NoRepair", 1)].iter().all(|(n, v)| por(n, REG_DWORD, &v.to_le_bytes()));
        if ok { Ok(()) } else { Err("O Acontese não entrou na lista de aplicativos do Windows; para remover, use o launcher.".to_owned()) }
    }

    /// A pasta da última instalação.
    pub fn onde() -> Option<std::path::PathBuf> {
        use std::os::windows::ffi::OsStringExt;
        let (c, n) = (largo(CHAVE), largo("InstallLocation"));
        let mut b = vec![0u16; 4096];
        let mut bytes = (b.len() * 2) as u32;
        // SAFETY: textos terminados em zero; `b` tem `bytes` bytes e vive durante a chamada.
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, c.as_ptr(), n.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), b.as_mut_ptr().cast(), &mut bytes) };
        let fim = b.iter().position(|u| *u == 0)?;
        (r == 0 && fim > 0).then(|| std::ffi::OsString::from_wide(&b[..fim]).into())
    }

    pub fn apagar() {
        let c = largo(CHAVE);
        // SAFETY: texto terminado em zero; a chave é só nossa.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, c.as_ptr()) };
    }
}

// ------------------------------------------------------------------ linha de comando

/// `--instalar <pasta do jogo> [--destino <pasta>] [--idioma <tag>] [--modo <id>] [--mod-menu] [--sem-atalhos]`: sem janela.
pub fn pela_linha_de_comando(args: &[String]) -> i32 {
    let valor = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1));
    let tem = |n: &str| args.iter().any(|a| a == n);
    let Some(jogo) = valor("--instalar") else { return 2 };
    let jogo = setup::ajustar_pasta(Path::new(jogo));
    let st = setup::validar_pasta_jogo(&jogo.to_string_lossy());
    if !st.ok() {
        eprintln!("{}", st.mensagem());
        return 1;
    }
    let destino = match valor("--destino") {
        Some(d) => destino_escolhido(Path::new(d), &jogo).0,
        None => destino_padrao(&jogo).0,
    };
    let modo = valor("--modo").map(|m| Perfil::from_id(m)).filter(|m| *m != Perfil::Custom).or_else(|| (!instalado_em(&destino)).then_some(Perfil::Balanceado));
    let e = Escolhas {
        idioma: valor("--idioma").cloned().or_else(|| (!instalado_em(&destino)).then(|| crate::i18n::do_sistema().to_owned())),
        mod_menu: tem("--mod-menu").then_some(true),
        atalhos: !tem("--sem-atalhos"),
        jogo,
        destino,
        modo,
    };
    sistema::iniciar_thread();
    let mut ultimo = String::new();
    let r = instalar(
        &e,
        &mut |_, _, t| {
            if ultimo != t {
                t.clone_into(&mut ultimo);
                eprintln!("  {t}");
            }
        },
        &AtomicBool::new(false),
    );
    match r {
        Ok(avisos) => {
            eprintln!("instalado em {}", e.destino.display());
            for a in &avisos {
                eprintln!("aviso: {a}");
            }
            0
        }
        Err(m) => {
            eprintln!("ERRO: {m}");
            1
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Um ZIP sem compressão.
    pub(crate) fn zip(arquivos: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut z, mut indice) = (Vec::new(), Vec::new());
        let campos = |nome: &str, d: &[u8]| {
            let mut c = vec![20, 0, 0, 0, 0, 0, 0, 0, 0, 0];
            c.extend(setup::crc32(d).to_le_bytes());
            c.extend((d.len() as u32).to_le_bytes());
            c.extend((d.len() as u32).to_le_bytes());
            c.extend((nome.len() as u16).to_le_bytes());
            c.extend([0, 0]);
            c
        };
        for (nome, d) in arquivos {
            let em = z.len() as u32;
            z.extend(b"PK\x03\x04");
            z.extend(campos(nome, d));
            z.extend(nome.as_bytes());
            z.extend(*d);
            indice.extend(b"PK\x01\x02\x14\x00");
            indice.extend(campos(nome, d));
            indice.extend([0; 10]);
            indice.extend(em.to_le_bytes());
            indice.extend(nome.as_bytes());
        }
        let em = z.len() as u32;
        let n = arquivos.len() as u16;
        z.extend(&indice);
        z.extend(b"PK\x05\x06\0\0\0\0");
        z.extend(n.to_le_bytes());
        z.extend(n.to_le_bytes());
        z.extend((indice.len() as u32).to_le_bytes());
        z.extend(em.to_le_bytes());
        z.extend([0, 0]);
        z
    }

    fn pasta(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("acontese-inst-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn montado(p: &Path, arquivos: &[(&str, &[u8])]) -> Pacote {
        fs::write(p.join("lancador"), b"o programa").unwrap();
        fs::write(p.join("pacote.zip"), zip(arquivos)).unwrap();
        montar(&p.join("lancador"), &p.join("pacote.zip"), &p.join("instalador")).unwrap();
        ler_rodape(&p.join("instalador")).unwrap()
    }

    #[test]
    fn instala_atualiza_e_remove_so_o_que_e_nosso() {
        let p = pasta("ciclo");
        let jogo = p.join("Meu Jogo ção");
        fs::create_dir_all(&jogo).unwrap();
        fs::write(jogo.join("data.rpf"), b"do jogo").unwrap();
        let nada = AtomicBool::new(false);

        let v1 = montado(&p, &[(concat!(curto!(), "/engine/amd/larp.exe"), b"um"), (concat!(curto!(), "/antigo/velho.txt"), b"x"), (AJUSTES, b"A=1")]);
        assert_eq!(extrair(&v1, &jogo, &mut |_, _, _| {}, &nada).unwrap(), None);
        assert!(instalado_em(&jogo));
        assert_eq!(fs::read(jogo.join(NOME)).unwrap(), b"o programa");
        fs::create_dir_all(jogo.join(concat!(curto!(), "/data"))).unwrap();
        fs::write(jogo.join(concat!(curto!(), "/data/save")), b"meu").unwrap();

        // A versão nova troca o motor e tira o que não existe mais.
        let v2 = montado(&p, &[(concat!(curto!(), "/engine/amd/larp.exe"), b"dois"), (AJUSTES, b"A=2")]);
        assert_eq!(extrair(&v2, &jogo, &mut |_, _, _| {}, &nada).unwrap(), None);
        assert_eq!(fs::read(jogo.join(AJUSTES)).unwrap(), b"A=2");

        // O arquivo de ajustes que a pessoa editou não se perde.
        fs::write(jogo.join(AJUSTES), b"A=99").unwrap();
        let copia = extrair(&v2, &jogo, &mut |_, _, _| {}, &nada).unwrap().unwrap();
        assert_eq!((fs::read(copia).unwrap(), fs::read(jogo.join(AJUSTES)).unwrap()), (b"A=99".to_vec(), b"A=2".to_vec()));

        // Outro instalador trabalhando na mesma pasta.
        let outro = fs::File::create(jogo.join(TRAVA)).unwrap();
        outro.lock().unwrap();
        assert!(extrair(&v2, &jogo, &mut |_, _, _| {}, &nada).is_err() && instalado_em(&jogo));
        drop(outro);
        assert_eq!(fs::read(jogo.join(concat!(curto!(), "/engine/amd/larp.exe"))).unwrap(), b"dois");
        assert!(!jogo.join(concat!(curto!(), "/antigo/velho.txt")).exists() && !jogo.join(TEMPORARIA).exists());

        // Por cima da 0.3.0, que não tinha a lista, o motor de nome antigo sai.
        fs::remove_file(jogo.join(curto!()).join(LISTA)).unwrap();
        let v3 = montado(&p, &[(concat!(curto!(), "/engine/amd/AconteseLegacy.exe"), b"tres"), (AJUSTES, b"A=2")]);
        extrair(&v3, &jogo, &mut |_, _, _| {}, &nada).unwrap();
        assert!(!jogo.join(concat!(curto!(), "/engine/amd/larp.exe")).exists() && jogo.join(concat!(curto!(), "/engine/amd/AconteseLegacy.exe")).exists());

        apagar_instalacao(&jogo).unwrap();
        assert!(!jogo.join(NOME).exists() && !jogo.join(concat!(curto!(), "/engine")).exists() && !jogo.join(AJUSTES).exists());
        assert_eq!(fs::read(jogo.join(concat!(curto!(), "/data/save"))).unwrap(), b"meu");
        assert_eq!(fs::read(jogo.join("data.rpf")).unwrap(), b"do jogo");
        let _ = fs::remove_dir_all(&p);
    }

    #[test]
    fn cancelar_ou_pacote_ruim_nao_estraga_a_instalacao() {
        let p = pasta("ruim");
        let d = p.join("destino");
        let v1 = montado(&p, &[(concat!(curto!(), "/engine/amd/larp.exe"), b"um")]);
        extrair(&v1, &d, &mut |_, _, _| {}, &AtomicBool::new(false)).unwrap();
        let intacto = || fs::read(d.join(concat!(curto!(), "/engine/amd/larp.exe"))).unwrap() == b"um" && !d.join(TEMPORARIA).exists();

        let v2 = montado(&p, &[(concat!(curto!(), "/engine/amd/larp.exe"), b"dois")]);
        assert!(extrair(&v2, &d, &mut |_, _, _| {}, &AtomicBool::new(true)).is_err());
        assert!(intacto());

        // Um byte trocado no meio, e o arquivo cortado (download pela metade).
        let mut b = fs::read(p.join("instalador")).unwrap();
        b[60] ^= 1;
        fs::write(p.join("instalador"), &b).unwrap();
        let ruim = ler_rodape(&p.join("instalador")).unwrap();
        assert!(extrair(&ruim, &d, &mut |_, _, _| {}, &AtomicBool::new(false)).is_err());
        assert!(intacto());
        fs::write(p.join("instalador"), &b[..b.len() - 5]).unwrap();
        assert!(ler_rodape(&p.join("instalador")).is_none());
        let _ = fs::remove_dir_all(&p);
    }

    #[test]
    fn caminhos_para_fora_sao_recusados() {
        for ruim in ["", "../x", "a/../../x", "/etc/x", "C:/x", "a\\b", "./x"] {
            assert!(!dentro(ruim), "{ruim}");
        }
        assert!(dentro(concat!(curto!(), "/engine/amd/larp.exe")));
        let p = pasta("fora");
        fs::write(p.join("l"), b"x").unwrap();
        fs::write(p.join("z"), zip(&[("../fora.txt", b"x")])).unwrap();
        assert!(montar(&p.join("l"), &p.join("z"), &p.join("i")).is_err());
        let _ = fs::remove_dir_all(&p);
    }

    #[test]
    fn mod_com_conteudo_diferente_nao_entra() {
        let p = pasta("mod");
        let falso = zip(&[("x/indiano_mod.dll", b"outro"), ("x/indiano.ini", b"outro"), ("x/indiano_licencas.txt", b"outro")]);
        assert!(por_mod(&falso, &p).is_err());
        assert!(por_mod(&zip(&[]), &p).is_err());
        assert_eq!(fs::read_dir(&p).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&p);
    }

    /// `ACONTESE_AJUSTES=<rx580_env.txt da 0.3.0>`: mostra a soma para [`AJUSTES_030`].
    #[test]
    #[ignore]
    fn soma_dos_ajustes() {
        println!("SOMA {}", blake3::hash(&fs::read(std::env::var_os("ACONTESE_AJUSTES").unwrap()).unwrap()).to_hex());
    }

    /// Um arquivo que sumiu da pasta temporária não leva junto o que estava instalado.
    #[test]
    fn trocar_sem_o_arquivo_novo_mantem_o_antigo() {
        let p = pasta("sumiu");
        fs::write(p.join("a"), b"antigo").unwrap();
        assert!(por_no_lugar(&p.join("nao-existe"), &p.join("a")).is_err());
        assert_eq!(fs::read(p.join("a")).unwrap(), b"antigo");
        let _ = fs::remove_dir_all(&p);
    }

    /// `ACONTESE_MOD=<pasta com a DLL e o .ini>`: mostra as somas para [`MOD_ARQUIVOS`].
    #[test]
    #[ignore]
    fn somas_do_mod() {
        let p = PathBuf::from(std::env::var_os("ACONTESE_MOD").unwrap());
        for (n, _) in MOD_ARQUIVOS {
            println!("SOMA {n} {}", blake3::hash(&fs::read(p.join(n)).unwrap()).to_hex());
        }
    }

    #[test]
    fn destino_escolhido_ganha_uma_pasta_nossa() {
        let j = Path::new("/jogos/GTA6");
        assert_eq!(destino_escolhido(j, j), (j.to_path_buf(), Motivo::PastaDoJogo));
        assert_eq!(destino_escolhido(Path::new("/dados"), j).0, Path::new("/dados").join(curto!()));
        assert_eq!(destino_escolhido(Path::new("/dados/AconteseAMDLegacy"), j).0, Path::new("/dados/AconteseAMDLegacy"));
        assert_eq!(destino_escolhido(&j.join(curto!()), j), (j.to_path_buf(), Motivo::PastaDoJogo));
    }
}
