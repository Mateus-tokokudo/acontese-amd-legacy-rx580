//! Pacote de suporte: junta os registros, as configurações e um resumo do PC num `.zip` dentro da pasta de logs, sem o
//! nome do usuário nem o do computador, para a pessoa anexar no relato. É feito aqui, sem o motor: funciona também
//! quando ele falta ou não abre. Veio do launcher do Acontese 1.11.1, adaptado para cá e para o Linux.

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::config::{self, Launcher};
use crate::hardware::{GpuVendor, HardwareInfo};
use crate::{larp_cfg, setup, telemetry};

/// De um log maior que a soma dos dois, vão o começo (placa, driver, motor) e o fim (a queda).
const COMECO: u64 = 2 << 20;
const FIM: u64 = 14 << 20;

/// Cria o pacote e devolve o caminho dele.
pub fn exportar(cfg: &Launcher, vendor: GpuVendor) -> Result<PathBuf, String> {
    let nomes = Nomes::deste_pc();
    let logs = cfg.logs_path();
    let hw = crate::hardware::detectar(&cfg.engine_path_for(vendor), &logs);
    let (mut entradas, faltam) = juntar(&arquivos(cfg), &nomes);
    if !entradas.iter().any(|(nome, _)| nome.starts_with("logs/")) {
        return Err("ainda não há registros para mandar: abra o jogo pelo menos uma vez".to_owned());
    }
    entradas.insert(0, ("resumo.txt".to_owned(), nomes.limpar(&resumo(cfg, &hw, &faltam)).into_bytes()));
    gravar_novo(&logs, &format!("acontese-amdlegacy-logs-{}", carimbo()), &montar_zip(&entradas)?)
}

/// O que vai no pacote, com o nome dentro dele. O `.dmp` da queda fica de fora: é uma cópia da memória do jogo.
fn arquivos(cfg: &Launcher) -> Vec<(String, PathBuf)> {
    let (logs, dados, base) = (cfg.logs_path(), cfg.data_path(), config::base_dir());
    let mut lista = Vec::new();
    for nome in ["play.log", "play.anterior.log", "vkd3d.log", "vkd3d.anterior.log", "preload.log", "telemetry.jsonl", "indiano_mod.log"] {
        lista.push((format!("logs/{nome}"), logs.join(nome)));
    }
    lista.push(("logs/stalls.log".to_owned(), dados.join("stalls.log")));
    let toml = config::file();
    let nome_toml = toml.file_name().map_or_else(|| "launcher.toml".to_owned(), |n| n.to_string_lossy().into_owned());
    lista.push((format!("config/{nome_toml}"), toml));
    lista.push(("config/options.ini".to_owned(), larp_cfg::options_ini_path()));
    lista.push(("config/controls.ini".to_owned(), larp_cfg::controls_ini_path(cfg)));
    lista.push(("config/rx580_env.txt".to_owned(), base.join("rx580_env.txt")));
    if let Some(titulo) = larp_cfg::settings_ini_path(cfg).as_deref().and_then(Path::parent) {
        lista.push(("logs/crashes.log".to_owned(), titulo.join("crashes.log")));
        for nome in ["settings.ini", "menu_style.ini"] {
            lista.push((format!("config/{nome}"), titulo.join(nome)));
        }
        lista.extend(quedas(&titulo.join("temp")));
    }
    lista
}

/// Os relatos de queda mais novos que o próprio jogo gravou (`*.crash.log`).
fn quedas(pasta: &Path) -> Vec<(String, PathBuf)> {
    let mut achados: Vec<_> = std::fs::read_dir(pasta)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".crash.log"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    achados.sort();
    achados.into_iter().rev().take(3).enumerate().map(|(i, (_, p))| (format!("logs/queda-{}.log", i + 1), p)).collect()
}

type Entradas = Vec<(String, Vec<u8>)>;

