// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Orquestração da execução do `larp.exe`: valida pasta do jogo + motor +
//! assinatura de DLLs, sincroniza `options.ini` / `settings.ini` / `menu_style.ini`
//! / `controls.ini`, aplica variáveis `LARP_*` que não travam o menu F10 e
//! redireciona `logs\play.log`.

use std::fs::File;
use std::io::Write as _;
use std::path::Path;
use std::process::Stdio;

use crate::config::Launcher;
use crate::{larp_cfg, motor, nvidia, setup};

/// Variáveis que travam opções no menu F10 ou bloqueiam edição in-game quando
/// definidas pelo ambiente: o launcher as grava nos arquivos do LARP e NÃO as
/// envia por `LARP_*`.
#[cfg(test)]
pub const VARS_QUE_TRAVAM_F10: &[&str] = &[
    "LARP_LANGUAGE",
    "LARP_RESOLUTION",
    "LARP_FRAME_RATE",
    "LARP_UPSCALER",
    "LARP_UPSCALER_SCALE",
    "LARP_SHARPENING",
    "LARP_HUD_PLACEMENT",
    "LARP_HUD_SCALE",
    "LARP_EXPOSURE",
    "LARP_FRAME_GENERATION",
    "LARP_FRAME_GENERATOR",
    "LARP_REFLEX",
    "LARP_TEXTURE_DETAIL",
    "LARP_CVV",
    "LARP_FIRST_PERSON",
    "LARP_DISPLAY_MODE",
    "LARP_STRETCH",
    "LARP_PROMPTS",
    "LARP_DS_TRIGGERS",
    "LARP_MFG_UNLOCKER",
    "LARP_PERF_OVERLAY",
    "LARP_NO_ADVISOR",
    "LARP_MOUSE_SENS",
    "LARP_MOUSE_INVERT_Y",
    "LARP_WHEEL_SCROLL_INVERT",
    "LARP_VEHICLE_AUTO_CENTER",
    "LARP_KEYBOARD_DRIVING",
];

/// O processo que abrimos. No Linux o `larp.exe` só aparece segundos depois do Jogar, e o Proton ainda fecha o prefixo
/// segundos depois de o jogo sair; nos dois intervalos não se abre outro.
static ABERTO: std::sync::Mutex<Option<std::process::Child>> = std::sync::Mutex::new(None);

pub fn game_running() -> bool {
    let nosso = ABERTO.lock().is_ok_and(|mut f| {
        let vivo = f.as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None)));
        if !vivo {
            *f = None;
        }
        vivo
    });
    nosso || crate::sistema::jogo_aberto()
}

/// O RADV sai sozinho se o Windows registrou uma queda de vídeo na última partida com ele. Devolve o aviso. Precisa ser
/// chamada antes de abrir de novo: `preparar_driver` troca a anotação que ela lê.
#[cfg(windows)]
pub fn conferir_queda_radv(cfg: &mut Launcher) -> Option<&'static str> {
    if game_running() || !crate::radv::houve_queda(&crate::config::base_dir()) || !cfg.radv {
        return None;
    }
    cfg.radv = false;
    let _ = cfg.save();
    Some("O Windows registrou uma queda de vídeo na última partida com o RADV. Voltei para o driver da AMD.")
}

/// O mesmo no Linux: o driver ajustado sai sozinho se o PC parou com o jogo aberto ou se a placa caiu na última partida.
#[cfg(not(windows))]
pub fn conferir_queda_radv(cfg: &mut Launcher) -> Option<&'static str> {
    if game_running() {
        return None;
    }
    let registro = cfg.logs_path().join("play.log");
    // Os dois são sempre lidos, para um sinal antigo não valer de novo quando a pessoa ligar o driver outra vez.
    let (parou, caiu) = (crate::radv::parou_no_meio(), crate::radv::placa_caiu(&registro));
    if caiu {
        let _ = std::fs::rename(&registro, registro.with_file_name("play_queda.log"));
    }
    if !crate::radv::ligado(cfg) {
        return None;
    }
    let aviso = if parou {
        "O PC parou com o jogo aberto na última partida. Por segurança, voltei para o driver do sistema; dá para ligar o ajustado de novo em Compatibilidade."
    } else if caiu {
        "O driver de vídeo caiu na última partida. Voltei para o driver do sistema; dá para ligar o ajustado de novo em Compatibilidade."
    } else {
        return None;
    };
    cfg.driver_ajustado = "off".to_owned();
    let _ = cfg.save();
    Some(aviso)
}

