// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Os 4 modos de gráfico da RX 580. Todos usam a mesma base (Series S, 1920x1080, 30 FPS e as mesmas opções do jogo) e
//! todos têm a correção da água, que vem do `rx580_env.txt` do pacote. O que muda de um para o outro é o tamanho em que
//! a imagem é desenhada antes do upscaling e se as outras correções de imagem entram (`Launcher::correcoes`).

use crate::config::Launcher;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Perfil {
    /// 976x544 e só a correção da água: o mais rápido.
    Desempenho,
    /// 1120x624 com todas as correções: o modo dos testes e o padrão.
    Balanceado,
    /// 1280x720 com todas as correções.
    Qualidade,
    /// 1488x832 com todas as correções: pesado demais para jogar, serve para desenvolvimento.
    Ultra,
    /// Ajustes feitos à mão.
    Custom,
}

impl Perfil {
    /// Os modos que dá para escolher, na ordem da tela.
    pub const MODOS: [Perfil; 4] = [Perfil::Desempenho, Perfil::Balanceado, Perfil::Qualidade, Perfil::Ultra];

    pub fn id(self) -> &'static str {
        match self {
            Perfil::Desempenho => "desempenho",
            Perfil::Balanceado => "balanceado",
            Perfil::Qualidade => "qualidade",
            Perfil::Ultra => "ultra",
            Perfil::Custom => "custom",
        }
    }

    pub fn from_id(id: &str) -> Self {
        Self::MODOS.into_iter().find(|p| p.id() == id).unwrap_or(Perfil::Custom)
    }

    /// O modo que substitui um perfil de versão anterior (`None`: `id` já é desta versão ou é um ajuste manual).
    pub fn de_versao_anterior(id: &str) -> Option<Self> {
        match id {
            "rx580_o3_desempenho" => Some(Perfil::Desempenho),
            "auto" | "rx580" | "rx580_o2_qualidade" | "rx580_qualidade_1080p" | "vram8" | "vram12" | "vram16" | "max_fps" => {
                Some(Perfil::Balanceado)
            }
            _ => None,
        }
    }

    pub fn titulo(self) -> &'static str {
        match self {
            Perfil::Desempenho => "Desempenho",
            Perfil::Balanceado => "Balanceado",
            Perfil::Qualidade => "Qualidade",
            Perfil::Ultra => "Ultra qualidade",
            Perfil::Custom => "Personalizado",
        }
    }

    pub fn descricao(self) -> &'static str {
        match self {
            Perfil::Desempenho => "O mais rápido: imagem interna de 976x544, com a correção da água e as sombras completas. As outras correções de imagem ficam desligadas.",
            Perfil::Balanceado => "O modo dos nossos testes na RX 580: todas as correções de imagem, com imagem interna de 1120x624.",
            Perfil::Qualidade => "Tudo do Balanceado com a imagem mais nítida: imagem interna de 1280x720. Perde alguns FPS.",
            Perfil::Ultra => "Não recomendado para jogar: imagem interna de 1488x832, bem mais pesada. Existe só para desenvolvimento.",
            Perfil::Custom => "As suas escolhas em Perfis e Gráficos. Clique num modo para voltar aos ajustes prontos.",
        }
    }

    /// Falso só no Ultra qualidade: ele existe para desenvolvimento.
    pub fn recomendado(self) -> bool {
        self != Perfil::Ultra
    }

    fn upscaling(self) -> &'static str {
        match self {
            Perfil::Desempenho => "performance",
            Perfil::Balanceado | Perfil::Custom => "balanced",
            Perfil::Qualidade => "quality",
            Perfil::Ultra => "ultra quality",
        }
    }
}

pub fn aplicar(cfg: &mut Launcher, perfil: Perfil) {
    if perfil == Perfil::Custom {
        return;
    }
    cfg.perfil = perfil.id().to_owned();
    cfg.correcoes = perfil != Perfil::Desempenho;
    cfg.sombra_extra = true;
    cfg.console = "series-s".to_owned();
    cfg.resolution = "1920x1080".to_owned();
    cfg.stream_budget = "3000".to_owned();
    cfg.frame_rate = "30".to_owned();
    cfg.upscaler = "dittosr".to_owned();
    cfg.upscaler_mode = perfil.upscaling().to_owned();
    cfg.upscaler_sharpening = "off".to_owned();
    cfg.texture_detail = "2 levels down".to_owned();
    cfg.frame_generation = "off".to_owned();
    cfg.frame_generator = "mvfg".to_owned();
    cfg.fg_backend = "streamline".to_owned();
    cfg.fg_hudless = true;
    cfg.motion_blur = "off".to_owned();
    cfg.reflex = "off".to_owned();
    cfg.exposure = 0.5;
    cfg.pipeline_wait_ms = 20;
    cfg.preload_threads = "8".to_owned();
    cfg.nvapi_cvv = false;
    cfg.game_extras.clear();
    for (k, v) in OPCOES_DO_JOGO {
        cfg.game_extras.insert((*k).to_owned(), (*v).to_owned());
    }
}

/// Acerta `cfg.perfil` pelos ajustes que estão valendo: mudar o upscaling na mão (ou no F10) vira Personalizado, e voltar
/// aos valores de um modo volta a ser esse modo. Brilho, controles e a 2ª área de sombra são gosto e não contam.
pub fn conferir(cfg: &mut Launcher) {
    let resumo = |c: &Launcher| {
        let mut jogo = c.game_extras.clone();
        jogo.retain(|_, v| v != "default");
        let textos = [
            &c.console, &c.resolution, &c.stream_budget, &c.frame_rate, &c.upscaler, &c.upscaler_mode, &c.upscaler_sharpening,
            &c.texture_detail, &c.frame_generation, &c.motion_blur,
        ];
        (textos.map(String::clone), jogo, c.correcoes)
    };
    let atual = resumo(cfg);
    let modo = Perfil::MODOS.into_iter().find(|p| {
        let mut c = cfg.clone();
        aplicar(&mut c, *p);
        resumo(&c) == atual
    });
    cfg.perfil = modo.unwrap_or(Perfil::Custom).id().to_owned();
}

