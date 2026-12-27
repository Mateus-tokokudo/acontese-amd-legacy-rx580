// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! HTTPS pelo `curl` do sistema, ou pelo `wget` onde não houver `curl`.

use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::Reply;

pub fn get(url: &str, _range: Option<(u64, u64)>, _follow: bool, _progress: &mut dyn FnMut(u64)) -> Result<Reply, String> {
    Err(format!("sem rede: {url}"))
}

/// Baixa `url` para `destino`. Sem `faixa`, continua de onde o arquivo parcial parou; com `faixa` (bytes de..até), baixa só o
/// trecho. `progress` recebe o tamanho do arquivo em disco.
pub fn baixar(
    url: &str,
    destino: &Path,
    faixa: Option<(u64, u64)>,
    progress: &mut dyn FnMut(u64),
    cancelar: &AtomicBool,
) -> Result<(), String> {
    baixar_com(&["curl", "wget"], url, destino, faixa, progress, cancelar)
}

fn comando(programa: &str, url: &str, destino: &Path, faixa: Option<(u64, u64)>) -> Command {
    let mut c = Command::new(programa);
    if programa == "curl" {
        c.args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "--connect-timeout", "30"]);
        // Sem dados por um minuto: desiste em vez de ficar parado para sempre.
        c.args(["--speed-limit", "1", "--speed-time", "60"]);
        match faixa {
            Some((de, ate)) => c.arg("-r").arg(format!("{de}-{ate}")),
            None => c.args(["-C", "-"]),
        };
        c.arg("-o").arg(destino).arg("--").arg(url);
    } else {
        c.args(["-q", "--https-only", "--timeout=60"]);
        // O wget não aceita o fim da faixa (e recusa a resposta a um cabeçalho Range posto à mão): pede do começo dela em
        // diante, e quem chama corta quando já veio o bastante.
        match faixa {
            Some((de, _)) => c.arg(format!("--start-pos={de}")),
            None => c.arg("-c"),
        };
        c.arg("-O").arg(destino).arg("--").arg(url);
    }
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    c
}

fn baixar_com(
    programas: &[&str],
    url: &str,
    destino: &Path,
    faixa: Option<(u64, u64)>,
    progress: &mut dyn FnMut(u64),
    cancelar: &AtomicBool,
) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err(format!("só baixo por https: {url}"));
    }
    for programa in programas {
        let mut filho = match comando(programa, url, destino, faixa).spawn() {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("não deu para abrir o {programa}: {e}")),
        };
        let cortar = faixa.filter(|_| *programa == "wget").map(|(de, ate)| ate - de + 1);
        let no_disco = || std::fs::metadata(destino).map_or(0, |m| m.len());
        while filho.try_wait().map_err(|e| e.to_string())?.is_none() {
            if cancelar.load(Ordering::Relaxed) {
                let _ = filho.kill();
                let _ = filho.wait();
                return Err("cancelado".to_owned());
            }
            if cortar.is_some_and(|n| no_disco() >= n) {
                let _ = filho.kill();
                break;
            }
            progress(no_disco());
            std::thread::sleep(Duration::from_millis(200));
        }
        let fim = filho.wait_with_output().map_err(|e| e.to_string())?;
        let cortado = cortar.filter(|&n| no_disco() >= n);
        if let Some(n) = cortado {
            std::fs::File::options()
                .write(true)
                .open(destino)
                .and_then(|f| f.set_len(n))
                .map_err(|e| format!("não deu para cortar {}: {e}", destino.display()))?;
        }
        return if fim.status.success() || cortado.is_some() {
            Ok(())
        } else {
            let erro = String::from_utf8_lossy(&fim.stderr);
            Err(format!("o download falhou ({programa}, {}). Confira a internet e tente de novo. {}", fim.status, erro.trim()))
        };
    }
    Err("falta o curl (ou o wget) para baixar os arquivos".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Precisa de internet: `cargo test -- --ignored`.
    #[test]
    #[ignore = "usa a internet"]
    fn faixa_igual_no_curl_e_no_wget() {
        let url = "https://github.com/Open-Wine-Components/umu-launcher/releases/download/1.4.3/umu-launcher-1.4.3-zipapp.tar";
        let ler = |programa: &str| {
            let arq = std::env::temp_dir().join(format!("acontese-net-{programa}-{}", std::process::id()));
            baixar_com(&[programa], url, &arq, Some((100, 1123)), &mut |_| {}, &AtomicBool::new(false)).unwrap();
            let dados = std::fs::read(&arq).unwrap();
            let _ = std::fs::remove_file(&arq);
            dados
        };
        let curl = ler("curl");
        assert_eq!(curl.len(), 1024);
        assert_eq!(curl, ler("wget"));
    }

    #[test]
    fn recusa_o_que_nao_e_https() {
        let e = baixar("http://exemplo", Path::new("/nao/existe"), None, &mut |_| {}, &AtomicBool::new(false));
        assert!(e.unwrap_err().contains("https"));
    }
}
