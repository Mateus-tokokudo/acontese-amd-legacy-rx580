// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Acontese AMD Legacy — lançador portátil em Rust nativo (Win32 e Direct2D)
//! para o motor LARP.
//!
//! Uso:
//! - Sem argumentos: abre a interface gráfica (ou o Assistente de Primeiros Passos).
//! - `--play`: inicia o jogo diretamente com as configurações salvas.
//! - `--tela <n>.<m>` e `--idioma <tag>`: abre a janela direto numa tela, para as fotos dos testes.
//! - `--criar-exe-direto <destino>`: grava um executável que abre o jogo direto por este lançador.
//! - `--gerar-chave <pasta>` / `--assinar <zip> <priv.bin>` / `--conferir <zip>`:
//!   ferramentas de assinatura ECDSA P-256 para Releases do GitHub.

#![windows_subsystem = "windows"]

mod atualizar;
mod changelog;
mod config;
// A tela da correção ainda vai chamar o resto.
#[cfg(any(windows, test))]
#[allow(dead_code)]
mod correcao_win;
mod dialog;
mod hardware;
mod i18n;
mod icone;
mod instalacao;
mod instalador;
mod json;
mod larp_cfg;
mod launch;
mod net;
mod motor;
mod nvidia;
mod profiles;
#[allow(dead_code)]
mod radv;
#[cfg(not(windows))]
mod proton;
mod vkd3d;
mod saves;
mod setup;
mod sistema;
mod telemetry;
mod ui;

