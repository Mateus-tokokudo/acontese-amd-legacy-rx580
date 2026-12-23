//! O RADV no Windows: quando pode, como entra no processo do jogo e quando sai sozinho.
//!
//! Regras: só a combinação testada; nada é instalado; o driver da AMD continua no PC; o arquivo conferido por SHA-256;
//! um teste curto na placa antes de ligar; e, se o Windows registrar uma queda de vídeo ou um desligamento forçado
//! durante o uso, o lançador volta sozinho para o driver da AMD.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::Teste;

/// A única combinação em que este porte do driver foi testado.
const DRIVER_TESTADO: &str = "31.0.21923.11000";
const PLACA_TESTADA: u32 = 0x6FDF;
const CORE: &str = "d3d12core.dll";
const LISTAS: [&str; 4] = ["created-shaders.bin", "quad-pipelines.txt", "drawn-pipelines.txt", "created-pipelines.bin"];
const MARCA: &str = "radv_em_uso.txt";

/// Uma condição para usar o RADV: se está atendida e o que ela é.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Condicao {
    pub ok: bool,
    pub texto: String,
}

pub fn como_funciona() -> &'static [&'static str] {
    &[
        "RADV é o driver aberto da AMD usado no Linux. Aqui ele vem dentro do pacote e só o jogo usa.",
        "Nada é instalado: o driver da AMD continua no Windows e todos os outros programas seguem com ele.",
        "Antes de ligar, o launcher testa o driver na sua placa por alguns segundos.",
        "Na primeira vez o jogo prepara os shaders de novo, porque cada driver tem os seus.",
        "Desligar é só um clique, sem reiniciar.",
    ]
}

pub fn riscos() -> &'static [&'static str] {
    &[
        "É experimental. O suporte à RX 580 é um porte nosso, não é um driver oficial da AMD nem do projeto Mesa.",
        "Pode travar o jogo, a tela ou o PC inteiro. Salve o que estiver aberto antes de jogar.",
        "Só foi testado por nós em um PC, com uma sessão de 56 minutos sem quedas. Live e gravação longas não foram testadas.",
        "A memória do PC usada pelo jogo cresce aos poucos em sessões longas (de 1,2 para 3 GB em 50 minutos). Ainda estamos investigando.",
        "O ganho que medimos foi de 17 a 19% de FPS, no nosso PC. No seu pode ser menor.",
        "Se o Windows registrar uma queda de vídeo ou um desligamento forçado, o launcher volta sozinho ao driver da AMD.",
    ]
}

/// `placa` e `driver` como o Windows informa; `vram_mb` da placa.
pub fn condicoes(engine_dir: &Path, placa: u32, driver: &str, vram_mb: u64) -> Vec<Condicao> {
    avaliar(&Situacao {
        placa,
        driver: driver.to_owned(),
        vram_mb,
        avx2: std::arch::is_x86_feature_detected!("avx2"),
        hags: agendamento_por_hardware(),
        elevado: elevado(),
        arquivos: arquivos_ok(engine_dir),
    })
}

struct Situacao {
    placa: u32,
    driver: String,
    vram_mb: u64,
    avx2: bool,
    hags: bool,
    elevado: bool,
    arquivos: bool,
}

fn avaliar(s: &Situacao) -> Vec<Condicao> {
    let c = |ok: bool, sim: String, nao: String| Condicao { ok, texto: if ok { sim } else { nao } };
    vec![
        c(
            s.placa == PLACA_TESTADA,
            "Placa testada: RX 580 2048SP".to_owned(),
            "Só funciona na RX 580 2048SP (código 6FDF). A sua placa é outra".to_owned(),
        ),
        c(s.vram_mb > 7000, "Placa de 8 GB".to_owned(), "A placa precisa ter 8 GB de memória".to_owned()),
        c(
            s.driver == DRIVER_TESTADO,
            format!("Driver da AMD testado: {}", s.driver),
            format!("Precisa do driver da AMD {DRIVER_TESTADO}. O seu é {}", if s.driver.is_empty() { "desconhecido" } else { &s.driver }),
        ),
        c(s.avx2, "Processador compatível (AVX2)".to_owned(), "O processador precisa ter AVX2".to_owned()),
        c(
            !s.hags,
            "Agendamento de GPU por hardware desligado".to_owned(),
            "Desligue o agendamento de GPU por hardware nas Configurações do Windows (Tela > Elementos gráficos) e reinicie".to_owned(),
        ),
        c(
            !s.elevado,
            "Launcher aberto sem administrador".to_owned(),
            "Abra o launcher normalmente, sem \"Executar como administrador\"".to_owned(),
        ),
        c(
            s.arquivos,
            "Arquivos do RADV conferidos".to_owned(),
            "Os arquivos do RADV não estão no pacote ou foram alterados".to_owned(),
        ),
    ]
}

