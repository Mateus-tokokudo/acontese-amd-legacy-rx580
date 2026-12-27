// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Assistente de configuração 1-clique: descoberta e validação da pasta do
//! jogo por seu manifesto local,
//! download/validação de NVIDIA Streamline/DLSS e Microsoft D3D12 Agility SDK,
//! configuração UAC do NVIDIA Shader Heap (`larp.exe nv-profile`), preparo de
//! pipelines (`LARP_PRELOAD=1`) e pacote de suporte (`larp.exe zip-logs`).

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, SyncSender};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::config::Launcher;
use crate::{motor, net, nvidia};

pub const STREAMLINE_URL: &str =
    "https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip";
pub const D3D12_URL: &str =
    "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg";
pub const D3D12_FALLBACK_URL: &str =
    "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.614.1/microsoft.direct3d.d3d12.1.614.1.nupkg";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PastaJogoStatus {
    NaoInformada,
    ManifestoInvalido(PathBuf),
    FaltaTtdb(PathBuf),
    Valida(PathBuf),
}

impl PastaJogoStatus {
    pub fn ok(&self) -> bool {
        matches!(self, PastaJogoStatus::Valida(_))
    }

    pub fn mensagem(&self) -> String {
        match self {
            PastaJogoStatus::NaoInformada => "Selecione a pasta da instalação do jogo".to_owned(),
            PastaJogoStatus::ManifestoInvalido(p) => {
                format!("Não encontrei um manifesto MicrosoftGame.Config com executável válido em {}", p.display())
            }
            PastaJogoStatus::FaltaTtdb(p) => format!(
                "Falta data\\ttdb\\graphics\\ttdb_graphics.ttpf em {}",
                p.display()
            ),
            PastaJogoStatus::Valida(p) => format!("Pasta do jogo validada: {}", p.display()),
        }
    }
}

pub fn validar_pasta_jogo(dir: &str) -> PastaJogoStatus {
    let trimmed = dir.trim();
    if trimmed.is_empty() {
        return PastaJogoStatus::NaoInformada;
    }
    let root = PathBuf::from(trimmed);
    if crate::instalacao::detectar(trimmed).is_none() {
        return PastaJogoStatus::ManifestoInvalido(root);
    }
    let ttdb = root
        .join("data")
        .join("ttdb")
        .join("graphics")
        .join("ttdb_graphics.ttpf");
    if !ttdb.is_file() {
        return PastaJogoStatus::FaltaTtdb(root);
    }
    PastaJogoStatus::Valida(root)
}

/// Abre pronto quando o pacote foi extraído na pasta do jogo: acha a instalação ao lado do lançador e, com o motor no
/// lugar, dispensa o assistente. Uma pasta já escolhida só muda se não servir mais e o jogo estiver ao lado.
pub fn preparar_primeiro_uso(cfg: &mut Launcher) -> bool {
    if validar_pasta_jogo(&cfg.game_dir).ok() {
        return false;
    }
    let exe_dir = crate::config::exe_dir();
    let achada = if validar_pasta_jogo(&exe_dir.to_string_lossy()).ok() {
        Some(exe_dir.clone())
    } else if cfg.game_dir.trim().is_empty() {
        descobrir_pasta_jogo()
    } else {
        None
    };
    let Some(pasta) = achada else { return false };
    let ao_lado = pasta == exe_dir;
    cfg.game_dir = pasta.to_string_lossy().into_owned();
    if ao_lado && (Launcher::engine_amd_padrao().is_file() || Launcher::engine_nvidia_padrao().is_file()) {
        cfg.wizard_done = true;
    }
    true
}

/// Procura automaticamente a pasta do jogo ao lado do launcher ou em locais comuns.
pub fn descobrir_pasta_jogo() -> Option<PathBuf> {
    let exe_dir = crate::config::exe_dir();
    let mut candidatos = vec![exe_dir.clone()];
    if let Some(p) = exe_dir.parent() {
        candidatos.push(p.to_path_buf());
        if let Some(pp) = p.parent() {
            candidatos.push(pp.to_path_buf());
        }
    }
    candidatos.extend(lugares_comuns());
    for c in candidatos {
        if validar_pasta_jogo(&c.to_string_lossy()).ok() {
            return Some(c);
        }
    }
    None
}

/// A pasta do jogo a partir da que a pessoa escolheu: ela mesma, uma de cima ou uma de dentro (até dois níveis).
pub fn ajustar_pasta(escolhida: &Path) -> PathBuf {
    let ok = |p: &Path| validar_pasta_jogo(&p.to_string_lossy()).ok();
    if let Some(p) = escolhida.ancestors().take(3).find(|p| ok(p)) {
        return p.to_path_buf();
    }
    varrer(&[escolhida.to_path_buf()], 2, Duration::from_secs(3), &AtomicBool::new(false)).unwrap_or_else(|| escolhida.to_path_buf())
}

/// Procura o jogo nos lugares comuns e, se não achar, em todos os discos, começando pelas pastas com nome de jogo.
pub fn procurar_jogo(limite: Duration, parar: &AtomicBool) -> Option<PathBuf> {
    let ao_lado = std::env::current_exe().ok().and_then(|e| e.parent().map(ajustar_pasta));
    ao_lado
        .filter(|p| validar_pasta_jogo(&p.to_string_lossy()).ok())
        .or_else(descobrir_pasta_jogo)
        .or_else(|| varrer(&discos(), 6, limite, parar))
}

