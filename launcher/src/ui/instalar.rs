// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.3.0, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! As telas do instalador (5 etapas), no lugar das páginas do launcher:
//! 1. Idioma
//! 2. Pasta do jogo, e onde o Acontese vai ficar
//! 3. Modo de gráfico
//! 4. O que vai ser instalado, com o mod menu e o atalho para escolher
//! 5. Pronto

use std::path::{Path, PathBuf};

use crate::instalador::{self, Motivo};
use crate::profiles::Perfil;
use crate::{config, sistema};

use super::gfx::{Alinha, Cor, Enquadra, Estilo, Gfx, Ret};
use super::theme::{self, EstiloBotao, NivelSaude, ic};
use super::wizard::{botao, cabecalho, etapa_perfil, item};
use super::{Acao, Alvo, Estado, SIDEBAR_W};

const ETAPAS: [&str; 5] = ["Idioma", "Pasta do jogo", "Modo de gráfico", "O que instalar", "Pronto!"];
pub const ULTIMA: u8 = ETAPAS.len() as u8;

/// O que a pessoa escolheu até agora.
pub struct Inst {
    pub etapa: u8,
    pub destino: Option<(PathBuf, Motivo)>,
    /// Já havia um Acontese no destino.
    pub atualizar: bool,
    livre: Option<u64>,
    /// `None`: numa atualização, fica o modo que já estava.
    pub modo: Option<Perfil>,
    /// A pessoa clicou num idioma: vale mais que o da instalação que já existe.
    pub idioma_clicado: bool,
    pub mod_menu: bool,
    pub atalhos: bool,
    pub procurando: bool,
    /// Os avisos da instalação que terminou.
    pub feito: Option<Vec<String>>,
}

impl Inst {
    pub fn nova() -> Self {
        Self {
            etapa: 1,
            destino: None,
            atualizar: false,
            livre: None,
            modo: Some(Perfil::Balanceado),
            idioma_clicado: false,
            mod_menu: false,
            atalhos: true,
            procurando: false,
            feito: None,
        }
    }

    pub fn definir_destino(&mut self, destino: Option<(PathBuf, Motivo)>) {
        self.atualizar = destino.as_ref().is_some_and(|(d, _)| instalador::instalado_em(d));
        self.livre = destino.as_ref().and_then(|(d, _)| sistema::espaco_livre(d));
        if let Some((d, _)) = &destino {
            config::usar_pasta(d);
        }
        self.destino = destino;
    }

    pub fn jogo_escolhido(&mut self, jogo: &Path) {
        self.definir_destino(Some(instalador::destino_padrao(jogo)));
    }
}

/// As etapas na barra lateral, no lugar das páginas.
pub fn barra_lateral(gfx: &Gfx, i: &Inst) {
    for (n, nome) in ETAPAS.iter().enumerate() {
        let r = Ret::new(14.0, 92.0 + n as f32 * 46.0, SIDEBAR_W - 28.0, 42.0);
        let n = n as u8 + 1;
        let (atual, feita) = (n == i.etapa, n < i.etapa || i.feito.is_some());
        if atual {
            gfx.degrade("nav_ativa", &[(0.0, theme::ROSA.a(0.26)), (1.0, theme::LARANJA.a(0.05))], r, 10.0, (r.x, r.y), (r.direita(), r.y));
        }
        let bola = Ret::new(r.x + 12.0, r.y + 9.0, 24.0, 24.0);
        let cor = if feita { theme::VERDE } else if atual { theme::CORAL } else { theme::BORDA_FORTE };
        gfx.anel(bola.x + bola.w / 2.0, bola.centro_y(), 11.5, cor, 1.3);
        if feita {
            gfx.texto_meio(ic::OK, Estilo::IconeP, bola, Alinha::Centro, cor);
        } else {
            gfx.texto_meio(&n.to_string(), Estilo::FortePequeno, bola, Alinha::Centro, if atual { theme::TEXTO } else { theme::TEXTO_SUAVE });
        }
        gfx.texto_meio(nome, Estilo::Aba, Ret::new(r.x + 48.0, r.y, r.w - 54.0, r.h), Alinha::Esq, if atual || feita { theme::TEXTO } else { theme::TEXTO_SUAVE });
    }
}

