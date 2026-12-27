// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! O hardware pelo Linux: `/sys` para a placa, `/proc` para a memória e a versão do Mesa pela biblioteca do RADV.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::{GpuVendor, HardwareInfo, ShaderHeapStatus};

fn ler(p: impl AsRef<Path>) -> Option<String> {
    std::fs::read_to_string(p).ok().map(|s| s.trim().to_owned())
}

fn hexa(p: PathBuf) -> Option<u32> {
    u32::from_str_radix(ler(p)?.trim_start_matches("0x"), 16).ok()
}

/// A placa de vídeo com mais memória: a pasta dela no `/sys` e a VRAM em MB.
fn placa() -> Option<&'static (PathBuf, u64)> {
    static PLACA: OnceLock<Option<(PathBuf, u64)>> = OnceLock::new();
    PLACA
        .get_or_init(|| {
            let cards = std::fs::read_dir("/sys/class/drm").ok()?;
            cards
                .flatten()
                .filter(|c| c.file_name().to_string_lossy().strip_prefix("card").is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit())))
                .map(|c| c.path().join("device"))
                .filter(|d| d.join("vendor").is_file())
                .map(|d| {
                    let vram = ler(d.join("mem_info_vram_total")).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) >> 20;
                    (d, vram)
                })
                .max_by_key(|(_, vram)| *vram)
        })
        .as_ref()
}

/// O nome da placa em `hwdata`/`pci.ids`, que quase toda distribuição tem.
fn nome_pci(vendor: u32, device: u32) -> Option<String> {
    let ids = ["/usr/share/hwdata/pci.ids", "/usr/share/misc/pci.ids", "/usr/share/pci.ids"].iter().find_map(|p| std::fs::read(p).ok())?;
    let ids = String::from_utf8_lossy(&ids);
    let (v, d) = (format!("{vendor:04x}  "), format!("\t{device:04x}  "));
    let nome = ids.lines().skip_while(|l| !l.starts_with(&v)).skip(1).take_while(|l| l.starts_with(['\t', '#'])).find_map(|l| l.strip_prefix(&d))?;
    // "Polaris 20 XL [Radeon RX 580 2048SP]": o nome conhecido fica entre colchetes.
    let nome = nome.split_once('[').and_then(|(_, r)| r.rsplit_once(']')).map_or(nome, |(r, _)| r);
    Some(nome.to_owned())
}

/// A versão do Mesa, que é a do driver RADV.
fn versao_mesa() -> String {
    let pastas = ["/usr/lib", "/usr/lib64", "/usr/lib/x86_64-linux-gnu"];
    let Some(dados) = pastas.iter().find_map(|p| std::fs::read(Path::new(p).join("libvulkan_radeon.so")).ok()) else {
        return String::new();
    };
    // O driver guarda o texto "Mesa 26.3.3-arch1.1" para o Vulkan mostrar (às vezes como molde, com um `%s` no fim).
    dados
        .windows(5)
        .enumerate()
        .filter(|(_, w)| *w == b"Mesa ")
        .find_map(|(i, _)| {
            let fim = dados[i..].iter().take(64).position(|&b| b == b'%' || !(0x20..0x7f).contains(&b))?;
            let s = std::str::from_utf8(&dados[i..i + fim]).ok()?;
            s.as_bytes().get(5).is_some_and(u8::is_ascii_digit).then(|| format!("RADV, {s}"))
        })
        .unwrap_or_default()
}

/// O driver do sistema: `RADV, Mesa <versão>`.
pub fn driver_do_sistema() -> String {
    static MESA: OnceLock<String> = OnceLock::new();
    MESA.get_or_init(versao_mesa).clone()
}

/// O código PCI da placa (0 se não achou).
pub fn device_id() -> u32 {
    placa().and_then(|(d, _)| hexa(d.join("device"))).unwrap_or(0)
}

pub fn detectar(_engine: &Path, _logs_dir: &Path) -> HardwareInfo {
    let achada = placa();
    let id = |campo: &str| achada.and_then(|(d, _)| hexa(d.join(campo))).unwrap_or(0);
    let (fabricante, device_id) = (id("vendor"), id("device"));
    let vendor = GpuVendor::do_pci(fabricante);
    let ram_kb = ler("/proc/meminfo")
        .and_then(|m| m.lines().find_map(|l| l.strip_prefix("MemTotal:")?.trim().trim_end_matches("kB").trim().parse::<u64>().ok()));
    let distro = ler("/etc/os-release")
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=").map(|v| v.trim_matches('"').to_owned())))
        .unwrap_or_else(|| "Linux".to_owned());
    HardwareInfo {
        gpu_nome: nome_pci(fabricante, device_id).unwrap_or_else(|| if achada.is_some() { vendor.nome().to_owned() } else { "GPU não detectada".to_owned() }),
        vendor,
        device_id,
        sistema: distro,
        driver_version: if vendor == GpuVendor::Amd { driver_do_sistema() } else { String::new() },
        gpu_temp_c: consultar_temp_gpu(),
        vram_mb: achada.map_or(0, |(_, v)| *v),
        ram_total_mb: ram_kb.unwrap_or(0) >> 10,
        cpu_threads: std::thread::available_parallelism().map_or(8, |n| n.get()),
        win_major: 0,
        win_build: 0,
        shader_heap: ShaderHeapStatus::Desconhecido,
        // Com a janela inteira da VRAM (Resizable BAR), o RADV deixa o processador ver os 8 GB.
        gpu_upload_suportado: achada.is_some_and(|(d, vram)| {
            let visivel = ler(d.join("mem_info_vis_vram_total")).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0) >> 20;
            *vram > 0 && visivel >= *vram
        }),
    }
}

/// A temperatura da placa agora, em °C.
pub fn consultar_temp_gpu() -> Option<u32> {
    let mons = std::fs::read_dir(placa()?.0.join("hwmon")).ok()?;
    mons.flatten().find_map(|m| ler(m.path().join("temp1_input"))?.parse::<u32>().ok()).map(|t| t / 1000)
}
