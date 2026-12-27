// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! A "janela de 8 GB" (Resizable BAR) no driver da AMD para Windows: diagnostica, liga e desfaz.
//!
//! Mexe no registro de outras pessoas, por isso: só Polaris 10/20, só a placa presente, cópia antes, valores
//! originais guardados em HKLM, releitura depois de escrever e volta ao original se algo falhar.
//! A decisão fica em funções puras (testadas em qualquer sistema); o que fala com o Windows fica em `win`.

use std::path::PathBuf;

pub const NOMES: [&str; 3] = ["KMD_EnableReBarForLegacyASIC", "KMD_RebarControlMode", "KMD_RebarControlSupport"];

/// Um valor do registro como está lá (tipo e bytes), para devolver igualzinho.
pub type Valor = Option<(u32, Vec<u8>)>;

const DWORD: u32 = 4; // REG_DWORD
/// Janela que o Windows reserva quando a BIOS não libera a memória toda.
const JANELA_PEQUENA_MB: u64 = 256;
const PEDIDO_BIOS: &str = "Para funcionar, é preciso que \"Above 4G Decoding\" e \"Resizable BAR\" (ou \"Smart Access \
    Memory\") estejam ligados na BIOS. Mexer na BIOS é decisão sua; o launcher não faz isso.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Veredito {
    Precisa { testada: bool },
    JaFeita,
    ReinicioPendente,
    NaoPrecisa(String),
    NaoPode(String),
}

#[derive(Clone, Debug)]
pub struct Diagnostico {
    pub placa: String,
    pub device_id: u32,
    pub driver: String,
    pub vram_mb: u64,
    /// Faixa de endereços que o Windows reservou para a placa (não é o que o driver deixa a CPU ver).
    pub janela_mb: Option<u64>,
    /// Na ordem de `NOMES`; `None` = não existe ou não é DWORD.
    pub valores: [Option<u32>; 3],
    pub veredito: Veredito,
    pub copia: Option<PathBuf>,
    pub feito_por_nos: bool,
}

/// Uma subchave numérica da classe de vídeo.
#[derive(Clone, Debug, Default)]
pub struct Placa {
    pub subchave: String,
    pub matching: String,
    pub nome: String,
    pub driver: String,
    pub vram_mb: u64,
    pub valores: [Valor; 3],
}

/// Um adaptador de vídeo ligado agora, segundo o Windows.
#[derive(Clone, Debug, Default)]
pub struct Presente {
    /// O valor `Driver` do nó do dispositivo: `{classe}\0000`.
    pub subchave: String,
    pub nome: String,
    pub janela_mb: Option<u64>,
}

/// O que sabemos sobre o que já foi feito.
#[derive(Clone, Copy, Debug, Default)]
pub struct Marcas {
    /// Há valores originais guardados por nós.
    pub guardado: bool,
    /// Aplicamos e o Windows ainda não reiniciou.
    pub pendente: bool,
}

pub fn riscos() -> &'static [&'static str] {
    &[
        "Mexe no registro do Windows, na parte do driver da placa de vídeo. Antes, o launcher guarda uma cópia e os \
         valores originais.",
        "É um ajuste que a AMD não oferece nem garante para a série RX 400/500.",
        "Só testamos em uma RX 580 2048SP (1002:6FDF), com um driver. Nas outras RX 470/480/570/580, não testamos.",
        "Há um relato de tela preta ao voltar da suspensão numa RX 580 2048SP. Não testamos a suspensão.",
        "Há relatos de problema do driver da AMD com janela de 4 GB em placas RX 570/470 de 4 GB.",
        "O ganho varia: há quem relate perda de desempenho em alguns jogos. Se piorar, use Desfazer.",
        "Se a tela ficar preta, ligue o Windows no Modo de Segurança e use Desfazer, ou reinstale o driver.",
        "Atualizar o driver da AMD pode apagar o ajuste; é só ligar de novo.",
    ]
}

