// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! O Proton no Linux: baixar, consertar, preparar e abrir o motor por ele.
//!
//! Tudo fica em [`pasta`]: `proton/`, `umu/` (com o runtime da Valve), `prefixo/`, `mesa/`, `dll/` e `motor/`. A pasta do
//! pacote nunca é alterada (ela pode ser a mesma que o Windows usa). O modelo é o `jogar_linux.sh` que funcionou na RX 580.

use std::ffi::{CString, OsStr};
use std::fs;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::config::{self, Launcher};
use crate::{motor, net, vkd3d};

// ------------------------------------------------------------------ o que se baixa (endereços e SHA-256 fixos)

/// A variante x86_64 da release oficial: o `ntdll.so` e o resto são iguais aos do pacote com que o jogo foi medido.
const PROTON_URL: &str = "https://github.com/CachyOS/proton-cachyos/releases/download/cachyos-11.0-20261204-slr/proton-cachyos-11.0-20261204-slr-x86_64.tar.xz";
const PROTON_SHA: &str = "16c7ce58c51379210e80c6ea90df688b86bcae7bfe3824acf7d558446a2b5cf9";
const PROTON_BYTES: u64 = 349_527_564;

const UMU_URL: &str = "https://github.com/Open-Wine-Components/umu-launcher/releases/download/1.4.3/umu-launcher-1.4.3-zipapp.tar";
const UMU_SHA: &str = "3f8fdc033f547afdb3408ea48ad07194769405148dcfa2b2f945b7fb368a33bb";
const UMU_BYTES: u64 = 430_080;

/// `d3dcompiler_47.dll` redistribuível da Microsoft (`c/Redist/D3D/x64` do pacote NuGet oficial do Windows SDK). O pacote
/// tem 160 MB; só o trecho do zip com a DLL é baixado. A do Wine não compila a luz indireta do motor.
const D3DC_URL: &str = "https://api.nuget.org/v3-flatcontainer/microsoft.windows.sdk.cpp/10.0.26100.9457/microsoft.windows.sdk.cpp.10.0.26100.9457.nupkg";
const D3DC_POSICAO: u64 = 46_155_278;
const D3DC_COMPRIMIDO: u64 = 2_154_325;
const D3DC_BYTES: usize = 4_741_544;
const D3DC_SHA: &str = "1da540a0ddbc54de4142570c8ec4a4566ef610fce72c181efb55a9332c480790";

// ------------------------------------------------------------------ o nosso vkd3d (vem no pacote, em engine/amd)

const D3D12_SHA: &str = "44517ac5801ea2c062b1c937fe3b771383d3e00811097b3eaa93d485caf04964";

const NTDLL: &str = "files/lib/wine/x86_64-unix/ntdll.so";
const NTDLL_ORIGINAL: &str = "b128725e668e1800dfde17a3a8f062c1c07ce4cbb3c8263ffb18d6b933949806";
const NTDLL_CONSERTADO: &str = "c44942c960528695b6cbfc32ae5575f5802eff46fd6569cd1b207a7e9c544ae0";
const VKD3D: &str = "files/lib/wine/vkd3d-proton/x86_64-windows";

/// Muda quando qualquer peça do Proton montado muda: a marca antiga deixa de valer.
const MARCA: &str = "cachyos-11.0-20261204-slr ntdll-c44942c9 vkd3d-e4267652";
const MARCA_ARQ: &str = ".acontese-ok";

/// Espaço para os downloads, o Proton aberto (1,6 GB), o runtime (0,7 GB), o prefixo e uma folga.
const ESPACO_MINIMO: u64 = 5 << 30;
/// Com o Proton já aberto, faltam só o runtime, o prefixo e a folga.
const ESPACO_SEM_PROTON: u64 = 2 << 30;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Estado {
    Pronto,
    Falta(Vec<&'static str>),
}

/// `$XDG_DATA_HOME/AconteseAMDLegacy`, ou `~/.local/share/AconteseAMDLegacy`.
pub fn pasta() -> PathBuf {
    let xdg = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute());
    xdg.unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"))
        .join("AconteseAMDLegacy")
}

/// O que é só desta edição do launcher, dentro de [`pasta`].
pub fn pasta_da_edicao() -> PathBuf {
    if crate::edicao::SUBPASTA.is_empty() { pasta() } else { pasta().join(crate::edicao::SUBPASTA) }
}

/// Outra edição está instalada e usa o mesmo Proton.
fn outra_edicao() -> bool {
    crate::edicao::OUTRAS.iter().any(|e| {
        let onde = fs::read_to_string(pasta().join(e).join(ONDE)).unwrap_or_default();
        !onde.trim().is_empty() && Path::new(onde.trim_end_matches('\n')).is_dir()
    })
}

fn umu_run() -> PathBuf {
    pasta().join("umu/zipapp/umu-run")
}

fn prefixo() -> PathBuf {
    pasta().join("prefixo")
}

fn marcada(dir: &Path) -> bool {
    fs::read_to_string(dir.join(MARCA_ARQ)).is_ok_and(|m| m == MARCA)
}

fn runtime_instalado() -> bool {
    pasta().join("umu/steamrt4/mtree.txt.gz").is_file()
}

/// Rápido: só olha arquivos.
pub fn estado() -> Estado {
    let p = pasta();
    let mut falta = Vec::new();
    for (tem, nome) in [
        (marcada(&p.join("proton")), "Proton"),
        (umu_run().is_file(), "umu-launcher"),
        (p.join("dll/d3dcompiler_47.dll").is_file(), "compilador de shaders da Microsoft"),
        (p.join("dll/d3d12core.dll").is_file(), "vkd3d para a RX 580"),
        (runtime_instalado(), "runtime da Valve"),
        (marcada(&prefixo()) && prefixo().join("drive_c").is_dir(), "prefixo do Windows"),
    ] {
        if !tem {
            falta.push(nome);
        }
    }
    if falta.is_empty() { Estado::Pronto } else { Estado::Falta(falta) }
}

// ------------------------------------------------------------------ discos

#[derive(Clone, Copy)]
struct Disco {
    tipo: u32,
    livre: u64,
    so_leitura: bool,
}

/// `statfs` da glibc em x86_64: `f_type`, `f_bsize`, `f_blocks`, `f_bfree`, `f_bavail`, ..., `f_flags` na 11ª (15 palavras de 8 bytes).
fn disco(caminho: &Path) -> Option<Disco> {
    #[repr(C)]
    struct Statfs([u64; 32]);
    unsafe extern "C" {
        fn statfs(caminho: *const std::ffi::c_char, saida: *mut Statfs) -> i32;
    }
    // Sobe até uma pasta que já exista (a nossa pode não ter sido criada).
    let existente = caminho.ancestors().find(|p| p.exists())?;
    let c = CString::new(existente.as_os_str().as_bytes()).ok()?;
    let mut s = Statfs([0; 32]);
    // SAFETY: `c` termina em NUL e vive durante a chamada; `s` é maior que o `struct statfs` (120 bytes).
    let rc = unsafe { statfs(c.as_ptr(), &mut s) };
    (rc == 0).then(|| Disco { tipo: s.0[0] as u32, livre: s.0[1].saturating_mul(s.0[4]), so_leitura: s.0[10] & 1 != 0 })
}

