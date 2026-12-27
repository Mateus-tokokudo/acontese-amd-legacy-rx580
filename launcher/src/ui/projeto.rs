// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Equipe Acontese (Acontese AMD Legacy). Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! O aviso de que o Acontese é gratuito: na primeira abertura de cada versão e em Configurações › Sobre. Em português,
//! ele também diz como ajudar por Pix, que só existe no Brasil.

use super::gfx::{Alinha, Estilo, Gfx, Ret};
use super::theme::{self, EstiloBotao, ic};
use super::wizard::botao;
use super::{Acao, Alvo, Estado};

/// A chave Pix do projeto (aleatória).
pub const PIX: &str = "76a6cd3e-9710-4a90-989d-432c4d7490e7";

const TITULO: &str = "O Acontese é gratuito, e sempre vai ser";
const GOLPE: &str = "Tem gente se passando pela equipe do Acontese e vendendo o nosso port. Não compre: nós não vendemos nada, e o port nunca vai ser pago. Se alguém cobrou de você, foi golpe. Baixe sempre da página oficial.";
const AJUDA_TITULO: &str = "Quer dar uma força?";
const AJUDA: &str = "O que mais pesa hoje são as assinaturas do Claude, a ferramenta que a gente usa para otimizar o jogo na RX 580. Se o port te divertiu e você quiser ajudar a manter isso, qualquer valor no Pix já faz diferença. Só se quiser e puder: quem não doa joga exatamente a mesma versão.";

fn com_pix() -> bool {
    crate::i18n::atual() == "pt-BR"
}

/// A altura do texto e dos botões de `conteudo`.
fn altura(gfx: &Gfx, w: f32) -> f32 {
    let golpe = gfx.altura_paragrafo(GOLPE, Estilo::Corpo, w) + 14.0 + 34.0;
    if com_pix() { golpe + 24.0 + 26.0 + gfx.altura_paragrafo(AJUDA, Estilo::Corpo, w) + 14.0 + 40.0 } else { golpe }
}

fn conteudo(gfx: &Gfx, est: &Estado, alvos: &mut Vec<Alvo>, x: f32, mut y: f32, w: f32) {
    let largura = |t: &str| gfx.medir(t, Estilo::Botao).0 + 56.0;
    y += gfx.paragrafo(GOLPE, Estilo::Corpo, Ret::new(x, y, w, 200.0), theme::TEXTO) + 14.0;
    let r = Ret::new(x, y, largura("Página oficial"), 34.0);
    botao(gfx, est, alvos, r, ic::ABRIR, "Página oficial", EstiloBotao::Secundario, Acao::AbrirLink(crate::atualizar::PAGINA.to_owned()), false);
    let d = Ret::new(r.direita() + 10.0, y, largura("Discord"), 34.0);
    botao(gfx, est, alvos, d, ic::GLOBO, "Discord", EstiloBotao::Secundario, Acao::AbrirLink(crate::atualizar::DISCORD.to_owned()), false);
    if !com_pix() {
        return;
    }
    y += 34.0 + 12.0;
    gfx.linha(x, y, x + w, y, theme::LINHA, 1.0);
    y += 12.0;
    gfx.texto(AJUDA_TITULO, Estilo::Forte, Ret::new(x, y, w, 20.0), Alinha::Esq, theme::LARANJA);
    y += 26.0;
    y += gfx.paragrafo(AJUDA, Estilo::Corpo, Ret::new(x, y, w, 200.0), theme::TEXTO_DIM) + 14.0;
    let bw = largura("Copiar chave Pix");
    let caixa = Ret::new(x, y, w - bw - 10.0, 40.0);
    gfx.arredondado(caixa, 10.0, theme::FUNDO.a(0.7));
    gfx.contorno(caixa, 10.0, theme::BORDA, 1.0);
    gfx.texto_meio(PIX, Estilo::Mono, Ret::new(caixa.x + 14.0, caixa.y, caixa.w - 20.0, caixa.h), Alinha::Esq, theme::TEXTO);
    botao(gfx, est, alvos, Ret::new(x + w - bw, y, bw, 40.0), ic::COPIAR, "Copiar chave Pix", EstiloBotao::Destaque, Acao::CopiarPix, false);
}

/// O painel do Sobre; devolve a altura dele.
pub fn painel(gfx: &Gfx, est: &Estado, alvos: &mut Vec<Alvo>, x: f32, y: f32, w: f32) -> f32 {
    let h = 46.0 + altura(gfx, w - 36.0) + 18.0;
    theme::painel(gfx, Ret::new(x, y, w, h), 16.0);
    theme::titulo_secao(gfx, x + 18.0, y + 16.0, w - 36.0, ic::AVISO, TITULO);
    conteudo(gfx, est, alvos, x + 18.0, y + 46.0, w - 36.0);
    h
}

/// O aviso por cima da janela inteira, com o botão de fechar.
pub fn sobreposto(gfx: &Gfx, janela: Ret, est: &Estado, alvos: &mut Vec<Alvo>) {
    gfx.fundo(janela, janela, super::gfx::Enquadra::Centro, true, 0.94);
    gfx.retangulo(janela, theme::FUNDO.a(0.6));
    let w = 640.0f32.min(janela.w - 40.0);
    let h = 84.0 + altura(gfx, w - 56.0) + 22.0 + 44.0 + 24.0;
    let r = Ret::new((janela.w - w) * 0.5, ((janela.h - h) * 0.5).max(10.0), w, h);
    theme::painel(gfx, r, 18.0);
    gfx.arredondado(r, 18.0, theme::FUNDO.a(0.35));
    let selo = Ret::new(r.x + 28.0, r.y + 24.0, 40.0, 40.0);
    gfx.degrade("projeto_icone", &theme::POR_DO_SOL, selo, 12.0, (selo.x, selo.y), (selo.direita(), selo.baixo()));
    gfx.texto_meio(ic::ESCUDO, Estilo::Icone, selo, Alinha::Centro, theme::ESCURO);
    gfx.texto_meio(TITULO, Estilo::Sub, Ret::new(selo.direita() + 16.0, selo.y, r.direita() - selo.direita() - 44.0, 40.0), Alinha::Esq, theme::TEXTO);
    let bw = gfx.medir("Entendi", Estilo::Botao).0 + 76.0;
    // O primeiro da fila do teclado e do controle.
    botao(gfx, est, alvos, Ret::new(r.direita() - 28.0 - bw, r.baixo() - 24.0 - 44.0, bw, 44.0), ic::OK, "Entendi", EstiloBotao::Principal, Acao::FecharAviso, false);
    conteudo(gfx, est, alvos, r.x + 28.0, r.y + 84.0, w - 56.0);
    let nota = Ret::new(r.x + 28.0, r.baixo() - 24.0 - 44.0, w - 56.0 - bw - 16.0, 44.0);
    gfx.texto_meio("Este aviso fica guardado em Configurações > Sobre.", Estilo::Pequeno, nota, Alinha::Esq, theme::TEXTO_SUAVE);
}