fn pasta(engine_dir: &Path) -> PathBuf {
    engine_dir.join("radv")
}

fn arquivos_ok(engine_dir: &Path) -> bool {
    let p = pasta(engine_dir);
    ["vulkan_radeon.dll", "radeon_icd.json"].iter().all(|n| crate::launch::arquivo_confiavel(&p.join(n), &format!("radv/{n}")))
}

/// As variáveis que colocam o RADV só no processo que as recebe.
fn ambiente_do_driver(engine_dir: &Path) -> Vec<(String, String)> {
    [
        ("VK_DRIVER_FILES", pasta(engine_dir).join("radeon_icd.json").to_string_lossy().into_owned()),
        // Camadas de outros programas (gravação, medidores) não foram testadas com este driver.
        ("VK_LOADER_LAYERS_DISABLE", "~implicit~".to_owned()),
        ("radv_enable_float16_gfx8", "true".to_owned()),
        ("radv_disable_aniso_single_level", "true".to_owned()),
        ("radv_disable_trunc_coord", "true".to_owned()),
        ("radv_device_coherent_memory", "true".to_owned()),
    ]
    .map(|(k, v)| (k.to_owned(), v))
    .to_vec()
}

/// O ambiente do jogo com o RADV: o driver, o cache dele e o que muda no motor em relação ao driver da AMD.
pub fn ambiente(engine_dir: &Path, cache_dir: &Path) -> Vec<(String, String)> {
    let mut v = ambiente_do_driver(engine_dir);
    v.push(("MESA_SHADER_CACHE_DIR".to_owned(), cache_dir.join("mesa").to_string_lossy().into_owned()));
    v.extend(
        [
            ("VKD3D_CONFIG", "no_staggered_submit,no_descriptor_heap,pipeline_library_app_cache"),
            // Contornos de defeitos do driver da AMD, que o RADV não tem.
            ("LARP_HEAP_FIRST_LANE", "0"),
            ("LARP_NO_LIVE_QUADS", "0"),
            ("LARP_LOOP_EXIT", "0"),
            ("LARP_JOIN_EDGES", "0"),
            ("LARP_BORDERLESS_EXACT", "1"),
        ]
        .map(|(k, v)| (k.to_owned(), v.to_owned())),
    );
    v
}

