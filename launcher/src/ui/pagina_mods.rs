// SPDX-License-Identifier: GPL-3.0-or-later
// Do AconteseNvidia 1.12.1, de baianoleek e badDevelopper; modificado em 2026 pela Equipe Acontese (Acontese AMD Legacy).
// Termos adicionais (GPL-3.0, seção 7): PROVENANCE.md.
//! A página Mods: os carros, o mod menu e os arquivos da pasta `mods`. Tudo vem desligado.

use crate::carros::{self, Situacao};
use crate::instalador;
use crate::mods;

use super::super::theme::{EstiloBotao, ic};
use super::{Acao, Alvo, L, Ret, botao, theme};
use super::super::gfx::{Cor, Estilo};

/// Um botão de [`linha_botoes`].
type Botao<'a> = (&'a str, &'a str, EstiloBotao, Acao);

/// Uma linha com botões à direita, o último na ponta.
fn linha_botoes(l: &mut L, titulo: &str, descricao: &str, etiq: Option<(&str, Cor)>, botoes: Vec<Botao>) {
    let larguras: Vec<f32> = botoes.iter().map(|b| (l.gfx.medir(b.1, Estilo::Botao).0 + 56.0).max(112.0)).collect();
    let total = larguras.iter().sum::<f32>() + 10.0 * botoes.len().saturating_sub(1) as f32;
    let r = Ret::new(l.x, l.y, l.w, super::LINHA_H);
    theme::linha_config(l.gfx, r, titulo, descricao, etiq, total, false, false, l.primeira);
    l.primeira = false;
    l.y += super::LINHA_H;
    let mut x = r.direita() - 18.0 - total;
    let ocupado = l.est.ocupado();
    for ((icone, rotulo, estilo, acao), w) in botoes.into_iter().zip(larguras) {
        // Abrir uma página não atrapalha a tarefa em curso; mexer na pasta, sim.
        let desab = ocupado && !matches!(acao, Acao::AbrirLink(_) | Acao::AbrirPasta(_));
        botao(l.gfx, l.est, l.alvos, Ret::new(x, r.centro_y() - 17.0, w, 34.0), icone, rotulo, estilo, acao, desab);
        x += w + 10.0;
    }
}

pub fn pagina(l: &mut L) {
    match l.est.subaba {
        0 => pagina_carros(l),
        _ => pagina_arquivos(l),
    }
}

fn pagina_carros(l: &mut L) {
    let est = l.est;
    let lista = carros::lista();
    let instalado = |s: &Situacao| matches!(s, Situacao::Instalado | Situacao::PorFora);
    let algum = est.foto.carros.iter().any(instalado);

    l.secao(ic::VELOCIMETRO, "Carros de mod", 1);
    let descricao = match (est.cfg.carros, algum) {
        (true, true) if est.cfg.mod_menu => "Ligados. No jogo: F4, VEÍCULOS, CARROS DE MOD",
        (true, true) => "Ligados. No jogo, F4 abre a lista dos carros novos",
        (true, false) => "Ligados, mas falta instalar um carro",
        (false, true) => "Desligados: os carros instalados não entram no jogo",
        (false, false) => "Desligados. Instale um carro aqui embaixo e ligue para ele entrar no jogo",
    };
    l.tog("Usar os carros no jogo", descricao, "carros", est.cfg.carros, Some(("EXPERIMENTAL", theme::AMARELO)));
    l.fim_secao();

    let esperando = est.carro_esperado();
    l.secao(ic::BAIXAR, "Carros para instalar", lista.carros.len());
    for (c, situacao) in lista.carros.iter().zip(&est.foto.carros) {
        let titulo = format!("{} · {}", c.nome, c.autor);
        let pagina = (ic::ABRIR, "Página", EstiloBotao::Fantasma, Acao::AbrirLink(c.pagina.clone()));
        let remover = (ic::CANCELAR, "Remover", EstiloBotao::Secundario, Acao::RemoverCarro(c.id.clone()));
        let baixar = (ic::BAIXAR, "Baixar", EstiloBotao::Destaque, Acao::BaixarCarro(c.id.clone()));
        let ja_baixei = (ic::ARQUIVO, "Já baixei", EstiloBotao::Fantasma, Acao::EscolherCarro(c.id.clone()));
        let (descricao, etiq, botoes) = match situacao {
            _ if esperando.as_deref() == Some(c.id.as_str()) => (
                "Clique em BAIXAR na página do autor. Quando o arquivo chegar, instala sozinho",
                Some(("ESPERANDO", theme::AMARELO)),
                vec![ja_baixei, (ic::FECHAR, "Cancelar", EstiloBotao::Secundario, Acao::CancelarCarro)],
            ),
            Situacao::Livre => (c.resumo.as_str(), None, vec![ja_baixei, baixar]),
            Situacao::Instalado => (c.resumo.as_str(), Some(("INSTALADO", theme::VERDE)), vec![pagina, remover]),
            Situacao::PorFora => ("Instalado à mão: o launcher não mexe nele", Some(("INSTALADO", theme::VERDE)), vec![pagina]),
            Situacao::Incompleto => ("Faltam arquivos dele na pasta de mods: baixe de novo ou remova", Some(("INCOMPLETO", theme::VERMELHO)), vec![baixar, remover]),
        };
        linha_botoes(l, &titulo, descricao, etiq, botoes);
    }
    l.fim_secao();

    let k = &lista.carloader;
    l.secao(ic::PACOTE, "Como funciona", 1);
    let etiq = est.foto.tem_carloader.then_some(("INSTALADO", theme::VERDE));
    let ver = (ic::ABRIR, "Página", EstiloBotao::Fantasma, Acao::AbrirLink(k.pagina.clone()));
    linha_botoes(l, &format!("Car Loader {} · {}", k.versao, k.autor), "Põe os carros no jogo. Vem sozinho da página oficial, junto com o primeiro carro", etiq, vec![ver]);
    l.fim_secao();
    l.nota("Os carros são de quem os fez: cada um é baixado na página do autor. O launcher só aceita o arquivo que já conferimos e não abre nenhum instalador que venha junto. Se o jogo fechar ou travar com eles, desligue a chave lá em cima.");
}

