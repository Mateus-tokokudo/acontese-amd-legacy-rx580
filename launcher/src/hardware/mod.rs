// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! O hardware da máquina. Os dados são os mesmos nos dois sistemas; quem os lê é o módulo de cada um.

#[cfg(windows)]
mod win;
#[cfg(windows)]
use win as plataforma;
#[cfg(not(windows))]
mod linux;
#[cfg(not(windows))]
use linux as plataforma;

pub use plataforma::{consultar_temp_gpu, detectar};
#[cfg(not(windows))]
pub use plataforma::{device_id, driver_do_sistema};
#[cfg(windows)]
pub use plataforma::{consultar_nv_profile, placa_e_driver};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Outro,
}

impl GpuVendor {
    /// O fabricante pelo código PCI.
    fn do_pci(id: u32) -> Self {
        match id {
            0x10DE => GpuVendor::Nvidia,
            0x1002 => GpuVendor::Amd,
            0x8086 => GpuVendor::Intel,
            _ => GpuVendor::Outro,
        }
    }

    pub fn nome(self) -> &'static str {
        match self {
            GpuVendor::Nvidia => "NVIDIA",
            GpuVendor::Amd => "AMD",
            GpuVendor::Intel => "Intel",
            GpuVendor::Outro => "Outro",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShaderHeapStatus {
    Desconhecido,
    PadraoDriver,
    Configurado(u32),
}

#[derive(Clone, Debug)]
pub struct HardwareInfo {
    pub gpu_nome: String,
    pub vendor: GpuVendor,
    /// O código PCI da placa (`0x6FDF` = RX 580 2048SP).
    pub device_id: u32,
    /// O nome do sistema, para mostrar.
    pub sistema: String,
    pub driver_version: String,
    pub gpu_temp_c: Option<u32>,
    pub vram_mb: u64,
    pub ram_total_mb: u64,
    pub cpu_threads: usize,
    pub win_major: u32,
    pub win_build: u32,
    pub shader_heap: ShaderHeapStatus,
    pub gpu_upload_suportado: bool,
}

impl HardwareInfo {
    pub fn is_windows_10(&self) -> bool {
        self.win_major == 10 && self.win_build < 22000
    }

    pub fn os_label(&self) -> String {
        self.sistema.clone()
    }

    pub fn heap_recomendado_mb(&self) -> u32 {
        if self.vram_mb >= 10_000 { 2048 } else { 1024 }
    }
}