/// ext2/3/4, btrfs, xfs, f2fs, zfs, bcachefs e eCryptfs (a pasta pessoal criptografada do Mint). NTFS, exFAT e FAT ficam de fora: não têm links nem permissões do Linux.
fn disco_de_linux(tipo: u32) -> bool {
    matches!(tipo, 0xEF53 | 0x9123_683E | 0x5846_5342 | 0xF2F5_2010 | 0x2FC1_2FC1 | 0xCA45_1A4E | 0xF15F)
}

/// Disco cheio não conta como "não dá para gravar": mudar de pasta por isso esconderia os saves.
fn gravavel(pasta: &Path) -> bool {
    use std::io::ErrorKind::{QuotaExceeded, StorageFull};
    let teste = pasta.join(format!(".gravacao-{}.tmp", std::process::id()));
    let ok = fs::write(&teste, b"ok").map_or_else(|e| matches!(e.kind(), StorageFull | QuotaExceeded), |()| true);
    let _ = fs::remove_file(teste);
    ok
}

/// Onde ficam toml, data, cache e logs: a pasta do pacote, como no Windows, se ela estiver num disco de Linux e der para
/// gravar; senão, [`pasta_da_edicao`].
pub fn pasta_dados(pacote: &Path) -> PathBuf {
    // Guarda a resposta de cada pasta: o instalador muda a do lançador no meio do caminho.
    static DADOS: std::sync::Mutex<Vec<(PathBuf, PathBuf)>> = std::sync::Mutex::new(Vec::new());
    let mut dados = DADOS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, d)) = dados.iter().find(|(p, _)| p == pacote) {
        return d.clone();
    }
    let existente = pacote.ancestors().find(|p| p.is_dir()).unwrap_or(pacote);
    let onde = if em_disco_de_linux(pacote) && gravavel(existente) {
        pacote.to_path_buf()
    } else {
        let fora = pasta_da_edicao();
        let _ = fs::create_dir_all(&fora);
        fora
    };
    dados.push((pacote.to_path_buf(), onde.clone()));
    onde
}

pub fn em_disco_de_linux(caminho: &Path) -> bool {
    disco(caminho).is_some_and(|d| disco_de_linux(d.tipo))
}

pub fn livre(caminho: &Path) -> Option<u64> {
    disco(caminho).map(|d| d.livre)
}

/// Apaga o que [`instalar`] baixou e criou. Saves e configurações, que podem estar na mesma pasta, ficam.
pub fn remover() {
    let (casa, nossa) = (pasta(), pasta_da_edicao());
    for d in ["cache", "logs", "mod-menu"] {
        let _ = fs::remove_dir_all(nossa.join(d));
    }
    let _ = fs::remove_file(nossa.join(ONDE));
    if !outra_edicao() {
        for d in ["proton", "proton.parcial", "umu", "prefixo", "dll", "mesa", "motor", "baixados"] {
            let _ = fs::remove_dir_all(casa.join(d));
        }
        for f in ["instalar.lock", "preparar.log", "pacotes.log"] {
            let _ = fs::remove_file(casa.join(f));
        }
    }
    let _ = fs::remove_dir(nossa);
    let _ = fs::remove_dir(casa);
}

// ------------------------------------------------------------------ requisitos

/// Um programa ou driver do sistema de que o jogo precisa e que todo gerenciador de pacotes tem.
#[derive(Debug, PartialEq)]
struct Pacote {
    falta: &'static str,
    /// Os nomes no pacman, no apt, no dnf e no zypper.
    nomes: [&'static str; 4],
}

const PYTHON: Pacote = Pacote { falta: "Falta o Python 3.10 ou mais novo (python3).", nomes: ["python", "python3", "python3", "python3"] };
const CURL: Pacote = Pacote { falta: "Falta o curl (ou o wget).", nomes: ["curl"; 4] };
const TAR: Pacote = Pacote { falta: "Falta o tar ou o xz.", nomes: ["tar xz", "tar xz-utils", "tar xz", "tar xz"] };
const RADV: Pacote = Pacote {
    falta: "Falta o driver Vulkan da AMD (RADV, do Mesa).",
    nomes: ["vulkan-radeon vulkan-icd-loader", "mesa-vulkan-drivers libvulkan1", "mesa-vulkan-drivers vulkan-loader", "libvulkan_radeon libvulkan1"],
};

#[derive(Clone, Copy, Debug)]
enum Gerenciador {
    Pacman,
    Apt,
    Dnf,
    Zypper,
}

impl Gerenciador {
    /// O da distribuição. Nas que não deixam mudar o sistema (Bazzite, Silverblue, SteamOS), nenhum.
    fn do_sistema() -> Option<Self> {
        let imutavel = Path::new("/run/ostree-booted").exists()
            || disco(Path::new("/usr")).is_some_and(|d| d.so_leitura)
            || fs::read_to_string("/etc/os-release").is_ok_and(|t| t.lines().any(|l| l == "ID=steamos"));
        if imutavel {
            return None;
        }
        [(Self::Pacman, "pacman"), (Self::Apt, "apt-get"), (Self::Dnf, "dnf"), (Self::Zypper, "zypper")]
            .into_iter()
            .find_map(|(g, p)| Path::new("/usr/bin").join(p).exists().then_some(g))
    }

    fn nomes(self, pacotes: &[&Pacote]) -> String {
        pacotes.iter().map(|p| p.nomes[self as usize]).collect::<Vec<_>>().join(" ")
    }

    /// Para a pessoa digitar.
    fn a_mao(self, nomes: &str) -> String {
        let comando = ["pacman -S", "apt install", "dnf install", "zypper install"][self as usize];
        format!("No terminal: sudo {comando} {nomes}")
    }

    /// O que roda como administrador. Sem perguntas, e nenhum deles tira um pacote para pôr outro: havendo conflito, desistem.
    fn roteiro(self, nomes: &str) -> String {
        match self {
            // Sem `-y`: renovar a lista sem atualizar o resto pode quebrar outros programas no Arch.
            Self::Pacman => format!("exec pacman -S --needed --noconfirm {nomes}"),
            // Primeiro com a lista que já existe; se ela faltar ou estiver velha, renova e tenta de novo. O apt não espera
            // outro programa terminar de mexer na lista, daí as tentativas.
            Self::Apt => format!(
                "export DEBIAN_FRONTEND=noninteractive NEEDRESTART_SUSPEND=1\n\
                 a() {{ apt-get -y -o DPkg::Lock::Timeout=300 \"$@\"; }}\n\
                 p() {{ a --no-remove --no-install-recommends install {nomes}; }}\n\
                 p && exit\n\
                 for i in 1 2 3 4 5 6; do a update && break; sleep 5; done\n\
                 p"
            ),
            Self::Dnf => format!("exec dnf -y install {nomes}"),
            Self::Zypper => format!("exec zypper --non-interactive install {nomes}"),
        }
    }
}

/// Como resolver à mão a falta destes pacotes.
fn a_mao(pacotes: &[&Pacote]) -> String {
    Gerenciador::do_sistema().map_or_else(
        || format!("Instale pelo gerenciador de pacotes da sua distribuição: {}.", Gerenciador::Apt.nomes(pacotes)),
        |g| g.a_mao(&g.nomes(pacotes)),
    )
}

pub fn no_path(programa: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(programa).is_file()))
}