pub fn env_vars_para_execucao(
    cfg: &Launcher,
    engine_dir: &Path,
    cache_dir: &Path,
    data_dir: &Path,
    logs_dir: &Path,
) -> Vec<(String, String)> {
    let mut vars = Vec::new();
    let mut push = |k: &str, v: String| vars.push((k.to_owned(), v));

    push("LARP_GAME_DIR", motor::caminho(Path::new(cfg.game_dir.trim())));
    push("LARP_CACHE_DIR", motor::caminho(&cache_dir));
    push("VKD3D_SHADER_CACHE_PATH", motor::caminho(&cache_dir));
    push("LARP_DATA_DIR", motor::caminho(&data_dir));

    push("LARP_FG_BACKEND", cfg.fg_backend.clone());
    push("LARP_FG_HUDLESS", if cfg.fg_hudless { "1" } else { "0" }.to_owned());
    push("LARP_SKIP_INTRO", if cfg.skip_intro { "1" } else { "0" }.to_owned());
    push("LARP_SKIP_BINK", cfg.skip_bink.clone());
    push("LARP_PRELOAD_THREADS", cfg.preload_threads.clone());

    // LARP_CONTROLS só é enviado se explicitamente fixado (mnk ou pad).
    if matches!(cfg.controls.as_str(), "mnk" | "pad") {
        push("LARP_CONTROLS", cfg.controls.clone());
    }
    if cfg.mouse_camera == "direct" {
        push("LARP_MOUSE_CAMERA", "direct".to_owned());
    }
    if !cfg.map_mouse {
        push("LARP_MAP_MOUSE", "0".to_owned());
    }
    if cfg.ds_trigger_rumble {
        push("LARP_DS_TRIGGER_RUMBLE", "1".to_owned());
    }
    if cfg.ds_lightbar != "default" && !cfg.ds_lightbar.trim().is_empty() {
        push("LARP_DS_LIGHTBAR", cfg.ds_lightbar.trim().to_owned());
    }

    if cfg.hdr {
        push("LARP_HDR", "1".to_owned());
        push("LARP_HDR_PAPER_WHITE", cfg.hdr_paper_white.to_string());
        if cfg.hdr_max_nits >= 200 {
            push("LARP_HDR_MAX_NITS", cfg.hdr_max_nits.to_string());
        }
    }

    let shared_engine_dir = crate::config::base_dir().join("engine");
    let dlss_dir = if engine_dir.join("dlss").is_dir() {
        engine_dir.join("dlss")
    } else {
        shared_engine_dir.join("dlss")
    };
    if dlss_dir.is_dir() && nvidia::check_dlss_any(&dlss_dir).is_ok() {
        push("LARP_DLSS_PATH", motor::caminho(&dlss_dir));
        if nvidia::check(&dlss_dir).is_ok() && cfg.fg_backend == "streamline" {
            push("LARP_STREAMLINE_DIR", motor::caminho(&dlss_dir));
        }
    }
    let fsr_dir = if engine_dir.join("fsr").is_dir() {
        engine_dir.join("fsr")
    } else {
        shared_engine_dir.join("fsr")
    };
    if fsr_dir.is_dir() {
        push("LARP_FSR_PATH", motor::caminho(&fsr_dir));
    }
    if !cfg.neural_plugin_path.trim().is_empty() {
        push("LARP_DITTOSR_PATH", motor::caminho(Path::new(cfg.neural_plugin_path.trim())));
    } else if engine_dir.join("dittosr").is_dir() {
        push("LARP_DITTOSR_PATH", motor::caminho(&engine_dir.join("dittosr")));
    } else if shared_engine_dir.join("dittosr").is_dir() {
        push("LARP_DITTOSR_PATH", motor::caminho(&shared_engine_dir.join("dittosr")));
    }

    if cfg.pipeline_wait_ms > 0 {
        push("LARP_PIPELINE_WAIT_MS", cfg.pipeline_wait_ms.to_string());
    }
    if cfg.sim_vram_mb > 0 {
        push("LARP_SIM_VRAM_MB", cfg.sim_vram_mb.to_string());
    }
    if !cfg.leave_out.trim().is_empty() {
        push("LARP_LEAVE_OUT", cfg.leave_out.trim().to_owned());
    }
    if cfg.disable_watchdog {
        push("LARP_TITLE_WATCHDOG", "0".to_owned());
    }
    if cfg.dred_enabled {
        push("LARP_D3D12_DRED", "1".to_owned());
    }
    if cfg.telemetry_enabled {
        let jsonl = logs_dir.join("telemetry.jsonl");
        push("LARP_TELEMETRY_JSONL", motor::caminho(&jsonl));
        push("LARP_TELEMETRY_INTERVAL_MS", "500".to_owned());
    }

    vars.extend(env_motor(cfg, cache_dir, std::thread::available_parallelism().map_or(1, |n| n.get())));
    // acontese-amdlegacy: variáveis do motor para a RX 580 (o ambiente medido), lidas de
    // rx580_env.txt ao lado do launcher. Vêm por último: vencem as de cima.
    vars.extend(env_rx580(&crate::config::base_dir().join(ARQ_ENV_RX580), logs_dir));
    // A correção da água já está nesse arquivo e vale em todos os modos; as outras dependem do modo.
    vars.extend(env_correcoes(cfg));
    vars.extend(env_do_driver(cfg, engine_dir, cache_dir));
    let menu = cfg.mod_menu;
    let versao = env!("CARGO_PKG_VERSION");
    vars.extend([
        ("ACONTESE_VERSAO".to_owned(), versao.to_owned()),
        // O nome que o motor põe na janela do jogo.
        ("LARP_CAPTION_NAME".to_owned(), format!("| {} {versao}", crate::edicao::NOME)),
        ("LARP_TRAINER".to_owned(), if menu { "1" } else { "0" }.to_owned()),
        ("DARNER_TRAINER".to_owned(), "0".to_owned()),
        // A pasta do motor é só de leitura no Linux: o mod não consegue gravar o registro ao lado da DLL.
        ("INDIANO_LOG".to_owned(), motor::caminho(&logs_dir.join("indiano_mod.log"))),
        // Pela mesma razão, os favoritos e os visuais salvos do menu ficam fora da pasta do motor.
        ("INDIANO_DADOS".to_owned(), motor::caminho(&crate::config::dados_dir().join("mod-menu"))),
    ]);
    vars.extend(crate::mods::ambiente(cfg));
    vars
}