#[cfg(windows)]
fn discos() -> Vec<PathBuf> {
    (b'C'..=b'Z').map(|l| PathBuf::from(format!("{}:\\", l as char))).filter(|d| d.is_dir()).collect()
}

fn varrer(raizes: &[PathBuf], niveis: u32, limite: Duration, parar: &AtomicBool) -> Option<PathBuf> {
    let mut achada = None;
    andar(raizes, niveis, &[], limite, parar, &mut |caminho, nome, _| {
        if nome != "microsoftgame.config" {
            return Passo::Entrar;
        }
        let pasta = caminho.parent().unwrap_or(caminho);
        if !validar_pasta_jogo(&pasta.to_string_lossy()).ok() {
            return Passo::Pular;
        }
        achada = Some(pasta.to_path_buf());
        Passo::Parar
    });
    achada
}

/// Visita as pastas de todos os discos até `niveis` abaixo da raiz; `achou` diz se a pasta já é a procurada.
pub fn andar_nos_discos(niveis: u32, limite: Duration, parar: &AtomicBool, achou: &mut dyn FnMut(&Path) -> bool) {
    const PORTS: [&str; 8] = ["acontese", "larp", "victory", "vodka", "darner", "scenova", "data", "save"];
    andar(&discos(), niveis, &PORTS, limite, parar, &mut |caminho, _, pasta| if pasta && achou(caminho) { Passo::Pular } else { Passo::Entrar });
}

/// As pastas em que os programas guardam dados, inclusive as do Windows vistas pelo Linux e as do Wine.
#[cfg(windows)]
pub fn pastas_de_programas() -> Vec<PathBuf> {
    let var = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let local = var("LOCALAPPDATA");
    [local.clone(), local.map(|l| l.join("Programs")), var("APPDATA")].into_iter().flatten().collect()
}

#[cfg(not(windows))]
pub fn pastas_de_programas() -> Vec<PathBuf> {
    let casa = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let mut pastas: Vec<PathBuf> = [".local/share", ".cache", ".config"].map(|p| casa.join(p)).to_vec();
    let mut usuarios: Vec<PathBuf> = discos().iter().map(|d| d.join("Users")).collect();
    usuarios.push(casa.join(".wine/drive_c/users"));
    usuarios.extend(subpastas(&casa.join(".local/share/Steam/steamapps/compatdata")).iter().map(|p| p.join("pfx/drive_c/users")));
    for u in usuarios.iter().flat_map(|u| subpastas(u)) {
        pastas.extend(["AppData/Local", "AppData/Local/Programs", "AppData/Roaming"].map(|p| u.join(p)));
    }
    pastas
}

enum Passo {
    Entrar,
    Pular,
    Parar,
}

/// Percorre as pastas, da mais promissora para a menos: cada nível custa 2 e um nome conhecido desconta 3. `visita`
/// recebe o caminho, o nome em minúsculas e se é pasta.
fn andar(
    raizes: &[PathBuf],
    niveis: u32,
    conhecidas: &[&str],
    limite: Duration,
    parar: &AtomicBool,
    visita: &mut dyn FnMut(&Path, &str, bool) -> Passo,
) {
    const PROMISSORES: [&str; 9] = ["gta", "grand theft", "game", "jogo", "xbox", "download", "users", "desktop", "documents"];
    const FORA: [&str; 13] = [
        "windows", "program files", "program files (x86)", "programdata", "appdata", "system volume information", "recovery",
        "node_modules", "steamapps", "proc", "sys", "windowsapps", "temp",
    ];
    let fim = Instant::now() + limite;
    let mut fila: BinaryHeap<Reverse<(u32, u32, PathBuf)>> = raizes.iter().map(|r| Reverse((10, 0, r.clone()))).collect();
    while let Some(Reverse((custo, nivel, pasta))) = fila.pop() {
        if Instant::now() > fim || parar.load(Ordering::Relaxed) {
            return;
        }
        let Ok(lista) = std::fs::read_dir(&pasta) else { continue };
        for e in lista.flatten() {
            let nome = e.file_name().to_string_lossy().to_lowercase();
            let Ok(tipo) = e.file_type() else { continue };
            match visita(&e.path(), &nome, tipo.is_dir()) {
                Passo::Entrar => {}
                Passo::Pular => continue,
                Passo::Parar => return,
            }
            if tipo.is_dir() && nivel < niveis && !nome.starts_with(['.', '$']) && !FORA.contains(&nome.as_str()) {
                let desconto = if PROMISSORES.iter().chain(conhecidas).any(|p| nome.contains(p)) { 3 } else { 0 };
                fila.push(Reverse((custo + 2 - desconto.min(custo + 2), nivel + 1, e.path())));
            }
        }
    }
}

/// Onde o jogo costuma estar em cada disco.
#[cfg(windows)]
fn lugares_comuns() -> Vec<PathBuf> {
    let mut lugares = Vec::new();
    for letter in b'C'..=b'Z' {
        let drive = format!("{}:\\", letter as char);
        let d = Path::new(&drive);
        if !d.exists() {
            continue;
        }
        for sub in [
            "GTA6",
            "GTA VI",
            "Games\\GTA6",
            "Games\\GTA VI",
            "Jogos\\GTA6",
            "Jogos\\GTA VI",
        ] {
            lugares.push(d.join(sub));
        }
    }
    lugares
}