use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // Num processo à parte: se o driver em teste cair, o lançador continua.
    if let (Some("--testar-vulkan"), Some(arquivo)) = (args.get(1).map(String::as_str), args.get(2)) {
        std::process::exit(radv::gravar_teste(Path::new(arquivo)));
    }
    if let [_, comando, lancador, zip, saida] = &args[..]
        && comando == "--montar-instalador"
    {
        let r = instalador::montar(Path::new(lancador), Path::new(zip), Path::new(saida));
        std::process::exit(r.map_or_else(|e| { eprintln!("{e}"); 1 }, |()| 0));
    }
    if instalador::incompleto() {
        message_box("O instalador está incompleto ou foi alterado. Baixe de novo.");
        std::process::exit(1);
    }
    // Antes de tudo: o processo elevado e o diagnóstico não podem criar nem mudar a configuração.
    #[cfg(windows)]
    match args.get(1).map(String::as_str) {
        Some("--correcao-win") => std::process::exit(match (args.get(2), args.get(3)) {
            (Some(acao), Some(resultado)) => correcao_win::executar_elevado(acao, Path::new(resultado)),
            _ => 2,
        }),
        Some("--diagnosticar-correcao") => std::process::exit(match args.get(2) {
            Some(arquivo) => i32::from(correcao_win::gravar_diagnostico(Path::new(arquivo)).is_err()),
            None => 2,
        }),
        _ => {}
    }
    if !args.iter().any(|a| {
        matches!(
            a.as_str(),
            "--abrir-launcher" | "--gerar-chave" | "--assinar" | "--conferir" | "--criar-exe-direto"
        )
    }) && let Ok(atual) = std::env::current_exe()
        && let Some(alvo) = icone::ler_alvo_exe_direto(&atual)
    {
        if !alvo.is_file() {
            message_box(&format!(
                "Não achei o launcher original em:\n{}\n\nAbra o Acontese AMD Legacy e gere o executável direto novamente.",
                alvo.display()
            ));
            std::process::exit(1);
        }
        let mut cmd = std::process::Command::new(&alvo);
        if let Some(dir) = alvo.parent() {
            cmd.current_dir(dir);
        }
        if args.iter().any(|a| a == "--simular") {
            cmd.args(&args[1..]);
            match cmd.status() {
                Ok(st) => std::process::exit(st.code().unwrap_or(1)),
                Err(e) => {
                    message_box(&format!("Não deu para executar {}: {e}", alvo.display()));
                    std::process::exit(1);
                }
            }
        }
        cmd.arg("--play");
        for a in &args[1..] {
            if a != "--play" {
                cmd.arg(a);
            }
        }
        if let Err(e) = cmd.spawn() {
            message_box(&format!("Não deu para iniciar {}: {e}", alvo.display()));
            std::process::exit(1);
        }
        return;
    }

    let sem_perguntar = args.iter().any(|a| a == "--sem-perguntar");
    if args.iter().any(|a| a == "--instalar") {
        std::process::exit(instalador::pela_linha_de_comando(&args));
    }
    if let (Some("--desinstalar-de"), Some(pasta)) = (args.get(1).map(String::as_str), args.get(2)) {
        config::usar_pasta(Path::new(pasta));
        i18n::definir(&config::Launcher::load().idioma);
        std::process::exit(instalador::concluir_remocao(Path::new(pasta), !sem_perguntar));
    }
    if instalador::pacote().is_some() {
        return ui::run_instalador();
    }

    let mut cfg = config::Launcher::load();
    if args.iter().any(|a| a == "--desinstalar") {
        i18n::definir(&cfg.idioma);
        std::process::exit(instalador::desinstalar(!sem_perguntar));
    }
    #[cfg(not(windows))]
    if let Some(i) = args.iter().position(|a| a == "--testar-proton") {
        let saida = args.get(i + 1).map_or("testar-proton.txt", String::as_str);
        std::process::exit(testar_proton(cfg, Path::new(saida)));
    }
    let so_simular = args.iter().any(|a| a == "--simular");
    let preparado = setup::preparar_primeiro_uso(&mut cfg);
    let jogar = args.iter().any(|a| a == "--play");
    let abre_janela = !args.iter().skip(1).any(|a| {
        matches!(a.as_str(), "--play" | "--simular" | "--gerar-chave" | "--assinar" | "--conferir" | "--criar-exe-direto")
    });
    if (jogar || abre_janela)
        && !so_simular
        && let Err(e) = config::Launcher::conferir_gravacao()
    {
        message_box(&e);
        if jogar {
            std::process::exit(1);
        }
    }
    if (preparado || cfg.perfil_migrado) && (jogar || abre_janela) && !so_simular {
        let _ = cfg.save();
        // Grava o perfil novo nos .ini antes que a interface leia os da última partida.
        if cfg.perfil_migrado {
            let _ = larp_cfg::sincronizar_para_larp(&cfg);
        }
    }

    if jogar {
        if let Some(aviso) = launch::conferir_queda_radv(&mut cfg) {
            message_box(aviso);
        }
        let hw = hardware::detectar(&cfg.engine_path(), &cfg.logs_path());
        if let Err(e) = launch::play(&cfg, &hw) {
            message_box(&e);
            std::process::exit(1);
        }
        return;
    }

    // acontese-amdlegacy: `--simular <arquivo>` grava o comando e o ambiente que o Jogar usaria, sem abrir o jogo.
    if let Some(i) = args.iter().position(|a| a == "--simular") {
        let saida = args.get(i + 1).cloned().unwrap_or_else(|| "simulacao.txt".to_owned());
        let hw = hardware::detectar(&cfg.engine_path(), &cfg.logs_path());
        // `--gravar-ini`: também faz o que a interface faz (lê o settings.ini e grava os .ini do LARP), para testar
        // numa pasta de dados de cópia.
        if args.iter().any(|a| a == "--gravar-ini") {
            let mut c = cfg.clone();
            if !c.perfil_migrado {
                larp_cfg::importar_de_settings(&mut c);
            }
            if let Err(e) = larp_cfg::sincronizar_para_larp(&c) {
                let _ = std::fs::write(&saida, format!("ERRO gravando ini: {e}\r\n"));
                return;
            }
        }
        let texto = match launch::play_ou_simular(&cfg, &hw, true) {
            Ok(p) => format!("vendor: {:?}\r\nmotor: {}\r\n{p}", hw.vendor, cfg.engine_path_for(hw.vendor).display()),
            Err(e) => format!("ERRO: {e}\r\n"),
        };
        let _ = std::fs::write(&saida, texto);
        return;
    }

    if let Some(i) = args.iter().position(|a| a == "--gerar-chave") {
        let Some(pasta) = args.get(i + 1) else { return };
        match atualizar::gerar_chave(Path::new(pasta)) {
            Ok((privada, publica)) => message_box(&format!(
                "Chaves ECDSA P-256 criadas.\n\nPRIVADA (nunca publicar):\n{}\n\nPÚBLICA:\n{}",
                privada.display(),
                publica.display()
            )),
            Err(e) => {
                message_box(&e);
                std::process::exit(1);
            }
        }
        return;
    }

    if let Some(i) = args.iter().position(|a| a == "--assinar") {
        let (Some(zip), Some(chave)) = (args.get(i + 1), args.get(i + 2)) else {
            std::process::exit(2);
        };
        match atualizar::assinar_pacote(Path::new(zip), Path::new(chave)) {
            Ok(_) => std::process::exit(0),
            Err(e) => {
                let _ = std::fs::write(format!("{zip}.sig.erro.txt"), e);
                std::process::exit(1);
            }
        }
    }

    if let Some(i) = args.iter().position(|a| a == "--conferir") {
        let Some(zip) = args.get(i + 1) else {
            std::process::exit(2);
        };
        match atualizar::conferir_pacote(Path::new(zip)) {
            Ok(()) => std::process::exit(0),
            Err(e) => {
                let _ = std::fs::write(format!("{zip}.sig.erro.txt"), e);
                std::process::exit(1);
            }
        }
    }

    if let Some(i) = args.iter().position(|a| a == "--criar-exe-direto") {
        let Some(destino) = args.get(i + 1) else {
            std::process::exit(2);
        };
        let exe = std::env::current_exe().unwrap_or_else(|_| config::exe_dir().join(config::NOME_EXE));
        match icone::criar_exe_direto(&exe, Path::new(destino)) {
            Ok(_) => std::process::exit(0),
            Err(e) => {
                message_box(&e);
                std::process::exit(1);
            }
        }
    }

    atualizar::limpar_restos(&cfg.engine_path());
    if !config::file().exists() {
        let _ = cfg.save();
    }
    let atualizado = args
        .iter()
        .position(|a| a == "--atualizado")
        .and_then(|i| args.get(i + 1))
        .cloned();
    ui::run(cfg, atualizado);
}