/// O que muda com o driver RADV: no Linux é o ajustado do pacote ou o do sistema; no Windows, o do pacote, se a pessoa ligou.
#[cfg(windows)]
fn env_do_driver(cfg: &Launcher, engine_dir: &Path, cache_dir: &Path) -> Vec<(String, String)> {
    if cfg.radv { crate::radv::ambiente(engine_dir, cache_dir) } else { Vec::new() }
}

#[cfg(not(windows))]
fn env_do_driver(cfg: &Launcher, _: &Path, _: &Path) -> Vec<(String, String)> {
    // Sem o segundo, o RADV cai ao criar pipelines de compute na RX 580.
    let mut v = vec![("VKD3D_CONFIG".to_owned(), "no_staggered_submit,no_descriptor_heap".to_owned())];
    v.extend(crate::radv::ambiente(cfg));
    v
}

/// O driver com que o jogo vai abrir, como aparece na tela, no registro e na marca dos shaders prontos.
pub fn nome_do_driver(_cfg: &Launcher, hw: &crate::hardware::HardwareInfo) -> String {
    #[cfg(not(windows))]
    if hw.vendor == crate::hardware::GpuVendor::Amd {
        return if crate::radv::em_uso(_cfg) { crate::radv::NOME.to_owned() } else { crate::hardware::driver_do_sistema() };
    }
    hw.driver_version.clone()
}

/// Antes de abrir o motor (jogar ou preparar shaders): confere de novo se o RADV pode ser usado e deixa ao lado do
/// motor o `d3d12core.dll` do driver escolhido.
#[cfg(windows)]
pub fn preparar_driver(cfg: &Launcher, engine_dir: &Path) -> Result<(), String> {
    use crate::radv;
    if cfg.radv {
        let (placa, driver, vram) = crate::hardware::placa_e_driver();
        if let Some(c) = radv::condicoes(engine_dir, placa, &driver, vram).into_iter().find(|c| !c.ok) {
            return Err(format!("O driver RADV não pode ser usado agora: {}. Desligue o RADV em Correções para jogar com o driver da AMD.", c.texto));
        }
        radv::copiar_listas(&cfg.cache_do_driver_amd(), &cfg.cache_path());
        radv::marcar_uso(&crate::config::base_dir());
    }
    radv::escolher_core(engine_dir, cfg.radv)
}

/// No Linux uma falha do driver ajustado não impede o jogo: ele abre com o do sistema (`radv::em_uso` passa a ser falso).
#[cfg(not(windows))]
pub fn preparar_driver(cfg: &Launcher, _: &Path) -> Result<(), String> {
    crate::radv::preparar_partida(cfg);
    Ok(())
}

/// O que o motor divide melhor e que depende deste PC ou do modo; o resto está no `rx580_env.txt`, que vence.
fn env_motor(cfg: &Launcher, cache_dir: &Path, threads: usize) -> Vec<(String, String)> {
    let mut v = Vec::new();
    // Medido num Ryzen de 6 núcleos e 12 threads. Com menos, ficam as 5 threads de gravação que o jogo já tem.
    v.push(("LARP_SUBRENDER_WORKERS", if threads >= 12 { "7" } else { "5" }.to_owned()));
    v.push(("LARP_SUBRENDER_ASYNC", "1".to_owned()));
    if threads >= 12 {
        v.push(("LARP_SUBRENDER_EARLY", "24".to_owned()));
    }
    if cfg.fila_paralela {
        v.extend([
            ("LARP_ASYNC_COMPUTE", "1".to_owned()),
            // Céu (1), sombras (2) e névoa (32).
            ("LARP_ASYNC_PASS", "35".to_owned()),
            ("LARP_ASYNC_LOOSE", "14".to_owned()),
        ]);
        // A névoa só vai adiantada com a lista das texturas que precisam de memória própria.
        if let Some(lista) = lista_de_formas(cfg, cache_dir) {
            v.push(("LARP_FOG_EARLY", "1".to_owned()));
            v.push(("LARP_POOL_OWN", motor::caminho(&lista)));
        }
    }
    v.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}

/// O tamanho em que o jogo desenha com as opções escolhidas.
fn render_do_modo(cfg: &Launcher) -> Option<(u32, u32)> {
    let (w, h) = cfg.resolution.split_once('x')?;
    let saida = (w.trim().parse().ok()?, h.trim().parse().ok()?);
    let escala = match cfg.upscaler_mode.as_str() {
        _ if cfg.upscaler == "off" => 1.0,
        "native" => 1.0,
        "ultra quality" => 0.77,
        "quality" => 2.0 / 3.0,
        "balanced" => 0.58,
        "performance" => 0.5,
        "ultra performance" => 1.0 / 3.0,
        _ => return None,
    };
    Some(render_do_larp(saida, escala))
}