/// Onde o jogo costuma estar: `~/Jogos`, `~/Games` e os discos montados (inclusive os do Windows). Só um nível de pastas.
#[cfg(not(windows))]
fn lugares_comuns() -> Vec<PathBuf> {
    lugares_em(&discos())
}

#[cfg(not(windows))]
fn discos() -> Vec<PathBuf> {
    let casa = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let mut raizes = vec![casa];
    let usuario = std::env::var("USER").unwrap_or_default();
    for montagem in [format!("/run/media/{usuario}"), format!("/media/{usuario}"), "/media".to_owned(), "/mnt".to_owned()] {
        raizes.extend(subpastas(Path::new(&montagem)));
    }
    raizes
}

#[cfg(not(windows))]
fn subpastas(pasta: &Path) -> Vec<PathBuf> {
    let Ok(lista) = std::fs::read_dir(pasta) else { return Vec::new() };
    let mut pastas: Vec<PathBuf> = lista.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    pastas.sort();
    pastas
}

#[cfg(not(windows))]
fn lugares_em(raizes: &[PathBuf]) -> Vec<PathBuf> {
    let mut lugares = Vec::new();
    for raiz in raizes {
        lugares.push(raiz.clone());
        for sub in ["GTA6", "GTA VI", "Games", "Jogos"] {
            lugares.push(raiz.join(sub));
        }
        for sub in ["Games", "Jogos"] {
            lugares.extend(subpastas(&raiz.join(sub)));
        }
        // Num disco do Windows o jogo pode ter ficado nos Downloads de alguém.
        for usuario in subpastas(&raiz.join("Users")) {
            lugares.extend(["GTA6", "GTA VI"].map(|s| usuario.join("Downloads").join(s)));
        }
    }
    lugares
}

/// O que já foi preparado para a placa.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CacheStatus {
    /// A preparação terminou nesta versão do lançador e com este driver.
    pub prontos: bool,
    pub shaders_count: usize,
    pub pipelines_count: usize,
    pub size_mb: u64,
}

/// Na pasta de cache, escrito quando a preparação termina: a versão do lançador, o driver, e o que havia no cache.
const PRONTOS: &str = "shaders_prontos.txt";

/// Lê só a marca, e não os milhares de arquivos do cache: isto roda a cada poucos segundos.
pub fn status_cache_shaders(cache_dir: &Path, driver: &str) -> CacheStatus {
    let Ok(texto) = std::fs::read_to_string(cache_dir.join(PRONTOS)) else { return CacheStatus::default() };
    let mut linhas = texto.lines();
    // Outra versão pode trazer outro motor, e outro driver recusa o que o anterior compilou.
    let versao = linhas.next() == Some(env!("CARGO_PKG_VERSION"));
    let mesmo_driver = linhas.next().is_some_and(|d| driver.is_empty() || d == driver);
    let mut n = linhas.next().unwrap_or("").split(' ').map(|n| n.parse().unwrap_or(0));
    let mut proximo = || n.next().unwrap_or(0u64);
    CacheStatus {
        prontos: versao && mesmo_driver,
        shaders_count: proximo() as usize,
        pipelines_count: proximo() as usize,
        size_mb: proximo(),
    }
}

/// Anota que a preparação terminou.
pub fn marcar_prontos(cache_dir: &Path, driver: &str) {
    let ((s, sb), (p, pb)) = (contar(&cache_dir.join("shaders")), contar(&cache_dir.join("pipelines")));
    let texto = format!("{}\n{driver}\n{s} {p} {}\n", env!("CARGO_PKG_VERSION"), (sb + pb) >> 20);
    let _ = std::fs::write(cache_dir.join(PRONTOS), texto);
}

/// O mesmo para uma partida: o motor também prepara no menu quando a pessoa vai direto no Jogar. Só vale se o cache ainda
/// está lá: o registro da última partida sobra quando alguém apaga a pasta.
pub fn marcar_prontos_pela_partida(cache_dir: &Path, driver: &str) -> bool {
    let tem = contar(&cache_dir.join("pipelines")).0 >= 100;
    if tem {
        marcar_prontos(cache_dir, driver);
    }
    tem
}

/// Quantos arquivos há em `pasta` e nas pastas de dentro (o motor separa por forma de shader e por driver), e os bytes.
fn contar(pasta: &Path) -> (usize, u64) {
    let (mut total, mut fila) = ((0, 0), vec![pasta.to_owned()]);
    while let Some(d) = fila.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            match e.metadata() {
                Ok(m) if m.is_dir() => fila.push(e.path()),
                Ok(m) => total = (total.0 + 1, total.1 + m.len()),
                Err(_) => {}
            }
        }
    }
    total
}

/// Onde o motor guarda as listas de pipelines, com a forma de shader do `rx580_env.txt` (`LARP_MESH_VS=2`).
const LISTAS_DO_MOTOR: &str = "pipelines/piloto-controle-v1";
const DESENHADOS: &str = "drawn-pipelines.txt";

/// Junta à lista do motor os pipelines que o jogo desenha, vistos nos nossos testes. O jogo cria mais de 80 mil e não
/// diz quais usa: sem a lista, numa instalação nova o motor só prepara os gráficos na hora de desenhar, e o jogo trava.
pub fn completar_lista_de_pipelines(cache_dir: &Path) {
    completar_lista(&crate::config::base_dir().join("pipelines_do_jogo.txt"), &cache_dir.join(LISTAS_DO_MOTOR));
}