/// Testa o driver num processo separado, para uma queda dele não derrubar o lançador.
pub fn testar_na_placa(engine_dir: &Path) -> Result<Teste, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let saida = std::env::temp_dir().join(format!("acontese_vulkan_{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&saida);
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--testar-vulkan").arg(&saida).envs(ambiente_do_driver(engine_dir));
    let mut filho = crate::sistema::sem_janela(&mut cmd).spawn().map_err(|e| format!("não deu para abrir o teste: {e}"))?;
    let inicio = Instant::now();
    let fim = loop {
        match filho.try_wait().map_err(|e| e.to_string())? {
            Some(s) => break s,
            None if inicio.elapsed() > Duration::from_secs(30) => {
                let _ = filho.kill();
                let _ = filho.wait();
                return Err("o teste não terminou em 30 segundos".to_owned());
            }
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    };
    let texto = std::fs::read_to_string(&saida).unwrap_or_default();
    let _ = std::fs::remove_file(&saida);
    if texto.is_empty() {
        return Err(format!("o driver caiu durante o teste ({fim})"));
    }
    let t = ler_teste(&texto)?;
    if !t.radv {
        return Err(format!("o Windows abriu outro driver ({})", t.driver));
    }
    if t.device_id != PLACA_TESTADA || t.memoria_mb < 7000 {
        return Err(format!("resposta inesperada da placa ({:04X}, {} MB)", t.device_id, t.memoria_mb));
    }
    Ok(t)
}

fn ler_teste(texto: &str) -> Result<Teste, String> {
    let mut linhas = texto.lines();
    if linhas.next() != Some("ok") {
        return Err(linhas.next().unwrap_or("sem resposta do driver").to_owned());
    }
    let campo = |k: &str| texto.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).unwrap_or_default().to_owned();
    Ok(Teste {
        placa: campo("placa"),
        driver: campo("driver"),
        device_id: u32::from_str_radix(&campo("id"), 16).unwrap_or(0),
        radv: campo("radv") == "true",
        memoria_mb: campo("memoria_mb").parse().unwrap_or(0),
    })
}

/// Deixa ao lado do motor o `d3d12core.dll` do driver escolhido: com o RADV, a variante que libera as baricêntricas, que
/// o driver da AMD não tem.
pub fn escolher_core(engine_dir: &Path, radv: bool) -> Result<(), String> {
    let arquivo = engine_dir.join(CORE);
    let Ok(atual) = std::fs::read(&arquivo) else {
        return if radv { Err(format!("falta o {CORE} do pacote")) } else { Ok(()) };
    };
    let sha = |b: &[u8]| crate::atualizar::sha256_bytes(b).map(|h| crate::atualizar::para_hex(&h)).unwrap_or_default();
    let novo = match crate::vkd3d::variante(&atual, radv, sha) {
        Ok(Some(novo)) => novo,
        Ok(None) => return Ok(()),
        // Um motor escolhido à mão pode ter outro vkd3d: com o driver da AMD, fica o que está lá.
        Err(e) => return if radv { Err(e) } else { Ok(()) },
    };
    let tmp = engine_dir.join("d3d12core.dll.novo");
    std::fs::write(&tmp, novo).map_err(|e| format!("não deu para gravar o {CORE}: {e}"))?;
    std::fs::rename(&tmp, &arquivo).map_err(|e| format!("não deu para trocar o {CORE} (o jogo está aberto?): {e}"))
}

/// Na primeira vez com o RADV, leva as listas do que o jogo já compilou com o driver da AMD: assim ele prepara tudo no
/// menu, em vez de parar durante o jogo. `antes` é a pasta de cache normal e `agora` a do RADV. As listas ficam em
/// `pipelines/<forma dos shaders>/`.
pub fn copiar_listas(antes: &Path, agora: &Path) {
    let Ok(formas) = std::fs::read_dir(antes.join("pipelines")) else { return };
    for forma in formas.flatten().filter(|e| e.path().is_dir()) {
        let destino = agora.join("pipelines").join(forma.file_name());
        // Só com o cache do RADV vazio: as listas se referem umas às outras e não podem ser misturadas.
        if destino.join(LISTAS[0]).exists() || destino.join(LISTAS[1]).exists() {
            continue;
        }
        let _ = std::fs::create_dir_all(&destino);
        // A lista de pipelines por último: se faltar espaço no meio, ela não aponta para shaders que não vieram.
        for nome in LISTAS {
            let de = forma.path().join(nome);
            if de.is_file() && std::fs::copy(&de, destino.join(nome)).is_err() {
                for n in LISTAS {
                    let _ = std::fs::remove_file(destino.join(n));
                }
                break;
            }
        }
    }
}

fn agora_s() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Anota que o jogo abriu com o RADV, para `houve_queda` conferir depois.
pub fn marcar_uso(base: &Path) {
    let _ = std::fs::write(base.join(MARCA), agora_s().to_string());
}

/// Se o Windows registrou, desde a última abertura com o RADV, que o driver de vídeo parou (evento 4101) ou que o PC
/// desligou sem encerrar (evento 41). A anotação é apagada; só chame com o jogo fechado.
pub fn houve_queda(base: &Path) -> bool {
    let marca = base.join(MARCA);
    let Some(inicio) = std::fs::read_to_string(&marca).ok().and_then(|t| t.trim().parse::<u64>().ok()) else { return false };
    let _ = std::fs::remove_file(&marca);
    let ms = agora_s().saturating_sub(inicio).saturating_add(5) * 1000;
    let consulta = format!("*[System[(EventID=41 or EventID=4101) and TimeCreated[timediff(@SystemTime) <= {ms}]]]");
    let mut cmd = std::process::Command::new("wevtutil.exe");
    cmd.args(["qe", "System", "/c:1", "/f:text", &format!("/q:{consulta}")]);
    crate::sistema::sem_janela(&mut cmd).output().is_ok_and(|o| o.status.success() && !o.stdout.trim_ascii().is_empty())
}

/// O agendamento de GPU por hardware (HAGS) está ligado.
fn agendamento_por_hardware() -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
    use windows_sys::w;
    let (mut valor, mut tam) = (0u32, 4u32);
    // SAFETY: os textos são constantes terminadas em nulo; `valor` tem os 4 bytes informados em `tam`.
    let r = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!(r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers"),
            w!("HwSchMode"),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            (&raw mut valor).cast(),
            &mut tam,
        )
    };
    r == 0 && valor == 2
}