fn roda_bem(programa: &str, args: &[&str]) -> Option<bool> {
    Command::new(programa).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().ok().map(|s| s.success())
}

/// Se há um RADV de 64 bits: o arquivo que ele deixa para o Vulkan, nas pastas em que o Vulkan procura.
fn radv_do_sistema() -> bool {
    let extras = std::env::var_os("XDG_DATA_DIRS").unwrap_or_default();
    let fixas = ["/usr/share", "/etc", "/usr/local/share", "/run/opengl-driver/share"].map(PathBuf::from);
    fixas.into_iter().chain(std::env::split_paths(&extras)).any(|d| {
        fs::read_dir(d.join("vulkan/icd.d")).is_ok_and(|l| {
            l.flatten().any(|f| {
                let nome = f.file_name().to_string_lossy().into_owned();
                nome.starts_with("radeon_icd") && !nome.contains(".i686") && !nome.contains(".i386")
            })
        })
    })
}

/// Se o jogo tem com que abrir a placa: o RADV do sistema ou, sem ele, o ajustado que vem no pacote.
pub fn tem_radv() -> bool {
    radv_do_sistema() || crate::radv::testar_a_parte(Vec::new()).is_ok_and(|t| t.radv) || crate::radv::basta(&config::Launcher::load())
}

/// O contêiner da Valve precisa criar "user namespaces" sem ser root.
fn tem_userns() -> bool {
    let valor = |p: &str| fs::read_to_string(p).map(|s| s.trim().to_owned()).ok();
    if valor("/proc/sys/user/max_user_namespaces").as_deref() == Some("0")
        || valor("/proc/sys/kernel/unprivileged_userns_clone").as_deref() == Some("0")
    {
        return false;
    }
    // Vale o teste de verdade: o Ubuntu recusa pelo AppArmor mesmo com os valores acima liberados.
    roda_bem("unshare", &["-Ur", "true"]).unwrap_or_else(|| valor("/proc/sys/kernel/apparmor_restrict_unprivileged_userns").as_deref() != Some("1"))
}

/// Diz ao próximo instalador onde está o launcher instalado.
pub const ONDE: &str = "instalado_em.txt";

/// O que falta no sistema, em português.
#[derive(Clone, Debug, Default)]
pub struct Sistema {
    /// O launcher instala, com a senha que o próprio sistema pede: os textos e os nomes dos pacotes.
    pub instalar: Vec<String>,
    pub pacotes: String,
    /// Só a pessoa resolve; diz como.
    pub impede: Vec<String>,
}

fn faltam() -> Vec<&'static Pacote> {
    let mut f = Vec::new();
    if roda_bem("python3", &["-c", "import sys; sys.exit(sys.version_info < (3, 10))"]) != Some(true) {
        f.push(&PYTHON);
    }
    if !no_path("curl") && !no_path("wget") {
        f.push(&CURL);
    }
    if !no_path("tar") || !no_path("xz") {
        f.push(&TAR);
    }
    if !tem_radv() || !crate::radv::tem_vulkan() {
        f.push(&RADV);
    }
    f
}

pub fn conferir_sistema() -> Sistema {
    let mut s = Sistema { impede: impedimentos(), ..Sistema::default() };
    let falta = faltam();
    match Gerenciador::do_sistema().filter(|_| no_path(PKEXEC)) {
        Some(g) => {
            s.instalar = falta.iter().map(|p| p.falta.to_owned()).collect();
            s.pacotes = g.nomes(&falta);
        }
        None => s.impede.extend(falta.iter().map(|p| format!("{} {}", p.falta, a_mao(&[p])))),
    }
    s
}

/// O que nenhum pacote resolve.
fn impedimentos() -> Vec<String> {
    let mut p = Vec::new();
    if !cfg!(target_arch = "x86_64") {
        p.push("Só há suporte a PCs x86_64 (64 bits da Intel ou AMD).".to_owned());
    }
    if !Path::new("/dev/dri/renderD128").exists() && !Path::new("/dev/dri/renderD129").exists() {
        p.push("Nenhuma placa de vídeo acessível em /dev/dri. Confira se o driver amdgpu está carregado.".to_owned());
    }
    if !tem_userns() {
        p.push(
            "O sistema bloqueia \"user namespaces\", que o contêiner da Valve precisa. No Ubuntu: sudo sysctl -w \
             kernel.apparmor_restrict_unprivileged_userns=0 (para manter depois de reiniciar, ponha a linha em \
             /etc/sysctl.d/). Em outras: sudo sysctl -w kernel.unprivileged_userns_clone=1 user.max_user_namespaces=15000."
                .to_owned(),
        );
    }
    let casa = pasta();
    if estado() != Estado::Pronto {
        if let Some(d) = disco(&casa) {
            if !disco_de_linux(d.tipo) {
                p.push(format!("{} precisa ficar num disco de Linux (ext4, btrfs, xfs...), não em NTFS ou pendrive FAT.", casa.display()));
            }
            let minimo = if marcada(&casa.join("proton")) { ESPACO_SEM_PROTON } else { ESPACO_MINIMO };
            if d.livre < minimo {
                p.push(format!(
                    "Pouco espaço em {}: {:.1} GB livres, a preparação precisa de {} GB. Libere espaço e tente de novo.",
                    casa.display(),
                    d.livre as f64 / f64::from(1 << 30),
                    minimo >> 30
                ));
            }
        }
        // Nas telas do instalador o pacote ainda não foi aberto.
        if !marcada(&casa.join("proton")) && crate::instalador::pacote().is_none() {
            for dll in ["d3d12.dll", "d3d12core.dll"] {
                let origem = pacote_amd().join(dll);
                if !origem.is_file() {
                    p.push(format!("A instalação está incompleta: falta {}. Rode o instalador de novo.", origem.display()));
                }
            }
        }
    }
    p
}

/// O programa do sistema que pede a senha de administrador numa janela dele; o launcher nunca a vê.
const PKEXEC: &str = "pkexec";

