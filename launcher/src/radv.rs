// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! O driver RADV (Mesa) só no processo do jogo. No Windows ele é experimental: vem no pacote e entra por variáveis de
//! ambiente, sem instalar nada e sem tocar no driver da AMD. Só é oferecido na combinação exata em que foi testado.
//! No Linux o RADV já é o driver do sistema; o pacote traz o nosso, ajustado para a RX 580, que entra do mesmo jeito.

use std::ffi::CStr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use ash::vk;

/// O que o teste da placa mediu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Teste {
    pub placa: String,
    pub driver: String,
    pub device_id: u32,
    pub radv: bool,
    /// A memória da placa que o driver oferece, em MB.
    pub memoria_mb: u64,
    /// Se um jogo D3D12 pode usar contas de 16 bits da própria placa (o que o vkd3d-proton exige para isso).
    pub f16: bool,
}

/// Se a biblioteca do Vulkan está no sistema.
#[cfg(not(windows))]
pub fn tem_vulkan() -> bool {
    // SAFETY: só carrega e solta a biblioteca do sistema.
    unsafe { ash::Entry::load() }.is_ok()
}

const BYTES: u64 = 64 << 20;
const PADRAO: u32 = 0xAC04_7E5E;

/// Abre o Vulkan como o jogo abriria (o RADV muda ajustes pelo nome do vkd3d), escreve 64 MB na memória da placa, copia de volta e confere tudo.
pub fn testar() -> Result<Teste, String> {
    // SAFETY: a biblioteca é a do sistema; cada objeto criado aqui é usado conforme a especificação e destruído em
    // `Recursos::drop`, depois de a fila ficar parada.
    unsafe {
        let entrada = ash::Entry::load().map_err(|e| format!("Vulkan não encontrado: {e}"))?;
        let app = vk::ApplicationInfo::default().application_name(c"Acontese").engine_name(c"vkd3d").api_version(vk::API_VERSION_1_3);
        let instancia = entrada
            .create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None)
            .map_err(|e| format!("o Vulkan não abriu: {e}"))?;
        let r = testar_em(&instancia);
        instancia.destroy_instance(None);
        r
    }
}

unsafe fn testar_em(instancia: &ash::Instance) -> Result<Teste, String> {
    // SAFETY: ver `testar`.
    unsafe {
        let placas = instancia.enumerate_physical_devices().map_err(|e| format!("nenhuma placa no Vulkan: {e}"))?;
        // A placa dedicada, se houver mais de uma.
        let placa = placas
            .into_iter()
            .max_by_key(|p| instancia.get_physical_device_properties(*p).device_type == vk::PhysicalDeviceType::DISCRETE_GPU)
            .ok_or("nenhuma placa no Vulkan")?;
        let mut drv = vk::PhysicalDeviceDriverProperties::default();
        let mut props = vk::PhysicalDeviceProperties2::default().push_next(&mut drv);
        instancia.get_physical_device_properties2(placa, &mut props);
        let p = props.properties;
        let texto = |v: Result<&CStr, _>| v.map(|c: &CStr| c.to_string_lossy().into_owned()).unwrap_or_default();
        let nome = texto(p.device_name_as_c_str());
        let mem = instancia.get_physical_device_memory_properties(placa);
        let memoria = mem.memory_heaps_as_slice().iter().filter(|h| h.flags.contains(vk::MemoryHeapFlags::DEVICE_LOCAL)).map(|h| h.size).max().unwrap_or(0);
        let mut teste = Teste {
            placa: nome,
            driver: format!("{} {}", texto(drv.driver_name_as_c_str()), texto(drv.driver_info_as_c_str())),
            device_id: p.device_id,
            radv: drv.driver_id == vk::DriverId::MESA_RADV,
            memoria_mb: memoria >> 20,
            f16: false,
        };
        if p.api_version >= vk::API_VERSION_1_2 {
            let (mut f11, mut f12) = (vk::PhysicalDeviceVulkan11Features::default(), vk::PhysicalDeviceVulkan12Features::default());
            let mut f = vk::PhysicalDeviceFeatures2::default().push_next(&mut f11).push_next(&mut f12);
            instancia.get_physical_device_features2(placa, &mut f);
            let i16_ok = f.features.shader_int16 == vk::TRUE;
            let mut p12 = vk::PhysicalDeviceVulkan12Properties::default();
            instancia.get_physical_device_properties2(placa, &mut vk::PhysicalDeviceProperties2::default().push_next(&mut p12));
            teste.f16 = i16_ok
                && f12.shader_float16 == vk::TRUE
                && f11.storage_buffer16_bit_access == vk::TRUE
                && p12.shader_denorm_preserve_float16 == vk::TRUE
                && p12.denorm_behavior_independence != vk::ShaderFloatControlsIndependence::NONE
                && p.limits.min_storage_buffer_offset_alignment <= 16;
        }

        let familia = instancia
            .get_physical_device_queue_family_properties(placa)
            .iter()
            .position(|q| q.queue_flags.contains(vk::QueueFlags::GRAPHICS))
            .ok_or("a placa não tem fila de gráficos")? as u32;
        let fila_info = [vk::DeviceQueueCreateInfo::default().queue_family_index(familia).queue_priorities(&[1.0])];
        let dev = instancia
            .create_device(placa, &vk::DeviceCreateInfo::default().queue_create_infos(&fila_info), None)
            .map_err(|e| format!("a placa não abriu: {e}"))?;
        let mut r = Recursos { dev, memorias: Vec::new(), buffers: Vec::new(), pool: vk::CommandPool::null(), cerca: vk::Fence::null() };
        r.escrever_e_ler(&mem, familia).map_err(|e| format!("o teste de escrita na placa falhou: {e}"))?;
        Ok(teste)
    }
}