/// Lê e limpa cada arquivo; o que não deu para ler vai na segunda lista.
fn juntar(arquivos: &[(String, PathBuf)], nomes: &Nomes) -> (Entradas, Vec<String>) {
    let (mut entradas, mut faltam) = (Vec::new(), Vec::new());
    for (nome, caminho) in arquivos {
        match ler_texto(caminho) {
            Ok(texto) if texto.trim().is_empty() => faltam.push(format!("{nome}: vazio")),
            Ok(texto) => entradas.push((nome.clone(), nomes.limpar(&texto).into_bytes())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => faltam.push(format!("{nome}: não existe")),
            Err(e) => faltam.push(format!("{nome}: não deu para ler ({e})")),
        }
    }
    (entradas, faltam)
}

fn resumo(cfg: &Launcher, hw: &HardwareInfo, faltam: &[String]) -> String {
    let motor = cfg.engine_path_for(hw.vendor);
    let liga = |v: bool| if v { "ligado" } else { "desligado" };
    let mut linhas = vec![
        crate::launch::cabecalho_do_registro(&crate::launch::nome_do_driver(cfg, hw)),
        format!("Sistema: {} ({})", hw.os_label(), std::env::consts::OS),
        format!("Placa: {} ({}, {:#06x}), {} MB", hw.gpu_nome, hw.vendor.nome(), hw.device_id, hw.vram_mb),
        format!("Driver do sistema: {}", hw.driver_version),
        format!("RAM: {} MB, {} threads", hw.ram_total_mb, hw.cpu_threads),
        format!("Motor: {} ({})", motor.display(), if motor.is_file() { "instalado" } else { "NÃO ESTÁ LÁ" }),
        format!("Pasta do jogo: {}", setup::validar_pasta_jogo(&cfg.game_dir).mensagem()),
        String::new(),
        format!("Modo: {}, console: {}, resolução: {}", cfg.perfil, cfg.console, cfg.resolution),
        format!("Upscaler: {} {}", cfg.upscaler, cfg.upscaler_mode),
        format!("Geração de quadros: {} ({})", cfg.frame_generation, cfg.frame_generator),
        format!("Mod menu: {}, trabalho em paralelo na placa: {}", liga(cfg.mod_menu), liga(cfg.fila_paralela)),
    ];
    if !faltam.is_empty() {
        linhas.push(String::new());
        linhas.push("Ficaram de fora:".to_owned());
        linhas.extend(faltam.iter().map(|f| format!("  {f}")));
    }
    linhas.join("\r\n") + "\r\n"
}

/// O texto do arquivo, sem as cores de terminal; de um muito grande, o começo e o fim.
/// O motor pode estar escrevendo nele: o que crescer durante a leitura fica de fora.
fn ler_texto(caminho: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(caminho)?;
    let tamanho = f.metadata()?.len();
    let mut bytes = Vec::new();
    if tamanho <= COMECO + FIM {
        f.take(COMECO + FIM).read_to_end(&mut bytes)?;
        return Ok(telemetry::strip_ansi(&String::from_utf8_lossy(&bytes)));
    }
    (&mut f).take(COMECO).read_to_end(&mut bytes)?;
    // Corta nas quebras de linha: uma linha pela metade poderia esconder um nome da limpeza.
    bytes.truncate(bytes.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1));
    let mut fim = Vec::new();
    f.seek(SeekFrom::Start(tamanho - FIM))?;
    f.take(FIM).read_to_end(&mut fim)?;
    let corte = fim.iter().position(|&b| b == b'\n').map_or(fim.len(), |i| i + 1);
    let cortados = tamanho - bytes.len() as u64 - (fim.len() - corte) as u64;
    bytes.extend(format!("\n[... {} MB cortados pelo launcher ...]\n\n", cortados >> 20).bytes());
    bytes.extend_from_slice(&fim[corte..]);
    Ok(telemetry::strip_ansi(&String::from_utf8_lossy(&bytes)))
}

/// Os nomes deste PC, que não podem ir no pacote.
struct Nomes {
    usuario: String,
    computador: String,
}

impl Nomes {
    fn deste_pc() -> Self {
        let var = |nome: &str| std::env::var(nome).unwrap_or_default().trim().to_owned();
        #[cfg(windows)]
        let (usuario, computador) = (var("USERNAME"), var("COMPUTERNAME"));
        #[cfg(not(windows))]
        let (usuario, computador) = (var("USER"), std::fs::read_to_string("/etc/hostname").unwrap_or_default().trim().to_owned());
        Self { usuario, computador }
    }