/// A lista das texturas que a névoa adiantada escreve, uma por tamanho de imagem. O motor acrescenta o que descobrir
/// jogando, então o arquivo que já existe fica como está.
fn lista_de_formas(cfg: &Launcher, cache_dir: &Path) -> Option<std::path::PathBuf> {
    let (w, h) = render_do_modo(cfg)?;
    let arquivo = cache_dir.join(format!("formas_{w}x{h}.txt"));
    if !arquivo.is_file() {
        std::fs::create_dir_all(cache_dir).ok()?;
        std::fs::write(&arquivo, formas_da_nevoa(w, h)).ok()?;
    }
    Some(arquivo)
}

fn formas_da_nevoa(w: u32, h: u32) -> String {
    format!(
        "t{w}x{h}x1m1f16u5\nt{w}x{h}x1m1f3u5\nt{w}x{h}x1m1f41u1\nt{w}x{h}x1m1f61u5\nt{}x{h}x1m1f42u5\nt{}x{}x1m1f34u1\n",
        w / 4,
        w / 2,
        h / 2
    )
}

/// As correções de imagem do modo escolhido, por cima do que está no `rx580_env.txt`.
fn env_correcoes(cfg: &Launcher) -> Vec<(String, String)> {
    let base = crate::config::base_dir();
    let arquivo = |nome: &str| motor::caminho(&base.join(nome));
    let mut v = Vec::new();
    if cfg.correcoes {
        v.extend([
            // Termina o reflexo das superfícies lisas: a pintura dos carros sem manchas.
            ("LARP_OPAQUE_STATS", "1".to_owned()),
            // Dentro dos cômodos vale a luz do cômodo, e não a do céu.
            ("LARP_AMBIENT_ROOM", "1.2".to_owned()),
            // Palmeiras e árvores nítidas de longe.
            ("LARP_LOD_SCALE", "0.28".to_owned()),
        ]);
    }
    if cfg.sombra_extra {
        v.extend([
            // 24 (a área 2 do sol) em quadros alternados, e em todos quando o olho anda (o motor confere). A 21 (as sombras
            // das lâmpadas) tem de ir em todo quadro: alternada, as sombras da noite piscavam e corriam atrás dos carros.
            ("LARP_PHASE_RATE", "24:2;25:0;26:0;44:0".to_owned()),
            ("LARP_VISUAL_SETTINGS", arquivo("visual_sombra.txt")),
            ("LARP_TIMECYCLE_OVERRIDES", arquivo("tc_sombra.txt")),
        ]);
    }
    v.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}

/// Desligam as camadas Vulkan do OBS e do RTSS só no processo do jogo.
const CAMADAS_DESLIGAVEIS: [&str; 2] = ["DISABLE_VULKAN_OBS_CAPTURE", "DISABLE_RTSS_LAYER"];

/// Arquivo com as variáveis extras do motor (`CHAVE=valor` por linha, `#` comenta). Só `LARP_`, `VKD3D_`, `DXVK_` e
/// as duas de [`CAMADAS_DESLIGAVEIS`];
/// `{logs}` vira a pasta de logs e `{launcher}` a pasta do launcher.
pub const ARQ_ENV_RX580: &str = "rx580_env.txt";

pub fn env_rx580(arquivo: &Path, logs_dir: &Path) -> Vec<(String, String)> {
    let Ok(texto) = std::fs::read_to_string(arquivo) else { return Vec::new() };
    let logs = motor::caminho(logs_dir);
    let base = motor::caminho(&crate::config::base_dir());
    let mut out = Vec::new();
    for linha in texto.lines() {
        let linha = linha.trim().trim_start_matches('\u{feff}');
        if linha.is_empty() || linha.starts_with('#') || linha.starts_with(';') {
            continue;
        }
        let Some((k, v)) = linha.split_once('=') else { continue };
        let k = k.trim();
        let valido = CAMADAS_DESLIGAVEIS.contains(&k)
            || ["LARP_", "VKD3D_", "DXVK_"].iter().any(|p| k.starts_with(p))
                && k.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_');
        if !valido || matches!(k, "LARP_NO_MODS" | "LARP_MODS_DIR" | "LARP_MODS_ONLY" | "LARP_TRAINER") {
            continue;
        }
        let v = v.trim().replace("{logs}", &logs).replace("{launcher}", &base);
        out.retain(|(chave, _): &(String, String)| chave != k);
        out.push((k.to_owned(), v));
    }
    out
}

/// DLLs de proxy liberadas ao lado do motor só se o SHA-256 estiver em motor_confiavel.txt (`<sha256> <nome>`), que
/// o deploy do acontese-amdlegacy gera para as DLLs que ele mesmo compilou (vkd3d-proton e DXVK).
pub(crate) fn proxy_confiavel(dll: &Path) -> bool {
    let nome = dll.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    arquivo_confiavel(dll, &nome)
}