fn pagina_arquivos(l: &mut L) {
    let est = l.est;
    let (tem_menu, ocupado) = (instalador::mod_instalado(), est.ocupado());
    l.secao(ic::CONTROLE, "Mod menu", if tem_menu { 2 } else { 1 });
    if tem_menu {
        l.tog("Mod menu (INDIANO MOD)", "No jogo, F4 ou RB + esquerda abre o menu. Só para jogar offline", "mod_menu", est.cfg.mod_menu, Some(("EXPERIMENTAL", theme::AMARELO)));
        l.acao("Remover o mod menu", "Apaga os arquivos do INDIANO MOD; o jogo e os saves ficam", ic::CANCELAR, "Remover", EstiloBotao::Secundario, Acao::ModRemover, ocupado);
    } else {
        l.acao("Mod menu (INDIANO MOD)", "Só para jogar offline. É baixado da página do projeto; o antivírus pode estranhar", ic::BAIXAR, "Instalar", EstiloBotao::Secundario, Acao::ModInstalar, ocupado);
    }
    l.fim_secao();

    let lista = &est.foto.mods;
    let pasta = mods::pasta().to_string_lossy().into_owned();
    l.secao(ic::PASTA, "Outros mods", 1 + lista.len().max(1));
    linha_botoes(
        l,
        "Pasta mods",
        &pasta,
        None,
        vec![
            (ic::ATUALIZAR, "Atualizar lista", EstiloBotao::Fantasma, Acao::RecarregarMods),
            (ic::PASTA, "Abrir pasta", EstiloBotao::Secundario, Acao::AbrirPasta(pasta.clone())),
        ],
    );
    if lista.is_empty() {
        l.linha("Nenhum mod encontrado", "Coloque arquivos .dll ou .asi na pasta mods e eles aparecem aqui, desligados", None, 0.0);
    }
    for nome in lista {
        let ligado = mods::ligado(&est.cfg, nome);
        let r = l.linha(nome, if ligado { "Ligado: entra com o jogo" } else { "Desligado" }, None, theme::LARGURA_CHAVE);
        theme::chave(l.gfx, r.direita() - 18.0, r.centro_y(), ligado, est.hover_em(&r));
        l.alvos.push(Alvo { r, acao: Acao::AlternarMod(nome.clone()), focavel: true });
    }
    l.fim_secao();
    l.nota("Um mod roda dentro do jogo com as mesmas permissões que ele: ligue só os de quem você confia. Mods feitos para outros ports podem não funcionar aqui; se o jogo não abrir, desligue o último que você ligou.");
}
