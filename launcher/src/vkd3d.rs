// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! A variante do nosso `d3d12core.dll` que aceita as baricêntricas na RX 580 com o RADV: três bytes do mesmo arquivo. O
//! pacote traz só o normal (o do driver da AMD); a outra nasce dele, e as duas são conferidas por SHA-256.

/// O `d3d12core.dll` do pacote.
pub const CORE_SHA: &str = "e4267652f3e51d05161b5c515e7806c8db44a32037e61f1f82f1808274bc1142";
/// O mesmo com as baricêntricas liberadas.
pub const BARIC_SHA: &str = "821614f7cc13b0ad01b8a88abc99bec76f9b0ee8d588fe86ffb0dde0028dd1f4";
/// Posição, byte do normal e byte da variante.
const TROCAS: [(usize, u8, u8); 3] = [(116_007, 0x74, 0x90), (116_008, 0x0c, 0x90), (116_049, 0x20, 0x40)];

/// O arquivo na variante pedida, a partir de qualquer uma das duas. `None`: já é a pedida.
pub fn variante(core: &[u8], baricentricas: bool, sha: impl Fn(&[u8]) -> String) -> Result<Option<Vec<u8>>, String> {
    let quero = if baricentricas { BARIC_SHA } else { CORE_SHA };
    let tenho = sha(core);
    if tenho == quero {
        return Ok(None);
    }
    if tenho != CORE_SHA && tenho != BARIC_SHA {
        return Err("o d3d12core.dll não é o que veio na instalação; rode o instalador de novo".to_owned());
    }
    let mut novo = core.to_vec();
    for (posicao, normal, variante) in TROCAS {
        *novo.get_mut(posicao).ok_or("o d3d12core.dll é menor que o esperado")? = if baricentricas { variante } else { normal };
    }
    if sha(&novo) == quero { Ok(Some(novo)) } else { Err("a variante do d3d12core.dll não saiu como esperado".to_owned()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recusa_arquivo_desconhecido() {
        assert!(variante(&[0u8; 200_000], true, |_| "outro".to_owned()).is_err());
        assert_eq!(variante(b"x", true, |_| BARIC_SHA.to_owned()), Ok(None));
        assert_eq!(variante(b"x", false, |_| CORE_SHA.to_owned()), Ok(None));
    }

    #[test]
    fn troca_so_os_tres_bytes_e_volta() {
        let normal = { let mut b = vec![0u8; 200_000]; for (p, n, _) in TROCAS { b[p] = n; } b };
        let sha = |b: &[u8]| if b[TROCAS[0].0] == TROCAS[0].1 { CORE_SHA.to_owned() } else { BARIC_SHA.to_owned() };
        let v = variante(&normal, true, sha).unwrap().unwrap();
        assert_eq!(v.iter().zip(&normal).filter(|(a, b)| a != b).count(), 3);
        assert_eq!(variante(&v, false, sha).unwrap().unwrap(), normal);
    }
}
