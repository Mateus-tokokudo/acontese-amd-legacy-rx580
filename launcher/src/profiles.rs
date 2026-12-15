//! Perfis automáticos por hardware (estilo Project Alpha): aplicam em 1 clique
//! os melhores ajustes para 8 GB VRAM / 16 GB RAM, 12 GB VRAM, 16 GB+ Series X
//! ou Máximo FPS Nativo.

use crate::config::Launcher;
use crate::hardware::{GpuVendor, HardwareInfo};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Perfil {
    /// Onda 3 RX 580 Desempenho: maior fluidez medida na RX 580 (DittoSR Ultra Desempenho + barreiras otimizadas).
    Rx580Desempenho,
    /// Onda 2 RX 580 Qualidade: equilíbrio visual medido na RX 580 (DittoSR Desempenho, render 656x368).
    Rx580Qualidade,
    Vram8,
    Vram12,
    Vram16,
    MaxFps,
    Custom,
}

impl Perfil {
    pub const ALL: [Perfil; 7] = [
        Perfil::Rx580Desempenho,
        Perfil::Rx580Qualidade,
        Perfil::Vram8,
        Perfil::Vram12,
        Perfil::Vram16,
        Perfil::MaxFps,
        Perfil::Custom,
    ];

    /// Acontese AMD Legacy: apenas os perfis calibrados da RX 580 ficam destravados. Os demais seguem travados até
    /// serem medidos nesta linha de placas. `Custom` identifica ajustes manuais, sem ser um perfil selecionável.
    pub fn liberado(self) -> bool {
        matches!(self, Perfil::Rx580Desempenho | Perfil::Rx580Qualidade)
    }

    /// O perfil que vale de fato: um travado vira o perfil RX 580 Desempenho.
    pub fn efetivo(self) -> Perfil {
        if self.liberado() { self } else { Perfil::Rx580Desempenho }
    }

    pub fn id(self) -> &'static str {
        match self {
            Perfil::Rx580Desempenho => "rx580_o3_desempenho",
            Perfil::Rx580Qualidade => "rx580_o2_qualidade",
            Perfil::Vram8 => "vram8",
            Perfil::Vram12 => "vram12",
            Perfil::Vram16 => "vram16",
            Perfil::MaxFps => "max_fps",
            Perfil::Custom => "custom",
        }
    }

    pub fn from_id(id: &str) -> Self {
        match id {
            "rx580_o3_desempenho" | "rx580" => Perfil::Rx580Desempenho,
            "rx580_o2_qualidade" => Perfil::Rx580Qualidade,
            "vram8" => Perfil::Vram8,
            "vram12" => Perfil::Vram12,
            "vram16" => Perfil::Vram16,
            "max_fps" => Perfil::MaxFps,
            _ => Perfil::Custom,
        }
    }

    pub fn titulo(self) -> &'static str {
        match self {
            Perfil::Rx580Desempenho => "Onda 3 RX 580 Desempenho",
            Perfil::Rx580Qualidade => "Onda 2 RX 580 Qualidade",
            Perfil::Vram8 => "8 GB VRAM / 16 GB RAM",
            Perfil::Vram12 => "12 GB VRAM (Equilibrado)",
            Perfil::Vram16 => "16 GB+ Series X (Qualidade)",
            Perfil::MaxFps => "Máximo FPS Nativo",
            Perfil::Custom => "Personalizado",
        }
    }

    pub fn descricao(self) -> &'static str {
        match self {
            Perfil::Rx580Desempenho => "Foco em FPS na RX 580: Series S, 1280x720, DittoSR Ultra Desempenho (render 432x240), barreira otimizada e 1 cascata de sombra",
            Perfil::Rx580Qualidade => "Foco em nitidez na RX 580: Series S, 1280x720, DittoSR Desempenho (render 656x368), luz e sombra equilibradas e textura média/baixa",
            Perfil::Vram8 => "Para placas de 8 GB: Series S em 1080p, texturas um nível abaixo e DLSS/FSR em Desempenho",
            Perfil::Vram12 => "Para placas de 12 GB: Series X em 1080p com DLSS/FSR em Desempenho",
            Perfil::Vram16 => "Para 16 GB ou mais: Series X em 1440p, DLSS/FSR em Qualidade e Frame Gen 2x",
            Perfil::MaxFps => "Series S mirando 60 FPS estáveis, sem geração de quadros",
            Perfil::Custom => "Suas escolhas nas abas Gráficos e Controles",
        }
    }

    /// O nome curto, para os botões de perfil da tela inicial.
    pub fn titulo_curto(self) -> &'static str {
        match self {
            Perfil::Rx580Desempenho => "Onda 3 RX 580",
            Perfil::Rx580Qualidade => "Onda 2 RX 580",
            Perfil::Vram8 => "Leve",
            Perfil::Vram12 => "Equilibrado",
            Perfil::Vram16 => "Qualidade",
            Perfil::MaxFps => "Máx FPS",
            Perfil::Custom => "Meu ajuste",
        }
    }

    /// A linha de baixo do botão de perfil (para quem é).
    pub fn sub(self) -> &'static str {
        match self {
            Perfil::Rx580Desempenho => "desempenho",
            Perfil::Rx580Qualidade => "qualidade",
            Perfil::Vram8 => "8 GB",
            Perfil::Vram12 => "12 GB",
            Perfil::Vram16 => "16 GB+",
            Perfil::MaxFps => "sem FG",
            Perfil::Custom => "manual",
        }
    }
}