    fn limpar(&self, texto: &str) -> String {
        let t = limpar_pastas_de_usuario(texto);
        let t = trocar_palavra(&t, &self.usuario, "<usuario>");
        trocar_palavra(&t, &self.computador, "<computador>")
    }
}

/// `C:\Users\Fulano\...` e `/home/fulano/...` viram `C:\Users\<usuario>\...` e `/home/<usuario>/...`, com qualquer
/// barra (`\`, `\\` ou `/`).
fn limpar_pastas_de_usuario(texto: &str) -> String {
    let t = trocar_depois_de(texto, "users", false);
    trocar_depois_de(&t, "home", true)
}

/// Troca o nome da pasta que vem logo depois de `pasta`; com `so_apos_barra`, `pasta` precisa ter uma barra antes.
fn trocar_depois_de(texto: &str, pasta: &str, so_apos_barra: bool) -> String {
    // Só ASCII muda de caixa: as posições são as mesmas nos dois textos.
    let minusculo = texto.to_ascii_lowercase();
    let mut saida = String::with_capacity(texto.len());
    let mut p = 0;
    while let Some(i) = minusculo[p..].find(pasta) {
        let depois = p + i + pasta.len();
        let barras = texto[depois..].bytes().take_while(|b| matches!(b, b'\\' | b'/')).count();
        let vale = barras > 0 && (!so_apos_barra || texto[..p + i].ends_with(['\\', '/']));
        saida.push_str(&texto[p..depois + barras]);
        p = depois + barras;
        if !vale {
            continue;
        }
        let resto = &texto[p..];
        let fim = resto.find(|c: char| "\\/\"'<>|:*?".contains(c) || c.is_control()).unwrap_or(resto.len());
        // Sem outra barra depois, um espaço pode já ser o resto da frase.
        let mut nome = &resto[..fim];
        if !resto[fim..].starts_with(['\\', '/']) {
            nome = nome.split(' ').next().unwrap_or(nome);
        }
        if !nome.is_empty() {
            saida.push_str("<usuario>");
            p += nome.len();
        }
    }
    saida.push_str(&texto[p..]);
    saida
}

/// Nomes de usuário que não dizem quem é a pessoa e aparecem no registro com outro sentido.
const NOMES_COMUNS: [&str; 9] = ["linux", "windows", "user", "usuario", "admin", "administrator", "administrador", "steam", "deck"];

/// Troca `nome` onde ele é uma palavra inteira, sem diferenciar maiúsculas. Nome muito curto ou comum fica: trocaria
/// pedaços do registro que não são nome de ninguém.
fn trocar_palavra(texto: &str, nome: &str, por: &str) -> String {
    if nome.chars().count() < 3 || NOMES_COMUNS.contains(&nome.to_ascii_lowercase().as_str()) {
        return texto.to_owned();
    }
    let (minusculo, alvo) = (texto.to_ascii_lowercase(), nome.to_ascii_lowercase());
    let letra = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let mut saida = String::with_capacity(texto.len());
    let mut p = 0;
    while let Some(i) = minusculo[p..].find(&alvo) {
        let (inicio, fim) = (p + i, p + i + alvo.len());
        let inteira = !letra(texto[..inicio].chars().next_back()) && !letra(texto[fim..].chars().next());
        saida.push_str(&texto[p..inicio]);
        saida.push_str(if inteira { por } else { &texto[inicio..fim] });
        p = fim;
    }
    saida.push_str(&texto[p..]);
    saida
}

