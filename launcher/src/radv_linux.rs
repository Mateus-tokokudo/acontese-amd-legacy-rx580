// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! O RADV ajustado para a RX 580, no Linux: o driver do Mesa com o nosso remendo (`third_party/mesa`), só no processo do
//! jogo. Nada é instalado e o driver do sistema continua valendo para todo o resto.
//!
//! Regras: só nas placas RX 580; o arquivo conferido por SHA-256; um teste curto na placa antes de abrir o jogo; e, se o PC
//! reiniciar com o jogo aberto ou a placa cair, o lançador volta sozinho para o driver do sistema.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use super::Teste;
use crate::config::Launcher;

/// A placa dos nossos testes: a RX 580 2048SP. Nela o driver já vem ligado.
const TESTADA: u32 = 0x6FDF;
/// A RX 580 comum (e a 470, 480 e 570): mesmo chip, mas não testamos. A pessoa liga, se quiser.
const DA_FAMILIA: u32 = 0x67DF;
const ARQUIVO: &str = "libvulkan_radeon.so";
/// Existe enquanto o jogo está aberto com o driver ajustado (quem cria e apaga é o comando do jogo, `proton::comando`); se
/// sobrar de outra vez em que o PC foi ligado, ele parou no meio da partida.
const MARCA: &str = "em_uso.txt";
/// Como ele aparece no lançador e no registro da partida.
pub const NOME: &str = "RADV ajustado, Mesa 26.3.3";
/// As opções do driver que o motor novo usa, no formato que o remendo lê: menos esperas entre lotes, vértices
/// reaproveitados e desenho indireto repartido.
const AJUSTES: &str = "a=40 b=904\n";

/// Por que o último teste falhou nesta execução do lançador.
static FALHA: Mutex<Option<String>> = Mutex::new(None);

fn falha() -> Option<String> {
    FALHA.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Esquece uma falha anterior, para testar de novo.
pub fn testar_de_novo() {
    *FALHA.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn origem() -> PathBuf {
    crate::proton::pacote_amd().join("radv").join(ARQUIVO)
}

fn pasta() -> PathBuf {
    crate::proton::pasta().join("driver")
}

/// O arquivo da anotação de uso.
pub fn marca() -> PathBuf {
    pasta().join(MARCA)
}

pub fn como_funciona() -> &'static [&'static str] {
    &[
        "Nada é instalado no sistema: ele fica na pasta do launcher, e os outros programas seguem com o driver de sempre.",
        "Antes de cada partida o launcher testa o driver na placa. Se não passar, o jogo abre com o driver do sistema.",
        "Se o PC parar ou a placa cair durante uma partida, o launcher desliga o driver ajustado e avisa.",
        "Na primeira vez com cada driver o jogo prepara os shaders de novo.",
        "O código das nossas mudanças está no repositório, na pasta third_party/mesa.",
    ]
}

/// O que impede o uso neste PC, em português. `None`: dá para usar.
pub fn impedimento() -> Option<&'static str> {
    static ARQUIVO_OK: OnceLock<bool> = OnceLock::new();
    avaliar(
        crate::hardware::device_id(),
        std::arch::is_x86_feature_detected!("avx2"),
        || *ARQUIVO_OK.get_or_init(|| crate::launch::arquivo_confiavel(&origem(), &format!("radv/{ARQUIVO}"))),
    )
}

fn avaliar(placa: u32, avx2: bool, arquivo: impl Fn() -> bool) -> Option<&'static str> {
    if !matches!(placa, TESTADA | DA_FAMILIA) {
        Some("O driver ajustado é só para a RX 580. A sua placa usa o do sistema")
    } else if !avx2 {
        Some("O driver ajustado precisa de um processador com AVX2. O jogo usa o do sistema")
    } else if !arquivo() {
        Some("O driver ajustado não está no pacote ou foi alterado. Rode o instalador de novo")
    } else {
        None
    }
}

pub fn placa_testada() -> bool {
    crate::hardware::device_id() == TESTADA
}

/// O que a pessoa escolheu; sem escolha, ligado só na placa testada.
pub fn ligado(cfg: &Launcher) -> bool {
    escolhido(&cfg.driver_ajustado, crate::hardware::device_id())
}

fn escolhido(escolha: &str, placa: u32) -> bool {
    match escolha {
        "on" => true,
        "off" => false,
        _ => placa == TESTADA,
    }
}

/// Se o jogo vai abrir com ele: ligado, possível neste PC e sem falha no teste.
pub fn em_uso(cfg: &Launcher) -> bool {
    ligado(cfg) && impedimento().is_none() && falha().is_none()
}

