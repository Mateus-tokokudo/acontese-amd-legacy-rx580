// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
use super::*;

fn d(v: u32) -> Valor {
    Some((DWORD, v.to_le_bytes().to_vec()))
}

fn placa(sub: &str, dev: &str, valores: [Valor; 3]) -> Placa {
    Placa {
        subchave: sub.into(),
        matching: format!(r"PCI\VEN_1002&DEV_{dev}&REV_EF"),
        nome: "placa".into(),
        driver: "31.0.21923.11000".into(),
        vram_mb: 8192,
        valores,
    }
}

fn presente(sub: &str, janela: Option<u64>) -> Presente {
    Presente { subchave: sub.into(), nome: format!("adaptador {sub}"), janela_mb: janela }
}

fn original() -> [Valor; 3] {
    [None, d(0), None]
}

fn ligada() -> [Valor; 3] {
    [d(1), d(1), d(1)]
}

const SEM: Marcas = Marcas { guardado: false, pendente: false };
const NOSSA: Marcas = Marcas { guardado: true, pendente: false };
const PENDENTE: Marcas = Marcas { guardado: true, pendente: true };

fn veredito(v: [Valor; 3], janela: Option<u64>, visivel: Option<u64>, m: Marcas) -> Veredito {
    decidir(&placa("0000", "6FDF", v), janela, visivel, m)
}

fn nao_pode(v: &Veredito, trecho: &str) {
    assert!(matches!(v, Veredito::NaoPode(t) if t.contains(trecho)), "{v:?}");
}

#[test]
fn placa_testada_e_nao_testada() {
    assert_eq!(veredito(original(), Some(8192), Some(256), SEM), Veredito::Precisa { testada: true });
    assert_eq!(veredito(original(), Some(8192), None, SEM), Veredito::Precisa { testada: true });
    let outra = placa("0000", "67DF", original());
    assert_eq!(decidir(&outra, Some(8192), Some(256), SEM), Veredito::Precisa { testada: false });
    // Janela maior que 256 MB mas menor que a memória: não é o caso que testamos.
    assert_eq!(veredito(original(), Some(2048), Some(256), SEM), Veredito::Precisa { testada: false });
}

#[test]
fn janela_pequena_ou_desconhecida_nao_mexe() {
    nao_pode(&veredito(original(), Some(256), Some(256), SEM), "BIOS");
    nao_pode(&veredito(original(), None, Some(256), SEM), "reservou");
    let sem_vram = Placa { vram_mb: 0, ..placa("0000", "6FDF", original()) };
    nao_pode(&decidir(&sem_vram, Some(8192), None, SEM), "memória");
}

#[test]
fn ja_visivel_nao_precisa() {
    assert!(matches!(veredito(original(), Some(8192), Some(8176), SEM), Veredito::NaoPrecisa(_)));
    // Com uma das chaves em 1 não é "ausente": segue para ligar as três.
    assert_eq!(veredito([d(1), d(0), None], Some(8192), Some(8176), SEM), Veredito::Precisa { testada: true });
}

#[test]
fn ja_feita_so_depois_de_reiniciar() {
    assert_eq!(veredito(ligada(), Some(8192), Some(256), PENDENTE), Veredito::ReinicioPendente);
    assert_eq!(veredito(ligada(), Some(8192), None, PENDENTE), Veredito::ReinicioPendente);
    assert_eq!(veredito(ligada(), Some(8192), Some(8192), PENDENTE), Veredito::JaFeita);
    assert_eq!(veredito(ligada(), Some(8192), None, NOSSA), Veredito::JaFeita);
    assert_eq!(veredito(ligada(), None, Some(8192), SEM), Veredito::JaFeita);
    assert_eq!(veredito(ligada(), Some(8192), Some(256), SEM), Veredito::ReinicioPendente);
    nao_pode(&veredito(ligada(), Some(8192), Some(256), NOSSA), "Desfazer");
}

#[test]
fn valores_estranhos() {
    let texto: Valor = Some((1, b"1\0\0\0".to_vec()));
    nao_pode(&veredito([None, texto, None], Some(8192), Some(256), SEM), "tipo inesperado");
    let curto: Valor = Some((DWORD, vec![1]));
    nao_pode(&veredito([curto, None, None], Some(8192), None, SEM), "tipo inesperado");
    assert_eq!(veredito([d(7), d(2), d(u32::MAX)], Some(8192), Some(256), SEM), Veredito::Precisa { testada: true });
    // Atualização de driver apagou as chaves: volta a precisar, mesmo com originais guardados.
    assert_eq!(veredito(original(), Some(8192), Some(256), NOSSA), Veredito::Precisa { testada: true });
}