pub fn desenhar(gfx: &Gfx, janela: Ret, area: Ret, est: &Estado, alvos: &mut Vec<Alvo>) {
    let Some(i) = &est.inst else { return };
    let x = area.x + 36.0;
    // O painel deixa a direita da foto à mostra.
    let w = (area.w * 0.7).clamp(620.0, 900.0).min(area.w - 72.0);
    let y = area.y + 48.0;
    let titulo = if i.atualizar { "ATUALIZAR O ACONTESE" } else { "INSTALAR O ACONTESE" };
    gfx.texto(titulo, Estilo::Titulo, Ret::new(x, y, w, 40.0), Alinha::Esq, theme::TEXTO);

    let topo = y + 58.0;
    let c = Ret::new(x, topo, w, (area.baixo() - topo - 86.0).max(220.0));
    theme::painel_vidro(gfx, janela, c, 18.0, Enquadra::Heroi);
    let (ix, iy, iw) = (c.x + 26.0, c.y + 22.0, (c.w - 52.0).max(200.0));
    match i.etapa {
        1 => idioma(gfx, ix, iy, iw, est, alvos),
        2 => pasta(gfx, ix, iy, iw, est, i, alvos),
        3 => etapa_perfil(gfx, ix, iy, iw, est, alvos, true),
        4 => componentes(gfx, ix, iy, iw, est, i, alvos),
        _ => pronto(gfx, ix, iy, iw, est, i, alvos),
    }

    let fy = c.baixo() + 18.0;
    let (prox_w, texto, icone, acao) = match i.etapa {
        4 if i.atualizar => (200.0, "Atualizar", ic::BAIXAR, Acao::InstInstalar),
        4 => (200.0, "Instalar", ic::BAIXAR, Acao::InstInstalar),
        ULTIMA => (230.0, "Abrir o launcher", ic::PLAY, Acao::InstAbrir),
        n => (150.0, "Próximo", ic::AVANCAR, Acao::InstPasso(n + 1)),
    };
    let falta = i.etapa >= 2 && (!est.foto.pasta_ok || i.destino.is_none());
    let rp = Ret::new(x + w - prox_w, fy, prox_w, 40.0);
    botao(gfx, est, alvos, rp, icone, texto, EstiloBotao::Principal, acao, falta);
    if i.etapa > 1 && i.etapa < ULTIMA {
        let rv = Ret::new(rp.x - 12.0 - 130.0, fy, 130.0, 40.0);
        botao(gfx, est, alvos, rv, ic::VOLTAR, "Voltar", EstiloBotao::Secundario, Acao::InstPasso(i.etapa - 1), false);
    }
}

fn idioma(gfx: &Gfx, x: f32, y: f32, w: f32, est: &Estado, alvos: &mut Vec<Alvo>) {
    let y = cabecalho(gfx, x, y, w, "Escolha o idioma", "Vale para o launcher e para o menu dentro do jogo. Dá para trocar depois, no próprio launcher.");
    let lw = (w - 14.0) / 2.0;
    for (n, (tag, nome)) in crate::i18n::idiomas().enumerate() {
        let r = Ret::new(x + (n % 2) as f32 * (lw + 14.0), y + (n / 2) as f32 * 58.0, lw, 48.0);
        let ativo = tag == crate::i18n::atual();
        cartao(gfx, est, &r, ativo);
        gfx.texto_meio(nome, Estilo::Forte, Ret::new(r.x + 44.0, r.y, r.w - 56.0, r.h), Alinha::Esq, theme::TEXTO);
        alvos.push(Alvo { r, acao: Acao::DefinirIdioma(tag), focavel: true });
    }
}

/// Um cartão de escolha única, com a bolinha à esquerda.
fn cartao(gfx: &Gfx, est: &Estado, r: &Ret, ativo: bool) {
    let hover = est.hover_em(r);
    if ativo {
        gfx.degrade("inst_cartao", &[(0.0, theme::ROSA.a(0.24)), (1.0, theme::LARANJA.a(0.08))], *r, 12.0, (r.x, r.y), (r.direita(), r.y));
        gfx.contorno(*r, 12.0, theme::CORAL.a(0.7), 1.0);
    } else {
        gfx.arredondado(*r, 12.0, Cor(1.0, 1.0, 1.0, if hover { 0.07 } else { 0.035 }));
        gfx.contorno(*r, 12.0, if hover { theme::BORDA_FORTE } else { theme::BORDA }, 1.0);
    }
    if est.focado_em(r) {
        theme::foco(gfx, *r, 12.0);
    }
    gfx.anel(r.x + 24.0, r.centro_y(), 8.0, if ativo { theme::CORAL } else { theme::BORDA_FORTE }, 1.5);
    if ativo {
        gfx.circulo(r.x + 24.0, r.centro_y(), 4.0, theme::CORAL);
    }
}