pub fn como_funciona() -> &'static [&'static str] {
    &[
        "Sem o ajuste, o processador enxerga só 256 MB da memória da placa por vez; com ele, enxerga tudo.",
        "O launcher grava três valores (DWORD = 1) na chave do driver da sua placa.",
        "O Windows pede sua permissão de administrador (UAC). Se você recusar, nada muda.",
        "Só vale depois de usar Reiniciar. Desligar e ligar não basta por causa da Inicialização rápida.",
        "Desfazer devolve os valores que existiam antes, e também pede reinício.",
        "A BIOS não é alterada.",
    ]
}

fn dword(v: &Valor) -> Option<u32> {
    match v {
        Some((DWORD, b)) => b.as_slice().try_into().ok().map(u32::from_le_bytes),
        _ => None,
    }
}

/// `PCI\VEN_1002&DEV_xxxx...`: o ID do dispositivo, só para placas da AMD.
pub fn id_amd(matching: &str) -> Option<u32> {
    let resto = matching.to_ascii_uppercase();
    let resto = resto.strip_prefix(r"PCI\VEN_1002&DEV_")?;
    u32::from_str_radix(resto.get(..4)?, 16).ok()
}

fn polaris(matching: &str) -> bool {
    matches!(id_amd(matching), Some(0x6FDF | 0x67DF))
}

/// Acha a única placa Polaris ligada agora. Na dúvida, não escolhe.
pub fn escolher<'a>(placas: &'a [Placa], presentes: &[Presente]) -> Result<(&'a Placa, Option<u64>), String> {
    let ligada = |p: &Placa| presentes.iter().find(|d| d.subchave.eq_ignore_ascii_case(&p.subchave));
    let achadas: Vec<_> = placas.iter().filter(|p| polaris(&p.matching)).filter_map(|p| Some((p, ligada(p)?.janela_mb))).collect();
    match achadas[..] {
        [uma] => Ok(uma),
        [] if presentes.is_empty() => Err("Não consegui confirmar qual placa está ligada, então não mexo em nada.".into()),
        [] => {
            let nomes: Vec<_> = presentes.iter().map(|d| d.nome.as_str()).collect();
            Err(format!(
                "Este ajuste é só para RX 470/480/570/580 (1002:67DF e 1002:6FDF). Placa ligada agora: {}.",
                nomes.join(", ")
            ))
        }
        _ => Err("Há mais de uma placa dessas ligada. Para não mexer na errada, não faço nada.".into()),
    }
}

/// `visivel_mb`: quanto da memória da placa o driver deixa a CPU ver (medido pelo Vulkan), se deu para medir.
pub fn decidir(p: &Placa, janela_mb: Option<u64>, visivel_mb: Option<u64>, m: Marcas) -> Veredito {
    use Veredito::*;
    if let Some(i) = p.valores.iter().position(|v| v.is_some() && dword(v).is_none()) {
        return NaoPode(format!("O valor {} está no registro com um tipo inesperado. Não vou mexer.", NOMES[i]));
    }
    // 90%: o driver reserva um pouco da memória para si.
    let tudo = visivel_mb.map(|v| p.vram_mb > 0 && v * 10 >= p.vram_mb * 9);
    if p.valores.iter().all(|v| dword(v) == Some(1)) {
        return match tudo {
            Some(true) => JaFeita,
            _ if m.pendente => ReinicioPendente,
            Some(false) if m.guardado => NaoPode(
                "O ajuste está gravado e o PC já reiniciou, mas o driver continua sem mostrar a memória toda. Não fez \
                 efeito neste PC; use Desfazer."
                    .into(),
            ),
            // Aplicado por fora: sem como saber a hora, o que o driver mostra é o que vale.
            Some(false) => ReinicioPendente,
            None => JaFeita,
        };
    }
    if tudo == Some(true) && p.valores.iter().all(|v| dword(v) != Some(1)) {
        return NaoPrecisa(
            "O driver já mostra a memória toda da placa. Se você acabou de desfazer o ajuste, vale depois de reiniciar."
                .into(),
        );
    }
    if p.vram_mb == 0 {
        return NaoPode("Não consegui ler quanta memória a placa tem.".into());
    }
    match janela_mb {
        None => NaoPode("Não consegui saber quanto o Windows reservou para a placa, então não mexo em nada.".into()),
        Some(j) if j <= JANELA_PEQUENA_MB => {
            NaoPode(format!("O Windows só reservou {j} MB para a placa: o ajuste no driver não adiantaria. {PEDIDO_BIOS}"))
        }
        Some(j) => Precisa { testada: id_amd(&p.matching) == Some(0x6FDF) && j >= p.vram_mb },
    }
}