fn completar_lista(nossos: &Path, pasta: &Path) {
    let Ok(nossos) = std::fs::read_to_string(nossos) else { return };
    let destino = pasta.join(DESENHADOS);
    let mut texto = match std::fs::read_to_string(&destino) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(_) => return,
    };
    let ja: std::collections::HashSet<String> = texto.lines().map(|l| l.trim().to_owned()).collect();
    let faltam: Vec<&str> = nossos.lines().map(str::trim).filter(|l| !l.is_empty() && !ja.contains(*l)).collect();
    if faltam.is_empty() {
        return;
    }
    if !texto.is_empty() && !texto.ends_with('\n') {
        texto.push('\n');
    }
    texto.push_str(&faltam.join("\n"));
    texto.push('\n');
    // Inteira ou nada: uma lista pela metade faria o motor esquecer o que a pessoa já jogou.
    let novo = pasta.join("drawn-pipelines.novo");
    if std::fs::create_dir_all(pasta).is_ok() && std::fs::write(&novo, texto).is_ok() {
        let _ = std::fs::rename(&novo, &destino);
    }
}

#[cfg(not(windows))]
pub fn aplicar_nv_profile_uac(_engine: &Path, _mb: u32) -> Result<(), String> {
    Err("o perfil da NVIDIA só existe no Windows".to_owned())
}

#[cfg(windows)]
pub fn aplicar_nv_profile_uac(engine: &Path, mb: u32) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    if !engine.is_file() {
        return Err(format!("motor não encontrado em {}", engine.display()));
    }
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = engine.as_os_str().encode_wide().chain(Some(0)).collect();
    let params_str = format!("nv-profile --mb {mb}");
    let params: Vec<u16> = params_str.encode_utf16().chain(Some(0)).collect();
    let dir: Vec<u16> = engine
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();

    // SAFETY: strings NUL-terminated vivem durante ShellExecuteW.
    let rc = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            dir.as_ptr(),
            SW_HIDE,
        )
    } as isize;
    if rc <= 32 {
        return Err("elevação UAC cancelada ou recusada pelo Windows".to_owned());
    }
    // Aguarda brevemente o processo elevado aplicar o perfil no driver.
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(250));
        if matches!(
            crate::hardware::consultar_nv_profile(engine),
            crate::hardware::ShaderHeapStatus::Configurado(v) if v == mb
        ) {
            return Ok(());
        }
    }
    Ok(())
}

/// Abre o jogo com `LARP_PRELOAD=1`: o motor prepara os shaders no menu e fecha sozinho. `progress` recebe quantos já
/// estão prontos.
pub fn executar_preload(
    cfg: &Launcher,
    vendor: crate::hardware::GpuVendor,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(usize),
) -> Result<(), String> {
    let exe = crate::instalacao::detectar(&cfg.game_dir)
        .ok_or("selecione uma instalação do jogo com manifesto válido")?
        .executavel;
    if !exe.is_file() {
        return Err("pasta do jogo inválida para pré-carregar shaders".to_owned());
    }
    let engine = cfg.engine_path_for(vendor);
    if !engine.is_file() {
        return Err(format!("motor não encontrado em {}", engine.display()));
    }
    let _ = std::fs::create_dir_all(cfg.cache_path());
    let _ = std::fs::create_dir_all(cfg.data_path());
    let _ = std::fs::create_dir_all(cfg.logs_path());
    // As mesmas opções do Jogar: os pipelines dependem também da resolução e do upscaler.
    crate::launch::preparar_driver(cfg, &cfg.engine_dir_for(vendor))?;
    crate::larp_cfg::sincronizar_para_larp(cfg)?;
    completar_lista_de_pipelines(&cfg.cache_path());

    let mut cmd = motor::comando(cfg, &engine)?;
    cmd.arg("run")
        .arg(motor::caminho(&exe))
        .arg("--execute")
        .arg("--console")
        .arg(if cfg.console == "series-s" { "series-s" } else { "series-x" })
        // O mesmo ambiente do Jogar: as formas de shader fazem parte da chave do cache.
        .current_dir(crate::config::base_dir())
        .envs(crate::launch::env_vars_para_execucao(
            cfg,
            &cfg.engine_dir_for(vendor),
            &cfg.cache_path(),
            &cfg.data_path(),
            &cfg.logs_path(),
        ))
        .env("LARP_PRELOAD", "1")
        .env("LARP_PRELOAD_THREADS", &cfg.preload_threads)
        // Sem limite: passado o limite do Jogar, o jogo seguiria para o menu e nunca fecharia.
        .env("LARP_MENU_HOLD_MAX_S", "0")
        .env("LARP_NO_ADVISOR", "1")
        // Só os shaders: nenhum mod entra na preparação.
        .env("LARP_NO_MODS", "1")
        .env("LARP_TRAINER", "0")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let child = cmd.spawn().map_err(|e| format!("falha ao iniciar preload: {e}"))?;
    let logs_dir = cfg.logs_path();
    let log = std::fs::create_dir_all(&logs_dir)
        .and_then(|()| std::fs::File::create(logs_dir.join("preload.log")))
        .ok();
    let pipelines = cfg.cache_path().join("pipelines");
    acompanhar_preload(child, cancel, log, &mut || progress(contar(&pipelines).0))
}

fn drenar_pipe(pipe: impl Read, tx: SyncSender<Vec<u8>>) {
    let mut reader = BufReader::new(pipe);
    loop {
        let mut line = Vec::new();
        match reader.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                if tx.send(line).is_err() {
                    break;
                }
            }
        }
    }
}