/// Este processo é de administrador: nesse caso o Vulkan ignora `VK_DRIVER_FILES`.
fn elevado() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let mut token = std::ptr::null_mut();
    // SAFETY: `token` é fechado aqui e o buffer tem o tamanho de TOKEN_ELEVATION.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut e = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut n = 0;
        let ok = GetTokenInformation(token, TokenElevation, (&raw mut e).cast(), size_of::<TOKEN_ELEVATION>() as u32, &mut n);
        CloseHandle(token);
        ok != 0 && e.TokenIsElevated != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn certa() -> Situacao {
        Situacao { placa: 0x6FDF, driver: DRIVER_TESTADO.to_owned(), vram_mb: 8192, avx2: true, hags: false, elevado: false, arquivos: true }
    }

    #[test]
    fn so_a_combinacao_testada_passa() {
        assert!(avaliar(&certa()).iter().all(|c| c.ok));
        let falhas = |s: Situacao| avaliar(&s).iter().filter(|c| !c.ok).count();
        assert_eq!(falhas(Situacao { placa: 0x67DF, ..certa() }), 1);
        assert_eq!(falhas(Situacao { driver: "31.0.21924.1".to_owned(), ..certa() }), 1);
        assert_eq!(falhas(Situacao { vram_mb: 4096, ..certa() }), 1);
        assert_eq!(falhas(Situacao { avx2: false, ..certa() }), 1);
        assert_eq!(falhas(Situacao { hags: true, ..certa() }), 1);
        assert_eq!(falhas(Situacao { elevado: true, ..certa() }), 1);
        assert_eq!(falhas(Situacao { arquivos: false, ..certa() }), 1);
    }

    #[test]
    fn le_a_resposta_do_teste() {
        let t = ler_teste("ok\nplaca=RX 580\ndriver=radv\nid=6FDF\nradv=true\nmemoria_mb=8192\n").unwrap();
        assert_eq!((t.device_id, t.radv, t.memoria_mb), (0x6FDF, true, 8192));
        assert_eq!(ler_teste("erro\nsem placa\n").unwrap_err(), "sem placa");
        assert!(ler_teste("").is_err());
    }

    #[test]
    fn listas_vao_uma_vez_so() {
        let p = std::env::temp_dir().join(format!("acontese-listas-{}", std::process::id()));
        let (a, b) = (p.join("a"), p.join("b"));
        let forma = |r: &Path| r.join("pipelines").join("forma-v1");
        std::fs::create_dir_all(forma(&a).join("blobs-driver-amd")).unwrap();
        std::fs::write(forma(&a).join("created-shaders.bin"), b"1").unwrap();
        std::fs::write(forma(&a).join("created-pipelines.bin"), b"1").unwrap();
        copiar_listas(&a, &b);
        std::fs::write(forma(&a).join("created-pipelines.bin"), b"22").unwrap();
        copiar_listas(&a, &b);
        assert_eq!(std::fs::read(forma(&b).join("created-pipelines.bin")).unwrap(), b"1");
        assert!(!forma(&b).join("blobs-driver-amd").exists(), "o que o driver da AMD compilou não vai");
        let _ = std::fs::remove_dir_all(p);
    }

    #[test]
    fn sem_anotacao_nao_ha_queda() {
        assert!(!houve_queda(&std::env::temp_dir().join("acontese-nao-existe")));
    }
}