/// O arquivo existe e tem o SHA-256 que a lista do pacote dá para `nome` (`radv/x.dll` para os de uma subpasta).
pub(crate) fn arquivo_confiavel(dll: &Path, nome: &str) -> bool {
    let lista = crate::config::base_dir().join("motor_confiavel.txt");
    let Ok(texto) = std::fs::read_to_string(lista) else { return false };
    let Ok(sha) = nvidia::sha256_file(dll) else { return false };
    texto.lines().any(|l| {
        let mut partes = l.split_whitespace();
        matches!((partes.next(), partes.next()), (Some(h), Some(n)) if h.eq_ignore_ascii_case(&sha) && n.eq_ignore_ascii_case(nome))
    })
}

/// O tamanho de render como o larp calcula (larp-gpu dlss.rs `render_size`/`sized`, com a correção do
/// acontese-amdlegacy): cada lado a escala do de saída, na linha mais próxima da grade de 16 que não passe do de
/// saída; e linhas a mais de largura quando ela sai exatamente metade da saída e a altura não (o par de
/// "performance", 640x368 de 1280x720 e 960x544 de 1920x1080, deixava a cena branca) ou mais estreita que a saída.
pub fn render_do_larp(saida: (u32, u32), escala: f64) -> (u32, u32) {
    let lado = |s: u32| {
        let linhas = (f64::from(s) * escala / 16.0 + 0.5).floor() as u32;
        linhas.min(s / 16).max(1) * 16
    };
    let (mut w, h) = (lado(saida.0), lado(saida.1));
    if w * 2 == saida.0 && h * 2 != saida.1 && w + 16 <= saida.0 {
        w += 16;
    }
    while u64::from(w) * u64::from(saida.1) < u64::from(h) * u64::from(saida.0) && w + 16 <= saida.0 {
        w += 16;
    }
    (w, h)
}

/// Avisos para a RX 580, do que já se viu nos testes. O da tela branca do modo performance saiu: o motor deste
/// lançador já corrige o tamanho de render.
pub fn avisos_rx580(cfg: &Launcher, vendor: crate::hardware::GpuVendor) -> Vec<String> {
    let mut av = Vec::new();
    if vendor != crate::hardware::GpuVendor::Amd {
        return av;
    }
    if matches!(cfg.texture_detail.as_str(), "full" | "1 level down") {
        av.push(format!(
            "Texturas em \"{}\": em 8 GB os modos prontos usam \"Baixo\" (sem isso a memória da placa enche e as texturas somem).",
            crate::ui::opcoes::rotulo_atual(cfg, "texture_detail")
        ));
    }
    let altas: Vec<String> = ["texture_quality", "texture_streaming_quality"]
        .iter()
        .filter_map(|k| cfg.game_extras.get(*k).filter(|v| matches!(v.as_str(), "high" | "ultra")).map(|v| format!("{k} = {v}")))
        .collect();
    if !altas.is_empty() {
        av.push(format!("Texturas altas ({}): mais memória de vídeo numa placa de 8 GB.", altas.join(", ")));
    }
    av
}

fn confirmar_avisos(avisos: &[String]) -> bool {
    let texto = format!(
        "Antes de abrir, na RX 580:\n\n• {}\n\nOs modos prontos da tela inicial voltam aos ajustes testados.\n\nAbrir mesmo assim?",
        avisos.join("\n\n• ")
    );
    crate::sistema::confirmar(&crate::i18n::tr(&texto))
}

pub fn play(cfg: &Launcher, hw: &crate::hardware::HardwareInfo) -> Result<String, String> {
    if game_running() {
        return Err("O jogo já está aberto ou abrindo.".to_owned());
    }
    let avisos = avisos_rx580(cfg, hw.vendor);
    if !avisos.is_empty() && !confirmar_avisos(&avisos) {
        return Err("Abertura cancelada para rever as opções.".to_owned());
    }
    play_ou_simular(cfg, hw, false)
}

/// A primeira linha do `play.log`: com que versão e driver foi a partida.
pub fn cabecalho_do_registro(driver: &str) -> String {
    format!("Acontese AMD Legacy {}, driver: {driver}", env!("CARGO_PKG_VERSION"))
}

/// O registro da partida anterior fica ao lado do novo: quem caiu e abriu de novo ainda pode mandar o da queda.
fn guardar_partida_anterior(logs: &Path) {
    for nome in ["play", "vkd3d"] {
        let atual = logs.join(format!("{nome}.log"));
        let anterior = logs.join(format!("{nome}.anterior.log"));
        let _ = std::fs::remove_file(&anterior);
        let _ = std::fs::rename(&atual, &anterior);
    }
}