/// O que o motor escreve quando a preparação termina, e quando não consegue gravar o que preparou (disco cheio).
const TERMINOU: &str = "pipelines: preload done";
pub const SEM_GRAVAR: &str = "pipeline blobs: an entry was not written";

fn acompanhar_preload(
    mut child: Child,
    cancel: &AtomicBool,
    mut log: Option<std::fs::File>,
    a_cada_segundo: &mut dyn FnMut(),
) -> Result<(), String> {
    let (tx, rx) = mpsc::sync_channel(128);
    let stderr = child.stderr.take().expect("stderr redirecionado");
    let stdout = child.stdout.take().expect("stdout redirecionado");
    let tx_out = tx.clone();
    std::thread::spawn(move || drenar_pipe(stdout, tx_out));
    std::thread::spawn(move || drenar_pipe(stderr, tx));
    let intervalo = Duration::from_millis(50);
    let (mut terminou, mut sem_gravar) = (false, false);
    let mut ultimo: Option<Instant> = None;
    let status = loop {
        if ultimo.is_none_or(|u| u.elapsed() >= Duration::from_secs(1)) {
            a_cada_segundo();
            ultimo = Some(Instant::now());
        }
        if cancel.load(Ordering::Relaxed) {
            #[cfg(windows)]
            {
                let _ = child.kill();
                let _ = child.wait();
            }
            // Pelo Proton, matar só o umu deixaria o motor aberto.
            #[cfg(not(windows))]
            crate::proton::encerrar(&mut child);
            return Err("pré-carregamento cancelado pelo usuário".to_owned());
        }
        match rx.recv_timeout(intervalo) {
            Ok(bytes) => {
                if let Some(f) = log.as_mut() && f.write_all(&bytes).is_err() {
                    log = None;
                }
                let linha = String::from_utf8_lossy(&bytes);
                terminou |= linha.contains(TERMINOU);
                sem_gravar |= linha.contains(SEM_GRAVAR);
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                if let Some(status) = child.try_wait().map_err(|e| format!("erro aguardando preload: {e}"))? {
                    break status;
                }
                std::thread::sleep(intervalo);
            }
        }
    };
    // Só vale a palavra do motor: fechar a janela do jogo no meio também termina com código 0.
    if sem_gravar {
        Err("Uma parte dos shaders não pôde ser gravada. Veja se há espaço no disco e clique de novo.".to_owned())
    } else if terminou {
        Ok(())
    } else {
        Err(format!("A preparação parou antes do fim (código {}). O que ficou pronto não se perde: é só clicar de novo.", status.code().unwrap_or(-1)))
    }
}

#[cfg(all(test, not(windows)))]
mod lugares_tests {
    use super::*;

    #[test]
    fn acha_o_jogo_so_um_nivel_abaixo() {
        let raiz = std::env::temp_dir().join(format!("acontese-lugares-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        for d in ["Jogos/qualquer/fundo", "Users/fulano/Downloads"] {
            std::fs::create_dir_all(raiz.join(d)).unwrap();
        }
        let lugares = lugares_em(std::slice::from_ref(&raiz));
        for d in ["Jogos/qualquer", "GTA6", "Users/fulano/Downloads/GTA6"] {
            assert!(lugares.contains(&raiz.join(d)), "{d}");
        }
        assert!(!lugares.contains(&raiz.join("Jogos/qualquer/fundo")));
        let _ = std::fs::remove_dir_all(raiz);
    }
}

#[cfg(test)]
mod preload_tests {
    use super::*;