/// Um `.zip` comum (deflate), com os nomes em UTF-8.
fn montar_zip(entradas: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let grande = |_| "os logs são grandes demais para um zip".to_owned();
    let mut zip = Vec::new();
    let mut indice = Vec::new();
    for (nome, dados) in entradas {
        let mut saida = vec![0u8; zlib_rs::compress_bound(dados.len())];
        let config = zlib_rs::DeflateConfig { window_bits: -15, ..Default::default() };
        let (comprimido, rc) = zlib_rs::compress_slice(&mut saida, dados, config);
        if rc != zlib_rs::ReturnCode::Ok {
            return Err(format!("{nome}: não deu para compactar ({rc:?})"));
        }
        let inicio = u32::try_from(zip.len()).map_err(grande)?;
        // Versão 2.0, nomes em UTF-8, deflate, 01/01/1980 00:00 (o formato exige uma data válida).
        let mut comum = Vec::new();
        for v in [20u16, 1 << 11, 8, 0, 0x21] {
            comum.extend(v.to_le_bytes());
        }
        comum.extend(setup::crc32(dados).to_le_bytes());
        comum.extend(u32::try_from(comprimido.len()).map_err(grande)?.to_le_bytes());
        comum.extend(u32::try_from(dados.len()).map_err(grande)?.to_le_bytes());
        comum.extend(u16::try_from(nome.len()).map_err(grande)?.to_le_bytes());
        comum.extend(0u16.to_le_bytes());

        zip.extend(b"PK\x03\x04");
        zip.extend(&comum);
        zip.extend(nome.as_bytes());
        zip.extend_from_slice(comprimido);

        indice.extend(b"PK\x01\x02");
        indice.extend(20u16.to_le_bytes());
        indice.extend(&comum);
        // Comentário, disco, atributos internos (2 bytes cada) e externos (4).
        indice.extend([0u8; 10]);
        indice.extend(inicio.to_le_bytes());
        indice.extend(nome.as_bytes());
    }
    let n = u16::try_from(entradas.len()).map_err(grande)?.to_le_bytes();
    let inicio = u32::try_from(zip.len()).map_err(grande)?;
    let tamanho = u32::try_from(indice.len()).map_err(grande)?;
    zip.extend(indice);
    zip.extend(b"PK\x05\x06\0\0\0\0");
    zip.extend(n);
    zip.extend(n);
    zip.extend(tamanho.to_le_bytes());
    zip.extend(inicio.to_le_bytes());
    zip.extend(0u16.to_le_bytes());
    Ok(zip)
}

/// Grava `<nome>.zip` em `pasta` sem trocar um pacote que já esteja lá.
fn gravar_novo(pasta: &Path, nome: &str, dados: &[u8]) -> Result<PathBuf, String> {
    std::fs::create_dir_all(pasta).map_err(|e| format!("não deu para criar {}: {e}", pasta.display()))?;
    for n in 1..100 {
        let destino = pasta.join(if n == 1 { format!("{nome}.zip") } else { format!("{nome}-{n}.zip") });
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&destino) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(dados) {
                    drop(f);
                    let _ = std::fs::remove_file(&destino);
                    return Err(format!("não deu para gravar {}: {e}", destino.display()));
                }
                return Ok(destino);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("não deu para criar {}: {e}", destino.display())),
        }
    }
    Err("já há muitos pacotes com este horário em logs\\".to_owned())
}