/// As 58 opções do jogo, iguais nos 4 modos: as que rodaram nos testes na RX 580 2048SP de 8 GB.
const OPCOES_DO_JOGO: &[(&str, &str)] = &[
    ("directional_shadow_quality", "low"),
    ("global_illumination_quality", "low"),
    ("graphics_quality_preset", "0"),
    ("lighting_quality", "medium"),
    ("local_shadow_quality", "low"),
    ("mirror_quality", "medium"),
    ("particle_quality", "medium"),
    ("reflection_quality", "low"),
    ("subsurface_scatter_quality", "low"),
    ("tessellation", "low"),
    ("texture_quality", "medium"),
    ("volumetrics_quality", "low"),
    ("water_quality", "medium"),
    ("alpha_transmission", "low"),
    ("bvh_quality", "low"),
    ("decal_quality", "medium"),
    ("decoration_texture_shift", "0"),
    ("deepsurface_quality", "medium"),
    ("directional_screen_space_shadow_quality", "0"),
    ("fur_display_quality", "low"),
    ("grass_lod", "0.5"),
    ("hair_gpu_memory_budget", "low"),
    ("hair_simulation_quality", "low"),
    ("object_detail_distance", "0.5"),
    ("small_cull_threshold", "1"),
    ("texture_streaming_quality", "low"),
    ("people_texture_limit", "high"),
    ("people_props_texture_limit", "high"),
    ("pom_quality", "medium"),
    ("rt_directional_shadows", "low"),
    ("rt_local_shadows", "low"),
    ("rt_lod_light_shadows", "off"),
    ("rt_dynamic_shadows", "off"),
    ("shadow_alpha_shadow_quality", "low"),
    ("shadow_alpha_tinted_shadows", "off"),
    ("shadow_grass_shadows", "low"),
    ("shadow_long_shadows", "off"),
    ("shadow_particle_shadows", "off"),
    ("shadow_soft_shadows", "low"),
    ("ssro_sample_count", "1"),
    ("tree_quality", "low"),
    ("tree_tessellation_enabled", "off"),
    ("imposter_quality", "low"),
    ("vehicle_texture_limit", "medium"),
    ("vehicle_hd_count", "0"),
    ("volumetrics_lighting_quality", "low"),
    ("volumetrics_raymarch_resolution_unclamped", "off"),
    ("water_lighting_quality", "low"),
    ("water_reflection_res_x", "512"),
    ("water_reflection_res_y", "256"),
    ("water_reflection_ssr", "off"),
    ("water_simulation_quality", "medium"),
    ("water_surface_wave_sim_quality", "medium"),
    ("water_tessellation_quality", "low"),
    ("weapon_texture_limit", "medium"),
    ("map_msaa", "off"),
    ("timecycle_quality", "low"),
    ("texture_distance_far_3", "default"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn os_4_modos_so_mudam_o_upscaling_e_as_correcoes() {
        let mut base = Launcher::default();
        aplicar(&mut base, Perfil::Balanceado);
        for (p, upscaling, correcoes) in [
            (Perfil::Desempenho, "performance", false),
            (Perfil::Balanceado, "balanced", true),
            (Perfil::Qualidade, "quality", true),
            (Perfil::Ultra, "ultra quality", true),
        ] {
            let mut cfg = Launcher::default();
            aplicar(&mut cfg, p);
            assert_eq!((cfg.upscaler_mode.as_str(), cfg.correcoes), (upscaling, correcoes), "{p:?}");
            assert_eq!(Perfil::from_id(&cfg.perfil), p);
            assert_eq!(cfg.game_extras.len(), 58, "{p:?}");
            (cfg.perfil, cfg.upscaler_mode, cfg.correcoes) = (base.perfil.clone(), base.upscaler_mode.clone(), base.correcoes);
            assert_eq!(cfg, base, "{p:?}");
        }
    }

    #[test]
    fn so_o_ultra_nao_e_recomendado() {
        assert_eq!(Perfil::MODOS.into_iter().filter(|p| !p.recomendado()).collect::<Vec<_>>(), [Perfil::Ultra]);
    }

    #[test]
    fn reconhece_o_modo_pelos_ajustes() {
        let mut cfg = Launcher::default();
        aplicar(&mut cfg, Perfil::Balanceado);
        cfg.exposure = 1.0;
        cfg.sombra_extra = false;
        cfg.controls = "pad".to_owned();
        // O settings.ini do motor não guarda as opções que estão no padrão.
        cfg.game_extras.retain(|_, v| v != "default");
        conferir(&mut cfg);
        assert_eq!(cfg.perfil, "balanceado");
        cfg.upscaler_mode = "quality".to_owned();
        conferir(&mut cfg);
        assert_eq!(cfg.perfil, "qualidade");
        cfg.resolution = "1280x720".to_owned();
        conferir(&mut cfg);
        assert_eq!(cfg.perfil, "custom");
    }

    #[test]
    fn personalizado_nao_mexe_em_nada() {
        let mut cfg = Launcher { resolution: "1600x900".to_owned(), ..Launcher::default() };
        let antes = cfg.clone();
        aplicar(&mut cfg, Perfil::Custom);
        assert_eq!(cfg, antes);
    }
}