/// Instala os pacotes com o gerenciador da distribuição.
fn instalar_pacotes(falta: &[&Pacote], g: Gerenciador, pkexec: &Path, progresso: &mut Progresso, cancelar: &AtomicBool) -> Result<(), String> {
    let nomes = g.nomes(falta);
    let registro = pasta().join("pacotes.log");
    let saida = fs::File::create(&registro).map_err(|e| erro("criar", &registro, e))?;
    let copia = saida.try_clone().map_err(|e| erro("abrir", &registro, e))?;
    progresso(0, 0, &format!("instalando {nomes}: confirme na janela de senha do sistema e espere…"));
    let mut filho = Command::new(pkexec)
        .args(["/bin/sh", "-c", &g.roteiro(&nomes)])
        .stdin(Stdio::null())
        .stdout(saida)
        .stderr(copia)
        .spawn()
        .map_err(|e| format!("Não deu para pedir a senha de administrador: {e}. {}", g.a_mao(&nomes)))?;
    let fim = loop {
        if let Some(s) = filho.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        // Antes da senha dá para desistir; depois ele já é do administrador, o sinal é recusado e a instalação termina.
        if cancelar.load(Ordering::Relaxed) && filho.kill().is_ok() {
            let _ = filho.wait();
            return Err("cancelado".to_owned());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    // O pkexec: 126 é a janela fechada; 127, recusa ou nenhuma janela para abrir.
    match fim.code() {
        Some(0) => Ok(()),
        Some(126) => Err(format!("A senha de administrador não foi confirmada, e nada foi instalado. Tente de novo ou instale você. {}", g.a_mao(&nomes))),
        Some(127) => Err(format!("O sistema não abriu a janela de senha, e nada foi instalado. {}", g.a_mao(&nomes))),
        _ => {
            let texto = fs::read(&registro).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
            let ultima = texto.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("sem detalhes").chars().take(200).collect::<String>();
            Err(format!("O gerenciador de pacotes não conseguiu instalar ({ultima}). Atualize o sistema e tente de novo. {}", g.a_mao(&nomes)))
        }
    }
}

pub fn pacote_amd() -> PathBuf {
    config::base_dir().join("engine").join("amd")
}

// ------------------------------------------------------------------ instalar

type Progresso<'a> = dyn FnMut(u64, u64, &str) + 'a;

fn parou(cancelar: &AtomicBool) -> Result<(), String> {
    if cancelar.load(Ordering::Relaxed) { Err("cancelado".to_owned()) } else { Ok(()) }
}

fn erro(o_que: &str, caminho: &Path, e: impl std::fmt::Display) -> String {
    format!("não deu para {o_que} {}: {e}", caminho.display())
}

fn hexa(dados: &[u8]) -> String {
    dados.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha_de(arquivo: &Path, cancelar: &AtomicBool) -> Result<String, String> {
    let mut f = fs::File::open(arquivo).map_err(|e| erro("abrir", arquivo, e))?;
    let mut soma = Sha256::new();
    let mut bloco = vec![0u8; 1 << 20];
    loop {
        parou(cancelar)?;
        let n = f.read(&mut bloco).map_err(|e| erro("ler", arquivo, e))?;
        if n == 0 {
            return Ok(hexa(&soma.finalize()));
        }
        soma.update(&bloco[..n]);
    }
}

/// Grava por um arquivo ao lado e troca de uma vez: nunca fica um arquivo pela metade no nome final.
pub fn gravar(destino: &Path, dados: &[u8]) -> Result<(), String> {
    let novo = destino.with_extension("novo");
    let modo = fs::metadata(destino).map(|m| m.permissions().mode());
    let _ = fs::remove_file(&novo);
    fs::write(&novo, dados).map_err(|e| erro("gravar", &novo, e))?;
    if let Ok(modo) = modo {
        let _ = fs::set_permissions(&novo, fs::Permissions::from_mode(modo));
    }
    fs::rename(&novo, destino).map_err(|e| erro("trocar", destino, e))
}

/// Baixa com retomada e só entrega o arquivo com o SHA-256 certo. Um arquivo estragado é apagado e baixado uma vez do zero.
fn baixar(
    url: &str,
    destino: &Path,
    tamanho: u64,
    sha: &str,
    rotulo: &str,
    progresso: &mut Progresso,
    cancelar: &AtomicBool,
) -> Result<(), String> {
    let parte = destino.with_extension("parte");
    for tentativa in 0..2 {
        parou(cancelar)?;
        let ja = fs::metadata(&parte).map_or(0, |m| m.len());
        if ja > tamanho {
            let _ = fs::remove_file(&parte);
        }
        if ja != tamanho {
            net::baixar(url, &parte, None, &mut |n| progresso(n.min(tamanho), tamanho, rotulo), cancelar)?;
        }
        progresso(tamanho, tamanho, &format!("conferindo {rotulo}"));
        if sha_de(&parte, cancelar)? == sha {
            return fs::rename(&parte, destino).map_err(|e| erro("gravar", destino, e));
        }
        let _ = fs::remove_file(&parte);
        if tentativa == 0 {
            progresso(0, tamanho, &format!("{rotulo}: arquivo estragado, baixando de novo"));
        }
    }
    Err(format!("{rotulo}: o arquivo baixado não confere com o SHA-256 esperado. Confira a internet e tente de novo."))
}

/// Roda um programa esperando e olhando o botão de cancelar.
fn esperar(mut filho: Child, cancelar: &AtomicBool, a_cada: &mut dyn FnMut()) -> Result<bool, String> {
    loop {
        if let Some(st) = filho.try_wait().map_err(|e| e.to_string())? {
            return Ok(st.success());
        }
        if cancelar.load(Ordering::Relaxed) {
            encerrar(&mut filho);
            return Err("cancelado".to_owned());
        }
        a_cada();
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Fecha um programa aberto por [`comando`]. Com `SIGTERM` o umu fecha o contêiner junto; um `SIGKILL` direto deixaria o
/// motor aberto.
pub fn encerrar(filho: &mut Child) {
    let _ = Command::new("kill").arg("-TERM").arg(filho.id().to_string()).status();
    let inicio = Instant::now();
    while inicio.elapsed() < Duration::from_secs(10) {
        if !matches!(filho.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = filho.kill();
    let _ = filho.wait();
}

fn extrair(arquivo: &Path, destino: &Path, tirar_um_nivel: bool, cancelar: &AtomicBool, a_cada: &mut dyn FnMut()) -> Result<(), String> {
    let _ = fs::remove_dir_all(destino);
    fs::create_dir_all(destino).map_err(|e| erro("criar", destino, e))?;
    let mut c = Command::new("tar");
    c.arg("-xf").arg(arquivo).arg("-C").arg(destino);
    if tirar_um_nivel {
        c.arg("--strip-components=1");
    }
    let filho = c.stdin(Stdio::null()).spawn().map_err(|e| format!("não deu para abrir o tar: {e}"))?;
    let r = match esperar(filho, cancelar, a_cada) {
        Ok(true) => return Ok(()),
        Ok(false) => Err(format!("o tar não conseguiu abrir {}", arquivo.display())),
        Err(e) => Err(e),
    };
    let _ = fs::remove_dir_all(destino); // incompleto: só ocuparia espaço
    r
}

/// Troca de página de seção sem a janela gravável do Wine, que perdia escritas e derrubava o jogo. `virtual_map_section`
/// passa a chamar um desvio (numa folga depois de um `jmp`) que tira o bit "committed" (0x20) antes de `map_view`: o lugar
/// fica `PROT_NONE` até o `mmap` da página verdadeira, como no Windows. São os 13 bytes do `conserta_ntdll.py`.
fn consertar_ntdll(b: &mut [u8]) -> Result<(), String> {
    const CHAMADA: usize = 0x792d0;
    const FOLGA: usize = 0x74607;
    const MAP_VIEW: usize = 0x769e0;
    let desconhecido = || "o ntdll.so deste Proton não é o que o conserto conhece: não mexi nele".to_owned();
    if hexa(&Sha256::digest(&*b)) != NTDLL_ORIGINAL {
        return Err(desconhecido());
    }
    let mut desvio = [0x41, 0x83, 0xe0, 0xdf, 0xe9, 0, 0, 0, 0]; // and r8d,~0x20 ; jmp map_view
    desvio[5..].copy_from_slice(&((MAP_VIEW as i64 - (FOLGA + 9) as i64) as i32).to_le_bytes());
    b.get_mut(FOLGA..FOLGA + desvio.len()).ok_or_else(desconhecido)?.copy_from_slice(&desvio);
    let salto = (FOLGA as i64 - (CHAMADA + 5) as i64) as i32;
    b.get_mut(CHAMADA + 1..CHAMADA + 5).ok_or_else(desconhecido)?.copy_from_slice(&salto.to_le_bytes());
    if hexa(&Sha256::digest(&*b)) != NTDLL_CONSERTADO {
        return Err(desconhecido());
    }
    Ok(())
}

fn instalar_proton(progresso: &mut Progresso, cancelar: &AtomicBool) -> Result<(), String> {
    let casa = pasta();
    let (pronto, parcial) = (casa.join("proton"), casa.join("proton.parcial"));
    if marcada(&pronto) {
        return Ok(());
    }
    // As nossas DLLs primeiro: sem elas não adianta baixar 350 MB.
    let ler_nossa = |nome: &str, sha: &str| {
        let origem = pacote_amd().join(nome);
        let dados = fs::read(&origem).map_err(|e| erro("ler", &origem, e))?;
        if hexa(&Sha256::digest(&dados)) != sha {
            return Err(format!("{} não é o que veio na instalação. Rode o instalador de novo.", origem.display()));
        }
        Ok(dados)
    };
    let d3d12 = ler_nossa("d3d12.dll", D3D12_SHA)?;
    // Com a mesma pasta usada nos dois sistemas, o Windows pode ter deixado a variante do RADV no lugar.
    let origem = pacote_amd().join("d3d12core.dll");
    let d3d12core = fs::read(&origem).map_err(|e| erro("ler", &origem, e))?;
    let d3d12core = vkd3d::variante(&d3d12core, false, |b| hexa(&Sha256::digest(b)))?.unwrap_or(d3d12core);

    let pacote = casa.join("baixados/proton.tar.xz");
    if !pacote.is_file() || sha_de(&pacote, cancelar)? != PROTON_SHA {
        baixar(PROTON_URL, &pacote, PROTON_BYTES, PROTON_SHA, "Proton (350 MB)", progresso, cancelar)?;
    }
    extrair(&pacote, &parcial, true, cancelar, &mut || progresso(0, 0, "extraindo o Proton (1,6 GB, leva um ou dois minutos)"))?;

    progresso(0, 0, "aplicando o nosso conserto no Proton");
    let ntdll = parcial.join(NTDLL);
    let mut bytes = fs::read(&ntdll).map_err(|e| erro("ler", &ntdll, e))?;
    consertar_ntdll(&mut bytes)?;
    gravar(&ntdll, &bytes)?;
    let do_proton = parcial.join(VKD3D);
    gravar(&do_proton.join("d3d12.dll"), &d3d12)?;
    gravar(&do_proton.join("d3d12core.dll"), &d3d12core)?;

    // A que aceita as baricêntricas vai ao lado do motor.
    let baric = vkd3d::variante(&d3d12core, true, |b| hexa(&Sha256::digest(b)))?.unwrap_or(d3d12core);
    gravar(&casa.join("dll/d3d12core.dll"), &baric)?;

    fs::write(parcial.join(MARCA_ARQ), MARCA).map_err(|e| erro("gravar em", &parcial, e))?;
    let _ = fs::remove_dir_all(&pronto);
    fs::rename(&parcial, &pronto).map_err(|e| erro("criar", &pronto, e))?;
    let _ = fs::remove_file(pacote);
    Ok(())
}

fn instalar_umu(progresso: &mut Progresso, cancelar: &AtomicBool) -> Result<(), String> {
    if umu_run().is_file() {
        return Ok(());
    }
    let casa = pasta();
    let pacote = casa.join("baixados/umu.tar");
    baixar(UMU_URL, &pacote, UMU_BYTES, UMU_SHA, "umu-launcher", progresso, cancelar)?;
    // O tar traz `umu/umu-run`.
    let parcial = casa.join("umu/zipapp.parcial");
    extrair(&pacote, &parcial, true, cancelar, &mut || {})?;
    let pronto = casa.join("umu/zipapp");
    let _ = fs::remove_dir_all(&pronto);
    fs::rename(&parcial, &pronto).map_err(|e| erro("criar", &pronto, e))?;
    let _ = fs::remove_file(pacote);
    Ok(())
}

fn instalar_d3dcompiler(progresso: &mut Progresso, cancelar: &AtomicBool) -> Result<(), String> {
    let destino = pasta().join("dll/d3dcompiler_47.dll");
    if destino.is_file() && sha_de(&destino, cancelar)? == D3DC_SHA {
        return Ok(());
    }
    let parte = pasta().join("baixados/d3dcompiler.parte");
    let _ = fs::remove_file(&parte);
    // Cabeçalho local do zip (30 bytes, nome e extra) e os dados comprimidos.
    let faixa = (D3DC_POSICAO, D3DC_POSICAO + D3DC_COMPRIMIDO + 511);
    let total = D3DC_COMPRIMIDO + 512;
    net::baixar(D3DC_URL, &parte, Some(faixa), &mut |n| progresso(n.min(total), total, "compilador de shaders da Microsoft"), cancelar)?;
    let zip = fs::read(&parte).map_err(|e| erro("ler", &parte, e))?;
    let dll = abrir_entrada(&zip).filter(|d| hexa(&Sha256::digest(d)) == D3DC_SHA);
    let _ = fs::remove_file(parte);
    gravar(&destino, &dll.ok_or("o compilador de shaders baixado não confere com o SHA-256 esperado. Tente de novo.")?)
}

/// A entrada de zip que começa no início de `zip` (método "deflate"), com o tamanho já conhecido.
fn abrir_entrada(zip: &[u8]) -> Option<Vec<u8>> {
    let curto = |i: usize| Some(usize::from(u16::from_le_bytes([*zip.get(i)?, *zip.get(i + 1)?])));
    if !zip.starts_with(b"PK\x03\x04") {
        return None;
    }
    let inicio = 30 + curto(26)? + curto(28)?;
    let dados = zip.get(inicio..inicio + D3DC_COMPRIMIDO as usize)?;
    let mut saida = vec![0u8; D3DC_BYTES];
    let (lidos, rc) = zlib_rs::decompress_slice(&mut saida, dados, zlib_rs::InflateConfig { window_bits: -15 });
    let inteiro = rc == zlib_rs::ReturnCode::Ok && lidos.len() == D3DC_BYTES;
    inteiro.then_some(saida)
}

/// O umu baixa o runtime da Valve (só na primeira vez) e o Proton cria o prefixo.
fn criar_prefixo(progresso: &mut Progresso, cancelar: &AtomicBool) -> Result<(), String> {
    if marcada(&prefixo()) && runtime_instalado() {
        return Ok(());
    }
    let casa = pasta();
    let registro = casa.join("preparar.log");
    let saida = fs::File::create(&registro).map_err(|e| erro("criar", &registro, e))?;
    let erros = saida.try_clone().map_err(|e| erro("criar", &registro, e))?;
    let _ = fs::remove_file(prefixo().join(MARCA_ARQ));
    let mut c = base_umu(Path::new(""), Path::new("."));
    c.arg("wineboot").arg("-u").stdin(Stdio::null()).stdout(saida).stderr(erros);
    let filho = c.spawn().map_err(|e| format!("não deu para abrir o umu (python3): {e}"))?;
    let rotulo = if runtime_instalado() {
        "criando o prefixo do Windows"
    } else {
        "baixando o runtime da Valve (download grande, só na primeira vez) e criando o prefixo"
    };
    let ok = esperar(filho, cancelar, &mut || progresso(0, 0, rotulo))?;
    // O umu sai com 0 mesmo quando ele próprio falha: vale o que ficou no disco.
    if !ok || !runtime_instalado() || !prefixo().join("drive_c").is_dir() {
        let texto = fs::read(&registro).unwrap_or_default();
        let texto = String::from_utf8_lossy(&texto);
        let fim: Vec<&str> = texto.lines().rev().take(8).collect();
        return Err(format!(
            "não deu para preparar o runtime e o prefixo. Confira a internet e tente de novo. Registro em {}:\n{}",
            registro.display(),
            fim.into_iter().rev().collect::<Vec<_>>().join("\n")
        ));
    }
    fs::write(prefixo().join(MARCA_ARQ), MARCA).map_err(|e| erro("gravar em", &prefixo(), e))
}

/// Baixa, confere, extrai, conserta e cria o prefixo. Retoma de onde parou e não repete o que já está pronto.
pub fn instalar(progresso: &mut dyn FnMut(u64, u64, &str), cancelar: &AtomicBool) -> Result<String, String> {
    let falta = faltam();
    if estado() == Estado::Pronto && falta.is_empty() {
        return Ok("O Proton já está pronto.".to_owned());
    }
    let casa = pasta();
    fs::create_dir_all(&casa).map_err(|e| erro("criar", &casa, e))?;
    // Uma preparação por vez, mesmo com dois launchers abertos. A trava cai sozinha quando o arquivo fecha.
    let caminho_trava = casa.join("instalar.lock");
    let trava = fs::File::create(&caminho_trava).map_err(|e| erro("criar", &caminho_trava, e))?;
    if trava.try_lock().is_err() {
        return Err("Já há outra preparação do Proton em andamento. Espere ela terminar.".to_owned());
    }
    let _ = fs::remove_dir_all(casa.join("proton.parcial"));
    let problemas = impedimentos();
    if !problemas.is_empty() {
        return Err(problemas.join("\n\n"));
    }
    if !falta.is_empty() {
        if let Some(g) = Gerenciador::do_sistema().filter(|_| no_path(PKEXEC)) {
            instalar_pacotes(&falta, g, Path::new(PKEXEC), progresso, cancelar)?;
            parou(cancelar)?;
        }
        let falta = faltam();
        if !falta.is_empty() {
            return Err(format!("{} {}", falta.iter().map(|p| p.falta).collect::<Vec<_>>().join(" "), a_mao(&falta)));
        }
        if estado() == Estado::Pronto {
            return Ok("O que faltava no sistema foi instalado. É só jogar.".to_owned());
        }
    }
    for sub in ["baixados", "dll", "umu", "prefixo", "mesa"] {
        let dir = casa.join(sub);
        fs::create_dir_all(&dir).map_err(|e| erro("criar", &dir, e))?;
    }
    instalar_umu(progresso, cancelar)?;
    instalar_d3dcompiler(progresso, cancelar)?;
    instalar_proton(progresso, cancelar)?;
    criar_prefixo(progresso, cancelar)?;
    let _ = fs::remove_dir(casa.join("baixados"));
    Ok(format!("Proton pronto em {}.", casa.display()))
}

// ------------------------------------------------------------------ abrir

/// Variáveis do usuário que mudariam o Proton, o vkd3d ou o driver: nenhuma é herdada.
const PREFIXOS_LIMPOS: [&str; 10] =
    ["LARP_", "VKD3D_", "DXVK_", "PROTON_", "RADV_", "MESA_", "WINE", "UMU_", "PRESSURE_VESSEL_", "STEAM_COMPAT_"];

/// `VKD3D_CONFIG` é decidido por quem chama (`rx580_env.txt`); aqui só se acrescenta `no_descriptor_heap`, sem o qual o RADV
/// cai no shader "clear" da luz indireta. Por isso um `sh` entre o lançador e o umu.
/// O primeiro argumento é a pasta de onde rodar (`.` = a de quem chamou). `ACONTESE_MARCA` é um arquivo que existe
/// só enquanto o jogo está aberto, mesmo com o lançador fechado, e guarda em que vez o PC foi ligado: se sobrar de outra vez,
/// o PC parou no meio da partida (`radv::parou_no_meio`). Não conseguir gravá-lo não impede o jogo.
const ENVOLTORIO: &str = r#"cd "$1" || exit; shift
if [ -n "$ACONTESE_MARCA" ] && cat /proc/sys/kernel/random/boot_id 2>/dev/null > "$ACONTESE_MARCA"; then
    ( trap 'rm -f "$ACONTESE_MARCA"; exit' TERM HUP INT
    while kill -0 $$ 2>/dev/null; do sleep 1; done
    rm -f "$ACONTESE_MARCA" ) </dev/null >/dev/null 2>&1 &
fi
case ",$VKD3D_CONFIG," in *,no_descriptor_heap,*) ;; *) VKD3D_CONFIG="${VKD3D_CONFIG:+$VKD3D_CONFIG,}no_descriptor_heap" ;; esac
export VKD3D_CONFIG
exec python3 -I "$@""#;

/// `umu-run` com o Proton, o prefixo e o runtime nossos; `instalacao` é a pasta do executável que vai rodar.
fn base_umu(instalacao: &Path, pasta_de_trabalho: &Path) -> Command {
    let casa = pasta();
    let mut c = Command::new("sh");
    c.arg("-c").arg(ENVOLTORIO).arg("sh").arg(pasta_de_trabalho).arg(umu_run());
    for (k, _) in std::env::vars_os() {
        let nome = k.to_string_lossy();
        if PREFIXOS_LIMPOS.iter().any(|p| nome.starts_with(p)) {
            c.env_remove(&k);
        }
    }
    c.env("PROTONPATH", casa.join("proton"))
        .env("WINEPREFIX", prefixo())
        .env("GAMEID", "umu-default")
        .env("UMU_FOLDERS_PATH", &casa)
        .env("STEAM_COMPAT_INSTALL_PATH", instalacao)
        .env("PROTON_FSR4_UPGRADE", "0") // senão o Proton baixa o FSR 4, que não serve na RX 580
        .env("PROTON_USE_XALIA", "0"); // programa auxiliar do Proton que abriria junto com o jogo
    // Não troca o runtime sozinho depois de instalado.
    if runtime_instalado() {
        c.env("UMU_RUNTIME_UPDATE", "0");
    }
    c
}

/// Os discos do Windows montados (o `/proc/mounts` troca espaços por `\040`).
fn discos_windows() -> Vec<PathBuf> {
    let montagens = fs::read_to_string("/proc/mounts").unwrap_or_default();
    montagens.lines().filter_map(disco_windows_da_linha).collect()
}

fn disco_windows_da_linha(linha: &str) -> Option<PathBuf> {
    let mut campos = linha.split(' ').skip(1);
    let (ponto, tipo) = (campos.next()?, campos.next()?);
    matches!(tipo, "ntfs" | "ntfs3" | "fuseblk" | "exfat")
        .then(|| PathBuf::from(ponto.replace("\\040", " ").replace("\\011", "\t").replace("\\134", "\\")))
}

/// O que o contêiner enxerga só para leitura e para gravar. O jogo entra só para leitura; o que precisa de gravação dentro
/// dele (dados e cache) entra à parte.
fn montagens(jogo: &Path, pacote: &Path, motor_dir: &Path, gravar: &[PathBuf], discos: Vec<PathBuf>) -> (Vec<PathBuf>, Vec<PathBuf>) {
    // Uma pasta que seja o jogo (ou o contenha) não pode ser liberada inteira para gravação.
    let rw: Vec<PathBuf> =
        gravar.iter().filter(|p| !p.as_os_str().is_empty() && (jogo.as_os_str().is_empty() || !jogo.starts_with(p))).cloned().collect();
    let mut ro: Vec<PathBuf> = Vec::new();
    for p in [jogo, pacote, motor_dir].into_iter().map(Path::to_path_buf).chain(discos) {
        if !p.as_os_str().is_empty() && !rw.contains(&p) && !ro.contains(&p) {
            ro.push(p);
        }
    }
    (ro, rw)
}

fn lista(caminhos: &[PathBuf]) -> Result<std::ffi::OsString, String> {
    if let Some(p) = caminhos.iter().find(|p| p.as_os_str().as_bytes().contains(&b':')) {
        return Err(format!("o Proton não aceita \":\" no caminho: {}", p.display()));
    }
    Ok(caminhos.iter().map(|p| p.as_os_str()).collect::<Vec<_>>().join(OsStr::new(":")))
}

/// A pasta de onde o motor roda no Linux: atalhos para tudo da pasta dele no pacote, mais o `d3d12core.dll` da RX 580 e o
/// compilador da Microsoft ao lado do executável. Assim o pacote não muda (o Windows usa o mesmo).
fn montar_motor(origem: &Path, destino: &Path, dll: &Path) -> Result<(), String> {
    const NOSSAS: [&str; 2] = ["d3d12core.dll", "d3dcompiler_47.dll"];
    fs::create_dir_all(destino).map_err(|e| erro("criar", destino, e))?;
    let nossa = |nome: &OsStr| NOSSAS.iter().any(|n| nome.to_string_lossy().eq_ignore_ascii_case(n));
    // Atalhos de um motor anterior que este não tem.
    for f in fs::read_dir(destino).map_err(|e| erro("ler", destino, e))?.flatten() {
        if f.file_type().is_ok_and(|t| t.is_symlink()) && !origem.join(f.file_name()).exists() {
            let _ = fs::remove_file(f.path());
        }
    }
    for f in fs::read_dir(origem).map_err(|e| erro("ler", origem, e))?.flatten() {
        if nossa(&f.file_name()) {
            continue;
        }
        let atalho = destino.join(f.file_name());
        if fs::read_link(&atalho).is_ok_and(|alvo| alvo == f.path()) {
            continue;
        }
        let _ = fs::remove_file(&atalho);
        symlink(f.path(), &atalho).map_err(|e| erro("criar o atalho", &atalho, e))?;
    }
    for nome in NOSSAS {
        let (de, para) = (dll.join(nome), destino.join(nome));
        let dados = fs::read(&de).map_err(|e| erro("ler", &de, e))?;
        if fs::read(&para).ok().as_ref() != Some(&dados) {
            gravar(&para, &dados)?;
        }
    }
    Ok(())
}

/// `umu-run` com o ambiente que funcionou na RX 580; quem chama acrescenta os argumentos do motor e as variáveis `LARP_*`.
pub fn comando(cfg: &Launcher, engine: &Path) -> Result<Command, String> {
    if let Estado::Falta(o_que) = estado() {
        return Err(format!("O Proton ainda não foi preparado. Falta: {}.", o_que.join(", ")));
    }
    let casa = pasta();
    let (Some(origem), Some(nome)) = (engine.parent(), engine.file_name()) else {
        return Err(format!("caminho do motor inválido: {}", engine.display()));
    };
    let motor_dir = casa.join("motor");
    montar_motor(origem, &motor_dir, &casa.join("dll"))?;

    let (dados, cache, logs) = (cfg.data_path(), cfg.cache_path(), cfg.logs_path());
    for dir in [&dados, &cache, &logs] {
        fs::create_dir_all(dir).map_err(|e| erro("criar", dir, e))?;
    }
    let base = config::base_dir();
    let mut gravaveis = vec![casa.clone(), dados, cache, logs];
    if config::dados_dir() == base {
        gravaveis.push(base.clone());
    }
    let jogo = Path::new(cfg.game_dir.trim());
    let (ro, rw) = montagens(jogo, &base, origem, &gravaveis, discos_windows());
    // O contêiner libera para gravação a pasta de onde se roda: com o pacote na própria pasta do jogo, roda-se de outra.
    let de_onde = if !jogo.as_os_str().is_empty() && jogo.starts_with(&base) { &motor_dir } else { Path::new(".") };

    let mut c = base_umu(&motor_dir, de_onde);
    c.arg(motor::caminho(&motor_dir.join(nome)))
        .env("PRESSURE_VESSEL_FILESYSTEMS_RO", lista(&ro)?)
        .env("PRESSURE_VESSEL_FILESYSTEMS_RW", lista(&rw)?)
        .env("MESA_SHADER_CACHE_DIR", casa.join("mesa"))
        .env("MESA_SHADER_CACHE_MAX_SIZE", "8G")
        .env_remove("ACONTESE_MARCA");
    if crate::radv::em_uso(cfg) {
        c.env("ACONTESE_MARCA", crate::radv::marca());
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GERENCIADORES: [Gerenciador; 4] = [Gerenciador::Pacman, Gerenciador::Apt, Gerenciador::Dnf, Gerenciador::Zypper];

    #[test]
    fn a_instalacao_dos_pacotes_e_so_isso() {
        for g in GERENCIADORES {
            let nomes = g.nomes(&[&PYTHON, &CURL, &TAR, &RADV]);
            assert!(nomes.contains("curl") && nomes.contains("vulkan"), "{nomes}");
            // Vão para um shell de administrador: nada além de nomes de pacote.
            assert!(nomes.chars().all(|c| c.is_ascii_alphanumeric() || " -_".contains(c)), "{nomes}");
            let r = g.roteiro(&nomes);
            assert!(r.contains(&nomes) && ["remov", "-Sy", "upgrade", "erasing", "--force"].iter().all(|p| !r.replace("--no-remove", "").contains(p)), "{r}");
            assert_eq!(roda_bem("sh", &["-n", "-c", &r]), Some(true), "{r}");
            assert!(g.a_mao(&nomes).starts_with("No terminal: sudo "));
        }
    }

    #[test]
    fn a_senha_recusada_e_o_erro_do_gerenciador_sao_explicados() {
        let dir = std::env::temp_dir().join(format!("acontese-pkexec-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let _ = fs::create_dir_all(pasta());
        let falso = |nome: &str, corpo: &str| {
            let p = dir.join(nome);
            fs::write(&p, format!("#!/bin/sh\n{corpo}\n")).unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
            p
        };
        let roda = |p: &Path, cancelar: bool| instalar_pacotes(&[&RADV], Gerenciador::Apt, p, &mut |_, _, _| {}, &AtomicBool::new(cancelar));
        assert_eq!(roda(&falso("ok", "[ \"$1 $2\" = '/bin/sh -c' ] || exit 9"), false), Ok(()));
        assert!(roda(&falso("nao", "exit 126"), false).unwrap_err().contains("não foi confirmada"));
        assert!(roda(&falso("sem", "exit 127"), false).unwrap_err().contains("sudo apt install mesa-vulkan-drivers"));
        assert!(roda(&falso("erro", "echo 'E: sem rede' >&2; echo; exit 100"), false).unwrap_err().contains("(E: sem rede)"));
        assert_eq!(roda(&falso("espera", "exec sleep 20"), true), Err("cancelado".to_owned()));
        assert!(roda(&dir.join("inexistente"), false).unwrap_err().contains("No terminal"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn jogo_so_para_leitura_e_dados_dentro_dele_gravaveis() {
        let p = PathBuf::from;
        // Pacote extraído na própria pasta do jogo.
        let gravar = [p("/j/data"), p("/j"), p("/casa")];
        let (ro, rw) = montagens(Path::new("/j"), Path::new("/j"), Path::new("/j/engine"), &gravar, vec![p("/mnt/win")]);
        assert_eq!(ro, [p("/j"), p("/j/engine"), p("/mnt/win")]);
        assert_eq!(rw, [p("/j/data"), p("/casa")]);
        // Pacote num disco do Windows: nada dele fica gravável.
        let (ro, rw) = montagens(Path::new("/w/jogo"), Path::new("/w/pacote"), Path::new("/w/pacote/engine"), &[p("/casa")], vec![p("/w")]);
        assert_eq!(ro, [p("/w/jogo"), p("/w/pacote"), p("/w/pacote/engine"), p("/w")]);
        assert_eq!(rw, [p("/casa")]);
        assert!(lista(&[p("/a:b")]).is_err());
        assert_eq!(lista(&[p("/a"), p("/b c")]).unwrap(), "/a:/b c");
    }

    #[test]
    fn envoltorio_acrescenta_no_descriptor_heap_sem_repetir() {
        for (antes, depois) in [
            ("", "no_descriptor_heap"),
            ("no_staggered_submit", "no_staggered_submit,no_descriptor_heap"),
            ("no_descriptor_heap,x", "no_descriptor_heap,x"),
        ] {
            let mut c = Command::new("sh");
            c.args(["-c", ENVOLTORIO, "sh", ".", "-c", "import os; print(os.environ['VKD3D_CONFIG'])"]);
            let saida = c.env("VKD3D_CONFIG", antes).output().unwrap();
            assert_eq!(String::from_utf8_lossy(&saida.stdout).trim(), depois);
        }
    }

    #[test]
    fn marca_existe_so_com_o_jogo_aberto() {
        let marca = std::env::temp_dir().join(format!("acontese-marca-{}", std::process::id()));
        let mut c = Command::new("sh");
        c.args(["-c", ENVOLTORIO, "sh", ".", "-c", "import time; time.sleep(1)"]).env("ACONTESE_MARCA", &marca);
        let mut filho = c.spawn().unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(fs::read_to_string(&marca).ok(), fs::read_to_string(crate::radv::VEZ_LIGADO).ok(), "a marca não apareceu com o jogo aberto");
        assert!(filho.wait().unwrap().success());
        let inicio = Instant::now();
        while marca.exists() && inicio.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!marca.exists(), "a marca sobrou depois de o jogo fechar");
        // Sem poder gravar a marca, o jogo abre assim mesmo.
        let mut c = Command::new("sh");
        c.args(["-c", ENVOLTORIO, "sh", ".", "-c", "print(7)"]).env("ACONTESE_MARCA", marca.join("nao/existe"));
        assert_eq!(String::from_utf8_lossy(&c.output().unwrap().stdout).trim(), "7");
    }

    #[test]
    fn so_disco_do_windows_entra_na_lista() {
        assert_eq!(disco_windows_da_linha("/dev/sda1 /run/media/u/Meu\\040HD ntfs3 rw 0 0"), Some(PathBuf::from("/run/media/u/Meu HD")));
        assert_eq!(disco_windows_da_linha("/dev/sdb4 /home btrfs rw 0 0"), None);
    }

    #[test]
    fn statfs_le_o_disco_de_verdade() {
        let d = disco(Path::new("/proc/nao-existe")).unwrap();
        assert_eq!(d.tipo, 0x9fa0); // procfs
        assert!(!disco_de_linux(d.tipo));
        assert!(disco(Path::new("/tmp")).unwrap().livre > 0);
    }

    #[test]
    fn conserto_recusa_ntdll_desconhecido() {
        let mut outro = vec![0u8; 0x80000];
        assert!(consertar_ntdll(&mut outro).unwrap_err().contains("não mexi"));
        assert!(outro.iter().all(|&b| b == 0));
    }

    #[test]
    fn motor_montado_sem_tocar_na_origem() {
        let raiz = std::env::temp_dir().join(format!("acontese-motor-{}", std::process::id()));
        let _ = fs::remove_dir_all(&raiz);
        let (origem, destino, dll) = (raiz.join("o"), raiz.join("d"), raiz.join("dll"));
        fs::create_dir_all(origem.join("fsr")).unwrap();
        fs::create_dir_all(&dll).unwrap();
        for (p, t) in [(origem.join("larp.exe"), "motor"), (origem.join("d3d12core.dll"), "do windows")] {
            fs::write(p, t).unwrap();
        }
        for n in ["d3d12core.dll", "d3dcompiler_47.dll"] {
            fs::write(dll.join(n), "nossa").unwrap();
        }
        montar_motor(&origem, &destino, &dll).unwrap();
        montar_motor(&origem, &destino, &dll).unwrap();
        assert_eq!(fs::read_to_string(destino.join("larp.exe")).unwrap(), "motor");
        assert_eq!(fs::read_to_string(destino.join("d3d12core.dll")).unwrap(), "nossa");
        assert_eq!(fs::read_to_string(origem.join("d3d12core.dll")).unwrap(), "do windows");
        assert!(destino.join("fsr").is_dir());
        fs::remove_file(origem.join("larp.exe")).unwrap();
        montar_motor(&origem, &destino, &dll).unwrap();
        assert!(fs::symlink_metadata(destino.join("larp.exe")).is_err());
        let _ = fs::remove_dir_all(raiz);
    }
}