/// Por que o driver está ligado mas não vai ser usado.
pub fn motivo_de_nao_usar(cfg: &Launcher) -> Option<String> {
    if !ligado(cfg) {
        return None;
    }
    impedimento().map(str::to_owned).or_else(falha)
}

fn ambiente_do_driver() -> Vec<(String, String)> {
    let p = |nome: &str| pasta().join(nome).to_string_lossy().into_owned();
    [
        ("VK_DRIVER_FILES", p("icd.json")),
        // O nome antigo da mesma opção: o Vulkan do Ubuntu 22.04 só conhece este.
        ("VK_ICD_FILENAMES", p("icd.json")),
        ("RADV_NOITE_CTL", p("ajustes.txt")),
        // Entra no nome do cache: shaders deste driver não se misturam com os do sistema. Mude ao mudar o compilador.
        ("RADV_NOITE_ID", "aco1".to_owned()),
        ("RADV_NOITE_ONDAS", "52".to_owned()),
        ("RADV_NOITE_REMAT", "1".to_owned()),
        // MB de memória de comandos guardados para reaproveitar: sem isso a memória da placa enche aos poucos.
        ("RADV_NOITE_ESTANTE", "256".to_owned()),
        ("radv_enable_transfer_queue", "true".to_owned()),
        // O que o Mesa 26.3 liga para o vkd3d nesta placa. Ele lê isso de um arquivo do Mesa da distribuição, que pode ser mais
        // velho que o nosso driver (Ubuntu, Debian) ou nem existir (openSUSE).
        ("radv_enable_float16_gfx8", "true".to_owned()),
        ("radv_disable_trunc_coord", "true".to_owned()),
        ("radv_disable_aniso_single_level", "true".to_owned()),
        ("radv_device_coherent_memory", "true".to_owned()),
    ]
    .map(|(k, v)| (k.to_owned(), v))
    .to_vec()
}

/// O que muda no jogo com o driver que vai ser usado: as opções do ajustado e os shaders com as instruções próprias da placa
/// (contas de 16 bits e o produto antigo), que valem também no RADV do sistema se ele as aceitar.
pub fn ambiente(cfg: &Launcher) -> Vec<(String, String)> {
    let mut v = if em_uso(cfg) { ambiente_do_driver() } else { Vec::new() };
    if F16.load(Ordering::Relaxed) {
        v.extend(["LARP_F16_NATIVE", "LARP_LEGACY_NATIVE", "LARP_GCN_FLOAT"].map(|k| (k.to_owned(), "1".to_owned())));
    }
    v
}

/// Se o driver com que o jogo vai abrir aceita os shaders de 16 bits; sem isso, abrir com eles daria erro.
static F16: AtomicBool = AtomicBool::new(false);

/// Deixa pronto o driver da próxima partida e pergunta à placa o que ele aceita. Uma falha não impede o jogo.
pub fn preparar_partida(cfg: &Launcher) {
    let ajustado = if ligado(cfg) { preparar().ok() } else { None };
    let teste = ajustado.or_else(|| super::testar_a_parte(Vec::new()).ok());
    F16.store(teste.is_some_and(|t| t.radv && t.f16), Ordering::Relaxed);
}

/// Copia o driver para a pasta do lançador (o pacote pode estar num disco do Windows) e escreve o que o Vulkan lê.
fn montar() -> Result<(), String> {
    let (de, dir) = (origem(), pasta());
    let erro = |o_que: &str, e: std::io::Error| format!("não deu para {o_que} o driver ajustado: {e}");
    fs::create_dir_all(&dir).map_err(|e| erro("criar a pasta para", e))?;
    let dados = fs::read(&de).map_err(|e| erro("ler", e))?;
    let para = dir.join(ARQUIVO);
    if fs::read(&para).ok().as_ref() != Some(&dados) {
        crate::proton::gravar(&para, &dados)?;
    }
    let caminho = para.to_str().ok_or("a pasta do lançador tem um nome que o Vulkan não lê")?;
    crate::proton::gravar(&dir.join("icd.json"), icd(caminho).as_bytes())?;
    crate::proton::gravar(&dir.join("ajustes.txt"), AJUSTES.as_bytes())
}

fn icd(caminho: &str) -> String {
    let caminho = caminho.replace('\\', "\\\\").replace('"', "\\\"");
    format!("{{\"file_format_version\": \"1.0.1\", \"ICD\": {{\"api_version\": \"1.4.363\", \"library_arch\": \"64\", \"library_path\": \"{caminho}\"}}}}\n")
}