#[test]
fn escolhe_so_a_placa_presente() {
    let placas = [placa("0000", "6FDF", original()), placa("0003", "6FDF", original())];
    let (p, j) = escolher(&placas, &[presente("0003", Some(8192))]).unwrap();
    assert_eq!((p.subchave.as_str(), j), ("0003", Some(8192)));
    assert!(escolher(&placas, &[]).unwrap_err().contains("confirmar"));
    let duas = [presente("0000", None), presente("0003", None)];
    assert!(escolher(&placas, &duas).unwrap_err().contains("mais de uma"));
}

#[test]
fn placa_errada() {
    let placas = [placa("0000", "73BF", original()), placa("0001", "6FDF", original())];
    // A Polaris do registro não está ligada: quem está é outra.
    assert!(escolher(&placas, &[presente("0000", Some(16384))]).unwrap_err().contains("adaptador 0000"));
    // Com as duas ligadas, fica a Polaris.
    let duas = [presente("0000", Some(16384)), presente("0001", Some(8192))];
    assert_eq!(escolher(&placas, &duas).unwrap().0.subchave, "0001");
    assert_eq!(id_amd(r"pci\ven_1002&dev_6fdf&rev_ef"), Some(0x6FDF));
    assert_eq!(id_amd(r"PCI\VEN_10DE&DEV_6FDF"), None);
    assert_eq!(id_amd(r"Root\Parsec\VDA"), None);
    assert_eq!(id_amd(""), None);
}

#[test]
fn originais_guardados_sobrevivem_a_repeticao() {
    assert_eq!(originais(None, &original()), original());
    assert_eq!(originais(Some(&original()), &ligada()), original());
    // Interrompido no meio: só a primeira foi escrita.
    assert_eq!(originais(Some(&original()), &[d(1), d(0), None]), original());
    // Driver novo mudou os valores: eles passam a ser os originais.
    assert_eq!(originais(Some(&original()), &[None, d(3), None]), [None, d(3), None]);
}

fn lista(descritores: &[(u8, u16, u32)]) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [1u32, 5, 1] {
        b.extend(v.to_le_bytes());
    }
    b.extend([1, 0, 1, 0]);
    b.extend((descritores.len() as u32).to_le_bytes());
    for &(tipo, flags, tam) in descritores {
        let mut d = [0u8; 20];
        d[0] = tipo;
        d[2..4].copy_from_slice(&flags.to_le_bytes());
        d[12..16].copy_from_slice(&tam.to_le_bytes());
        b.extend(d);
    }
    b
}

#[test]
fn faixas_do_windows() {
    // 8 GB em faixa grande (LARGE_40), 2 MB, registradores de 256 KB.
    let oito = lista(&[(7, 0x284, 0x0200_0000), (3, 0x84, 0x20_0000), (3, 0x80, 0x4_0000)]);
    assert_eq!(maior_faixa_mb(&oito), Some(8192));
    assert_eq!(maior_faixa_mb(&lista(&[(3, 0x84, 0x1000_0000), (3, 0, 0x20_0000)])), Some(256));
    assert_eq!(maior_faixa_mb(&lista(&[(1, 0, 16), (2, 0, 7)])), None);
    assert_eq!(maior_faixa_mb(&oito[..30]), None);
    assert_eq!(maior_faixa_mb(&[]), None);
    assert_eq!(janela_crivel(Some(2), None), None);
    assert_eq!(janela_crivel(Some(2), Some(8192)), Some(8192));
    assert_eq!(janela_crivel(Some(256), None), Some(256));
}

#[test]
fn heap_visivel() {
    // Sem a janela: heaps de 8 GB (invisível) e de 256 MB (visível).
    let heaps = [(7936u64 << 20, 1), (16384 << 20, 0), (256 << 20, 1)];
    assert_eq!(heap_visivel_mb(&[(1, 0), (6, 1), (7, 2)], &heaps), Some(256));
    assert_eq!(heap_visivel_mb(&[(1, 0), (6, 1), (7, 0)], &heaps), Some(7936));
    assert_eq!(heap_visivel_mb(&[(1, 0), (6, 1), (7, 9)], &heaps), None);
}

#[test]
fn padrao_sem_estado_guardado() {
    assert_eq!(padrao_de_fabrica(), original());
    assert!(!riscos().is_empty() && !como_funciona().is_empty());
}