    fn pasta(nome: &str) -> PathBuf {
        let r = std::env::temp_dir().join(format!("acontese-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        r
    }

    #[test]
    fn marca_o_que_foi_preparado_nas_pastas_do_motor() {
        let c = pasta("prontos");
        assert_eq!(status_cache_shaders(&c, "d1"), CacheStatus::default());
        for f in ["shaders/piloto-controle-v1/00/a.dxil", "pipelines/piloto-controle-v1/blobs-1/00/a", "pipelines/piloto-controle-v1/blobs-1/01/b"] {
            std::fs::create_dir_all(c.join(f).parent().unwrap()).unwrap();
            std::fs::write(c.join(f), vec![0; 1 << 20]).unwrap();
        }
        // Os arquivos sozinhos não dizem que terminou.
        assert!(!status_cache_shaders(&c, "d1").prontos);
        marcar_prontos(&c, "d1");
        assert_eq!(status_cache_shaders(&c, "d1"), CacheStatus { prontos: true, shaders_count: 1, pipelines_count: 2, size_mb: 3 });
        // Sem saber o driver, vale a marca; com outro, prepara de novo.
        assert!(status_cache_shaders(&c, "").prontos);
        assert!(!status_cache_shaders(&c, "d2").prontos);
        // Pelo registro da partida, só com o cache no lugar.
        assert!(!marcar_prontos_pela_partida(&c, "d2") && !status_cache_shaders(&c, "d2").prontos);
        for n in 0..100 {
            std::fs::write(c.join(format!("pipelines/piloto-controle-v1/blobs-1/00/{n}")), "x").unwrap();
        }
        assert!(marcar_prontos_pela_partida(&c, "d2") && status_cache_shaders(&c, "d2").prontos);
        let _ = std::fs::remove_dir_all(c);
    }

    #[test]
    fn completa_a_lista_do_motor_sem_perder_a_da_pessoa() {
        let r = pasta("lista");
        let (nossos, motor) = (r.join("nossos.txt"), r.join("cache/pipelines"));
        completar_lista(&nossos, &motor);
        assert!(!motor.exists());
        std::fs::write(&nossos, "aa\r\nbb\r\n").unwrap();
        completar_lista(&nossos, &motor);
        let ler = || std::fs::read_to_string(motor.join(DESENHADOS)).unwrap();
        assert_eq!(ler(), "aa\nbb\n");
        std::fs::write(motor.join(DESENHADOS), "cc\nbb").unwrap();
        completar_lista(&nossos, &motor);
        assert_eq!(ler(), "cc\nbb\naa\n");
        completar_lista(&nossos, &motor);
        assert_eq!(ler(), "cc\nbb\naa\n");
        // A lista do pacote: um identificador de 32 dígitos por linha, sem repetir. O repositório público não a traz.
        let pacote = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../pacote/pipelines_do_jogo.txt")).unwrap_or_default();
        assert!(pacote.lines().all(|l| l.trim().len() == 32 && l.trim().bytes().all(|b| b.is_ascii_hexdigit())));
        assert_eq!(pacote.lines().collect::<std::collections::HashSet<_>>().len(), pacote.lines().count());
        let _ = std::fs::remove_dir_all(r);
    }

    /// Só a palavra do motor diz que terminou; a janela fechada no meio sai com código 0.
    #[test]
    #[cfg(not(windows))]
    fn so_termina_quando_o_motor_diz() {
        let rodar = |script: &str| {
            let child = std::process::Command::new("sh").args(["-c", script]).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
            let mut vezes = 0;
            let r = acompanhar_preload(child, &AtomicBool::new(false), None, &mut || vezes += 1);
            assert!(vezes > 0);
            r
        };
        assert!(rodar("echo 'INFO pipelines: preload done, leaving made=9' >&2").is_ok());
        assert!(rodar("echo 'pipelines: every queued one is made'; exit 0").is_err());
        assert!(rodar("echo 'WARN pipeline blobs: an entry was not written error=x'; echo 'pipelines: preload done'").is_err());
    }

    #[test]
    #[cfg(windows)]
    fn drena_os_dois_pipes_ate_o_motor_dizer_que_terminou() {
        let mut cmd = std::process::Command::new("powershell.exe");
        cmd
            .args(["-NoProfile", "-NonInteractive", "-Command",
                "[Console]::Error.WriteLine(('e' * 98304)); [Console]::Out.WriteLine(('o' * 98304)); \
                 [Console]::Error.WriteLine('pipelines: preload done')"])
            .stdout(Stdio::piped()).stderr(Stdio::piped());
        let child = crate::sistema::sem_janela(&mut cmd).spawn().unwrap();
        acompanhar_preload(child, &AtomicBool::new(false), None, &mut || {}).unwrap();
    }
}

pub fn exportar_zip_logs(cfg: &Launcher, vendor: crate::hardware::GpuVendor) -> Result<PathBuf, String> {
    let engine = cfg.engine_path_for(vendor);
    if !engine.is_file() {
        return Err(format!("motor não encontrado em {}", engine.display()));
    }
    let out = motor::comando(cfg, &engine)?
        .arg("zip-logs")
        .current_dir(crate::config::base_dir())
        .env("LARP_DATA_DIR", motor::caminho(&cfg.data_path()))
        .env("LARP_CACHE_DIR", motor::caminho(&cfg.cache_path()))
        .output()
        .map_err(|e| format!("falha ao rodar larp zip-logs: {e}"))?;
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if !out.status.success() {
        return Err(format!("zip-logs falhou: {}", combined.trim()));
    }
    // Procura o arquivo .zip mais recente em logs\
    let logs_dir = cfg.logs_path();
    let newest = std::fs::read_dir(&logs_dir)
        .ok()
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|ext| ext == "zip"))
        .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
        .map(|e| e.path());
    newest.ok_or_else(|| "pacote de logs criado, verifique a pasta logs\\".to_owned())
}

// --- Utilitários ZIP + CRC32 + Downloads Oficiais (Streamline & Agility SDK) ---

struct Entry {
    name: String,
    method: u16,
    crc: u32,
    csize: u64,
    usize: u64,
    offset: u64,
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

pub fn crc32(data: &[u8]) -> u32 {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (i, slot) in t.iter_mut().enumerate() {
            let mut c = i as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *slot = c;
        }
        t
    });
    !data.iter().fold(!0u32, |c, &b| table[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8))
}

pub fn ler_zip(zip: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut arquivos = Vec::new();
    para_cada_no_zip(zip, &mut |nome, dados| {
        arquivos.push((nome, dados));
        Ok(())
    })?;
    Ok(arquivos)
}

/// Entrega a `f` cada arquivo do ZIP, já aberto e conferido, um de cada vez.
pub fn para_cada_no_zip(zip: &[u8], f: &mut dyn FnMut(String, Vec<u8>) -> Result<(), String>) -> Result<(), String> {
    para_alguns_no_zip(zip, &mut |_, _| true, f)
}