/// `--testar-proton <arquivo>`: prepara o Proton se preciso, roda `larp config` por ele (não abre o jogo) e grava tudo no
/// arquivo. Não grava as configurações.
#[cfg(not(windows))]
fn testar_proton(mut cfg: config::Launcher, saida: &Path) -> i32 {
    use std::io::Write;
    let Ok(mut arq) = std::fs::File::create(saida) else { return 2 };
    let mut anotar = |linha: String| {
        eprintln!("{linha}");
        let _ = writeln!(arq, "{linha}");
    };
    setup::preparar_primeiro_uso(&mut cfg);
    anotar(format!("pasta: {}", proton::pasta().display()));
    anotar(format!("dados: {}", config::dados_dir().display()));
    anotar(format!("jogo: {}", cfg.game_dir));
    anotar(format!("requisitos: {:?}", proton::conferir_sistema()));
    anotar(format!("estado antes: {}", nome_estado(&proton::estado())));
    let mut ultimo = (String::new(), 0);
    let resultado = proton::instalar(
        &mut |feito, total, texto| {
            // Uma linha por etapa e a cada 10%.
            let passo = (feito * 10).checked_div(total).unwrap_or(0);
            if ultimo != (texto.to_owned(), passo) {
                ultimo = (texto.to_owned(), passo);
                anotar(format!("  {texto}: {feito} de {total}"));
            }
        },
        &std::sync::atomic::AtomicBool::new(false),
    );
    match resultado {
        Ok(msg) => anotar(msg),
        Err(e) => {
            anotar(format!("ERRO: {e}"));
            return 1;
        }
    }
    anotar(format!("estado depois: {}", nome_estado(&proton::estado())));
    let _ = launch::preparar_driver(&cfg, &cfg.engine_dir_for(hardware::GpuVendor::Amd));
    let engine = cfg.engine_path_for(hardware::GpuVendor::Amd);
    let mut cmd = match motor::comando(&cfg, &engine) {
        Ok(c) => c,
        Err(e) => {
            anotar(format!("ERRO: {e}"));
            return 1;
        }
    };
    cmd.arg("config").current_dir(config::base_dir());
    cmd.envs(launch::env_vars_para_execucao(
        &cfg,
        &cfg.engine_dir_for(hardware::GpuVendor::Amd),
        &cfg.cache_path(),
        &cfg.data_path(),
        &cfg.logs_path(),
    ));
    anotar(format!("comando: {cmd:?}"));
    for (k, v) in cmd.get_envs() {
        if let Some(v) = v {
            anotar(format!("env: {}={}", k.to_string_lossy(), v.to_string_lossy()));
        }
    }
    match cmd.stdin(std::process::Stdio::null()).output() {
        Ok(o) => {
            anotar(format!("saída: {}", o.status));
            anotar(format!("--- stdout\n{}", String::from_utf8_lossy(&o.stdout)));
            anotar(format!("--- stderr\n{}", String::from_utf8_lossy(&o.stderr)));
            i32::from(!o.status.success() || o.stdout.is_empty())
        }
        Err(e) => {
            anotar(format!("ERRO: {e}"));
            1
        }
    }
}

#[cfg(not(windows))]
fn nome_estado(e: &proton::Estado) -> String {
    match e {
        proton::Estado::Pronto => "pronto".to_owned(),
        proton::Estado::Falta(o_que) => format!("falta {}", o_que.join(", ")),
    }
}

/// Um aviso numa janela do sistema, no idioma atual.
pub(crate) fn message_box(text: &str) {
    sistema::avisar(&i18n::tr(text));
}