struct Recursos {
    dev: ash::Device,
    memorias: Vec<vk::DeviceMemory>,
    buffers: Vec<vk::Buffer>,
    pool: vk::CommandPool,
    cerca: vk::Fence,
}

impl Recursos {
    unsafe fn buffer(&mut self, mem: &vk::PhysicalDeviceMemoryProperties, uso: vk::BufferUsageFlags, quero: vk::MemoryPropertyFlags) -> Result<(vk::Buffer, vk::DeviceMemory), String> {
        // SAFETY: ver `testar`.
        unsafe {
            let e = |e: vk::Result| e.to_string();
            let b = self.dev.create_buffer(&vk::BufferCreateInfo::default().size(BYTES).usage(uso), None).map_err(e)?;
            self.buffers.push(b);
            let req = self.dev.get_buffer_memory_requirements(b);
            let tipo = mem
                .memory_types_as_slice()
                .iter()
                .enumerate()
                .position(|(i, t)| req.memory_type_bits & (1 << i) != 0 && t.property_flags.contains(quero))
                .ok_or("sem o tipo de memória")? as u32;
            let m = self.dev.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(tipo), None).map_err(e)?;
            self.memorias.push(m);
            self.dev.bind_buffer_memory(b, m, 0).map_err(e)?;
            Ok((b, m))
        }
    }

    unsafe fn escrever_e_ler(&mut self, mem: &vk::PhysicalDeviceMemoryProperties, familia: u32) -> Result<(), String> {
        // SAFETY: ver `testar`.
        unsafe {
            let e = |e: vk::Result| e.to_string();
            let na_placa = vk::BufferUsageFlags::TRANSFER_DST | vk::BufferUsageFlags::TRANSFER_SRC;
            let (placa, _) = self.buffer(mem, na_placa, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
            let visivel = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;
            let (volta, volta_mem) = self.buffer(mem, vk::BufferUsageFlags::TRANSFER_DST, visivel)?;
            self.pool = self.dev.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(familia), None).map_err(e)?;
            let cmd = self.dev.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(self.pool).command_buffer_count(1)).map_err(e)?[0];
            self.dev
                .begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT))
                .map_err(e)?;
            // Metades com valores diferentes: uma cópia trocada ou incompleta aparece.
            self.dev.cmd_fill_buffer(cmd, placa, 0, BYTES / 2, PADRAO);
            self.dev.cmd_fill_buffer(cmd, placa, BYTES / 2, BYTES / 2, !PADRAO);
            let barreira = |de: vk::AccessFlags, para: vk::AccessFlags| [vk::MemoryBarrier::default().src_access_mask(de).dst_access_mask(para)];
            let transf = vk::PipelineStageFlags::TRANSFER;
            let b = barreira(vk::AccessFlags::TRANSFER_WRITE, vk::AccessFlags::TRANSFER_READ);
            self.dev.cmd_pipeline_barrier(cmd, transf, transf, vk::DependencyFlags::empty(), &b, &[], &[]);
            self.dev.cmd_copy_buffer(cmd, placa, volta, &[vk::BufferCopy::default().size(BYTES)]);
            let b = barreira(vk::AccessFlags::TRANSFER_WRITE, vk::AccessFlags::HOST_READ);
            self.dev.cmd_pipeline_barrier(cmd, transf, vk::PipelineStageFlags::HOST, vk::DependencyFlags::empty(), &b, &[], &[]);
            self.dev.end_command_buffer(cmd).map_err(e)?;
            self.cerca = self.dev.create_fence(&vk::FenceCreateInfo::default(), None).map_err(e)?;
            let cmds = [cmd];
            self.dev.queue_submit(self.dev.get_device_queue(familia, 0), &[vk::SubmitInfo::default().command_buffers(&cmds)], self.cerca).map_err(e)?;
            self.dev.wait_for_fences(&[self.cerca], true, 5_000_000_000).map_err(e)?;
            let p = self.dev.map_memory(volta_mem, 0, BYTES, vk::MemoryMapFlags::empty()).map_err(e)?.cast::<u32>();
            let n = (BYTES / 4) as usize;
            let dados = std::slice::from_raw_parts(p, n);
            let erros = dados.iter().enumerate().filter(|&(i, v)| *v != if i < n / 2 { PADRAO } else { !PADRAO }).count();
            self.dev.unmap_memory(volta_mem);
            if erros == 0 { Ok(()) } else { Err(format!("{erros} valores errados")) }
        }
    }
}