fn pasta(gfx: &Gfx, x: f32, y: f32, w: f32, est: &Estado, i: &Inst, alvos: &mut Vec<Alvo>) {
    let mut y = cabecalho(gfx, x, y, w, "Onde está o jogo?", "É a pasta que tem o arquivo MicrosoftGame.Config. Se você escolher uma pasta acima ou abaixo dela, o instalador acha a certa.");
    let f = &est.foto;
    y = if i.procurando {
        item(gfx, est, alvos, x, y, w, NivelSaude::Aviso, "Procurando o jogo nos seus discos…", None)
    } else if f.pasta_ok {
        item(gfx, est, alvos, x, y, w, NivelSaude::Ok, &format!("Jogo encontrado em {}", est.cfg.game_dir), None)
    } else if est.cfg.game_dir.is_empty() {
        item(gfx, est, alvos, x, y, w, NivelSaude::Aviso, "Ainda não achei o jogo. Clique em Escolher pasta.", None)
    } else {
        item(gfx, est, alvos, x, y, w, NivelSaude::Erro, &f.pasta_msg, None)
    } + 6.0;
    botao(gfx, est, alvos, Ret::new(x, y, 200.0, 40.0), ic::PASTA, "Escolher pasta…", EstiloBotao::Principal, Acao::EscolherJogo, false);
    botao(gfx, est, alvos, Ret::new(x + 212.0, y, 210.0, 40.0), ic::SYNC, "Procurar sozinho", EstiloBotao::Secundario, Acao::InstProcurar, i.procurando);
    y += 64.0;

    let (Some((d, motivo)), true) = (&i.destino, f.pasta_ok) else { return };
    gfx.texto("Onde o Acontese vai ficar", Estilo::Sub, Ret::new(x, y, w, 24.0), Alinha::Esq, theme::TEXTO);
    y += 32.0;
    y = item(gfx, est, alvos, x, y, w, NivelSaude::Ok, &d.display().to_string(), Some(("Mudar pasta", Acao::InstDestino)));
    let porque = match motivo {
        _ if i.atualizar => "Já há um Acontese aqui: ele será atualizado, e os seus saves e configurações ficam.",
        Motivo::PastaDoJogo => "Fica na pasta do jogo, em arquivos só dele. Nenhum arquivo do jogo é alterado.",
        Motivo::DiscoDoWindows => "O jogo está num disco do Windows, que o Linux pode abrir só para leitura. Por isso o Acontese fica numa pasta sua e só lê o jogo.",
        Motivo::SemGravar => "Não dá para gravar na pasta do jogo. Por isso o Acontese fica numa pasta sua e só lê o jogo.",
        Motivo::Escolhida => "O Acontese fica na pasta que você escolheu e só lê o jogo.",
    };
    gfx.paragrafo(porque, Estilo::Pequeno, Ret::new(x, y + 2.0, w, 40.0), theme::TEXTO_DIM);
}

fn componentes(gfx: &Gfx, x: f32, y: f32, w: f32, est: &Estado, i: &Inst, alvos: &mut Vec<Alvo>) {
    let mut y = cabecalho(gfx, x, y, w, "O que vai ser instalado", "O necessário já vem no instalador. Embaixo, o que é opcional.");
    let fixos: &[&str] = if cfg!(windows) {
        &["Motor do Acontese, com o vkd3d para a RX 580", "DirectX 12 (Agility SDK) e Visual C++, da Microsoft", "DittoSR, FSR e geração de quadros"]
    } else {
        &[
            "Motor do Acontese, com o vkd3d para a RX 580",
            "DirectX 12 (Agility SDK) e Visual C++, da Microsoft",
            "DittoSR, FSR e geração de quadros",
            "Proton, que roda o jogo no Linux: baixa cerca de 600 MB dos endereços oficiais",
        ]
    };
    for t in fixos {
        theme::item_check(gfx, x + 4.0, y, w - 8.0, NivelSaude::Ok, t);
        y += 27.0;
    }
    #[cfg(not(windows))]
    if let Some(s) = est.exame.as_ref().map(|e| &e.sistema) {
        let senha = (!s.instalar.is_empty()).then(|| (NivelSaude::Aviso, format!("O sistema vai pedir a sua senha para instalar: {}", s.pacotes)));
        if let Some((nivel, t)) = s.impede.first().map(|t| (NivelSaude::Erro, t.clone())).or(senha) {
            theme::item_check(gfx, x + 4.0, y, w - 8.0, nivel, &t);
            y += 27.0;
        }
    }
    y += 10.0;
    y = opcao(
        gfx,
        est,
        alvos,
        (x, y, w),
        "Mod menu (INDIANO MOD)",
        "Só para jogar offline. É baixado da página do projeto; o antivírus pode estranhar. Dá para pôr ou tirar depois.",
        Some("EXPERIMENTAL"),
        i.mod_menu,
        Acao::InstMod,
    );
    y = opcao(gfx, est, alvos, (x, y, w), "Criar atalho", "Na área de trabalho e no menu de aplicativos.", None, i.atalhos, Acao::InstAtalhos);

    let gb = |b: u64| super::telas::virgula(b as f64 / f64::from(1 << 30), 1);
    let usa = instalador::pacote().map_or(0, |p| p.aberto) + if cfg!(windows) { 0 } else { 3 << 30 };
    if let Some(livre) = i.livre {
        let texto = format!("Espaço livre: {} GB. A instalação usa {} GB, e jogando os shaders chegam a uns {} GB.", gb(livre), gb(usa), instalador::ESPACO_SHADERS >> 30);
        let cor = if livre < usa + instalador::ESPACO_SHADERS { theme::AMARELO } else { theme::TEXTO_SUAVE };
        gfx.paragrafo(&texto, Estilo::Pequeno, Ret::new(x, y + 4.0, w, 36.0), cor);
    }
}