/// A hora do computador no nome do arquivo: `27-12-2026_20h10`.
fn carimbo() -> String {
    let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    crate::sistema::data_hora(agora).replace('/', "-").replace(' ', "_").replace(':', "h")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nomes() -> Nomes {
        Nomes { usuario: "Fulano".to_owned(), computador: "PC-DA-SALA".to_owned() }
    }

    #[test]
    fn tira_o_usuario_e_o_computador_com_qualquer_barra() {
        for (entra, sai) in [
            (r"C:\Users\Fulano\AppData", r"C:\Users\<usuario>\AppData"),
            (r#"dir = "c:\\users\\fulano\\jogo""#, r#"dir = "c:\\users\\<usuario>\\jogo""#),
            ("D:/Users/Fulano de Tal/x", "D:/Users/<usuario>/x"),
            (r"C:\Users\Outro falhou", r"C:\Users\<usuario> falhou"),
            (r"C:\Users\José\a e C:\Users\Ana\b", r"C:\Users\<usuario>\a e C:\Users\<usuario>\b"),
            ("host=pc-da-sala, user=FULANO", "host=<computador>, user=<usuario>"),
            ("fulanos users de coração", "fulanos users de coração"),
            (r"C:\Users\", r"C:\Users\"),
            ("/home/ana/jogo e Z:\\home\\ana\\x", "/home/<usuario>/jogo e Z:\\home\\<usuario>\\x"),
            ("home/end keys, /home", "home/end keys, /home"),
            ("/run/media/fulano/HD", "/run/media/<usuario>/HD"),
        ] {
            assert_eq!(nomes().limpar(entra), sai);
        }
    }

    #[test]
    fn nome_curto_ou_vazio_nao_estraga_o_log() {
        let n = Nomes { usuario: "pc".to_owned(), computador: String::new() };
        assert_eq!(n.limpar("pc fps"), "pc fps");
        let n = Nomes { usuario: "linux".to_owned(), computador: String::new() };
        assert_eq!(n.limpar("CachyOS Linux, /home/linux/x"), "CachyOS Linux, /home/<usuario>/x");
    }

    /// O defeito da 0.5.0: o pacote saía sem o `play.log` e o `vkd3d.log`.
    #[test]
    fn os_registros_principais_entram_no_pacote() {
        let pasta = std::env::temp_dir().join(format!("acontese-pacote-{}", std::process::id()));
        std::fs::create_dir_all(pasta.join("temp")).unwrap();
        let mut lista = Vec::new();
        for nome in ["play.log", "vkd3d.log"] {
            std::fs::write(pasta.join(nome), format!("{nome} de C:\\Users\\Fulano\\jogo\n")).unwrap();
            lista.push((format!("logs/{nome}"), pasta.join(nome)));
        }
        lista.push(("logs/telemetry.jsonl".to_owned(), pasta.join("telemetry.jsonl")));
        for n in 0..5 {
            std::fs::write(pasta.join(format!("temp/jogo-{n}.crash.log")), "queda").unwrap();
        }
        std::fs::write(pasta.join("temp/jogo.dmp"), "memória").unwrap();
        let relatos = quedas(&pasta.join("temp"));
        assert_eq!(relatos.len(), 3);
        assert!(relatos.iter().all(|(_, p)| p.to_string_lossy().ends_with(".crash.log")));
        lista.extend(relatos);
        let (entradas, faltam) = juntar(&lista, &nomes());
        let volta = setup::ler_zip(&montar_zip(&entradas).unwrap()).unwrap();
        let texto = |nome: &str| String::from_utf8(volta.iter().find(|(n, _)| n == nome).unwrap().1.clone()).unwrap();
        assert_eq!(texto("logs/play.log"), "play.log de C:\\Users\\<usuario>\\jogo\n");
        assert_eq!(texto("logs/vkd3d.log"), "vkd3d.log de C:\\Users\\<usuario>\\jogo\n");
        assert_eq!(texto("logs/queda-1.log"), "queda");
        assert_eq!(faltam, ["logs/telemetry.jsonl: não existe"]);
        std::fs::remove_dir_all(&pasta).unwrap();
    }

    #[test]
    fn o_zip_volta_igual_pelo_leitor_do_launcher() {
        let entradas = vec![
            ("resumo.txt".to_owned(), "ação\r\n".as_bytes().to_vec()),
            ("logs/vazio.log".to_owned(), Vec::new()),
            ("logs/play.log".to_owned(), b"fps 60\n".repeat(50_000)),
        ];
        let zip = montar_zip(&entradas).unwrap();
        assert!(zip.len() < 20_000);
        assert_eq!(setup::ler_zip(&zip).unwrap(), entradas);
    }

    #[test]
    fn log_enorme_guarda_o_comeco_e_o_fim_em_linhas_inteiras() {
        let pasta = std::env::temp_dir().join(format!("acontese-suporte-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let p = pasta.join("play.log");
        let linha = b"\x1b[2muma linha do log\x1b[0m\n";
        let mut dados = b"primeira\n".to_vec();
        dados.extend(linha.repeat((COMECO + FIM) as usize / linha.len() + 100_000));
        dados.extend(b"queda 0x887A0005\n");
        std::fs::write(&p, &dados).unwrap();
        let t = ler_texto(&p).unwrap();
        assert!(t.starts_with("primeira\n") && t.ends_with("queda 0x887A0005\n"));
        assert!(t.contains("MB cortados pelo launcher"));
        assert!(t.lines().all(|l| l.is_empty() || ["primeira", "uma linha do log", "queda 0x887A0005"].contains(&l) || l.starts_with("[...")));
        let um = gravar_novo(&pasta, "pacote", b"a").unwrap();
        let dois = gravar_novo(&pasta, "pacote", b"b").unwrap();
        assert_ne!(um, dois);
        assert_eq!(std::fs::read(um).unwrap(), b"a");
        std::fs::remove_dir_all(&pasta).unwrap();
    }
}
