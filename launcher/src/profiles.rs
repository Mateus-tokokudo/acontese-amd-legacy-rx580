// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! Os 4 modos de gráfico da RX 580. Todos usam a mesma base (Series S, 1920x1080, 30 FPS e as mesmas opções do jogo) e
//! todos têm a correção da água, que vem do `rx580_env.txt` do pacote. O que muda de um para o outro é o tamanho em que
//! a imagem é desenhada antes do upscaling e se as outras correções de imagem entram (`Launcher::correcoes`).

use crate::config::Launcher;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Perfil {
    /// "Seco": 976x544 e só a correção da água.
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
            Perfil::Desempenho => "Seco",
            Perfil::Balanceado => "Balanceado",
            Perfil::Qualidade => "Qualidade",
            Perfil::Ultra => "Ultra qualidade",
            Perfil::Custom => "Personalizado",
        }
    }

    pub fn descricao(self) -> &'static str {
        match self {
            Perfil::Desempenho => "Corta quase tudo: imagem interna de 976x544, com a correção da água e as sombras completas. As outras correções de imagem ficam desligadas.",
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

/// O upscaling e a geração de quadros são escolhas à parte, ao lado do modo: trocar de modo não mexe nelas, e elas não
/// viram "Personalizado". O que não serve para a RX 580 (DLSS, sem upscaling) volta ao padrão.
const UPSCALERS: [&str; 3] = ["dittosr", "fsr", "xess"];
const GERADORES: [&str; 4] = ["mvfg", "fsr", "xess", "ditto"];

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
    if !UPSCALERS.contains(&cfg.upscaler.as_str()) {
        cfg.upscaler = "dittosr".to_owned();
    }
    cfg.upscaler_mode = perfil.upscaling().to_owned();
    cfg.upscaler_sharpening = "off".to_owned();
    cfg.texture_detail = "2 levels down".to_owned();
    cfg.taa = "default".to_owned();
    if !GERADORES.contains(&cfg.frame_generator.as_str()) {
        cfg.frame_generation = "off".to_owned();
        cfg.frame_generator = "mvfg".to_owned();
    }
    cfg.fg_backend = "streamline".to_owned();
    cfg.fg_hudless = true;
    cfg.motion_blur = "off".to_owned();
    cfg.reflex = "off".to_owned();
    cfg.exposure = 0.5;
    cfg.pipeline_wait_ms = 20;
    cfg.preload_threads = "8".to_owned();
    cfg.nvapi_cvv = false;
    cfg.game_extras.clear();
    for (k, v) in opcoes_do_jogo() {
        cfg.game_extras.insert(k.to_owned(), v.to_owned());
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
            &c.texture_detail, &c.taa, &c.frame_generator, &c.motion_blur,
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

/// As 58 opções do jogo, iguais nos 4 modos. O menu F10 lê o mesmo arquivo, para um modo escolhido lá ser o mesmo daqui.
fn opcoes_do_jogo() -> impl Iterator<Item = (&'static str, &'static str)> {
    include_str!("../modos.ini").lines().filter(|l| !l.starts_with(';')).filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim()))
}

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
    fn upscaling_e_geracao_de_quadros_ficam_ao_trocar_de_modo() {
        let mut cfg = Launcher::default();
        aplicar(&mut cfg, Perfil::Balanceado);
        (cfg.upscaler, cfg.fsr4) = ("fsr".to_owned(), "lite".to_owned());
        (cfg.frame_generation, cfg.frame_generator) = ("2x".to_owned(), "fsr".to_owned());
        conferir(&mut cfg);
        assert_eq!(cfg.perfil, "balanceado");
        aplicar(&mut cfg, Perfil::Desempenho);
        assert_eq!((cfg.upscaler.as_str(), cfg.fsr4.as_str(), cfg.upscaler_mode.as_str()), ("fsr", "lite", "performance"));
        assert_eq!((cfg.frame_generation.as_str(), cfg.frame_generator.as_str()), ("2x", "fsr"));
        cfg.upscaler = "off".to_owned();
        conferir(&mut cfg);
        assert_eq!(cfg.perfil, "custom");
        (cfg.upscaler, cfg.frame_generator) = ("dlss".to_owned(), "dlss".to_owned());
        aplicar(&mut cfg, Perfil::Qualidade);
        assert_eq!((cfg.upscaler.as_str(), cfg.frame_generation.as_str()), ("dittosr", "off"));
    }

    #[test]
    fn personalizado_nao_mexe_em_nada() {
        let mut cfg = Launcher { resolution: "1600x900".to_owned(), ..Launcher::default() };
        let antes = cfg.clone();
        aplicar(&mut cfg, Perfil::Custom);
        assert_eq!(cfg, antes);
    }
}
