// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! HTTPS pelo WinHTTP no Windows e pelo curl no Linux (o TLS e o proxy do sistema, sem crate de rede): pedidos GET inteiros ou por
//! faixa (`Range`), e o endereço final depois dos redirecionamentos (o GitHub manda as releases para outro servidor).

#[cfg(windows)]
#[path = "win.rs"]
mod plataforma;
#[cfg(not(windows))]
#[path = "linux.rs"]
mod plataforma;

/// Download para arquivo, de endereço e SHA-256 fixos no código (o Proton no Linux): fora da trava abaixo.
#[cfg(not(windows))]
pub use plataforma::baixar;

/// O conteúdo de um arquivo pequeno de endereço fixo no código; quem chama confere a soma dele. Fora da trava abaixo.
pub fn baixar_pequeno(url: &str, cancelar: &std::sync::atomic::AtomicBool) -> Result<Vec<u8>, String> {
    #[cfg(windows)]
    {
        let _ = cancelar;
        let r = plataforma::get(url, None, true, &mut |_| {})?;
        if r.status == 200 { Ok(r.body) } else { Err(format!("o servidor respondeu HTTP {}", r.status)) }
    }
    #[cfg(not(windows))]
    {
        let temp = std::env::temp_dir().join(format!("acontese-{}.baixado", std::process::id()));
        let _ = std::fs::remove_file(&temp);
        let r = baixar(url, &temp, None, &mut |_| {}, cancelar).and_then(|()| std::fs::read(&temp).map_err(|e| e.to_string()));
        let _ = std::fs::remove_file(&temp);
        r
    }
}

/// Baixa um arquivo grande para `destino`; quem chama confere a assinatura dele. Fora da trava abaixo.
pub fn baixar_arquivo(url: &str, destino: &std::path::Path, progress: &mut dyn FnMut(u64), cancelar: &std::sync::atomic::AtomicBool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let _ = cancelar;
        let r = plataforma::get(url, None, true, progress)?;
        if r.status != 200 {
            return Err(format!("o servidor respondeu HTTP {}", r.status));
        }
        std::fs::write(destino, r.body).map_err(|e| format!("não deu para gravar {}: {e}", destino.display()))
    }
    #[cfg(not(windows))]
    baixar(url, destino, None, progress, cancelar)
}

const REDE_DESLIGADA: bool = true;

/// Uma resposta: status, corpo e os cabeçalhos pedidos.
pub struct Reply {
    pub status: u32,
    pub body: Vec<u8>,
    pub location: Option<String>,
    pub content_range: Option<String>,
}

/// GET de `url` (`range`: bytes de..até, inclusive). `follow`: segue redirecionamentos sozinho. `progress` recebe os
/// bytes lidos até agora.
pub fn get(url: &str, range: Option<(u64, u64)>, follow: bool, progress: &mut dyn FnMut(u64)) -> Result<Reply, String> {
    // acontese-amdlegacy: o que o pacote usa já vem nele; as atualizações vêm por `baixar_arquivo`.
    if REDE_DESLIGADA {
        return Err(format!("rede desligada neste build local (acontese-amdlegacy): {url}"));
    }
    plataforma::get(url, range, follow, progress)
}

/// O endereço final de `url` (seguindo até 6 redirecionamentos) e o tamanho total do arquivo, pedindo 1 byte.
pub fn resolve(url: &str) -> Result<(String, u64), String> {
    let mut at = url.to_owned();
    for _ in 0..6 {
        let r = get(&at, Some((0, 0)), false, &mut |_| {})?;
        match r.status {
            301 | 302 | 303 | 307 | 308 => {
                at = r.location.ok_or("redirecionamento sem endereço")?;
            }
            206 => {
                let total = r
                    .content_range
                    .as_deref()
                    .and_then(|c| c.rsplit('/').next())
                    .and_then(|t| t.trim().parse::<u64>().ok())
                    .ok_or("o servidor não disse o tamanho do arquivo")?;
                return Ok((at, total));
            }
            other => return Err(format!("o servidor respondeu HTTP {other} para {at}")),
        }
    }
    Err("redirecionamentos demais".to_owned())
}

/// Os bytes `de..=até` de `url` (que já é o endereço final).
pub fn range(url: &str, from: u64, to: u64, progress: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> {
    let r = get(url, Some((from, to)), true, progress)?;
    if r.status != 206 {
        return Err(format!("o servidor não deu a faixa pedida (HTTP {})", r.status));
    }
    if r.body.len() as u64 != to - from + 1 {
        return Err(format!("faixa incompleta: {} de {} bytes", r.body.len(), to - from + 1));
    }
    Ok(r.body)
}