/// Deixa o driver no lugar e o testa na placa. A falha fica guardada, e o jogo abre com o driver do sistema.
pub fn preparar() -> Result<Teste, String> {
    let r = impedimento().map_or(Ok(()), |m| Err(m.to_owned())).and_then(|()| montar()).and_then(|()| {
        let t = super::testar_a_parte(ambiente_do_driver())?;
        if !t.radv || !t.driver.contains("26.3.3") || !matches!(t.device_id, TESTADA | DA_FAMILIA) {
            return Err(format!("o Vulkan abriu outro driver ou outra placa ({}, {})", t.driver, t.placa));
        }
        Ok(t)
    });
    *FALHA.lock().unwrap_or_else(|e| e.into_inner()) = r.as_ref().err().cloned();
    r
}

/// Se o driver do pacote abre a placa sozinho, num PC sem o RADV do sistema.
pub fn basta(cfg: &Launcher) -> bool {
    ligado(cfg) && preparar().is_ok()
}

/// Muda a cada vez que o PC é ligado.
pub const VEZ_LIGADO: &str = "/proc/sys/kernel/random/boot_id";

/// Se o PC parou com o jogo aberto na última partida: a anotação sobrou de outra vez em que ele foi ligado. A desta vez é de
/// um jogo aberto, abrindo ou que acabou de fechar, e fica.
pub fn parou_no_meio() -> bool {
    fs::read_to_string(VEZ_LIGADO).is_ok_and(|agora| sobrou_de_outra_vez(&marca(), &agora))
}

fn sobrou_de_outra_vez(marca: &std::path::Path, agora: &str) -> bool {
    fs::read_to_string(marca).is_ok_and(|vez| vez != agora) && fs::remove_file(marca).is_ok()
}

/// Se o registro é de uma partida com este driver em que a placa caiu.
pub fn placa_caiu(registro: &std::path::Path) -> bool {
    use std::io::{BufRead, BufReader};
    let Ok(f) = fs::File::open(registro) else { return false };
    let mut linhas = BufReader::new(f).split(b'\n').map_while(Result::ok);
    if !linhas.next().is_some_and(|l| String::from_utf8_lossy(&l).contains(NOME)) {
        return false;
    }
    const SINAIS: [&str; 4] = ["DEVICE_LOST", "device removed", "887A0005", "887A0006"];
    linhas.any(|l| {
        let l = String::from_utf8_lossy(&l);
        SINAIS.iter().any(|s| l.contains(s))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_a_rx580_com_o_arquivo_certo() {
        assert_eq!(avaliar(TESTADA, true, || true), None);
        assert_eq!(avaliar(DA_FAMILIA, true, || true), None);
        assert!(avaliar(0x73BF, true, || true).unwrap().contains("só para a RX 580"));
        assert!(avaliar(TESTADA, false, || true).unwrap().contains("AVX2"));
        assert!(avaliar(TESTADA, true, || false).unwrap().contains("instalador"));
    }

    #[test]
    fn ligado_sozinho_so_na_placa_testada() {
        assert!(escolhido("auto", TESTADA));
        assert!(!escolhido("auto", DA_FAMILIA));
        assert!(escolhido("on", DA_FAMILIA));
        assert!(!escolhido("off", TESTADA));
    }

    #[test]
    fn icd_e_json_valido_com_qualquer_caminho() {
        let j = crate::json::parse(&icd("/casa/a \"b\"/c\\d/libvulkan_radeon.so")).unwrap();
        assert_eq!(j.get("ICD").and_then(|i| i.get("library_path")).and_then(|v| v.as_str()), Some("/casa/a \"b\"/c\\d/libvulkan_radeon.so"));
    }

    #[test]
    fn so_e_travada_se_o_pc_foi_religado() {
        let m = std::env::temp_dir().join(format!("acontese-vez-{}.txt", std::process::id()));
        assert!(!sobrou_de_outra_vez(&m, "b"));
        fs::write(&m, "b").unwrap();
        assert!(!sobrou_de_outra_vez(&m, "b") && m.exists(), "o jogo que acabou de fechar não é travada");
        assert!(sobrou_de_outra_vez(&m, "c") && !m.exists());
    }

    #[test]
    fn queda_so_conta_na_partida_com_este_driver() {
        let p = std::env::temp_dir().join(format!("acontese-queda-{}.log", std::process::id()));
        let cab = crate::launch::cabecalho_do_registro(NOME);
        for (texto, caiu) in [
            (format!("{cab}\ntudo certo\n"), false),
            (format!("{cab}\nx\nERROR DXGI_ERROR_DEVICE_REMOVED 0x887A0005\n"), true),
            ("Acontese AMD Legacy, driver: RADV, Mesa 26.3.3\n0x887A0005\n".to_owned(), false),
            (String::new(), false),
        ] {
            fs::write(&p, &texto).unwrap();
            assert_eq!(placa_caiu(&p), caiu, "{texto}");
        }
        let _ = fs::remove_file(&p);
        assert!(!placa_caiu(&p));
    }
}