impl Drop for Recursos {
    fn drop(&mut self) {
        // SAFETY: ver `testar`; com a fila parada nada mais usa estes objetos.
        unsafe {
            let _ = self.dev.device_wait_idle();
            self.dev.destroy_fence(self.cerca, None);
            self.dev.destroy_command_pool(self.pool, None);
            for b in &self.buffers {
                self.dev.destroy_buffer(*b, None);
            }
            for m in &self.memorias {
                self.dev.free_memory(*m, None);
            }
            self.dev.destroy_device(None);
        }
    }
}

/// `--testar-vulkan <arquivo>`: roda o teste neste processo e grava o resultado (uma linha por dado).
pub fn gravar_teste(arquivo: &std::path::Path) -> i32 {
    let (texto, codigo) = match testar() {
        Ok(t) => (format!("ok\nplaca={}\ndriver={}\nid={:04X}\nradv={}\nmemoria_mb={}\nf16={}\n", t.placa, t.driver, t.device_id, t.radv, t.memoria_mb, t.f16), 0),
        Err(e) => (format!("erro\n{e}\n"), 1),
    };
    if std::fs::write(arquivo, texto).is_ok() { codigo } else { 2 }
}

/// Roda o teste com `ambiente` num processo separado, para uma queda do driver não derrubar o lançador.
pub fn testar_a_parte(ambiente: Vec<(String, String)>) -> Result<Teste, String> {
    static VEZ: AtomicU32 = AtomicU32::new(0);
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let saida = std::env::temp_dir().join(format!("acontese_vulkan_{}_{}.txt", std::process::id(), VEZ.fetch_add(1, Ordering::Relaxed)));
    let _ = std::fs::remove_file(&saida);
    let mut cmd = std::process::Command::new(exe);
    cmd.arg("--testar-vulkan").arg(&saida).envs(ambiente);
    let mut filho = crate::sistema::sem_janela(&mut cmd).spawn().map_err(|e| format!("não deu para abrir o teste: {e}"))?;
    let inicio = Instant::now();
    let fim = loop {
        match filho.try_wait().map_err(|e| e.to_string())? {
            Some(s) => break s,
            None if inicio.elapsed() > Duration::from_secs(30) => {
                let _ = filho.kill();
                let _ = filho.wait();
                return Err("o teste não terminou em 30 segundos".to_owned());
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    let texto = std::fs::read_to_string(&saida).unwrap_or_default();
    let _ = std::fs::remove_file(&saida);
    if texto.is_empty() {
        return Err(format!("o driver caiu durante o teste ({fim})"));
    }
    ler_teste(&texto)
}

fn ler_teste(texto: &str) -> Result<Teste, String> {
    let mut linhas = texto.lines();
    if linhas.next() != Some("ok") {
        return Err(linhas.next().unwrap_or("sem resposta do driver").to_owned());
    }
    let campo = |k: &str| texto.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix('=')).unwrap_or_default().to_owned();
    Ok(Teste {
        placa: campo("placa"),
        driver: campo("driver"),
        device_id: u32::from_str_radix(&campo("id"), 16).unwrap_or(0),
        radv: campo("radv") == "true",
        memoria_mb: campo("memoria_mb").parse().unwrap_or(0),
        f16: campo("f16") == "true",
    })
}

#[cfg(windows)]
pub use win::*;
#[cfg(windows)]
#[path = "radv_win.rs"]
mod win;
#[cfg(not(windows))]
pub use linux::*;
#[cfg(not(windows))]
#[path = "radv_linux.rs"]
mod linux;