/// Uma linha com título, explicação e a chave de ligar.
#[allow(clippy::too_many_arguments)]
fn opcao(gfx: &Gfx, est: &Estado, alvos: &mut Vec<Alvo>, (x, y, w): (f32, f32, f32), titulo: &str, texto: &str, etiqueta: Option<&str>, ligada: bool, acao: Acao) -> f32 {
    let lw = w - 100.0;
    let h = gfx.altura_paragrafo(texto, Estilo::Pequeno, lw);
    let r = Ret::new(x, y, w, 43.0 + h);
    let hover = est.hover_em(&r);
    gfx.arredondado(r, 12.0, Cor(1.0, 1.0, 1.0, if hover { 0.07 } else { 0.035 }));
    gfx.contorno(r, 12.0, if hover { theme::BORDA_FORTE } else { theme::BORDA }, 1.0);
    if est.focado_em(&r) {
        theme::foco(gfx, r, 12.0);
    }
    let (tw, _) = gfx.texto(titulo, Estilo::Forte, Ret::new(r.x + 16.0, r.y + 9.0, lw, 20.0), Alinha::Esq, theme::TEXTO);
    if let Some(e) = etiqueta {
        theme::etiqueta(gfx, r.x + 26.0 + tw, r.y + 19.0, e, theme::AMARELO);
    }
    gfx.paragrafo(texto, Estilo::Pequeno, Ret::new(r.x + 16.0, r.y + 32.0, lw, h + 2.0), theme::TEXTO_DIM);
    theme::chave(gfx, r.direita() - 16.0, r.centro_y(), ligada, hover);
    alvos.push(Alvo { r, acao, focavel: true });
    r.baixo() + 8.0
}

fn pronto(gfx: &Gfx, x: f32, y: f32, w: f32, est: &Estado, i: &Inst, alvos: &mut Vec<Alvo>) {
    let mut y = cabecalho(gfx, x, y, w, "Tudo certo!", "Abra o launcher e clique em Jogar. A primeira abertura demora alguns minutos, porque o jogo prepara os shaders para a sua placa.");
    if let Some((d, _)) = &i.destino {
        y = item(gfx, est, alvos, x, y, w, NivelSaude::Ok, &format!("Instalado em {}", d.display()), None);
    }
    if i.mod_menu && instalador::mod_instalado() {
        y = item(gfx, est, alvos, x, y, w, NivelSaude::Ok, if cfg!(windows) {
            "Mod menu instalado: com o jogo em janela, F4 ou RB + esquerda abre"
        } else {
            "Mod menu instalado: no jogo, F4 ou RB + esquerda abre"
        }, None);
    }
    for a in i.feito.iter().flatten() {
        y += gfx.paragrafo(a, Estilo::Corpo, Ret::new(x + 4.0, y + 4.0, w - 8.0, 80.0), theme::AMARELO) + 14.0;
    }
    y += 6.0;
    botao(gfx, est, alvos, Ret::new(x, y, 210.0, 40.0), ic::SALVAR, "Importar saves…", EstiloBotao::Secundario, Acao::ImportarSaves, est.ocupado());
    let h = gfx.paragrafo(
        "Já jogava em outra instalação do Acontese ou do VIctory? Traga os seus saves para cá. Dá para fazer depois, na página Saves.",
        Estilo::Pequeno,
        Ret::new(x + 226.0, y + 3.0, w - 230.0, 60.0),
        theme::TEXTO_DIM,
    );
    y += (h + 12.0).max(54.0);
    if cfg!(windows) {
        gfx.paragrafo(
            "Opcional para a RX 580: no launcher, a página Compatibilidade explica a correção da memória da placa e o driver RADV, com os riscos.",
            Estilo::Pequeno,
            Ret::new(x, y + 8.0, w, 40.0),
            theme::TEXTO_DIM,
        );
    }
}