/// Os valores a guardar como "originais". Um valor que já é o nosso (1) e tem original guardado mantém o guardado
/// (aplicação interrompida ou repetida); o que foi mudado por fora (driver novo) vira o novo original.
pub fn originais(guardados: Option<&[Valor; 3]>, atuais: &[Valor; 3]) -> [Valor; 3] {
    std::array::from_fn(|i| match guardados {
        Some(g) if dword(&atuais[i]) == Some(1) => g[i].clone(),
        _ => atuais[i].clone(),
    })
}

/// Sem nada guardado, o padrão medido antes de aplicar: `Mode` = 0 e as outras duas não existem.
fn padrao_de_fabrica() -> [Valor; 3] {
    [None, Some((DWORD, 0u32.to_le_bytes().to_vec())), None]
}

/// Maior faixa de memória, em MB, de uma `REG_RESOURCE_LIST` (CM_RESOURCE_LIST x64, descritores de 20 bytes).
pub fn maior_faixa_mb(b: &[u8]) -> Option<u64> {
    let u32_em = |o: usize| Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?));
    let mut o = 4;
    let mut maior = 0u64;
    for _ in 0..u32_em(0)? {
        let n = u32_em(o + 12)?;
        o += 16;
        for _ in 0..n {
            let d = b.get(o..o + 20)?;
            let flags = u16::from_le_bytes([d[2], d[3]]);
            let tam = u64::from(u32_em(o + 12)?);
            o += 20;
            match d[0] {
                3 => maior = maior.max(tam),
                // Faixa grande: o tamanho vem deslocado conforme a flag LARGE_40/48/64.
                7 => {
                    let desloca = if flags & 0x200 != 0 { 8 } else if flags & 0x400 != 0 { 16 } else { 32 };
                    maior = maior.max(tam << desloca);
                }
                // Dados do driver: o primeiro campo diz quantos bytes extras vêm em seguida.
                5 => o += u32_em(o - 16)? as usize,
                _ => {}
            }
        }
    }
    Some(maior >> 20).filter(|&m| m > 0)
}

/// Uma GPU sempre tem uma faixa de pelo menos 256 MB; menos que isso é a leitura que não enxergou a faixa grande.
fn janela_crivel(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    a.max(b).filter(|&m| m >= JANELA_PEQUENA_MB)
}

/// Do `VkPhysicalDeviceMemoryProperties`: o maior heap da placa que tem um tipo visível à CPU.
/// `tipos`: (propriedades, heap); `heaps`: (bytes, flags).
pub fn heap_visivel_mb(tipos: &[(u32, u32)], heaps: &[(u64, u32)]) -> Option<u64> {
    const DEVICE_LOCAL: u32 = 1;
    const HOST_VISIBLE: u32 = 2;
    tipos
        .iter()
        .filter(|t| t.0 & (DEVICE_LOCAL | HOST_VISIBLE) == DEVICE_LOCAL | HOST_VISIBLE)
        .filter_map(|t| heaps.get(t.1 as usize))
        .filter(|h| h.1 & 1 != 0)
        .map(|h| h.0 >> 20)
        .max()
}

#[cfg(windows)]
mod win;
#[cfg(windows)]
#[allow(unused_imports)]
pub use win::{desligar, diagnosticar, executar_elevado, gravar_diagnostico, ligar};

#[cfg(test)]
mod tests;