/// `simular`: confere tudo e devolve o comando e o ambiente, sem gravar os .ini nem abrir o jogo.
pub fn play_ou_simular(cfg: &Launcher, hw: &crate::hardware::HardwareInfo, simular: bool) -> Result<String, String> {
    let vendor = hw.vendor;
    let pasta_status = setup::validar_pasta_jogo(&cfg.game_dir);
    if !pasta_status.ok() {
        return Err(pasta_status.mensagem());
    }
    let game_exe = crate::instalacao::detectar(&cfg.game_dir)
        .ok_or("selecione uma instalação do jogo com manifesto válido")?
        .executavel;
    let engine = cfg.engine_path_for(vendor);
    if !engine.is_file() {
        return Err(format!(
            "Não achei o motor do jogo em {}. Rode o instalador de novo ou aponte o arquivo nas configurações.",
            engine.display()
        ));
    }
    let engine_dir = cfg.engine_dir_for(vendor);

    // Política #2: nenhuma DLL de proxy não validada ao lado do motor.
    for proxy in [
        "winmm.dll",
        "version.dll",
        "dxgi.dll",
        "d3d12.dll",
        "xinput1_4.dll",
        "dinput8.dll",
        "winhttp.dll",
    ] {
        if engine_dir.join(proxy).exists() && !proxy_confiavel(&engine_dir.join(proxy)) {
            return Err(format!(
                "Arquivo de proxy não permitido ao lado do motor: {}",
                engine_dir.join(proxy).display()
            ));
        }
    }

    let d3d12_dir = engine_dir.join("D3D12");
    if d3d12_dir.exists() {
        nvidia::check_d3d12(&d3d12_dir).map_err(|e| format!("Pasta D3D12 inválida: {e}"))?;
    }

    if cfg.mfg_unlocker && !cfg.mfg_sha256.trim().is_empty() {
        let mfg_dll = engine_dir.join("mfg").join("winmm.dll");
        if mfg_dll.is_file() {
            let actual = nvidia::sha256_file(&mfg_dll)?;
            let expected = cfg.mfg_sha256.trim().to_ascii_lowercase();
            if actual != expected {
                return Err(format!(
                    "SHA-256 de mfg\\winmm.dll não confere ({actual} != {expected})"
                ));
            }
        }
    }

    let cache_dir = cfg.cache_path();
    let data_dir = cfg.data_path();
    let logs_dir = cfg.logs_path();
    if simular {
        let settings = larp_cfg::settings_ini_path(cfg).ok_or("não foi possível identificar a pasta de configurações do jogo")?;
        let mut plano = format!(
            "comando: {} run {} --execute --{}\r\ncwd: {}\r\n",
            engine.display(),
            game_exe.display(),
            if cfg.skip_intro { " -skipToIIS" } else { "" },
            crate::config::base_dir().display()
        );
        plano.push_str(&format!("settings.ini: {}\r\n", settings.display()));
        for a in avisos_rx580(cfg, vendor) {
            plano.push_str(&format!("AVISO: {a}\r\n"));
        }
        for (k, v) in env_vars_para_execucao(cfg, &engine_dir, &cache_dir, &data_dir, &logs_dir) {
            plano.push_str(&format!("env: {k}={v}\r\n"));
        }
        return Ok(plano);
    }

    preparar_driver(cfg, &engine_dir)?;
    crate::carros::escolher_menu(&crate::mods::pasta(), cfg.mod_menu);
    larp_cfg::sincronizar_para_larp(cfg)?;
    setup::completar_lista_de_pipelines(&cache_dir);

    std::fs::create_dir_all(&cache_dir).map_err(|e| format!("erro criando cache: {e}"))?;
    std::fs::create_dir_all(&data_dir).map_err(|e| format!("erro criando data: {e}"))?;
    std::fs::create_dir_all(&logs_dir).map_err(|e| format!("erro criando logs: {e}"))?;

    if cfg.telemetry_enabled {
        let _ = std::fs::remove_file(logs_dir.join("telemetry.jsonl"));
    }

    guardar_partida_anterior(&logs_dir);
    let log_path = logs_dir.join("play.log");
    let mut log_file = File::create(&log_path)
        .map_err(|e| format!("não deu para abrir {}: {e}", log_path.display()))?;
    let _ = writeln!(log_file, "{}", cabecalho_do_registro(&nome_do_driver(cfg, hw)));
    let err_file = log_file
        .try_clone()
        .map_err(|e| format!("erro clonando handle do log: {e}"))?;

    let mut cmd = motor::comando(cfg, &engine)?;
    cmd.current_dir(crate::config::base_dir())
        .arg("run")
        .arg(motor::caminho(&game_exe))
        .arg("--execute")
        .arg("--");
    if cfg.skip_intro {
        cmd.arg("-skipToIIS");
    }

    // Ambiente limpo para LARP_*: nenhuma variável herdada trava o menu F10.
    for (k, _) in std::env::vars_os() {
        let ks = k.to_string_lossy();
        if ks.starts_with("LARP_") {
            cmd.env_remove(&k);
        }
    }

    for (k, v) in env_vars_para_execucao(cfg, &engine_dir, &cache_dir, &data_dir, &logs_dir) {
        cmd.env(k, v);
    }

    cmd.stdout(Stdio::from(log_file)).stderr(Stdio::from(err_file));

    let filho = cmd
        .spawn()
        .map_err(|e| format!("não deu para iniciar {}: {e}", engine.display()))?;

    // acontese-amdlegacy: a vigia (guarda de RAM, monitor, detector de tela branca e cópia dos logs numa pasta por
    // rodada) entra junto, se vigia_lancador.ps1 estiver ao lado do launcher.
    #[cfg(windows)]
    {
    let vigia = crate::config::base_dir().join("vigia_lancador.ps1");
    if vigia.is_file() {
        let mut ps = std::process::Command::new("powershell.exe");
        ps.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-File"])
            .arg(&vigia)
            .arg("-LarpPid")
            .arg(filho.id().to_string())
            .arg("-LogsLancador")
            .arg(&logs_dir);
        let _ = crate::sistema::sem_janela(&mut ps).spawn();
    }
    }

    if let Ok(mut f) = ABERTO.lock() {
        *f = Some(filho);
    }
    #[cfg(not(windows))]
    if let Some(m) = crate::radv::motivo_de_nao_usar(cfg) {
        return Ok(format!("Jogo iniciado com o driver do sistema: {m}. Log em {}", log_path.display()));
    }
    let motor_tag = if cfg.usando_motor_amd(vendor) { "AMD WIP" } else { "NVIDIA" };
    Ok(format!("Jogo iniciado: motor {motor_tag} ({}). Log em {}", cfg.console, log_path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_partida_nova_guarda_o_registro_da_anterior() {
        let p = std::env::temp_dir().join(format!("acontese-anterior-{}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        guardar_partida_anterior(&p);
        std::fs::write(p.join("play.log"), "um").unwrap();
        std::fs::write(p.join("vkd3d.log"), "erro").unwrap();
        guardar_partida_anterior(&p);
        assert_eq!(std::fs::read_to_string(p.join("vkd3d.anterior.log")).unwrap(), "erro");
        std::fs::write(p.join("play.log"), "dois").unwrap();
        guardar_partida_anterior(&p);
        assert_eq!(std::fs::read_to_string(p.join("play.anterior.log")).unwrap(), "dois");
        // O vkd3d não gravou nada na segunda: o aviso da primeira não pode parecer dela.
        assert!(!p.join("vkd3d.anterior.log").exists());
        std::fs::remove_dir_all(&p).unwrap();
    }

    /// Enquanto o processo que abrimos vive, não se abre outro; quando ele sai, a trava cai sozinha.
    #[cfg(not(windows))]
    #[test]
    fn nao_abre_o_jogo_duas_vezes() {
        let filho = std::process::Command::new("sleep").arg("30").spawn().unwrap();
        *ABERTO.lock().unwrap() = Some(filho);
        assert!(game_running());
        assert_eq!(play(&Launcher::default(), &crate::hardware::detectar(Path::new(""), Path::new(""))), Err("O jogo já está aberto ou abrindo.".to_owned()));
        ABERTO.lock().unwrap().as_mut().unwrap().kill().unwrap();
        for _ in 0..100 {
            if !ABERTO.lock().unwrap().as_mut().is_some_and(|c| matches!(c.try_wait(), Ok(None))) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(game_running(), crate::sistema::jogo_aberto());
    }

    /// Os mesmos casos do teste do larp (dlss.rs `sized`).
    #[test]
    fn render_igual_ao_do_larp() {
        assert_eq!(render_do_larp((1920, 1080), 0.5), (976, 544));
        assert_eq!(render_do_larp((1280, 720), 0.5), (656, 368));
        assert_eq!(render_do_larp((2560, 1440), 0.5), (1280, 720));
        assert_eq!(render_do_larp((1280, 720), 1.0 / 3.0), (432, 240));
        assert_eq!(render_do_larp((1280, 720), 0.58), (752, 416));
        assert_eq!(render_do_larp((1280, 720), 2.0 / 3.0), (864, 480));
        assert_eq!(render_do_larp((1280, 720), 0.77), (1008, 560));
    }

    /// Os tamanhos que os quatro modos prometem na tela, e a lista de cada um.
    #[test]
    fn nevoa_adiantada_tem_a_lista_do_modo() {
        use crate::profiles::Perfil;
        let dir = std::env::temp_dir().join(format!("acontese-formas-{}", std::process::id()));
        for (perfil, w, h) in [(Perfil::Desempenho, 976, 544), (Perfil::Balanceado, 1120, 624), (Perfil::Qualidade, 1280, 720), (Perfil::Ultra, 1488, 832)] {
            let mut cfg = Launcher { fila_paralela: true, ..Launcher::default() };
            crate::profiles::aplicar(&mut cfg, perfil);
            assert_eq!(render_do_modo(&cfg), Some((w, h)));
            let v = env_motor(&cfg, &dir, 12);
            let arquivo = dir.join(format!("formas_{w}x{h}.txt"));
            assert!(v.contains(&("LARP_POOL_OWN".to_owned(), motor::caminho(&arquivo))));
            assert!(v.contains(&("LARP_FOG_EARLY".to_owned(), "1".to_owned())));
            assert_eq!(std::fs::read_to_string(&arquivo).unwrap(), formas_da_nevoa(w, h));
        }
        assert_eq!(formas_da_nevoa(1120, 624), "t1120x624x1m1f16u5\nt1120x624x1m1f3u5\nt1120x624x1m1f41u1\nt1120x624x1m1f61u5\nt280x624x1m1f42u5\nt560x312x1m1f34u1\n");
        // O que o motor acrescentou não se perde.
        let (cfg, arquivo) = (Launcher { fila_paralela: true, ..Launcher::default() }, dir.join("formas_1120x624.txt"));
        std::fs::write(&arquivo, "do motor\n").unwrap();
        env_motor(&cfg, &dir, 12);
        assert_eq!(std::fs::read_to_string(&arquivo).unwrap(), "do motor\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn motor_novo_sem_a_fila_paralela_e_com_poucas_threads() {
        let cfg = Launcher { fila_paralela: false, ..Launcher::default() };
        let v = env_motor(&cfg, Path::new("/nao/existe"), 8);
        assert_eq!(v, [("LARP_SUBRENDER_WORKERS", "5"), ("LARP_SUBRENDER_ASYNC", "1")].map(|(k, v)| (k.to_owned(), v.to_owned())));
    }

    #[test]
    fn avisos_da_rx580() {
        use crate::hardware::GpuVendor;
        let mut cfg = Launcher::default();
        cfg.upscaler = "fsr".to_owned();
        cfg.resolution = "1280x720".to_owned();
        cfg.texture_detail = "2 levels down".to_owned();
        cfg.upscaler_mode = "ultra performance".to_owned();
        assert!(avisos_rx580(&cfg, GpuVendor::Amd).is_empty());
        cfg.upscaler_mode = "performance".to_owned();
        assert!(avisos_rx580(&cfg, GpuVendor::Amd).is_empty());
        cfg.texture_detail = "1 level down".to_owned();
        cfg.game_extras.insert("texture_quality".to_owned(), "high".to_owned());
        assert_eq!(avisos_rx580(&cfg, GpuVendor::Amd).len(), 2);
        assert!(avisos_rx580(&cfg, GpuVendor::Nvidia).is_empty());
    }

    #[test]
    fn modos_prontos_sem_avisos() {
        for p in crate::profiles::Perfil::MODOS {
            let mut cfg = Launcher::default();
            crate::profiles::aplicar(&mut cfg, p);
            assert!(avisos_rx580(&cfg, crate::hardware::GpuVendor::Amd).is_empty(), "{p:?}");
        }
    }

    /// A água vem do arquivo do pacote, em todos os modos; as outras correções só entram com `correcoes`.
    #[test]
    fn correcoes_de_cada_modo() {
        let pacote = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../pacote/rx580_env.txt");
        // O repositório público não traz a pasta `pacote`; o ZIP de fontes, sim.
        if pacote.parent().is_some_and(Path::is_dir) {
            let base = env_rx580(&pacote, Path::new("logs"));
            assert!(base.contains(&("LARP_COHERENT_VIEWS".to_owned(), "0".to_owned())), "a correção da água saiu do pacote");
        }
        for p in crate::profiles::Perfil::MODOS {
            let mut cfg = Launcher::default();
            crate::profiles::aplicar(&mut cfg, p);
            let v = env_correcoes(&cfg);
            assert!(v.iter().all(|(k, _)| k != "LARP_COHERENT_VIEWS"));
            let nomes: Vec<&str> = v.iter().map(|(k, _)| k.as_str()).collect();
            // As 2 áreas de sombra valem em todos os modos.
            const SOMBRAS: [&str; 3] = ["LARP_PHASE_RATE", "LARP_VISUAL_SETTINGS", "LARP_TIMECYCLE_OVERRIDES"];
            if p == crate::profiles::Perfil::Desempenho {
                assert_eq!(nomes, SOMBRAS);
            } else {
                assert_eq!(nomes, [&["LARP_OPAQUE_STATS", "LARP_AMBIENT_ROOM", "LARP_LOD_SCALE"][..], &SOMBRAS].concat());
            }
        }
        let cfg = Launcher { sombra_extra: false, correcoes: false, ..Launcher::default() };
        assert!(env_correcoes(&cfg).is_empty());
    }

    #[test]
    fn nenhuma_variavel_que_trava_f10_e_emitida() {
        let mut cfg = Launcher::default();
        cfg.game_dir = "instalacao-de-teste".to_owned();
        cfg.console = "series-s".to_owned();
        cfg.resolution = "2560x1440".to_owned();
        cfg.frame_generation = "2x".to_owned();
        cfg.prompts = "playstation".to_owned();
        cfg.display_mode = "borderless".to_owned();
        cfg.stretch = true;
        cfg.ds_triggers = true;
        cfg.mfg_unlocker = true;
        cfg.perf_overlay = true;
        cfg.advisor = false;
        cfg.mouse_sens = 1.5;
        cfg.mouse_invert_y = true;
        cfg.wheel_invert = true;
        cfg.keyboard_driving = true;
        cfg.vehicle_auto_center = "auto".to_owned();
        cfg.hdr = true;
        cfg.hdr_max_nits = 1000;
        cfg.disable_watchdog = true;

        let p = Path::new("dados-de-teste");
        let vars = env_vars_para_execucao(&cfg, p, p, p, p);
        for (k, _) in &vars {
            assert!(
                !VARS_QUE_TRAVAM_F10.contains(&k.as_str()),
                "variável {k} travaria o menu F10 in-game!"
            );
        }
        assert!(vars.iter().all(|(k, _)| k != "LARP_CONTROLS"));
        for (chave, esperado) in [("LARP_NO_MODS", "1"), ("LARP_TRAINER", "0"), ("DARNER_TRAINER", "0")] {
            assert_eq!(vars.iter().find(|(k, _)| k == chave).map(|(_, v)| v.as_str()), Some(esperado));
        }
        assert!(vars.iter().any(|(k, v)| k == "LARP_HDR" && v == "1"));
        assert!(vars.iter().any(|(k, v)| k == "LARP_TITLE_WATCHDOG" && v == "0"));
    }
}