/// O mesmo, só para os arquivos que `querer` aceita pelo nome e pelo tamanho; os outros nem são abertos.
pub fn para_alguns_no_zip(
    zip: &[u8],
    querer: &mut dyn FnMut(&str, usize) -> bool,
    f: &mut dyn FnMut(String, Vec<u8>) -> Result<(), String>,
) -> Result<(), String> {
    let u16_em = |b: &[u8], i: usize| b.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]]));
    let u32_em = |b: &[u8], i: usize| b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]));
    let quebrado = || "zip quebrado".to_owned();
    let fim = zip.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or("zip sem índice")?;
    let n = u16_em(zip, fim + 10).ok_or_else(quebrado)? as usize;
    let tamanho = u32_em(zip, fim + 12).ok_or_else(quebrado)? as usize;
    let inicio = u32_em(zip, fim + 16).ok_or_else(quebrado)? as usize;
    let cd = zip.get(inicio..inicio + tamanho).ok_or_else(quebrado)?;
    let mut p = 0usize;
    for _ in 0..n {
        if cd.get(p..p + 4) != Some(b"PK\x01\x02") {
            return Err("índice do zip inesperado".to_owned());
        }
        let campo16 = |i: usize| u16_em(cd, p + i).ok_or_else(quebrado);
        let campo32 = |i: usize| u32_em(cd, p + i).ok_or_else(quebrado);
        let (metodo, crc, comprimido, tamanho) = (campo16(10)?, campo32(16)?, campo32(20)? as usize, campo32(24)? as usize);
        let (nlen, elen, clen) = (campo16(28)? as usize, campo16(30)? as usize, campo16(32)? as usize);
        let local = campo32(42)? as usize;
        let nome = String::from_utf8_lossy(cd.get(p + 46..p + 46 + nlen).ok_or_else(quebrado)?).replace('\\', "/");
        p += 46 + nlen + elen + clen;
        if nome.ends_with('/') || !querer(&nome, tamanho) {
            continue;
        }
        let cabecalho = zip.get(local..local + 30).ok_or_else(quebrado)?;
        if &cabecalho[..4] != b"PK\x03\x04" {
            return Err(format!("cabeçalho local inesperado em {nome}"));
        }
        let dados_em = local + 30 + u16_em(cabecalho, 26).ok_or_else(quebrado)? as usize + u16_em(cabecalho, 28).ok_or_else(quebrado)? as usize;
        let bruto = zip.get(dados_em..dados_em + comprimido).ok_or_else(quebrado)?;
        let dados = match metodo {
            0 => bruto.to_vec(),
            8 => {
                let mut saida = vec![0u8; tamanho];
                let (lidos, rc) = zlib_rs::decompress_slice(&mut saida, bruto, zlib_rs::InflateConfig { window_bits: -15 });
                if rc != zlib_rs::ReturnCode::Ok || lidos.len() != tamanho {
                    return Err(format!("{nome}: não descompactou ({rc:?})"));
                }
                saida
            }
            m => return Err(format!("{nome}: método {m} não suportado")),
        };
        if dados.len() != tamanho || crc32(&dados) != crc {
            return Err(format!("{nome}: tamanho ou CRC32 não batem"));
        }
        f(nome, dados)?;
    }
    Ok(())
}

fn index(url: &str, total: u64) -> Result<Vec<Entry>, String> {
    let tail_from = total.saturating_sub(65_536);
    let tail = net::range(url, tail_from, total - 1, &mut |_| {})?;
    let i = tail.windows(4).rposition(|w| w == b"PK\x05\x06").ok_or("fim do índice do zip não encontrado")?;
    let (n, cd_size, cd_off) = (u16_at(&tail, i + 10), u32_at(&tail, i + 12), u32_at(&tail, i + 16));
    if cd_size == u32::MAX || cd_off == u32::MAX {
        return Err("zip64 não esperado".to_owned());
    }
    let cd = net::range(url, u64::from(cd_off), u64::from(cd_off) + u64::from(cd_size) - 1, &mut |_| {})?;
    let mut entries = Vec::new();
    let mut p = 0usize;
    for _ in 0..n {
        if cd.get(p..p + 4) != Some(b"PK\x01\x02") {
            return Err("índice do zip inesperado".to_owned());
        }
        let (nlen, elen, clen) = (u16_at(&cd, p + 28) as usize, u16_at(&cd, p + 30) as usize, u16_at(&cd, p + 32) as usize);
        entries.push(Entry {
            method: u16_at(&cd, p + 10),
            crc: u32_at(&cd, p + 16),
            csize: u64::from(u32_at(&cd, p + 20)),
            usize: u64::from(u32_at(&cd, p + 24)),
            offset: u64::from(u32_at(&cd, p + 42)),
            name: String::from_utf8_lossy(&cd[p + 46..p + 46 + nlen]).into_owned(),
        });
        p += 46 + nlen + elen + clen;
    }
    Ok(entries)
}