pub fn aplicar(cfg: &mut Launcher, perfil: Perfil, hw: Option<&HardwareInfo>) {
    // Acontese AMD Legacy: perfis travados não se aplicam; vale o perfil RX 580 Desempenho.
    let perfil = perfil.efetivo();
    cfg.perfil = perfil.id().to_owned();
    let is_nvidia = hw.is_some_and(|h| h.vendor == GpuVendor::Nvidia);
    let need_cvv = hw.is_some_and(|h| h.vendor == GpuVendor::Nvidia && !h.gpu_upload_suportado);
    match perfil {
        Perfil::Rx580Desempenho | Perfil::Rx580Qualidade => {
            // Perfis validados na RX 580 2048SP 8 GB (Onda 3 Desempenho e Onda 2 Qualidade).
            let ultra_perf = perfil == Perfil::Rx580Desempenho;
            cfg.console = "series-s".to_owned();
            cfg.resolution = "1280x720".to_owned();
            cfg.stream_budget = "default".to_owned();
            cfg.frame_rate = "30".to_owned();
            cfg.upscaler = "dittosr".to_owned();
            cfg.upscaler_mode = if ultra_perf { "ultra performance" } else { "performance" }.to_owned();
            cfg.upscaler_sharpening = "off".to_owned();
            cfg.texture_detail = "2 levels down".to_owned();
            cfg.frame_generation = "off".to_owned();
            cfg.frame_generator = "mvfg".to_owned();
            cfg.motion_blur = "off".to_owned();
            cfg.reflex = "off".to_owned();
            cfg.exposure = 0.5;
            cfg.pipeline_wait_ms = 20;
            cfg.nvapi_cvv = false;
            cfg.game_extras.clear();
            for (k, v) in RX580_JOGO {
                cfg.game_extras.insert((*k).to_owned(), (*v).to_owned());
            }
        }
        Perfil::Vram8 => {
            cfg.console = "series-s".to_owned();
            cfg.resolution = "1920x1080".to_owned();
            cfg.stream_budget = "2000".to_owned();
            cfg.frame_rate = "60".to_owned();
            cfg.upscaler = if is_nvidia { "dlss" } else { "fsr" }.to_owned();
            cfg.upscaler_mode = "performance".to_owned();
            cfg.texture_detail = "1 level down".to_owned();
            cfg.frame_generation = "off".to_owned();
            cfg.pipeline_wait_ms = 8;
            cfg.nvapi_cvv = need_cvv;
        }
        Perfil::Vram12 => {
            cfg.console = "series-x".to_owned();
            cfg.resolution = "1920x1080".to_owned();
            cfg.stream_budget = "4000".to_owned();
            cfg.frame_rate = "60".to_owned();
            cfg.upscaler = if is_nvidia { "dlss" } else { "fsr" }.to_owned();
            cfg.upscaler_mode = "performance".to_owned();
            cfg.texture_detail = "full".to_owned();
            cfg.frame_generation = "off".to_owned();
            cfg.pipeline_wait_ms = 8;
            cfg.nvapi_cvv = need_cvv;
        }
        Perfil::Vram16 => {
            cfg.console = "series-x".to_owned();
            cfg.resolution = "2560x1440".to_owned();
            cfg.stream_budget = "default".to_owned();
            cfg.frame_rate = "60".to_owned();
            cfg.upscaler = if is_nvidia { "dlss" } else { "fsr" }.to_owned();
            cfg.upscaler_mode = "quality".to_owned();
            cfg.texture_detail = "full".to_owned();
            cfg.frame_generation = "2x".to_owned();
            cfg.frame_generator = if is_nvidia { "dlss" } else { "fsr" }.to_owned();
            cfg.pipeline_wait_ms = 8;
            cfg.nvapi_cvv = need_cvv;
        }
        Perfil::MaxFps => {
            cfg.console = "series-s".to_owned();
            cfg.resolution = "1920x1080".to_owned();
            cfg.stream_budget = "3000".to_owned();
            cfg.frame_rate = "60".to_owned();
            cfg.upscaler = if is_nvidia { "dlss" } else { "fsr" }.to_owned();
            cfg.upscaler_mode = "performance".to_owned();
            cfg.texture_detail = "full".to_owned();
            cfg.frame_generation = "off".to_owned();
            cfg.reflex = if is_nvidia { "boost" } else { "on" }.to_owned();
            cfg.pipeline_wait_ms = 8;
            cfg.nvapi_cvv = need_cvv;
        }
        Perfil::Custom => {}
    }
}

