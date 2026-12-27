// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! O que muda de um sistema para o outro e não é tela: avisos, abrir pastas e links, área de transferência e idioma.

#[cfg(windows)]
mod win;
#[cfg(windows)]
use win as plataforma;
#[cfg(not(windows))]
mod linux;
#[cfg(not(windows))]
use linux as plataforma;

#[cfg(not(windows))]
pub use plataforma::tem_dialogo;
pub use plataforma::{abrir_externo, avisar, confirmar, copiar, espaco_livre, idiomas, iniciar_thread, jogo_aberto, sem_janela};

/// `struct tm` do C, com folga para os campos que só alguns sistemas têm.
#[repr(C)]
#[derive(Default)]
struct Tm {
    seg: i32,
    min: i32,
    hora: i32,
    dia: i32,
    mes: i32,
    ano: i32,
    _resto: [i32; 3],
    _folga: [u64; 4],
}

unsafe extern "C" {
    #[cfg(windows)]
    fn _localtime64_s(saida: *mut Tm, quando: *const i64) -> i32;
    #[cfg(not(windows))]
    fn localtime_r(quando: *const i64, saida: *mut Tm) -> *mut Tm;
}

/// `segundos` desde 1970 no horário do computador: "23/12/2026 12:31".
pub fn data_hora(segundos: u64) -> String {
    let (quando, mut t) = (segundos.min(i64::MAX as u64) as i64, Tm::default());
    // SAFETY: os dois ponteiros valem durante a chamada, e `Tm` é pelo menos do tamanho da estrutura do sistema.
    #[cfg(windows)]
    let ok = unsafe { _localtime64_s(&mut t, &quando) } == 0;
    #[cfg(not(windows))]
    let ok = !unsafe { localtime_r(&quando, &mut t) }.is_null();
    if ok { format!("{:02}/{:02}/{} {:02}:{:02}", t.dia, t.mes + 1, t.ano + 1900, t.hora, t.min) } else { String::new() }
}

#[cfg(test)]
mod tests {
    #[test]
    fn data_e_hora_do_computador() {
        // O fuso muda a hora e pode mudar o dia, mas não estes pedaços.
        let s = super::data_hora(1_798_000_000);
        assert_eq!((s.len(), &s[2..3], &s[3..11], &s[13..14]), (16, "/", "12/2026 ", ":"), "{s}");
        assert_eq!(super::data_hora(u64::MAX), "");
    }
}