fn baixar_arquivos_zip(
    url: &str,
    chosen: &[(&Entry, String)],
    staging: &Path,
    progress: &mut dyn FnMut(u64, u64, &str),
) -> Result<u64, String> {
    let all: u64 = chosen.iter().map(|(e, _)| e.csize).sum();
    let _ = std::fs::remove_dir_all(staging);
    std::fs::create_dir_all(staging).map_err(|e| format!("não deu para criar {}: {e}", staging.display()))?;
    let mut done = 0u64;
    for (e, name) in chosen {
        let file = e.name.rsplit('/').next().unwrap_or(&e.name);
        let text = format!("baixando {name}");
        let header = net::range(url, e.offset, e.offset + 29, &mut |_| {})?;
        if &header[..4] != b"PK\x03\x04" {
            return Err(format!("cabeçalho local inesperado em {}", e.name));
        }
        let start = e.offset + 30 + u64::from(u16_at(&header, 26)) + u64::from(u16_at(&header, 28));
        let packed = net::range(url, start, start + e.csize - 1, &mut |n| progress(done + n, all, &text))?;
        done += e.csize;
        let data = match e.method {
            0 => packed,
            8 => {
                let mut out = vec![0u8; e.usize as usize];
                let (got, rc) = zlib_rs::decompress_slice(&mut out, &packed, zlib_rs::InflateConfig { window_bits: -15 });
                if rc != zlib_rs::ReturnCode::Ok || got.len() as u64 != e.usize {
                    return Err(format!("{file}: não descompactou ({rc:?})"));
                }
                out
            }
            m => return Err(format!("{file}: método {m} não suportado")),
        };
        if data.len() as u64 != e.usize || crc32(&data) != e.crc {
            return Err(format!("{file}: tamanho ou CRC32 não batem com o índice do zip"));
        }
        std::fs::write(staging.join(name), &data).map_err(|err| format!("não deu para gravar {name}: {err}"))?;
    }
    Ok(all)
}

fn trocar_pasta(staging: &Path, dest: &Path) -> Result<(), String> {
    if dest.exists() {
        let old = dest.with_extension("antiga");
        let _ = std::fs::remove_dir_all(&old);
        std::fs::rename(dest, &old).map_err(|e| format!("não deu para trocar {}: {e}", dest.display()))?;
        let _ = std::fs::remove_dir_all(&old);
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::rename(staging, dest).map_err(|e| format!("não deu para pôr os arquivos em {}: {e}", dest.display()))
}

fn wanted_streamline(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let file = lower.rsplit('/').next().unwrap_or("");
    let dir = lower.strip_suffix(file).unwrap_or("");
    let in_bin = dir.ends_with("bin/x64/") && !dir.contains("/development/");
    (in_bin && (nvidia::DLLS.contains(&file) || (file.contains("license") && file.ends_with(".txt"))))
        || (file == "license.txt" && dir.is_empty())
}

pub fn nvidia_download(dest: &Path, progress: &mut dyn FnMut(u64, u64, &str)) -> Result<String, String> {
    progress(0, 0, "procurando a release oficial no GitHub da NVIDIA…");
    let (url, total) = net::resolve(STREAMLINE_URL)?;
    let entries = index(&url, total)?;
    let chosen: Vec<(&Entry, String)> = entries
        .iter()
        .filter(|e| wanted_streamline(&e.name))
        .map(|e| {
            let file = e.name.rsplit('/').next().unwrap_or(&e.name);
            let name = if file.eq_ignore_ascii_case("license.txt") && !e.name.to_ascii_lowercase().contains("bin/x64/") {
                "streamline-license.txt".to_owned()
            } else {
                file.to_owned()
            };
            (e, name)
        })
        .collect();
    for dll in nvidia::DLLS {
        if !chosen.iter().any(|(e, _)| e.name.to_ascii_lowercase().ends_with(&format!("bin/x64/{dll}"))) {
            return Err(format!("{dll} não está no zip da NVIDIA"));
        }
    }
    let staging = dest.with_extension("baixando");
    let all = baixar_arquivos_zip(&url, &chosen, &staging, progress)?;
    progress(all, all, "conferindo assinaturas Authenticode da NVIDIA…");
    nvidia::check(&staging).map_err(|e| format!("arquivos baixados recusados: {e}"))?;
    trocar_pasta(&staging, dest)?;
    Ok(format!(
        "{} arquivos oficiais da NVIDIA ({:.1} MB baixados), assinaturas conferidas",
        chosen.len(),
        all as f64 / 1_048_576.0
    ))
}

fn wanted_d3d12(name: &str) -> Option<&'static str> {
    let norm = name.replace('\\', "/").to_ascii_lowercase();
    match norm.as_str() {
        "build/native/bin/x64/d3d12core.dll" => Some("D3D12Core.dll"),
        "build/native/bin/x64/d3d12sdklayers.dll" => Some("d3d12SDKLayers.dll"),
        "license.txt" => Some("LICENSE.txt"),
        "license-code.txt" => Some("LICENSE-CODE.txt"),
        _ => None,
    }
}

pub fn d3d12_download(dest: &Path, progress: &mut dyn FnMut(u64, u64, &str)) -> Result<String, String> {
    progress(0, 0, "procurando Microsoft D3D12 Agility SDK (NuGet)…");
    let (url, total) = net::resolve(D3D12_URL).or_else(|_| net::resolve(D3D12_FALLBACK_URL))?;
    let entries = index(&url, total)?;
    let chosen: Vec<(&Entry, String)> = entries
        .iter()
        .filter_map(|e| wanted_d3d12(&e.name).map(|out| (e, out.to_owned())))
        .collect();
    if !chosen.iter().any(|(_, out)| out == "D3D12Core.dll") {
        return Err("D3D12Core.dll não está no pacote oficial da Microsoft".to_owned());
    }
    let staging = dest.with_extension("baixando");
    let all = baixar_arquivos_zip(&url, &chosen, &staging, progress)?;
    progress(all, all, "conferindo assinaturas da Microsoft…");
    nvidia::check_d3d12(&staging).map_err(|e| format!("arquivos D3D12 recusados: {e}"))?;
    trocar_pasta(&staging, dest)?;
    Ok(format!(
        "Microsoft D3D12 Agility SDK instalado ({:.1} MB, assinado)",
        all as f64 / 1_048_576.0
    ))
}