/// As opções do jogo do perfil validado na RX 580 (dez/2026). Ver README: fps medido e condições.
const RX580_JOGO: &[(&str, &str)] = &[
    ("alpha_transmission", "high"),
    ("bvh_quality", "low"),
    ("decal_quality", "high"),
    ("decoration_texture_shift", "0"),
    ("deepsurface_quality", "high"),
    ("directional_screen_space_shadow_quality", "0"),
    ("directional_shadow_quality", "medium"),
    ("fur_display_quality", "medium"),
    ("global_illumination_quality", "medium"),
    ("graphics_quality_preset", "0"),
    ("grass_lod", "0.5"),
    ("hair_gpu_memory_budget", "low"),
    ("hair_simulation_quality", "low"),
    ("imposter_quality", "low"),
    ("lighting_quality", "medium"),
    ("local_shadow_quality", "low"),
    ("map_msaa", "off"),
    ("mirror_quality", "low"),
    ("object_detail_distance", "0.5"),
    ("particle_quality", "medium"),
    ("people_props_texture_limit", "low"),
    ("people_texture_limit", "low"),
    ("pom_quality", "medium"),
    ("reflection_quality", "low"),
    ("rt_directional_shadows", "low"),
    ("rt_dynamic_shadows", "off"),
    ("rt_local_shadows", "low"),
    ("rt_lod_light_shadows", "off"),
    ("shadow_alpha_shadow_quality", "low"),
    ("shadow_alpha_tinted_shadows", "off"),
    ("shadow_grass_shadows", "low"),
    ("shadow_long_shadows", "off"),
    ("shadow_particle_shadows", "off"),
    ("shadow_soft_shadows", "high"),
    ("small_cull_threshold", "2"),
    ("ssro_sample_count", "2"),
    ("subsurface_scatter_quality", "medium"),
    ("tessellation", "low"),
    ("texture_quality", "low"),
    ("texture_streaming_quality", "low"),
    ("timecycle_quality", "low"),
    ("tree_quality", "low"),
    ("tree_tessellation_enabled", "off"),
    ("vehicle_hd_count", "0"),
    ("vehicle_texture_limit", "low"),
    ("volumetrics_lighting_quality", "low"),
    ("volumetrics_quality", "low"),
    ("volumetrics_raymarch_resolution_unclamped", "off"),
    ("water_lighting_quality", "high"),
    ("water_quality", "low"),
    ("water_reflection_res_x", "256"),
    ("water_reflection_res_y", "128"),
    ("water_reflection_ssr", "on"),
    ("water_simulation_quality", "low"),
    ("water_surface_wave_sim_quality", "low"),
    ("water_tessellation_quality", "low"),
    ("weapon_texture_limit", "low"),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// Acontese AMD Legacy: perfis RX 580 liberados; qualquer perfil travado vira o RX 580 Desempenho.
    #[test]
    fn apenas_os_dois_perfis_rx580_estao_liberados() {
        for p in Perfil::ALL {
            let mut cfg = Launcher::default();
            aplicar(&mut cfg, p, None);
            let esperado_liberado = matches!(p, Perfil::Rx580Desempenho | Perfil::Rx580Qualidade);
            assert_eq!(p.liberado(), esperado_liberado, "{p:?}");
            if p == Perfil::Rx580Qualidade {
                assert_eq!(cfg.perfil, "rx580_o2_qualidade", "{p:?}");
                assert_eq!(cfg.upscaler_mode, "performance", "{p:?}");
            } else {
                assert_eq!(cfg.perfil, "rx580_o3_desempenho", "{p:?}");
                assert_eq!(cfg.upscaler_mode, "ultra performance", "{p:?}");
            }
            assert_eq!(cfg.upscaler, "dittosr", "{p:?}");
        }
    }
}
