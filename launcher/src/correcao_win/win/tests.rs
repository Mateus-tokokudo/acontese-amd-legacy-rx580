// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Ida e volta numa árvore de teste em HKCU (roda no Windows ou no Wine).

use super::*;

fn d(v: u32) -> Valor {
    Some((DWORD, v.to_le_bytes().to_vec()))
}

fn montar(nome: &str, valores: &[Valor; 3]) -> (Alvo, Chave) {
    let base = format!(r"Software\AconteseAMDLegacyTeste\{}_{nome}", std::process::id());
    let placa = format!(r"{base}\0000");
    let c = Chave::criar(reg::HKEY_CURRENT_USER, &placa, reg::REG_OPTION_NON_VOLATILE).unwrap();
    c.por_texto("MatchingDeviceId", r"PCI\VEN_1002&DEV_6FDF&REV_EF").unwrap();
    for (n, v) in NOMES.iter().zip(valores) {
        c.por(n, v).unwrap();
    }
    let a = Alvo {
        raiz: reg::HKEY_CURRENT_USER,
        nativo: format!(r"HKCU\{placa}"),
        placa,
        estado: format!(r"{base}\Estado"),
        pendente: format!(r"{base}\Pendente"),
        copias: std::env::temp_dir().join(format!("acontese_teste_{}_{nome}", std::process::id())),
    };
    (a, c)
}

fn limpar(a: &Alvo, nome: &str) {
    let base = largo(&format!(r"Software\AconteseAMDLegacyTeste\{}_{nome}", std::process::id()));
    // SAFETY: apaga só a árvore criada por este teste.
    unsafe { reg::RegDeleteTreeW(reg::HKEY_CURRENT_USER, base.as_ptr()) };
    let _ = std::fs::remove_dir_all(&a.copias);
}

fn existe(caminho: &str) -> bool {
    Chave::abrir(reg::HKEY_CURRENT_USER, caminho, reg::KEY_READ).is_ok()
}

#[test]
fn ligar_e_desligar_devolve_o_original() {
    // Um valor estranho (7) e um ausente têm de voltar iguais.
    let antes = [None, d(7), None];
    let (a, c) = montar("volta", &antes);
    aplicar_em(&a).unwrap();
    assert_eq!(c.valores().unwrap(), [d(1), d(1), d(1)]);
    assert!(existe(&a.pendente));
    // Repetir não troca os originais pelos nossos.
    aplicar_em(&a).unwrap();
    let estado = ler_estado(a.raiz, &a.estado, r"PCI\VEN_1002&DEV_6FDF&REV_EF").unwrap();
    assert_eq!(estado.originais, antes);
    assert!(estado.copia.unwrap().is_file());
    assert!(desfazer_em(&a).unwrap());
    assert_eq!(c.valores().unwrap(), antes);
    assert!(!existe(&a.estado) && !existe(&a.pendente));
    assert!(!desfazer_em(&a).unwrap());
    assert_eq!(c.valores().unwrap(), antes);
    limpar(&a, "volta");
}

#[test]
fn falha_no_meio_volta_ao_original() {
    let antes = [None, d(0), None];
    for i in 0..3 {
        let nome = format!("falha{i}");
        let (a, c) = montar(&nome, &antes);
        FALHAR_NA.set(Some(i));
        assert!(aplicar_em(&a).unwrap_err().contains("Voltei"));
        assert_eq!(c.valores().unwrap(), antes);
        assert!(!existe(&a.estado) && !existe(&a.pendente));
        limpar(&a, &nome);
    }
}

#[test]
fn sem_estado_usa_o_padrao_medido() {
    // Aplicado por fora (o script), sem nada guardado.
    let (a, c) = montar("padrao", &[d(1), d(1), d(1)]);
    assert!(desfazer_em(&a).unwrap());
    assert_eq!(c.valores().unwrap(), [None, d(0), None]);
    limpar(&a, "padrao");
}

#[test]
fn chave_que_nao_existe_nao_faz_nada() {
    let (mut a, _c) = montar("sumiu", &[None, None, None]);
    a.placa.push_str("_nao");
    assert!(aplicar_em(&a).is_err() && desfazer_em(&a).is_err());
    assert!(!a.copias.exists() && !existe(&a.estado));
    limpar(&a, "sumiu");
}
